//! # daylight-source-core
//!
//! The source app's core: everything `apps/daylight-source` does that is
//! not a window. One method per shell command, same wire types
//! ([`wire`]), no Tauri, no daemon. The dead-drop transport (ADR-0009
//! option c, `docs/PRODUCT_PLAN.md` §2.6) needs no x0xd, so this crate
//! never starts, discovers or talks to one.
//!
//! ```text
//! shell command        core method            what happens
//! ─────────────        ───────────            ────────────
//! app_state            app_state              read state.json, passcodes.json, queue/
//! acknowledge_hiding   acknowledge_hiding     state.json.understood = true
//! scan_invite          scan_invite            Err: the shell's camera supplies the payload
//! parse_invite         parse_invite           from_qr_payload (verifies) → InviteSummary
//! seal_submission      seal_submission        Sender::from_invite (memory) → strip JPEG/PNG
//!                                             → Sender::seal → OfflineQueue::enqueue
//! submit_envelope      submit_envelope        put + set slot pointer; on failure: stays queued
//! queue_list           queue_list             ids + sizes from queue/
//! queue_flush          queue_flush            OfflineQueue::flush over the store
//! wipe_everything      wipe_everything        DuressWipe::wipe_all + shred state + clear memory
//! set_passcodes        set_passcodes          PasscodeHashes::new → passcodes.json
//! check_passcode       check_passcode         Normal→Open · Duress→wipe, Wiped · Wrong→Wrong
//! ```
//!
//! ## What is on disk under `data_dir`
//!
//! | Path | Holds | Never holds |
//! |---|---|---|
//! | `state.json` | `understood`, `duress_set` | — |
//! | `passcodes.json` | two salted BLAKE3 keyed hashes (`daylight_intake::PasscodeHashes`) | a passcode |
//! | `queue/<id>.drop` | sealed envelopes (ciphertext, reporter id, slot token, ephemeral signing *public* key) | plaintext, any secret key |
//!
//! The ephemeral `Source` identity lives inside a `daylight_intake::Sender`
//! for the duration of one [`SourceCore::seal_submission`] call and is
//! zeroized when that call returns. It is never parked — not in a file,
//! not in the OS keystore, not even under `MemoryWrappingKey`, because
//! nothing needs it after the envelope is signed. Invite payloads are
//! parsed on each call and never cached. Plaintext exists only inside
//! `seal_submission`, in types that zeroize on drop.
//!
//! ## Timing
//!
//! Calm timing (`docs/DESIGN_CONTRACT_SOURCE_INTAKE.md`) is the shell's
//! job. This crate is simply fast: `parse_invite` and `seal_submission`
//! touch no network and finish in milliseconds; only `submit_envelope`
//! and `queue_flush` reach a store, and both degrade to "still queued"
//! rather than fail when it is unreachable.
//!
//! ## Pre-production seams
//!
//! Each is marked `SEAM` at its site. Rows belong in `docs/ARCHITECTURE.md`
//! §7 (this crate must not edit that file).
//!
//! 1. **Scanner.** [`SourceCore::scan_invite`] always errs; the shell's
//!    camera plugin hands the payload to `parse_invite`.
//! 2. **Stripper coverage.** JPEG and PNG only ([`strip`]); everything
//!    else passes through and is reported with an empty `removed`.
//! 3. **Default store is `DevFs`** ([`StorageConfig::DevFs`]): a directory
//!    on the source's own device, which no reporter can poll. Production
//!    is `StorageConfig::Autonomi` chosen by the invite's `store_hint`.
//! 4. **Duress hashes are fast BLAKE3** and **secure delete is
//!    overwrite-then-remove** — inherited from `daylight-intake` seams 3
//!    and 4, unchanged here.
//! 5. **A passcode without a duress code** stores a random, unguessable
//!    duress placeholder (`PasscodeHashes` requires two); `duress_set`
//!    in `state.json` is what the surface sees.

#![forbid(unsafe_code)]

pub mod strip;
pub mod wire;

/// Re-exported so a shell built with the `autonomi` feature can configure
/// `StorageConfig::Autonomi` without depending on `daylight-storage`.
#[cfg(feature = "autonomi")]
pub use daylight_storage::AutonomiConfig;

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use daylight_identity::{four_word_address, now_millis};
use daylight_intake::{
    slot_namespace, DuressWipe, IntakeError, Invite, InvitePayload, OfflineQueue, PasscodeHashes,
    QueueId, Sender, Verdict,
};
use daylight_protocol::{
    to_canonical_bytes, AutonomiAddress, CanonicalError, ContentRef, IdentityId, SignedRecord,
};
use daylight_storage::{ContentStore, DevFsStore, PointerIndex, StorageError};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use zeroize::Zeroizing;

use strip::RecordingStripper;
use wire::{
    AppState, FlushResult, InviteSummary, PasscodeCheck, Passcodes, QueueItem, SealedEnvelope,
    SubmitOutcome,
};

/// Errors from the source core. The shell flattens them with
/// `to_string()`; nothing in a message is secret.
#[derive(Debug, Error)]
pub enum SourceError {
    /// The intake crate refused (bad invite, spent slot, malformed file…).
    #[error(transparent)]
    Intake(#[from] IntakeError),
    /// The store refused.
    #[error(transparent)]
    Storage(#[from] StorageError),
    /// A record could not be canonicalized.
    #[error(transparent)]
    Canonical(#[from] CanonicalError),
    /// Filesystem failure under `data_dir`.
    #[error("io {path}: {source}")]
    Io {
        /// Path involved.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
    /// A state file that does not parse.
    #[error("malformed {0}")]
    Malformed(String),
    /// Caller input refused.
    #[error("invalid input: {0}")]
    Invalid(String),
    /// No queued or pending envelope with that id.
    #[error("no such envelope: {0}")]
    NotFound(String),
    /// [`SourceCore::scan_invite`]: there is no camera in the core.
    #[error("scanner not available in core; the shell supplies the payload")]
    ScannerUnavailable,
    /// No store could be reached.
    #[error("store unavailable: {0}")]
    StoreUnavailable(String),
    /// The OS random source failed.
    #[error("random: {0}")]
    Random(String),
}

/// Result alias.
pub type Result<T> = std::result::Result<T, SourceError>;

// ---------------------------------------------------------------------------
// Storage
// ---------------------------------------------------------------------------

/// A store the dead-drop slots live on: content plus pointers. Blanket
/// implemented for every `ContentStore + PointerIndex`.
pub trait SlotStore: ContentStore + PointerIndex {}
impl<T: ContentStore + PointerIndex + ?Sized> SlotStore for T {}

/// Which store the slots live on.
#[derive(Clone)]
pub enum StorageConfig {
    /// `daylight_storage::DevFsStore` at this directory.
    ///
    /// SEAM (source-core default store): a directory on the source's own
    /// device is not a dead-drop anyone can poll. Development and tests
    /// only. Production target: `StorageConfig::Autonomi`, the backend
    /// named by the invite's `store_hint`. Trigger: F-4 wiring of the
    /// reporter-pre-funded slots (`daylight-intake` seam 2).
    DevFs(PathBuf),
    /// The real Autonomi network. Connecting takes seconds and may fail;
    /// [`SourceCore::open`] still succeeds and reports `online: false`,
    /// and every submit or flush retries the connection.
    #[cfg(feature = "autonomi")]
    Autonomi(daylight_storage::AutonomiConfig),
    /// An already-built store. Embedders and tests (a store that fails on
    /// demand is how the offline path is exercised).
    Custom(Arc<dyn SlotStore>),
}

impl fmt::Debug for StorageConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DevFs(p) => f.debug_tuple("DevFs").field(p).finish(),
            #[cfg(feature = "autonomi")]
            Self::Autonomi(c) => f.debug_tuple("Autonomi").field(c).finish(),
            Self::Custom(_) => f.write_str("Custom(..)"),
        }
    }
}

/// How to open a [`SourceCore`].
#[derive(Debug, Clone)]
pub struct SourceConfig {
    /// Where the three state files and the queue live. Created 0700.
    pub data_dir: PathBuf,
    /// Where the slots live.
    pub storage: StorageConfig,
}

impl SourceConfig {
    /// Development default: everything under `data_dir`, slots on a
    /// `DevFs` store at `data_dir/store` (SEAM 3 in the crate docs).
    pub fn dev_fs_under(data_dir: impl Into<PathBuf>) -> Self {
        let data_dir = data_dir.into();
        let store = data_dir.join("store");
        Self {
            data_dir,
            storage: StorageConfig::DevFs(store),
        }
    }
}

/// Object-safe wrapper so the intake crate's generic `flush<S>` can take
/// a store chosen at runtime.
struct DynStore(Arc<dyn SlotStore>);

#[async_trait]
impl ContentStore for DynStore {
    async fn put(&self, bytes: &[u8]) -> daylight_storage::Result<ContentRef> {
        self.0.put(bytes).await
    }
    async fn get(&self, address: &AutonomiAddress) -> daylight_storage::Result<Vec<u8>> {
        ContentStore::get(&*self.0, address).await
    }
}

#[async_trait]
impl PointerIndex for DynStore {
    async fn set(
        &self,
        namespace: &str,
        key: &str,
        target: &ContentRef,
    ) -> daylight_storage::Result<()> {
        self.0.set(namespace, key, target).await
    }
    async fn get(
        &self,
        namespace: &str,
        key: &str,
    ) -> daylight_storage::Result<Option<ContentRef>> {
        PointerIndex::get(&*self.0, namespace, key).await
    }
}

// ---------------------------------------------------------------------------
// Persisted state
// ---------------------------------------------------------------------------

const STATE_FILE: &str = "state.json";
const PASSCODES_FILE: &str = "passcodes.json";
const QUEUE_DIR: &str = "queue";
const STATE_VERSION: u16 = 1;

/// `state.json`: the two booleans the surface needs that nothing else
/// records.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct StateFile {
    v: u16,
    #[serde(default)]
    understood: bool,
    #[serde(default)]
    duress_set: bool,
}

/// One sealed envelope held in memory for the session, so
/// `submit_envelope` can write it without re-reading the queue file.
/// Ciphertext only; the queue file on disk is the copy that survives.
#[derive(Clone)]
struct Pending {
    bytes: Zeroizing<Vec<u8>>,
    recipient: IdentityId,
    slot: Zeroizing<String>,
}

// ---------------------------------------------------------------------------
// The core
// ---------------------------------------------------------------------------

/// The source app's core. `Send + Sync`; one per app.
pub struct SourceCore {
    data_dir: PathBuf,
    storage: StorageConfig,
    store: tokio::sync::Mutex<Option<Arc<DynStore>>>,
    online: AtomicBool,
    pending: Mutex<HashMap<String, Pending>>,
}

impl fmt::Debug for SourceCore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SourceCore")
            .field("data_dir", &self.data_dir)
            .field("storage", &self.storage)
            .field("online", &self.online.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

impl SourceCore {
    /// Open the core: create `data_dir` (0700) and connect the store. A
    /// store that cannot be reached is not fatal — the app opens offline.
    pub async fn open(config: SourceConfig) -> Result<Self> {
        fsutil::create_private_dir(&config.data_dir)?;
        let core = Self {
            data_dir: config.data_dir,
            storage: config.storage,
            store: tokio::sync::Mutex::new(None),
            online: AtomicBool::new(false),
            pending: Mutex::new(HashMap::new()),
        };
        core.queue()?; // the queue directory exists from the first open
                       // Best effort now; retried on every submit / flush.
        let _ = core.store().await;
        Ok(core)
    }

    /// The data directory.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    fn state_path(&self) -> PathBuf {
        self.data_dir.join(STATE_FILE)
    }
    fn passcodes_path(&self) -> PathBuf {
        self.data_dir.join(PASSCODES_FILE)
    }
    fn queue_dir(&self) -> PathBuf {
        self.data_dir.join(QUEUE_DIR)
    }

    /// Open the queue, creating its directory (a wipe removes it).
    fn queue(&self) -> Result<OfflineQueue> {
        Ok(OfflineQueue::open(self.queue_dir())?)
    }

    fn load_state(&self) -> Result<StateFile> {
        let path = self.state_path();
        match std::fs::read(&path) {
            Ok(bytes) => {
                let s: StateFile = serde_json::from_slice(&bytes)
                    .map_err(|e| SourceError::Malformed(format!("state: {e}")))?;
                Ok(s)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(StateFile {
                v: STATE_VERSION,
                ..Default::default()
            }),
            Err(source) => Err(SourceError::Io { path, source }),
        }
    }

    fn save_state(&self, state: &StateFile) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(state)
            .map_err(|e| SourceError::Malformed(format!("state: {e}")))?;
        fsutil::write_private(&self.state_path(), &bytes)
    }

    /// The connected store, connecting on demand.
    async fn store(&self) -> Result<Arc<DynStore>> {
        let mut slot = self.store.lock().await;
        if let Some(s) = slot.as_ref() {
            return Ok(s.clone());
        }
        let store: Arc<dyn SlotStore> = match &self.storage {
            StorageConfig::DevFs(path) => Arc::new(DevFsStore::open(path.clone())?),
            #[cfg(feature = "autonomi")]
            StorageConfig::Autonomi(config) => {
                match daylight_storage::AutonomiStore::connect(config).await {
                    Ok(s) => Arc::new(s),
                    Err(e) => {
                        self.online.store(false, Ordering::Relaxed);
                        return Err(SourceError::StoreUnavailable(e.to_string()));
                    }
                }
            }
            StorageConfig::Custom(s) => s.clone(),
        };
        let store = Arc::new(DynStore(store));
        *slot = Some(store.clone());
        self.online.store(true, Ordering::Relaxed);
        Ok(store)
    }

    /// Whether the last store interaction succeeded. Cheap; no probe.
    pub fn is_online(&self) -> bool {
        self.online.load(Ordering::Relaxed)
    }

    // -- commands ----------------------------------------------------------

    /// What the surface needs to choose its first screen.
    pub fn app_state(&self) -> Result<AppState> {
        let state = self.load_state()?;
        let locked = self.passcodes_path().exists();
        let queued = self.queue()?.len()? as u64;
        Ok(AppState {
            understood: state.understood,
            locked,
            duress_set: locked && state.duress_set,
            queued,
            online: self.is_online(),
        })
    }

    /// Record that "What is hidden, and what is not" was acknowledged.
    pub fn acknowledge_hiding(&self) -> Result<()> {
        let mut state = self.load_state()?;
        state.understood = true;
        self.save_state(&state)
    }

    /// There is no camera in the core.
    ///
    /// SEAM (source-core scanner): always
    /// [`SourceError::ScannerUnavailable`]. Production target: the shell's
    /// `tauri-plugin-barcode-scanner` (mobile) or paste (desktop) reads
    /// the QR / structured-append symbols and hands the payload to
    /// [`SourceCore::parse_invite`]. Trigger: F-4 shell wiring.
    pub fn scan_invite(&self) -> Result<String> {
        Err(SourceError::ScannerUnavailable)
    }

    /// Decode and verify a base64url invite payload (signature over the
    /// bytes as received, ADR-0004) and describe the reporter.
    pub fn parse_invite(&self, payload: &str) -> Result<InviteSummary> {
        let invite = SignedRecord::<Invite>::from_qr_payload(payload)?;
        Ok(summarize(&invite))
    }

    /// Strip metadata on device, seal to the reporter's identity KEM key
    /// with an ephemeral identity that exists only inside this call, and
    /// place the sealed envelope in the offline queue.
    ///
    /// Returns before touching any network. The envelope is on disk as
    /// ciphertext from here on, so closing the app keeps it (the surface's
    /// "save" path); [`SourceCore::submit_envelope`] or
    /// [`SourceCore::queue_flush`] delivers it.
    pub fn seal_submission(
        &self,
        invite_payload: &str,
        submission: wire::Submission,
    ) -> Result<SealedEnvelope> {
        let invite = SignedRecord::<Invite>::from_qr_payload(invite_payload)?;
        let now = now_millis();
        let stripper = RecordingStripper::new();
        let log = stripper.log();
        let sender = Sender::from_invite(&invite, now)?.with_stripper(Box::new(stripper));
        let recipient = sender.recipient();
        let slot = Zeroizing::new(sender.slot().to_string());
        let envelope = sender.seal(submission.into(), now)?;
        drop(sender); // the ephemeral identity ends here
        let bytes = Zeroizing::new(to_canonical_bytes(&envelope)?);
        let queue = self.queue()?;
        let id = queue.enqueue(&envelope, &slot)?;
        let size = queue_item_size(&queue, &id)?;
        self.pending().insert(
            id.0.clone(),
            Pending {
                bytes,
                recipient,
                slot,
            },
        );
        Ok(SealedEnvelope {
            id: id.0,
            bytes: size,
            stripped: log.take(),
        })
    }

    /// Write one sealed envelope to its slot. `Queued` when no store can
    /// be reached or the write fails: the envelope is already on disk and
    /// waits for [`SourceCore::queue_flush`].
    pub async fn submit_envelope(&self, envelope_id: &str) -> Result<SubmitOutcome> {
        let queue = self.queue()?;
        let queue_id = QueueId(envelope_id.to_string());
        let on_disk = queue.ids()?.contains(&queue_id);
        let pending = self.pending().get(envelope_id).cloned();
        match (pending, on_disk) {
            (None, false) => return Err(SourceError::NotFound(envelope_id.to_string())),
            // Already delivered by a flush; the memory copy is stale.
            (Some(_), false) => {
                self.pending().remove(envelope_id);
                return Ok(SubmitOutcome::Sent);
            }
            _ => {}
        }
        let store = match self.store().await {
            Ok(s) => s,
            Err(_) => return Ok(SubmitOutcome::Queued),
        };
        // Clone out of the guard: the lock must not be held across an await.
        let pending = self.pending().get(envelope_id).cloned();
        let outcome = match pending {
            Some(p) => match deliver(&store, &p).await {
                Ok(()) => {
                    queue.discard(&queue_id)?;
                    self.pending().remove(envelope_id);
                    SubmitOutcome::Sent
                }
                Err(_) => SubmitOutcome::Queued,
            },
            // Sealed in an earlier session: the queue file is the only
            // copy, and the intake crate reads it only inside `flush`.
            None => {
                let report = queue.flush(&*store).await?;
                self.prune_pending(&queue)?;
                if report.failed.iter().any(|(id, _)| *id == queue_id) {
                    SubmitOutcome::Queued
                } else {
                    SubmitOutcome::Sent
                }
            }
        };
        self.online
            .store(outcome == SubmitOutcome::Sent, Ordering::Relaxed);
        Ok(outcome)
    }

    /// Queued envelopes: ids and sizes, nothing else.
    pub fn queue_list(&self) -> Result<Vec<QueueItem>> {
        let queue = self.queue()?;
        queue
            .ids()?
            .into_iter()
            .map(|id| {
                Ok(QueueItem {
                    bytes: queue_item_size(&queue, &id)?,
                    id: id.0,
                })
            })
            .collect()
    }

    /// Deliver every queued envelope that can be delivered now.
    pub async fn queue_flush(&self) -> Result<FlushResult> {
        let queue = self.queue()?;
        let total = queue.len()? as u64;
        let store = match self.store().await {
            Ok(s) => s,
            Err(_) => {
                return Ok(FlushResult {
                    sent: 0,
                    remaining: total,
                })
            }
        };
        let report = queue.flush(&*store).await?;
        self.prune_pending(&queue)?;
        if total > 0 {
            self.online
                .store(report.failed.is_empty(), Ordering::Relaxed);
        }
        Ok(FlushResult {
            sent: report.sent.len() as u64,
            remaining: queue.len()? as u64,
        })
    }

    /// Remove the queue, the passcodes, the acknowledgement and every
    /// in-memory envelope. Everything. The store (the "network") is not
    /// touched: what was delivered is the reporter's now.
    pub fn wipe_everything(&self) -> Result<()> {
        let queue = self.queue()?;
        DuressWipe::wipe_all(&queue, None)?;
        fsutil::shred(&self.passcodes_path())?;
        fsutil::shred(&self.state_path())?;
        self.pending().clear(); // Zeroizing fields are wiped on drop
        Ok(())
    }

    /// Set or remove the passcodes. `passcode: None` removes both.
    pub fn set_passcodes(&self, passcodes: Passcodes) -> Result<()> {
        let mut state = self.load_state()?;
        let Some(passcode) = passcodes.passcode else {
            fsutil::shred(&self.passcodes_path())?;
            state.duress_set = false;
            return self.save_state(&state);
        };
        let hashes = match &passcodes.duress {
            Some(duress) => PasscodeHashes::new(&passcode, duress)?,
            // SEAM 5 (crate docs): `PasscodeHashes` needs two codes; with
            // no duress code chosen, the second is 256 random bits nobody
            // knows. `state.duress_set` is the truth the surface shows.
            None => PasscodeHashes::new(&passcode, &random_hex()?)?,
        };
        hashes.save(&self.passcodes_path())?;
        state.duress_set = passcodes.duress.is_some();
        self.save_state(&state)
    }

    /// Check a passcode. The duress passcode empties the app first and
    /// answers `Wiped`; the surface opens as new and says nothing.
    pub fn check_passcode(&self, code: &str) -> Result<PasscodeCheck> {
        let Some(hashes) = PasscodeHashes::load(&self.passcodes_path())? else {
            return Ok(PasscodeCheck::Wrong);
        };
        match DuressWipe::new(hashes).check(code)? {
            Verdict::Normal => Ok(PasscodeCheck::Open),
            Verdict::Wrong => Ok(PasscodeCheck::Wrong),
            Verdict::Duress => {
                self.wipe_everything()?;
                Ok(PasscodeCheck::Wiped)
            }
        }
    }

    // -- helpers -----------------------------------------------------------

    fn pending(&self) -> std::sync::MutexGuard<'_, HashMap<String, Pending>> {
        self.pending.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Drop memory copies of envelopes that are no longer queued.
    fn prune_pending(&self, queue: &OfflineQueue) -> Result<()> {
        let ids = queue.ids()?;
        self.pending()
            .retain(|id, _| ids.iter().any(|q| q.0 == *id));
        Ok(())
    }
}

/// `ContentStore::put` the envelope, then point the slot at it — the same
/// two writes `daylight_intake`'s delivery does (its helper is private).
async fn deliver(store: &DynStore, p: &Pending) -> daylight_storage::Result<()> {
    let r = store.put(&p.bytes).await?;
    store.set(&slot_namespace(&p.recipient), &p.slot, &r).await
}

fn queue_item_size(queue: &OfflineQueue, id: &QueueId) -> Result<u64> {
    let path = queue.dir().join(format!("{}.drop", id.0));
    std::fs::metadata(&path)
        .map(|m| m.len())
        .map_err(|source| SourceError::Io { path, source })
}

fn summarize(invite: &SignedRecord<Invite>) -> InviteSummary {
    let rec = &invite.record;
    InviteSummary {
        recipient: four_word_address(&rec.recipient),
        fingerprint: rec.recipient.fingerprint(),
        slot: rec.slot.clone(),
        store_hint: rec.store_hint.clone(),
        issued_at: clock::rfc3339(rec.issued_at),
    }
}

fn random_hex() -> Result<String> {
    let mut b = [0u8; 32];
    getrandom::getrandom(&mut b).map_err(|e| SourceError::Random(e.to_string()))?;
    Ok(hex::encode(b))
}

// ---------------------------------------------------------------------------
// Small utilities
// ---------------------------------------------------------------------------

/// RFC 3339 formatting without a date crate.
mod clock {
    /// `YYYY-MM-DDTHH:MM:SSZ` for Unix milliseconds (sub-second dropped).
    pub fn rfc3339(ms: u64) -> String {
        let secs = (ms / 1000) as i64;
        let days = secs.div_euclid(86_400);
        let sod = secs.rem_euclid(86_400);
        let (y, m, d) = civil_from_days(days);
        format!(
            "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
            sod / 3600,
            (sod % 3600) / 60,
            sod % 60
        )
    }

    /// Howard Hinnant's `civil_from_days`: proleptic Gregorian, days since
    /// 1970-01-01.
    fn civil_from_days(z: i64) -> (i64, u32, u32) {
        let z = z + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        (if m <= 2 { y + 1 } else { y }, m, d)
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn matches_known_instants() {
            assert_eq!(super::rfc3339(0), "1970-01-01T00:00:00Z");
            assert_eq!(super::rfc3339(1_757_062_800_999), "2025-09-05T09:00:00Z");
            assert_eq!(super::rfc3339(951_782_400_000), "2000-02-29T00:00:00Z");
            assert_eq!(super::rfc3339(4_107_542_399_000), "2100-02-28T23:59:59Z");
        }
    }
}

/// Private-file helpers (the intake crate's are `pub(crate)`).
mod fsutil {
    use std::io::{Seek, Write};
    use std::path::Path;

    use super::{Result, SourceError};

    fn io(path: &Path) -> impl FnOnce(std::io::Error) -> SourceError + '_ {
        move |source| SourceError::Io {
            path: path.to_path_buf(),
            source,
        }
    }

    /// Create `dir` (and parents), owner-only on Unix.
    pub(super) fn create_private_dir(dir: &Path) -> Result<()> {
        std::fs::create_dir_all(dir).map_err(io(dir))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
                .map_err(io(dir))?;
        }
        Ok(())
    }

    /// Atomic (tmp + rename), owner-only write.
    pub(super) fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
        let tmp = path.with_extension("tmp");
        {
            let mut opts = std::fs::OpenOptions::new();
            opts.write(true).create(true).truncate(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            let mut f = opts.open(&tmp).map_err(io(&tmp))?;
            f.write_all(bytes).map_err(io(&tmp))?;
            f.sync_all().map_err(io(&tmp))?;
        }
        std::fs::rename(&tmp, path).map_err(io(path))
    }

    /// Overwrite with zeros, sync, remove. Absent is fine. Same limits as
    /// `daylight-intake` seam 4 (copy-on-write and wear-levelled media).
    pub(super) fn shred(path: &Path) -> Result<()> {
        let meta = match std::fs::metadata(path) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(io(path)(e)),
        };
        if meta.is_file() {
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .open(path)
                .map_err(io(path))?;
            f.seek(std::io::SeekFrom::Start(0)).map_err(io(path))?;
            let zeros = vec![0u8; 64 * 1024];
            let mut remaining = meta.len() as usize;
            while remaining > 0 {
                let n = remaining.min(zeros.len());
                f.write_all(&zeros[..n]).map_err(io(path))?;
                remaining -= n;
            }
            f.sync_all().map_err(io(path))?;
        }
        std::fs::remove_file(path).map_err(io(path))
    }
}
