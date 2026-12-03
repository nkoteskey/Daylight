//! The source's side: an ephemeral sender and a ciphertext-only offline
//! queue.
//!
//! A [`Sender`] is built from a verified invite and holds an ephemeral
//! `Source` identity **in memory only**. It is never saved: there is no
//! `IdentityStore` here, and an app that must park it between screens
//! may do so only under `MemoryWrappingKey` (process-lifetime key), never
//! a file or OS keystore. Dropping the `Sender` zeroizes the keys.
//!
//! The [`OfflineQueue`] holds already-sealed envelopes on disk for when
//! there is no connectivity. On disk there is: the sealed envelope (whose
//! only cleartext fields are the reporter id, the timestamp and the
//! ephemeral signing public key), the slot token, and the recipient id.
//! Never plaintext, never a secret key. `flush` sends and shreds;
//! `wipe` shreds everything.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use daylight_identity::{Identity, IdentityRef};
use daylight_protocol::{
    to_canonical_bytes, ContentRef, IdentityId, IdentityKind, SignedRecord, UnixMillis,
};
use daylight_storage::{ContentStore, PointerIndex};
use serde::{Deserialize, Serialize};

use crate::dropbox::{slot_namespace, verify_invite, Invite};
use crate::envelope::{seal, IntakeEnvelope, MetadataStripper, NoopStripper, Submission};
use crate::{fsutil, random_bytes, IntakeError, Result};

/// What the source gets back after a successful write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    /// The reporter it went to.
    pub recipient: IdentityId,
    /// The slot it was written to.
    pub slot: String,
    /// The stored envelope.
    pub envelope: ContentRef,
    /// The envelope's `sent_at`.
    pub sent_at: UnixMillis,
}

/// A source's one-shot sender for one invite.
pub struct Sender {
    invite: Invite,
    identity: Identity,
    stripper: Box<dyn MetadataStripper>,
    spent: Cell<bool>,
}

impl Sender {
    /// Verify the invite and mint an ephemeral `Source` identity in
    /// memory. `now` is only the identity document's issue time.
    ///
    /// Starts with [`NoopStripper`]; apps set a real one with
    /// [`Sender::with_stripper`] (pre-production seam 1).
    pub fn from_invite(invite: &SignedRecord<Invite>, now: UnixMillis) -> Result<Self> {
        verify_invite(invite)?;
        let identity = Identity::create("", IdentityKind::Source, now)
            .map_err(|e| IntakeError::Invalid(format!("ephemeral identity: {e}")))?;
        Ok(Self {
            invite: invite.record.clone(),
            identity,
            stripper: Box::new(NoopStripper),
            spent: Cell::new(false),
        })
    }

    /// Replace the metadata stripper.
    pub fn with_stripper(mut self, stripper: Box<dyn MetadataStripper>) -> Self {
        self.stripper = stripper;
        self
    }

    /// The reporter this sender writes to.
    pub fn recipient(&self) -> IdentityId {
        self.invite.recipient
    }

    /// Display forms of the reporter, for the source to compare against
    /// the fingerprint or four words published with the article.
    pub fn recipient_ref(&self) -> IdentityRef {
        IdentityRef::for_id(self.invite.recipient)
    }

    /// The slot this sender will write to.
    pub fn slot(&self) -> &str {
        &self.invite.slot
    }

    /// The invite's store hint, if any.
    pub fn store_hint(&self) -> Option<&str> {
        self.invite.store_hint.as_deref()
    }

    /// The ephemeral identity's id. Exists only so a continuation
    /// channel can bind to it if the source chooses one.
    pub fn ephemeral_id(&self) -> IdentityId {
        self.identity.id()
    }

    /// True once this sender has produced its one envelope.
    pub fn is_spent(&self) -> bool {
        self.spent.get()
    }

    /// Strip metadata and seal `submission` into an envelope for this
    /// sender's slot. Consumes the sender's one shot: a second call
    /// fails with [`IntakeError::SlotSpent`]. The envelope goes either
    /// straight to a store ([`Sender::submit`]) or into an
    /// [`OfflineQueue`].
    pub fn seal(
        &self,
        mut submission: Submission,
        now: UnixMillis,
    ) -> Result<SignedRecord<IntakeEnvelope>> {
        if self.spent.get() {
            return Err(IntakeError::SlotSpent(self.invite.slot.clone()));
        }
        submission.strip_metadata(self.stripper.as_ref())?;
        let plaintext = submission.to_plaintext()?;
        let kem_pk = self.invite.recipient_kem_pk_bytes()?;
        let envelope = seal(
            &kem_pk,
            self.invite.recipient,
            &plaintext,
            &self.identity,
            now,
        )?;
        self.spent.set(true);
        Ok(envelope)
    }

    /// Seal and write directly: `ContentStore::put` the canonical envelope
    /// bytes, then point the slot at it.
    pub async fn submit<S: ContentStore + PointerIndex>(
        &self,
        store: &S,
        submission: Submission,
        now: UnixMillis,
    ) -> Result<Receipt> {
        let envelope = self.seal(submission, now)?;
        deliver(store, &envelope, &self.invite.slot).await
    }

    /// Seal and enqueue for later delivery by [`OfflineQueue::flush`].
    pub fn submit_offline(
        &self,
        queue: &OfflineQueue,
        submission: Submission,
        now: UnixMillis,
    ) -> Result<QueueId> {
        let envelope = self.seal(submission, now)?;
        queue.enqueue(&envelope, &self.invite.slot)
    }
}

impl std::fmt::Debug for Sender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sender")
            .field("recipient", &self.invite.recipient)
            .field("slot", &self.invite.slot)
            .field("spent", &self.spent.get())
            .finish_non_exhaustive()
    }
}

/// Write an envelope to `store` and point `slot` at it.
async fn deliver<S: ContentStore + PointerIndex>(
    store: &S,
    envelope: &SignedRecord<IntakeEnvelope>,
    slot: &str,
) -> Result<Receipt> {
    let bytes = to_canonical_bytes(envelope)?;
    let recipient = envelope.record.recipient;
    let r = store.put(&bytes).await?;
    store.set(&slot_namespace(&recipient), slot, &r).await?;
    Ok(Receipt {
        recipient,
        slot: slot.to_string(),
        envelope: r,
        sent_at: envelope.record.sent_at,
    })
}

// ---------------------------------------------------------------------------
// Offline queue
// ---------------------------------------------------------------------------

/// Identifier of a queued item: the file stem, 16 random hex characters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct QueueId(pub String);

/// Current on-disk queue item version.
const QUEUE_ITEM_VERSION: u16 = 1;

/// One queued item as stored. `envelope` is the already-signed, already-
/// sealed record; nothing else in this file is secret.
#[derive(Serialize, Deserialize)]
struct QueueItem {
    v: u16,
    recipient: IdentityId,
    slot: String,
    envelope: SignedRecord<IntakeEnvelope>,
}

/// Outcome of a flush.
#[derive(Debug, Default)]
pub struct FlushReport {
    /// Items delivered and shredded.
    pub sent: Vec<Receipt>,
    /// Items that failed to send and remain queued, with the reason.
    pub failed: Vec<(QueueId, String)>,
}

/// Directory-backed queue of sealed envelopes.
pub struct OfflineQueue {
    dir: PathBuf,
}

impl OfflineQueue {
    /// Open (creating the directory, mode 0700).
    pub fn open(dir: impl Into<PathBuf>) -> Result<Self> {
        let dir = dir.into();
        fsutil::create_private_dir(&dir)?;
        Ok(Self { dir })
    }

    /// The directory.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn item_path(&self, id: &QueueId) -> PathBuf {
        self.dir.join(format!("{}.drop", id.0))
    }

    /// Write a sealed envelope to disk for later delivery.
    pub fn enqueue(&self, envelope: &SignedRecord<IntakeEnvelope>, slot: &str) -> Result<QueueId> {
        let mut raw = [0u8; 8];
        random_bytes(&mut raw)?;
        let id = QueueId(hex::encode(raw));
        let item = QueueItem {
            v: QUEUE_ITEM_VERSION,
            recipient: envelope.record.recipient,
            slot: slot.to_string(),
            envelope: envelope.clone(),
        };
        let bytes = serde_json::to_vec(&item)
            .map_err(|e| IntakeError::Malformed(format!("queue item: {e}")))?;
        fsutil::write_private(&self.item_path(&id), &bytes)?;
        Ok(id)
    }

    /// Ids of queued items, in directory order.
    pub fn ids(&self) -> Result<Vec<QueueId>> {
        let entries = std::fs::read_dir(&self.dir).map_err(|source| IntakeError::Io {
            path: self.dir.clone(),
            source,
        })?;
        let mut ids = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|source| IntakeError::Io {
                path: self.dir.clone(),
                source,
            })?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("drop") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    ids.push(QueueId(stem.to_string()));
                }
            }
        }
        ids.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(ids)
    }

    /// Number of queued items.
    pub fn len(&self) -> Result<usize> {
        Ok(self.ids()?.len())
    }

    /// True when nothing is queued.
    pub fn is_empty(&self) -> Result<bool> {
        Ok(self.len()? == 0)
    }

    fn read_item(&self, id: &QueueId) -> Result<QueueItem> {
        let path = self.item_path(id);
        let bytes = std::fs::read(&path).map_err(|source| IntakeError::Io {
            path: path.clone(),
            source,
        })?;
        let item: QueueItem = serde_json::from_slice(&bytes)
            .map_err(|e| IntakeError::Malformed(format!("queue item {}: {e}", id.0)))?;
        if item.v != QUEUE_ITEM_VERSION {
            return Err(IntakeError::UnsupportedVersion {
                what: "queue item",
                v: item.v,
            });
        }
        Ok(item)
    }

    /// Deliver every queued item, shredding each on success. Items that
    /// fail stay queued and are reported; the flush continues past them.
    pub async fn flush<S: ContentStore + PointerIndex>(&self, store: &S) -> Result<FlushReport> {
        let mut report = FlushReport::default();
        for id in self.ids()? {
            let outcome = async {
                let item = self.read_item(&id)?;
                deliver(store, &item.envelope, &item.slot).await
            }
            .await;
            match outcome {
                Ok(receipt) => {
                    fsutil::shred(&self.item_path(&id))?;
                    report.sent.push(receipt);
                }
                Err(e) => report.failed.push((id, e.to_string())),
            }
        }
        Ok(report)
    }

    /// Shred one item without sending it.
    pub fn discard(&self, id: &QueueId) -> Result<()> {
        fsutil::shred(&self.item_path(id))
    }

    /// Shred every item and remove the directory.
    pub fn wipe(&self) -> Result<()> {
        fsutil::shred_dir(&self.dir)
    }
}

impl std::fmt::Debug for OfflineQueue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OfflineQueue")
            .field("dir", &self.dir)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dropbox::{DropBox, DropBoxSet};
    use crate::envelope::Attachment;
    use daylight_identity::keys::b64_encode;
    use daylight_storage::MemoryStore;

    fn reporter() -> Identity {
        Identity::create("R", IdentityKind::Reporter, 1).unwrap()
    }

    #[tokio::test]
    async fn full_flow_over_memory_store() {
        let store = MemoryStore::new();
        let r = reporter();
        let state_dir = tempfile::tempdir().unwrap();
        let box_dir = state_dir.path().join("box");

        // Reporter creates three slots and keeps the state locally.
        let (set, invites) = DropBox::create(&store, &r, 3, 10).await.unwrap();
        set.save(&box_dir).unwrap();
        assert_eq!(set.open_slots().count(), 3);

        // Source receives one invite via QR, submits once.
        let payload = {
            use crate::dropbox::InvitePayload;
            invites[1].to_qr_payload().unwrap()
        };
        let invite = {
            use crate::dropbox::InvitePayload;
            SignedRecord::<Invite>::from_qr_payload(&payload).unwrap()
        };
        let sender = Sender::from_invite(&invite, 20).unwrap();
        assert_eq!(sender.recipient(), r.id());
        assert_eq!(sender.recipient_ref().id, r.id());
        let submission = Submission {
            text: "the memo is in the second drawer".into(),
            attachments: vec![Attachment {
                name: "memo.txt".into(),
                mime: "text/plain".into(),
                bytes: b"memo body".to_vec(),
            }],
        };
        let receipt = sender.submit(&store, submission, 21).await.unwrap();
        assert_eq!(receipt.slot, invites[1].record.slot);
        assert_eq!(receipt.sent_at, 21);
        assert!(sender.is_spent());

        // The sender cannot reuse its slot.
        assert!(matches!(
            sender.submit(&store, Submission::text("again"), 22).await,
            Err(IntakeError::SlotSpent(_))
        ));

        // Reporter polls: exactly one submission, in the right slot.
        let mut loaded = DropBoxSet::load(&box_dir).unwrap().unwrap();
        let got = DropBox::poll(&store, &r, &mut loaded, 30).await.unwrap();
        assert_eq!(got.len(), 1);
        let rx = &got[0];
        assert_eq!(rx.slot, invites[1].record.slot);
        assert_eq!(rx.sent_at, 21);
        assert_eq!(rx.opened.source_id, sender.ephemeral_id());
        let sub = rx.submission().unwrap();
        assert_eq!(sub.text, "the memo is in the second drawer");
        assert_eq!(sub.attachments[0].bytes, b"memo body");
        assert_eq!(loaded.open_slots().count(), 2);
        loaded.save(&box_dir).unwrap();
        let cached = DropBox::cache_received(&box_dir, rx).unwrap();
        assert!(cached.exists());
        assert_eq!(
            &*DropBox::read_cached(&box_dir, &rx.slot).unwrap().unwrap(),
            &*rx.opened.plaintext
        );

        // A second sender given the same (spent) invite writes again, but
        // the reporter never reads a used slot.
        let sender2 = Sender::from_invite(&invite, 40).unwrap();
        sender2
            .submit(&store, Submission::text("replay"), 41)
            .await
            .unwrap();
        let mut loaded = DropBoxSet::load(&box_dir).unwrap().unwrap();
        let again = DropBox::poll(&store, &r, &mut loaded, 50).await.unwrap();
        assert!(again.is_empty(), "used slot must not be re-read");

        // Burn: state and cached plaintext gone, tokens returned.
        let tokens = DropBox::burn(&box_dir).unwrap();
        assert_eq!(tokens.len(), 3);
        assert!(!box_dir.exists());
        assert!(!cached.exists());
    }

    #[tokio::test]
    async fn spoiled_slot_is_spent_and_reported() {
        let store = MemoryStore::new();
        let r = reporter();
        let (mut set, _) = DropBox::create(&store, &r, 1, 1).await.unwrap();
        // Garbage written to the slot by someone holding the token.
        let junk = store.put(b"not an envelope").await.unwrap();
        store
            .set(&slot_namespace(&r.id()), &set.slots[0].token, &junk)
            .await
            .unwrap();
        let got = DropBox::poll(&store, &r, &mut set, 2).await.unwrap();
        assert!(got.is_empty());
        assert!(set.slots[0].used);
        assert!(set.slots[0].spoiled.is_some());
    }

    #[tokio::test]
    async fn offline_queue_holds_ciphertext_only_then_flushes() {
        let store = MemoryStore::new();
        let r = reporter();
        let (mut set, invites) = DropBox::create(&store, &r, 1, 1).await.unwrap();
        let qdir = tempfile::tempdir().unwrap();
        let queue = OfflineQueue::open(qdir.path().join("queue")).unwrap();
        assert!(queue.is_empty().unwrap());

        // "Offline": no store in reach. Seal and queue.
        let sender = Sender::from_invite(&invites[0], 2).unwrap();
        let secret_text = "meet at the old bridge at dawn";
        let attachment = b"attachment-bytes-that-must-not-leak".to_vec();
        let submission = Submission {
            text: secret_text.into(),
            attachments: vec![Attachment {
                name: "a.bin".into(),
                mime: "application/octet-stream".into(),
                bytes: attachment.clone(),
            }],
        };
        let id = sender.submit_offline(&queue, submission, 3).unwrap();
        assert_eq!(queue.len().unwrap(), 1);

        // What is on disk: no plaintext, in any encoding we emit.
        let on_disk = std::fs::read(queue.dir().join(format!("{}.drop", id.0))).unwrap();
        let text = String::from_utf8_lossy(&on_disk);
        assert!(!text.contains(secret_text));
        assert!(!text.contains("old bridge"));
        assert!(!text.contains(&b64_encode(secret_text.as_bytes())));
        assert!(!text.contains(&b64_encode(&attachment)));
        assert!(!text.contains("a.bin"));
        // The ephemeral signing public key IS on disk, by design: it is
        // the envelope signature's key, links to no person or device, and
        // is discarded with the Sender.
        assert!(text.contains(&sender.identity.signing_public_key_b64()));
        // The reporter's id and the slot are there (routing needs them).
        assert!(text.contains(&r.id().to_hex()));
        assert!(text.contains(&invites[0].record.slot));

        // Back online: flush delivers and shreds.
        let report = queue.flush(&store).await.unwrap();
        assert_eq!(report.sent.len(), 1);
        assert!(report.failed.is_empty());
        assert!(queue.is_empty().unwrap());

        let got = DropBox::poll(&store, &r, &mut set, 4).await.unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].submission().unwrap().text, secret_text);

        // Wipe removes the directory entirely.
        queue.wipe().unwrap();
        assert!(!queue.dir().exists());
    }

    #[test]
    fn source_identity_is_ephemeral_and_kind_source() {
        // No IdentityStore anywhere in this module: the identity lives in
        // the Sender and dies with it.
        let r = reporter();
        let doc = &r.document().record;
        let invite = r
            .sign(
                &daylight_protocol::SigningContext::new(crate::dropbox::INVITE_CONTEXT).unwrap(),
                Invite {
                    v: crate::dropbox::INVITE_VERSION,
                    recipient: r.id(),
                    recipient_kem_pk: doc.kem_public_key.clone(),
                    recipient_signing_pk: doc.signing_public_key.clone(),
                    slot: "cd".repeat(32),
                    store_hint: Some("dev".into()),
                    issued_at: 1,
                },
            )
            .unwrap();
        let a = Sender::from_invite(&invite, 1).unwrap();
        let b = Sender::from_invite(&invite, 1).unwrap();
        assert_ne!(a.ephemeral_id(), b.ephemeral_id());
        assert_eq!(a.identity.document().record.kind, IdentityKind::Source);
        assert_eq!(a.store_hint(), Some("dev"));
        assert_eq!(a.slot(), &"cd".repeat(32));
    }
}
