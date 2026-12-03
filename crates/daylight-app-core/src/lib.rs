//! # daylight-app-core
//!
//! The core behind every Daylight app shell (ADR-0008): one async
//! handle, [`AppCore`], that composes the crates —
//!
//! | Need | Crate |
//! |---|---|
//! | keys, documents, enrollment, rotation, recovery | `daylight-identity` |
//! | every article byte, every record, every pointer | `daylight-storage` (ADR-0005) |
//! | publish / fetch / verify / edit chains / discourse / bundles | `daylight-publish` |
//! | the five pillars | `daylight-score` |
//! | attestation stacks, propagation | `daylight-trust` |
//! | bonds and slash proofs (records only) | `daylight-accountability` |
//! | dead-drop source intake | `daylight-intake` |
//! | the mesh: daemon lifecycle, directory, notices, DMs | `daylight-x0x` (ADR-0003) |
//!
//! — into one method per command in `apps/daylight/src-tauri/src/commands.rs`,
//! speaking the [`wire`] types the frontend's `Backend.ts` expects. The
//! Tauri shell is a thin delegate; nothing in here depends on Tauri, so
//! the same core runs under a CLI, a test, or another shell.
//!
//! ## What the core holds
//!
//! - the sealed identity keystore and the loaded identity (absent on a
//!   reader-only install);
//! - the storage backend as `Arc<dyn Store>`;
//! - the local record index (`daylight_publish::index::RecordIndex`) for
//!   publications, discourse records and identity documents, plus the
//!   [`vault`] for attestations, enrollments, revocations, rotations,
//!   bonds and slash proofs — both persisted under the data directory and
//!   re-verified on open;
//! - the x0x client when the mesh is on, a directory cache, and the
//!   notice / DM subscribers that fill the index from the mesh (S-12);
//! - local state: subscriptions, skipped ladder layers, requests, the
//!   hash→address locator map ([`state`]).
//!
//! ## Rules
//!
//! - Nothing returned is a verdict: counts, records, links, facts.
//! - Every signature is `DST(context, JCS(record))` (ADR-0004); the core
//!   signs only through `daylight-identity`.
//! - Tipping carries a hardcoded 0% platform fee.
//! - Every stub or permissive default carries a `// SEAM:` comment and a
//!   row in `docs/ARCHITECTURE.md` §7.

#![forbid(unsafe_code)]

/// The C2PA verifier every verification in the app uses: c2pa-rs with
/// the bundled C2PA trust list (ADR-0014). Built once; parsing the trust
/// list is not free.
pub(crate) fn c2pa_verifier() -> &'static daylight_c2pa::C2paRsVerifier {
    static VERIFIER: std::sync::OnceLock<daylight_c2pa::C2paRsVerifier> =
        std::sync::OnceLock::new();
    VERIFIER.get_or_init(daylight_c2pa::C2paRsVerifier::default)
}

pub mod diff;
pub mod error;
pub mod mesh;
pub mod state;
pub mod store;
pub mod vault;
pub mod wire;

pub mod article;
mod attest;
pub mod check;
pub mod civic;
pub mod civic_feed;
pub mod desk;
mod discourse;
mod feed;
mod identity;
mod inbox;
mod outlet;
pub mod plain_record;
mod prefs;
pub mod provenance;
mod sample;
mod views;

pub use feed::rank;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use daylight_identity::{
    verify_identity_document, FileWrappingKey, Identity, IdentityStore, WrappingKeyProvider,
};
use daylight_protocol::{
    ContentHash, ContentRef, IdentityDocument, IdentityId, SignedRecord, UnixMillis,
};
use daylight_publish::index::RecordIndex;
use daylight_publish::signed::RecordKind;
use daylight_storage::{fetch_verified, DevFsStore, PointerIndex};
use daylight_x0x::{announce, Client, Directory, Notice, NoticeKind};
use tokio::sync::RwLock;

pub use error::{CoreError, Result};
pub use mesh::{EmbeddedSettings, X0xMode};
pub use state::{AttestationRequest, InboundRequest, PendingRequest, ATTESTATION_REQUEST_CONTEXT};
pub use store::{Overlay, SharedStore, Store};
pub use vault::{Vault, VaultRecord};

pub use daylight_identity::{RecoveryBlob, RecoveryShare};

/// Which keystore holds the identity wrapping key.
#[derive(Debug, Clone)]
pub enum Keystore {
    /// The wrapping key in a mode-0600 file next to the sealed blob.
    ///
    /// // SEAM: dev and CI only (`docs/ARCHITECTURE.md` §7 row S-2); app
    /// builds pass [`Keystore::Os`].
    FileWrappingKey,
    /// The OS credential store (feature `os-keystore`).
    Os {
        /// Credential-store service name, e.g. `org.daylight.identity`.
        service: String,
    },
}

/// Which storage backend to open.
#[derive(Clone)]
pub enum Storage {
    /// The dev filesystem store under `<data_dir>/store`.
    ///
    /// // SEAM: free, local, and not permanent (`docs/ARCHITECTURE.md` §7
    /// row S-1); apps enable `autonomi` and select [`Storage::Autonomi`].
    DevFs,
    /// The dev filesystem store at an explicit root, so several cores
    /// (tests; two apps on one machine) share one backend.
    DevFsAt(PathBuf),
    /// Autonomi (feature `autonomi`).
    #[cfg(feature = "autonomi")]
    Autonomi(daylight_storage::AutonomiConfig),
}

impl std::fmt::Debug for Storage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Storage::DevFs => f.write_str("DevFs"),
            Storage::DevFsAt(p) => f.debug_tuple("DevFsAt").field(p).finish(),
            #[cfg(feature = "autonomi")]
            Storage::Autonomi(c) => f.debug_tuple("Autonomi").field(c).finish(),
        }
    }
}

/// The platform the shell runs on; only tipping cares (iOS opens an
/// external link, `APP_STORE_CONFLICTS.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// macOS, Windows, Linux.
    Desktop,
    /// iOS and iPadOS.
    Ios,
    /// Android.
    Android,
}

/// How to open a core.
#[derive(Debug, Clone)]
pub struct AppConfig {
    /// Everything the core persists lives under here.
    pub data_dir: PathBuf,
    /// Keystore posture.
    pub keystore: Keystore,
    /// Storage backend.
    pub storage: Storage,
    /// Mesh posture.
    pub x0x: X0xMode,
    /// Platform, for tipping.
    pub platform: Platform,
    /// Label for this device's enrollment, e.g. "Anika's laptop".
    pub device_label: String,
    /// Base URL the iOS shell opens for a tip (`<base>/<article ref>`).
    /// `None` = the tip command errors on iOS instead of inventing one.
    pub tip_external_base: Option<String>,
}

impl AppConfig {
    /// Dev defaults: DevFs storage, file wrapping key, mesh disabled.
    pub fn dev(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
            keystore: Keystore::FileWrappingKey,
            storage: Storage::DevFs,
            x0x: X0xMode::Disabled,
            platform: Platform::Desktop,
            device_label: "this device".into(),
            tip_external_base: None,
        }
    }
}

/// The Autonomi configuration from `DAYLIGHT_AUTONOMI_*`, or `None` when
/// the environment names no network and no peers (a dev machine stays on
/// DevFs, S-1). A named network with bad values is an error worth seeing.
#[cfg(feature = "autonomi")]
pub fn autonomi_config_from_env() -> Option<daylight_storage::AutonomiConfig> {
    let named = std::env::var("DAYLIGHT_AUTONOMI_NETWORK").is_ok()
        || std::env::var("DAYLIGHT_AUTONOMI_PEERS").is_ok();
    if !named {
        return None;
    }
    match daylight_storage::AutonomiConfig::from_env() {
        Ok(c) => Some(c),
        Err(e) => {
            log::error!("[daylight-app-core] DAYLIGHT_AUTONOMI_*: {e}; staying on DevFs");
            None
        }
    }
}

/// Wrapping key label in the keystore, one per app.
pub const KEYSTORE_LABEL: &str = "daylight-identity";

/// Number of recovery shares issued and the threshold to recover.
pub const RECOVERY_THRESHOLD: u8 = daylight_identity::recovery::DEFAULT_THRESHOLD;
/// See [`RECOVERY_THRESHOLD`].
pub const RECOVERY_TOTAL: u8 = daylight_identity::recovery::DEFAULT_TOTAL;

/// Pointer namespace for identity documents on the store:
/// `identity/<id hex>` → the newest signed document. This is how a
/// verifier on another device learns an author's kind (institution,
/// outlet) without the mesh.
pub const IDENTITY_NAMESPACE: &str = "identity";

/// The index plus the set of hashes it holds (the index has no iterator
/// of its own; the set is rebuilt from its directory on open).
pub(crate) struct Records {
    pub(crate) index: RecordIndex,
    pub(crate) held: BTreeSet<ContentHash>,
}

impl Records {
    fn open(dir: &Path) -> Result<Self> {
        let index = RecordIndex::open(dir)?;
        let mut held = BTreeSet::new();
        for e in std::fs::read_dir(dir).map_err(|e| error::io_err(dir, e))? {
            let p = e.map_err(|e| error::io_err(dir, e))?.path();
            if p.extension().map(|x| x == "json").unwrap_or(false) {
                if let Some(h) = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .and_then(|s| ContentHash::from_hex(s).ok())
                {
                    if index.get(&h).is_some() {
                        held.insert(h);
                    }
                }
            }
        }
        Ok(Self { index, held })
    }

    pub(crate) fn ingest_value(
        &mut self,
        value: serde_json::Value,
    ) -> Result<daylight_publish::index::Ingested> {
        let i = self.index.ingest_value(value)?;
        self.held.insert(i.hash);
        Ok(i)
    }

    /// Every held record of one kind, in hash order.
    pub(crate) fn of_kind(&self, kind: RecordKind) -> Vec<&daylight_publish::index::Indexed> {
        self.held
            .iter()
            .filter_map(|h| self.index.get(h))
            .filter(|i| i.record.kind() == kind)
            .collect()
    }
}

pub(crate) struct Inner {
    config: AppConfig,
    keystore: IdentityStore<Box<dyn WrappingKeyProvider>>,
    identity: RwLock<Option<Identity>>,
    store: Arc<dyn Store>,
    records: RwLock<Records>,
    vault: RwLock<Vault>,
    state: RwLock<state::LocalState>,
    mesh: mesh::Mesh,
    /// The platform's Apple Reference Image verifier (§A5).
    apple: RwLock<Arc<dyn daylight_publish::capture::AppleReferenceVerifier>>,
    /// The whole Apple revocation list, in memory only (§A3).
    revocations: RwLock<daylight_publish::capture::RevocationCache>,
    /// Where civic bills are fetched from (ADR-0025).
    civic_source: RwLock<Arc<dyn civic_feed::CivicSource>>,
}

/// The app core. Cheap to clone; every clone is the same core.
#[derive(Clone)]
pub struct AppCore {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for AppCore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppCore")
            .field("data_dir", &self.inner.config.data_dir)
            .field("x0x", &self.inner.mesh.mode())
            .finish()
    }
}

impl AppCore {
    /// Open (or create) a core under `config.data_dir`: keystore, storage,
    /// index, vault, state, and — when the mesh is on — the daemon and
    /// its subscribers.
    pub async fn open(config: AppConfig) -> Result<Self> {
        let dir = &config.data_dir;
        std::fs::create_dir_all(dir).map_err(|e| error::io_err(dir, e))?;

        let provider: Box<dyn WrappingKeyProvider> = match &config.keystore {
            Keystore::FileWrappingKey => Box::new(FileWrappingKey::new(dir.join("identity"))),
            #[cfg(feature = "os-keystore")]
            Keystore::Os { service } => Box::new(daylight_identity::OsWrappingKey::new(service)),
            #[cfg(not(feature = "os-keystore"))]
            Keystore::Os { service } => {
                return Err(CoreError::Unsupported(format!(
                    "Keystore::Os({service}) needs the `os-keystore` feature of daylight-app-core"
                )))
            }
        };
        let keystore = IdentityStore::new(dir.join("identity"), KEYSTORE_LABEL, provider);
        let identity = keystore.load()?;

        let store: Arc<dyn Store> = match &config.storage {
            Storage::DevFs => Arc::new(DevFsStore::open(dir.join("store"))?),
            Storage::DevFsAt(root) => Arc::new(DevFsStore::open(root)?),
            #[cfg(feature = "autonomi")]
            Storage::Autonomi(cfg) => {
                let mut s = daylight_storage::AutonomiStore::connect(cfg).await?;
                if let Some(key) = &cfg.wallet_private_key {
                    let payer = daylight_storage::WalletPayer::from_private_key(
                        s.evm_network().clone(),
                        key,
                    )?;
                    s = s.with_payer(Arc::new(payer));
                }
                Arc::new(s)
            }
        };

        let records = Records::open(&dir.join("index"))?;
        let vault = Vault::open(dir.join("vault"))?;
        let state = state::LocalState::load(dir)?;
        let mesh = mesh::Mesh::new(config.x0x.clone(), dir);

        let platform_label = match config.platform {
            Platform::Ios => "iOS",
            Platform::Android => "Android",
            Platform::Desktop => std::env::consts::OS,
        };
        let core = AppCore {
            inner: Arc::new(Inner {
                config,
                keystore,
                identity: RwLock::new(identity),
                store,
                records: RwLock::new(records),
                vault: RwLock::new(vault),
                state: RwLock::new(state),
                mesh,
                apple: RwLock::new(Arc::new(
                    daylight_publish::capture::UnavailableAppleVerifier::new(platform_label),
                )),
                revocations: RwLock::new(daylight_publish::capture::RevocationCache::new()),
                civic_source: RwLock::new(civic_feed::default_source()),
            }),
        };
        // Our own document is the first thing the index should know.
        if let Some(doc) = core.identity_document().await {
            let _ = core
                .inner
                .records
                .write()
                .await
                .ingest_value(serde_json::to_value(&doc)?);
        }
        core.on_resume().await?;
        Ok(core)
    }

    /// The configuration this core was opened with.
    pub fn config(&self) -> &AppConfig {
        &self.inner.config
    }

    /// The data directory.
    pub fn data_dir(&self) -> &Path {
        &self.inner.config.data_dir
    }

    /// The storage backend.
    pub fn store(&self) -> Arc<dyn Store> {
        self.inner.store.clone()
    }

    /// Milliseconds since the epoch, now.
    pub fn now(&self) -> UnixMillis {
        daylight_identity::now_millis()
    }

    // -- lifecycle (skill §3) -------------------------------------------------

    /// Boot / `RunEvent::Resumed`: health-checked ensure of the daemon,
    /// then re-subscribe (gossip has no replay; subscriptions die with
    /// the daemon), publish this device to the directory if enrolled, and
    /// pull the directory into the local caches. Desktop calls the same.
    pub async fn on_resume(&self) -> Result<()> {
        // Civic bills come from government hosts, not the mesh
        // (ADR-0025): check in the background, at most hourly.
        let core = self.clone();
        tokio::spawn(async move {
            match core.civic_refresh_if_due().await {
                Ok(Some(r)) => {
                    for p in r.problems {
                        log::info!("[daylight-app-core] civic refresh: {p}");
                    }
                }
                Ok(None) => {}
                Err(e) => log::error!("[daylight-app-core] civic refresh: {e}"),
            }
        });
        if !self.inner.mesh.enabled() {
            return Ok(());
        }
        let client = match self.inner.mesh.connect().await {
            Ok(Some(c)) => c,
            Ok(None) => return Ok(()),
            Err(e) => {
                // A daemon that will not start must not make the app
                // unusable: reading and local publishing work without it.
                // The failure is visible through `whoami().mesh.connected`.
                log::error!("[daylight-app-core] mesh unavailable: {e}");
                return Ok(());
            }
        };
        self.inner.mesh.stop_subscribers().await;
        self.spawn_notice_subscriber(client.clone()).await;
        self.spawn_dm_subscriber(client.clone()).await;
        if let Err(e) = self.sync_directory(&client).await {
            log::error!("[daylight-app-core] directory sync: {e}");
        }
        Ok(())
    }

    /// `WindowEvent::Focused(false)` on mobile: stop subscribers, quiesce
    /// the embedded daemon. Returns whether a daemon was stopped.
    pub async fn on_background(&self) -> bool {
        self.inner.mesh.quiesce().await
    }

    /// Process exit: subscribers stop, then the daemon; state is flushed.
    pub async fn shutdown(&self) -> Result<()> {
        self.inner.mesh.quiesce().await;
        self.save_state().await
    }

    /// Mesh client, when on and reachable.
    pub async fn mesh_client(&self) -> Option<Arc<Client>> {
        self.inner.mesh.client().await
    }

    /// Whether the mesh is currently connected. Cheaper than [`Self::whoami`]
    /// for a lifecycle watchdog: it skips identity, devices and directory
    /// lookups and only checks daemon health.
    pub async fn mesh_connected(&self) -> bool {
        self.inner.mesh.health().await.is_some_and(|h| h.ok)
    }

    // -- identity access -----------------------------------------------------

    /// The loaded identity's signed document, if any.
    pub async fn identity_document(&self) -> Option<SignedRecord<IdentityDocument>> {
        self.inner
            .identity
            .read()
            .await
            .as_ref()
            .map(|i| i.document().clone())
    }

    /// The loaded identity's id, if any.
    pub async fn identity_id(&self) -> Option<IdentityId> {
        self.inner.identity.read().await.as_ref().map(|i| i.id())
    }

    /// Run `f` with the identity, or [`CoreError::NoIdentity`].
    pub(crate) async fn with_identity<T>(
        &self,
        f: impl FnOnce(&Identity) -> Result<T>,
    ) -> Result<T> {
        let guard = self.inner.identity.read().await;
        let id = guard.as_ref().ok_or(CoreError::NoIdentity)?;
        f(id)
    }

    // -- records ----------------------------------------------------------------

    /// Ingest a signed record given as raw bytes into whichever cache holds
    /// its type (index or vault), and remember where it lives. Returns the
    /// content hash.
    pub async fn ingest(&self, bytes: &[u8], address: Option<&str>) -> Result<ContentHash> {
        let raw: serde_json::Value = serde_json::from_slice(bytes)?;
        let context = raw
            .get("signature")
            .and_then(|s| s.get("context"))
            .and_then(|c| c.as_str())
            .ok_or_else(|| CoreError::Invalid("record has no signature.context".into()))?
            .to_string();
        let hash = if vault::is_vault_context(&context) {
            self.inner.vault.write().await.ingest_value(raw)?
        } else if RecordKind::from_context(&context).is_some() {
            self.inner.records.write().await.ingest_value(raw)?.hash
        } else {
            return Err(CoreError::Invalid(format!(
                "unsupported record context {context:?}"
            )));
        };
        if let Some(a) = address {
            self.remember_locator(&hash, a).await;
        }
        Ok(hash)
    }

    /// Fetch a signed record by content hash (hex) from storage, verify its bytes against the hash, and ingest it. What a
    /// notice consumer does with the pointer a gossip notice carries.
    pub async fn import_record(&self, reference: String) -> Result<ContentHash> {
        let r = self.parse_ref(&reference).await?;
        let bytes = daylight_storage::fetch_verified(&*self.inner.store, &r).await?;
        self.ingest(&bytes, r.address.as_ref().map(|a| a.0.as_str()))
            .await
    }

    /// Store a signed record this process made, ingest it, remember its
    /// address. Returns the content ref.
    pub(crate) async fn store_record<T: serde::Serialize>(
        &self,
        record: &SignedRecord<T>,
    ) -> Result<ContentRef> {
        let bytes = record.canonical_bytes()?;
        let content = self.inner.store.put(&bytes).await?;
        self.ingest(&bytes, content.address.as_ref().map(|a| a.0.as_str()))
            .await?;
        Ok(content)
    }

    pub(crate) async fn remember_locator(&self, hash: &ContentHash, address: &str) {
        let mut st = self.inner.state.write().await;
        st.locators.insert(hash.to_hex(), address.to_string());
    }

    /// Turn a content hash into a fetchable ref: the address this device
    /// saw it land at, else the hash itself.
    ///
    /// // SEAM: `address = hash` holds for `MemoryStore` and `DevFsStore`
    /// only; on Autonomi a ref for a record this device never saw land
    /// needs an address from a notice, a citation, or a bundle. Row S-30.
    pub async fn resolve_ref(&self, hash: &ContentHash) -> ContentRef {
        let st = self.inner.state.read().await;
        let address = st
            .locators
            .get(&hash.to_hex())
            .cloned()
            .unwrap_or_else(|| hash.to_hex());
        ContentRef {
            hash: *hash,
            address: Some(daylight_protocol::AutonomiAddress(address)),
        }
    }

    /// Parse a wire ref (64 hex) into a fetchable ref.
    pub(crate) async fn parse_ref(&self, r: &str) -> Result<ContentRef> {
        let hash = ContentHash::from_hex(r.trim())
            .map_err(|_| CoreError::Invalid(format!("ref {r:?} is not a content hash")))?;
        Ok(self.resolve_ref(&hash).await)
    }

    /// Publish the identity's document to the store under
    /// `identity/<id>` so other devices' verifiers can resolve it.
    pub(crate) async fn publish_identity_document(
        &self,
        doc: &SignedRecord<IdentityDocument>,
    ) -> Result<ContentRef> {
        let content = self.store_record(doc).await?;
        PointerIndex::set(
            &*self.inner.store,
            IDENTITY_NAMESPACE,
            &doc.record.id.to_hex(),
            &content,
        )
        .await?;
        Ok(content)
    }

    /// The newest known document for `id`: the index first, then the
    /// store's `identity/<id>` pointer (verified and ingested on the way).
    pub async fn resolve_identity(
        &self,
        id: &IdentityId,
    ) -> Option<SignedRecord<IdentityDocument>> {
        if let Some(e) = self.inner.records.read().await.index.identity_document(id) {
            return Some(e.record.clone());
        }
        let ptr = PointerIndex::get(&*self.inner.store, IDENTITY_NAMESPACE, &id.to_hex())
            .await
            .ok()??;
        let bytes = fetch_verified(&*self.inner.store, &ptr).await.ok()?;
        let doc: SignedRecord<IdentityDocument> = serde_json::from_slice(&bytes).ok()?;
        if verify_identity_document(&doc).is_err() || doc.record.id != *id {
            return None;
        }
        let _ = self
            .ingest(&bytes, ptr.address.as_ref().map(|a| a.0.as_str()))
            .await;
        Some(doc)
    }

    /// Every revocation the vault holds (tests and the settings surface).
    pub async fn revocations(&self) -> Vec<SignedRecord<daylight_protocol::Revocation>> {
        self.inner.vault.read().await.revocations()
    }

    /// Whether a sealed identity exists on disk.
    pub fn keystore_exists(&self) -> bool {
        self.inner.keystore.exists()
    }

    pub(crate) async fn save_state(&self) -> Result<()> {
        self.inner
            .state
            .read()
            .await
            .save(&self.inner.config.data_dir)
    }

    // -- mesh helpers -----------------------------------------------------------

    /// Announce a notice on gossip when the mesh is on. Failures are
    /// logged, never fatal: the record is already on storage.
    pub(crate) async fn announce_notice(&self, kind: NoticeKind, content: ContentRef) {
        let Some(client) = self.inner.mesh.client().await else {
            return;
        };
        let Some(author) = self.identity_id().await else {
            return;
        };
        let notice = Notice::new(kind, content, author, self.now());
        if let Err(e) = announce(&client, &notice).await {
            log::error!("[daylight-app-core] announce {kind:?}: {e}");
        }
    }

    /// Pull the directory (every enrolled agent's document + enrollment)
    /// into the index and vault.
    pub async fn sync_directory(&self, client: &Arc<Client>) -> Result<usize> {
        let directory = Directory::new(client.clone());
        directory.join().await?;
        let listing = directory.list().await?;
        let mut n = 0;
        for entry in listing.entries {
            let doc = serde_json::to_value(&entry.document)?;
            let enr = serde_json::to_value(&entry.enrollment)?;
            if self.inner.records.write().await.ingest_value(doc).is_ok() {
                n += 1;
            }
            if self.inner.vault.write().await.ingest_value(enr).is_ok() {
                n += 1;
            }
        }
        Ok(n)
    }

    /// The directory listing as verified entries (the embedded test
    /// asserts this device's enrollment is there).
    pub async fn directory_entries(&self) -> Result<Vec<daylight_x0x::DirectoryEntry>> {
        let client = self
            .inner
            .mesh
            .client()
            .await
            .ok_or_else(|| CoreError::Unsupported("mesh is off".into()))?;
        let directory = Directory::new(client);
        directory.join().await?;
        Ok(directory.list().await?.entries)
    }

    /// Fill the index from gossip notices (S-12): every notice is a
    /// pointer; the record is fetched through storage, verified, and
    /// ingested. Noise is skipped.
    async fn spawn_notice_subscriber(&self, client: Arc<Client>) {
        let mut stream = daylight_x0x::subscribe_notices(client, &[]);
        let weak = Arc::downgrade(&self.inner);
        let task = tokio::spawn(async move {
            while let Some(received) = stream.recv().await {
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                let core = AppCore { inner };
                let content = received.notice.content.clone();
                match fetch_verified(&*core.inner.store, &content).await {
                    Ok(bytes) => {
                        if let Err(e) = core
                            .ingest(&bytes, content.address.as_ref().map(|a| a.0.as_str()))
                            .await
                        {
                            log::error!("[daylight-app-core] notice record rejected: {e}");
                        }
                    }
                    Err(e) => log::error!("[daylight-app-core] notice {}: {e}", content.hash),
                }
            }
        });
        self.inner.mesh.hold(mesh::TaskGuard(task)).await;
    }

    /// Receive app messages over sealed DMs: attestation requests
    /// addressed to this identity and attestations sent back by an
    /// issuer. The sender is resolved by policy — the record inside is
    /// verified on its own signature; the DM's transport annotation is
    /// not trusted (skill §5).
    async fn spawn_dm_subscriber(&self, client: Arc<Client>) {
        let (mut rx, guard) =
            daylight_x0x::spawn_event_stream(client, daylight_x0x::Stream::Direct, Vec::new());
        let weak = Arc::downgrade(&self.inner);
        let task = tokio::spawn(async move {
            while let Some(ev) = rx.recv().await {
                let daylight_x0x::Event::Direct(dm) = ev else {
                    continue;
                };
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                let core = AppCore { inner };
                let Ok(bytes) = dm.bytes() else {
                    continue;
                };
                if let Err(e) = core.receive_app_message(&bytes, Some(&dm.sender)).await {
                    log::error!("[daylight-app-core] dm rejected: {e}");
                }
            }
            drop(guard);
        });
        self.inner.mesh.hold(mesh::TaskGuard(task)).await;
    }
}

/// Wire ids are lowercase hex; helper shared by the command modules.
pub(crate) fn parse_identity(s: &str) -> Result<IdentityId> {
    IdentityId::from_hex(s.trim())
        .map_err(|_| CoreError::Invalid(format!("{s:?} is not an identity id")))
}
