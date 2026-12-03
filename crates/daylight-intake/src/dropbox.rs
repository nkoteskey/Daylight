//! The reporter's side: pre-allocated drop slots, signed invites, polling,
//! burning.
//!
//! ## Slots
//!
//! A slot is a pointer key `drop/<reporter id hex>/<slot token hex>` where
//! the token is 32 random bytes. The reporter allocates a batch in
//! advance ([`DropBox::create`]) — on the Autonomi backend this is the
//! paid, owner-keyed create the source must never have to do — and hands
//! each token to exactly one source inside a signed [`Invite`]. The source
//! writes one sealed envelope and sets the slot pointer to it. The
//! reporter polls its slots and opens what it finds. A slot is one-time:
//! once read (or found spoiled) it is marked `used` in the local
//! [`DropBoxSet`] and never read again.
//!
//! **Pre-production seam 2** (crate docs): the `PointerIndex` seam has no
//! per-key ownership, so the token's unguessability is the only write
//! guard today. Production is an owner-keyed Autonomi Pointer/Scratchpad
//! per slot whose secret key travels in the invite.
//!
//! ## Local state
//!
//! [`DropBoxSet`] persists as `<dir>/dropbox.json` (mode 0600). It holds
//! slot tokens (write capabilities, so private) and per-slot status; it
//! never holds plaintext unless the caller uses [`DropBox::cache_received`],
//! which writes under `<dir>/received/`. [`DropBox::burn`] shreds the whole
//! directory.

use std::path::{Path, PathBuf};

use base64::Engine;
use daylight_identity::keys::b64_decode;
use daylight_identity::{verify_record, verify_signed_json, ExpectedSigner, Identity};
use daylight_protocol::{
    to_canonical_bytes, ContentHash, IdentityId, SignedRecord, SigningContext, UnixMillis,
};
use daylight_storage::{fetch_verified, ContentStore, PointerIndex, StorageError};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::envelope::{open_bytes, Opened, Submission};
use crate::{fsutil, random_bytes, IntakeError, Result};

/// Current invite version.
pub const INVITE_VERSION: u16 = 1;

/// The invite signing context, defined in the protocol crate.
pub const INVITE_CONTEXT: &str = daylight_protocol::contexts::INTAKE_INVITE;

/// Pointer-namespace prefix for drop slots: `drop/<reporter id hex>`.
pub const SLOT_NAMESPACE_PREFIX: &str = "drop";

/// Current drop-box state file version.
const DROPBOX_STATE_VERSION: u16 = 1;

/// File name of the persisted [`DropBoxSet`].
const STATE_FILE: &str = "dropbox.json";

/// Subdirectory for cached plaintext.
const RECEIVED_DIR: &str = "received";

/// Bytes of the blob an empty slot points at after pre-allocation. The
/// pointer existing (and pointing here) is what "pre-allocated" means on
/// the seam; on Autonomi it is the paid create.
const EMPTY_SLOT_MARKER: &[u8] = b"daylight.intake.slot-empty.v1";

/// The pointer namespace for a reporter's slots.
pub fn slot_namespace(reporter: &IdentityId) -> String {
    format!("{SLOT_NAMESPACE_PREFIX}/{}", reporter.to_hex())
}

fn invite_context() -> SigningContext {
    SigningContext::new(INVITE_CONTEXT).expect("built-in context is valid")
}

fn is_slot_token(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

// ---------------------------------------------------------------------------
// Invite
// ---------------------------------------------------------------------------

/// What travels to the source. Signed by the reporter under
/// [`INVITE_CONTEXT`]; self-certifying in the same way as an identity
/// document (`recipient` must derive from the signing key, and
/// `recipient_signing_pk` must equal it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invite {
    /// Record version, [`INVITE_VERSION`].
    pub v: u16,
    /// The reporter identity submissions are sealed to.
    pub recipient: IdentityId,
    /// Base64 ML-KEM-768 public key of `recipient`.
    pub recipient_kem_pk: String,
    /// Base64 ML-DSA-65 public key of `recipient` (duplicates the
    /// signature's key so the invite reads as a standalone document).
    pub recipient_signing_pk: String,
    /// The slot token, 64 lowercase hex. One-time.
    pub slot: String,
    /// Optional hint for which storage backend / network to write to,
    /// opaque to this crate (e.g. a bootstrap set name). Absent means
    /// the app default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store_hint: Option<String>,
    /// When the reporter issued it.
    pub issued_at: UnixMillis,
}

impl Invite {
    /// The reporter's raw ML-KEM-768 public key bytes.
    pub fn recipient_kem_pk_bytes(&self) -> Result<Vec<u8>> {
        Ok(b64_decode(
            &self.recipient_kem_pk,
            "invite.recipient_kem_pk",
        )?)
    }
}

/// Verify an invite: signature under [`INVITE_CONTEXT`] by the key that
/// derives to `recipient`, the embedded key equals `recipient_signing_pk`,
/// version and slot token well-formed.
pub fn verify_invite(invite: &SignedRecord<Invite>) -> Result<()> {
    verify_record(
        invite,
        &invite_context(),
        ExpectedSigner::Identity(&invite.record.recipient),
    )?;
    check_invite_fields(invite)
}

fn check_invite_fields(invite: &SignedRecord<Invite>) -> Result<()> {
    let rec = &invite.record;
    if rec.v != INVITE_VERSION {
        return Err(IntakeError::UnsupportedVersion {
            what: "invite",
            v: rec.v,
        });
    }
    if invite.signature.public_key != rec.recipient_signing_pk {
        return Err(IntakeError::Malformed(
            "invite.recipient_signing_pk differs from the signing key".into(),
        ));
    }
    if rec.recipient_kem_pk_bytes()?.len() != 1184 {
        return Err(IntakeError::Malformed(
            "invite.recipient_kem_pk is not an ML-KEM-768 key".into(),
        ));
    }
    if !is_slot_token(&rec.slot) {
        return Err(IntakeError::Malformed(
            "invite.slot must be 64 lowercase hex".into(),
        ));
    }
    Ok(())
}

/// QR / deep-link transport of a signed invite.
///
/// The payload is base64url (no padding) of the invite's canonical JSON.
/// It is about 9 KB — larger than a single QR symbol (~3 KB binary), so a
/// real scanner flow uses QR structured-append (multi-symbol) or a link
/// that resolves to these bytes. The four-word bundle in the product plan
/// is a directory lookup of the reporter's document plus the slot token;
/// that flow is F-4 and not in this crate.
pub trait InvitePayload: Sized {
    /// Encode for a QR code or link.
    fn to_qr_payload(&self) -> Result<String>;
    /// Decode and verify (over the bytes as received).
    fn from_qr_payload(payload: &str) -> Result<Self>;
}

impl InvitePayload for SignedRecord<Invite> {
    fn to_qr_payload(&self) -> Result<String> {
        let bytes = to_canonical_bytes(self)?;
        Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
    }

    fn from_qr_payload(payload: &str) -> Result<Self> {
        let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(payload.trim())
            .map_err(|e| IntakeError::Malformed(format!("invite payload base64: {e}")))?;
        let value: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|e| IntakeError::Malformed(format!("invite payload json: {e}")))?;
        let recipient_hex = value
            .get("record")
            .and_then(|r| r.get("recipient"))
            .and_then(|r| r.as_str())
            .ok_or_else(|| IntakeError::Malformed("invite payload lacks recipient".into()))?;
        let recipient = IdentityId::from_hex(recipient_hex)
            .map_err(|e| IntakeError::Malformed(format!("invite recipient: {e}")))?;
        verify_signed_json(
            &value,
            &invite_context(),
            ExpectedSigner::Identity(&recipient),
        )?;
        let invite: SignedRecord<Invite> = serde_json::from_value(value)
            .map_err(|e| IntakeError::Malformed(format!("invite record: {e}")))?;
        check_invite_fields(&invite)?;
        Ok(invite)
    }
}

// ---------------------------------------------------------------------------
// Local state
// ---------------------------------------------------------------------------

/// One pre-allocated slot and its local status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slot {
    /// The token, 64 lowercase hex. A write capability: keep private.
    pub token: String,
    /// True once read or spoiled. A used slot is never polled again.
    pub used: bool,
    /// When it was marked used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used_at: Option<UnixMillis>,
    /// Why a used slot yielded nothing (bad envelope, integrity failure).
    /// `None` on a slot that was read successfully.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spoiled: Option<String>,
}

/// The reporter's local record of a batch of slots. Persisted as JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropBoxSet {
    /// State file version.
    pub v: u16,
    /// The reporter these slots belong to.
    pub reporter: IdentityId,
    /// When the batch was created.
    pub created_at: UnixMillis,
    /// The slots.
    pub slots: Vec<Slot>,
}

impl DropBoxSet {
    /// Slots not yet used.
    pub fn open_slots(&self) -> impl Iterator<Item = &Slot> {
        self.slots.iter().filter(|s| !s.used)
    }

    /// All slot tokens, used or not.
    pub fn tokens(&self) -> Vec<String> {
        self.slots.iter().map(|s| s.token.clone()).collect()
    }

    /// Path of the state file inside `dir`.
    pub fn path_in(dir: &Path) -> PathBuf {
        dir.join(STATE_FILE)
    }

    /// Persist to `<dir>/dropbox.json` (creating `dir`, mode 0700/0600).
    pub fn save(&self, dir: &Path) -> Result<()> {
        fsutil::create_private_dir(dir)?;
        let json = serde_json::to_vec_pretty(self)
            .map_err(|e| IntakeError::Malformed(format!("dropbox state: {e}")))?;
        fsutil::write_private(&Self::path_in(dir), &json)
    }

    /// Load from `<dir>/dropbox.json`. `Ok(None)` when there is none.
    pub fn load(dir: &Path) -> Result<Option<Self>> {
        let path = Self::path_in(dir);
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(source) => return Err(IntakeError::Io { path, source }),
        };
        let set: Self = serde_json::from_slice(&bytes)
            .map_err(|e| IntakeError::Malformed(format!("dropbox state: {e}")))?;
        if set.v != DROPBOX_STATE_VERSION {
            return Err(IntakeError::UnsupportedVersion {
                what: "dropbox state",
                v: set.v,
            });
        }
        Ok(Some(set))
    }

    fn mark_used(&mut self, token: &str, now: UnixMillis, spoiled: Option<String>) {
        if let Some(slot) = self.slots.iter_mut().find(|s| s.token == token) {
            slot.used = true;
            slot.used_at = Some(now);
            slot.spoiled = spoiled;
        }
    }
}

/// A submission read from a slot.
pub struct Received {
    /// The slot it arrived in.
    pub slot: String,
    /// The envelope's `sent_at` (the source's clock).
    pub sent_at: UnixMillis,
    /// Content hash of the stored envelope, for the reporter's records.
    pub envelope_hash: ContentHash,
    /// The opened envelope.
    pub opened: Opened,
}

impl std::fmt::Debug for Received {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Received")
            .field("slot", &self.slot)
            .field("sent_at", &self.sent_at)
            .field("opened", &self.opened)
            .finish_non_exhaustive()
    }
}

impl Received {
    /// Parse the plaintext as a [`Submission`].
    pub fn submission(&self) -> Result<Submission> {
        Submission::from_plaintext(&self.opened.plaintext)
    }
}

/// Envelope header fields needed by `poll` without opening.
#[derive(Deserialize)]
struct EnvelopePeek {
    record: EnvelopePeekRecord,
}
#[derive(Deserialize)]
struct EnvelopePeekRecord {
    sent_at: UnixMillis,
}

/// Reporter-side operations. Stateless; the state is the [`DropBoxSet`].
pub struct DropBox;

impl DropBox {
    /// Allocate `count` slots for `reporter` on `store`, returning the
    /// local state and one signed invite per slot.
    ///
    /// Each slot pointer is set to the empty marker so that "allocated"
    /// is a real write on the seam (the paid create on Autonomi).
    pub async fn create<S: ContentStore + PointerIndex>(
        store: &S,
        reporter: &Identity,
        count: usize,
        now: UnixMillis,
    ) -> Result<(DropBoxSet, Vec<SignedRecord<Invite>>)> {
        if count == 0 {
            return Err(IntakeError::Invalid("count must be at least 1".into()));
        }
        let ns = slot_namespace(&reporter.id());
        let marker = store.put(EMPTY_SLOT_MARKER).await?;
        let doc = &reporter.document().record;
        let mut slots = Vec::with_capacity(count);
        let mut invites = Vec::with_capacity(count);
        for _ in 0..count {
            let mut token = [0u8; 32];
            random_bytes(&mut token)?;
            let token = hex::encode(token);
            store.set(&ns, &token, &marker).await?;
            let invite = reporter.sign(
                &invite_context(),
                Invite {
                    v: INVITE_VERSION,
                    recipient: reporter.id(),
                    recipient_kem_pk: doc.kem_public_key.clone(),
                    recipient_signing_pk: doc.signing_public_key.clone(),
                    slot: token.clone(),
                    store_hint: None,
                    issued_at: now,
                },
            )?;
            slots.push(Slot {
                token,
                used: false,
                used_at: None,
                spoiled: None,
            });
            invites.push(invite);
        }
        Ok((
            DropBoxSet {
                v: DROPBOX_STATE_VERSION,
                reporter: reporter.id(),
                created_at: now,
                slots,
            },
            invites,
        ))
    }

    /// Read every open slot. A filled slot is fetched with integrity
    /// checking, verified and opened; it is then marked used whether it
    /// opened or not (a slot that has been written to is spent). Spoiled
    /// slots record the reason in [`Slot::spoiled`] and are not returned.
    /// A transient backend or I/O error on a slot leaves it open for the
    /// next poll rather than spoiling it.
    ///
    /// The caller persists `set` afterwards with [`DropBoxSet::save`].
    pub async fn poll<S: ContentStore + PointerIndex>(
        store: &S,
        reporter: &Identity,
        set: &mut DropBoxSet,
        now: UnixMillis,
    ) -> Result<Vec<Received>> {
        if set.reporter != reporter.id() {
            return Err(IntakeError::Invalid(
                "dropbox state belongs to a different identity".into(),
            ));
        }
        let ns = slot_namespace(&reporter.id());
        let marker_hash = ContentHash::of(EMPTY_SLOT_MARKER);
        let tokens: Vec<String> = set.open_slots().map(|s| s.token.clone()).collect();
        let mut received = Vec::new();
        for token in tokens {
            let Some(target) = PointerIndex::get(store, &ns, &token).await? else {
                continue;
            };
            if target.hash == marker_hash {
                continue;
            }
            let outcome = async {
                let bytes = fetch_verified(store, &target).await?;
                let peek: EnvelopePeek = serde_json::from_slice(&bytes)
                    .map_err(|e| IntakeError::Malformed(format!("envelope: {e}")))?;
                let opened = open_bytes(reporter, &bytes)?;
                Ok::<Received, IntakeError>(Received {
                    slot: token.clone(),
                    sent_at: peek.record.sent_at,
                    envelope_hash: target.hash,
                    opened,
                })
            }
            .await;
            match outcome {
                Ok(r) => {
                    set.mark_used(&token, now, None);
                    received.push(r);
                }
                // A transient backend or I/O failure leaves the slot open
                // for the next poll; anything else (integrity, bad
                // signature, wrong recipient, undecryptable) spoils it.
                Err(IntakeError::Storage(StorageError::Backend(_) | StorageError::Io { .. })) => {}
                Err(e) => set.mark_used(&token, now, Some(e.to_string())),
            }
        }
        Ok(received)
    }

    /// Cache a received plaintext under `<dir>/received/<slot>.bin` (mode
    /// 0600) so the reporter app can show it later. [`DropBox::burn`]
    /// shreds it.
    pub fn cache_received(dir: &Path, received: &Received) -> Result<PathBuf> {
        let sub = dir.join(RECEIVED_DIR);
        fsutil::create_private_dir(&sub)?;
        let path = sub.join(format!("{}.bin", received.slot));
        fsutil::write_private(&path, &received.opened.plaintext)?;
        Ok(path)
    }

    /// Read a cached plaintext back.
    pub fn read_cached(dir: &Path, slot: &str) -> Result<Option<Zeroizing<Vec<u8>>>> {
        let path = dir.join(RECEIVED_DIR).join(format!("{slot}.bin"));
        match std::fs::read(&path) {
            Ok(b) => Ok(Some(Zeroizing::new(b))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(source) => Err(IntakeError::Io { path, source }),
        }
    }

    /// Burn: shred the state file, every cached plaintext, and the
    /// directory. Returns the slot tokens that were allocated so the
    /// caller can publish a `Revocation` naming them if it wants to; an
    /// absent state file yields an empty list. Nothing is published here.
    pub fn burn(dir: &Path) -> Result<Vec<String>> {
        let tokens = DropBoxSet::load(dir)?
            .map(|s| s.tokens())
            .unwrap_or_default();
        fsutil::shred_dir(dir)?;
        Ok(tokens)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use daylight_protocol::IdentityKind;
    use daylight_storage::MemoryStore;

    fn reporter() -> Identity {
        Identity::create("R", IdentityKind::Reporter, 1).unwrap()
    }

    #[tokio::test]
    async fn invite_round_trip_through_qr_payload() {
        let store = MemoryStore::new();
        let r = reporter();
        let (set, invites) = DropBox::create(&store, &r, 2, 5).await.unwrap();
        assert_eq!(set.slots.len(), 2);
        assert_eq!(invites.len(), 2);
        assert_ne!(set.slots[0].token, set.slots[1].token);
        for (slot, invite) in set.slots.iter().zip(&invites) {
            verify_invite(invite).unwrap();
            assert_eq!(invite.record.slot, slot.token);
            assert_eq!(invite.signature.context.as_str(), INVITE_CONTEXT);
            let payload = invite.to_qr_payload().unwrap();
            assert!(payload
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
            let back = SignedRecord::<Invite>::from_qr_payload(&payload).unwrap();
            assert_eq!(&back, invite);
        }
        // Every slot is pre-allocated on the seam.
        let ns = slot_namespace(&r.id());
        for slot in &set.slots {
            let p = PointerIndex::get(&store, &ns, &slot.token)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(p.hash, ContentHash::of(EMPTY_SLOT_MARKER));
        }
    }

    #[tokio::test]
    async fn forged_invite_rejected() {
        let store = MemoryStore::new();
        let r = reporter();
        let impostor = reporter();
        let (_, invites) = DropBox::create(&store, &r, 1, 5).await.unwrap();
        let genuine = &invites[0];

        // Re-signed by someone else claiming to be `r`.
        let forged = impostor
            .sign(&invite_context(), genuine.record.clone())
            .unwrap();
        assert!(matches!(
            verify_invite(&forged),
            Err(IntakeError::Verify(_))
        ));
        let payload = forged.to_qr_payload().unwrap();
        assert!(SignedRecord::<Invite>::from_qr_payload(&payload).is_err());

        // Impostor swaps in their own KEM key on an otherwise genuine invite.
        let mut swapped = genuine.clone();
        swapped.record.recipient_kem_pk = impostor.document().record.kem_public_key.clone();
        assert!(matches!(
            verify_invite(&swapped),
            Err(IntakeError::Verify(_))
        ));

        // Signature valid but the duplicated signing key disagrees.
        let mut rec = genuine.record.clone();
        rec.recipient_signing_pk = impostor.signing_public_key_b64();
        let inconsistent = r.sign(&invite_context(), rec).unwrap();
        assert!(matches!(
            verify_invite(&inconsistent),
            Err(IntakeError::Malformed(_))
        ));

        // Wrong context.
        let replay = r
            .sign(
                &SigningContext::new(daylight_protocol::contexts::ATTESTATION).unwrap(),
                genuine.record.clone(),
            )
            .unwrap();
        assert!(verify_invite(&replay).is_err());
    }

    #[test]
    fn state_round_trip_and_burn() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("box");
        let set = DropBoxSet {
            v: DROPBOX_STATE_VERSION,
            reporter: IdentityId::from_bytes([1; 32]),
            created_at: 1,
            slots: vec![Slot {
                token: "ab".repeat(32),
                used: false,
                used_at: None,
                spoiled: None,
            }],
        };
        assert!(DropBoxSet::load(&root).unwrap().is_none());
        set.save(&root).unwrap();
        assert_eq!(DropBoxSet::load(&root).unwrap().unwrap(), set);
        let tokens = DropBox::burn(&root).unwrap();
        assert_eq!(tokens, vec!["ab".repeat(32)]);
        assert!(!root.exists());
        // Burning again is a no-op.
        assert!(DropBox::burn(&root).unwrap().is_empty());
    }
}
