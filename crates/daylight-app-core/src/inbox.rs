//! The reporter's inbox over `daylight-intake`'s dead-drop (ADR-0009
//! option c): allocate slots and hand out invites, poll the slots
//! through storage, cache what arrived in the local history scope, burn.

use std::path::PathBuf;

use daylight_identity::IdentityRef;
use daylight_intake::{DropBox, DropBoxSet, Invite, Submission as IntakeSubmission};
use daylight_protocol::{ContentHash, SignedRecord};

use crate::error::{io_err, CoreError, Result};
use crate::store::SharedStore;
use crate::wire::{Attachment, ChannelMessage, ChannelSummary, ExportedBundle, Submission};
use crate::AppCore;

/// What the dead-drop transport does and does not hide, stated plainly
/// (`DESIGN_CONTRACT_SOURCE_INTAKE.md`; ADR-0009; wording per
/// `docs/PLAIN_WORDS.md`, kept identical to the reader fixture).
pub const TRANSPORT_NOTE_DEAD_DROP: &str = "One-way drop: the source locked this to your key and saved it straight to storage with a one-time pass. Nothing stays on their device, and they never connected to yours. The storage computers did see their IP address. Daylight can't hide that yet, so it tells you.";

impl AppCore {
    fn inbox_dir(&self) -> PathBuf {
        self.data_dir().join("inbox")
    }

    /// Allocate `count` dead-drop slots and return the signed invites to
    /// hand to sources (QR / four-word bundle). Slots accumulate across
    /// calls.
    pub async fn create_invites(&self, count: usize) -> Result<Vec<SignedRecord<Invite>>> {
        let (mut set, invites) = {
            let guard = self.inner.identity.read().await;
            let identity = guard.as_ref().ok_or(CoreError::NoIdentity)?;
            DropBox::create(&SharedStore(self.store()), identity, count, self.now()).await?
        };
        let dir = self.inbox_dir();
        if let Some(existing) = DropBoxSet::load(&dir)? {
            if existing.reporter == set.reporter {
                let mut merged = existing;
                merged.slots.extend(set.slots);
                set = merged;
            }
        }
        set.save(&dir)?;
        Ok(invites)
    }

    /// Poll every open slot; cache what arrived. Returns the number of
    /// new submissions.
    pub async fn poll_inbox(&self) -> Result<usize> {
        let dir = self.inbox_dir();
        let Some(mut set) = DropBoxSet::load(&dir)? else {
            return Ok(0);
        };
        let received = {
            let guard = self.inner.identity.read().await;
            let identity = guard.as_ref().ok_or(CoreError::NoIdentity)?;
            if set.reporter != identity.id() {
                return Ok(0);
            }
            DropBox::poll(&SharedStore(self.store()), identity, &mut set, self.now()).await?
        };
        let n = received.len();
        for r in &received {
            DropBox::cache_received(&dir, r)?;
            // Sender continuity and arrival time beside the plaintext.
            let meta = serde_json::json!({
                "slot": r.slot,
                "sent_at": r.sent_at,
                "received_at": self.now(),
                "envelope_hash": r.envelope_hash,
                "source_id": r.opened.source_id,
            });
            let path = dir.join("received").join(format!("{}.meta.json", r.slot));
            std::fs::write(&path, serde_json::to_vec(&meta)?).map_err(|e| io_err(&path, e))?;
        }
        set.save(&dir)?;
        Ok(n)
    }

    /// Source channels: every cached submission, newest first. Polls the
    /// open slots first.
    pub async fn list_inbox(&self) -> Result<Vec<ChannelSummary>> {
        if self.identity_id().await.is_none() {
            return Ok(Vec::new());
        }
        if let Err(e) = self.poll_inbox().await {
            log::error!("[daylight-app-core] inbox poll: {e}");
        }
        let dir = self.inbox_dir();
        let Some(set) = DropBoxSet::load(&dir)? else {
            return Ok(Vec::new());
        };
        let (read, burned) = {
            let st = self.inner.state.read().await;
            (st.read_channels.clone(), st.burned_channels.clone())
        };
        let mut out = Vec::new();
        for slot in set.slots.iter().filter(|s| s.used && s.spoiled.is_none()) {
            let meta = self.channel_meta(&slot.token);
            let cached = DropBox::read_cached(&dir, &slot.token)?;
            let is_burned = burned.contains(&slot.token) || cached.is_none();
            let subject = cached
                .as_ref()
                .and_then(|b| IntakeSubmission::from_plaintext(b).ok())
                .map(|s| first_line(&s.text))
                .unwrap_or_else(|| "(burned)".to_string());
            let handle = meta
                .get("source_id")
                .and_then(|v| v.as_str())
                .and_then(|s| daylight_protocol::IdentityId::from_hex(s).ok())
                .map(|id| IdentityRef::for_id(id).four_word_address)
                .unwrap_or_else(|| slot.token[..8].to_string());
            let last_at = meta
                .get("received_at")
                .and_then(|v| v.as_u64())
                .or(slot.used_at)
                .unwrap_or(0);
            let state = if is_burned {
                "burned"
            } else if read.contains(&slot.token) {
                "open"
            } else {
                "new"
            };
            out.push(ChannelSummary {
                id: slot.token.clone(),
                handle,
                subject,
                state: state.to_string(),
                last_at,
                unread: u32::from(state == "new"),
                transport: "dead_drop".into(),
            });
        }
        out.sort_by(|a, b| b.last_at.cmp(&a.last_at).then_with(|| a.id.cmp(&b.id)));
        Ok(out)
    }

    fn channel_meta(&self, slot: &str) -> serde_json::Value {
        let path = self
            .inbox_dir()
            .join("received")
            .join(format!("{slot}.meta.json"));
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// Open a channel: the cached plaintext, decoded in the local history
    /// scope. Marks it read.
    pub async fn open_submission(&self, channel_id: String) -> Result<Submission> {
        let summaries = self.list_inbox().await?;
        let channel = summaries
            .into_iter()
            .find(|c| c.id == channel_id)
            .ok_or_else(|| CoreError::NotFound(format!("channel {channel_id}")))?;
        let dir = self.inbox_dir();
        let bytes = DropBox::read_cached(&dir, &channel_id)?
            .ok_or_else(|| CoreError::NotFound(format!("channel {channel_id} is burned")))?;
        let sub = IntakeSubmission::from_plaintext(&bytes)?;
        let meta = self.channel_meta(&channel_id);
        let at = meta
            .get("sent_at")
            .and_then(|v| v.as_u64())
            .unwrap_or(channel.last_at);
        let message = ChannelMessage {
            id: format!("{channel_id}:0"),
            from: "source".into(),
            at,
            text: sub.text.clone(),
            attachments: sub
                .attachments
                .iter()
                .map(|a| Attachment {
                    name: a.name.clone(),
                    mime: a.mime.clone(),
                    bytes: a.bytes.len() as u64,
                    reference: ContentHash::of(&a.bytes).to_hex(),
                    // SEAM: no C2PA verifier (row S-3); a source's
                    // attachment is never called verified here.
                    manifest: "none".into(),
                })
                .collect(),
        };
        {
            let mut st = self.inner.state.write().await;
            st.read_channels.insert(channel_id.clone());
        }
        self.save_state().await?;
        let mut channel = channel;
        channel.state = "open".into();
        channel.unread = 0;
        Ok(Submission {
            channel,
            messages: vec![message],
            transport_note: TRANSPORT_NOTE_DEAD_DROP.into(),
        })
    }

    /// Reply on a continuation channel.
    ///
    /// // SEAM: dead-drop channels are one-way by design and continuation
    /// channels (durable DMs over a throwaway instance the source keeps)
    /// are not wired in the core yet (row S-33); every channel today is
    /// `dead_drop`, so a reply is refused with that stated.
    pub async fn reply_channel(&self, channel_id: String, text: String) -> Result<ChannelMessage> {
        let _ = text;
        Err(CoreError::Unsupported(format!(
            "channel {channel_id} is a one-shot dead-drop; there is no return path to the source"
        )))
    }

    /// Burn one channel: overwrite and remove its cached plaintext; the
    /// slot stays marked used so it is never polled again. Publishes
    /// nothing.
    pub async fn burn_channel(&self, channel_id: String) -> Result<()> {
        let dir = self.inbox_dir().join("received");
        for name in [
            format!("{channel_id}.bin"),
            format!("{channel_id}.meta.json"),
        ] {
            shred(&dir.join(name))?;
        }
        {
            let mut st = self.inner.state.write().await;
            st.burned_channels.insert(channel_id.clone());
            st.read_channels.remove(&channel_id);
        }
        self.save_state().await
    }

    /// Burn every channel and the slot set (PANIC). Returns how many
    /// channels held a submission.
    pub(crate) async fn burn_all_channels(&self) -> Result<usize> {
        let dir = self.inbox_dir();
        let held = match DropBoxSet::load(&dir)? {
            Some(set) => set
                .slots
                .iter()
                .filter(|s| s.used && s.spoiled.is_none())
                .filter(|s| {
                    DropBox::read_cached(&dir, &s.token)
                        .ok()
                        .flatten()
                        .is_some()
                })
                .count(),
            None => 0,
        };
        if dir.exists() {
            DropBox::burn(&dir)?;
        }
        {
            let mut st = self.inner.state.write().await;
            st.read_channels.clear();
            st.burned_channels.clear();
        }
        Ok(held)
    }

    /// Export a sealed archive of one channel: the plaintext re-sealed to
    /// this identity's own KEM key as an intake envelope, so only this
    /// identity (on any enrolled device, or after recovery) can open it.
    pub async fn export_channel(&self, channel_id: String) -> Result<ExportedBundle> {
        let dir = self.inbox_dir();
        let bytes = DropBox::read_cached(&dir, &channel_id)?
            .ok_or_else(|| CoreError::NotFound(format!("channel {channel_id}")))?;
        let envelope = {
            let guard = self.inner.identity.read().await;
            let identity = guard.as_ref().ok_or(CoreError::NoIdentity)?;
            let kem = daylight_identity::keys::b64_decode(
                &identity.document().record.kem_public_key,
                "kem public key",
            )
            .map_err(daylight_identity::IdentityError::from)?;
            // The archive is signed by the archiving identity itself; a
            // fresh ephemeral signer would only obscure who exported it.
            daylight_intake::seal(&kem, identity.id(), &bytes, identity, self.now())?
        };
        let json = serde_json::to_vec_pretty(&envelope)?;
        let out_dir = self.data_dir().join("exports");
        std::fs::create_dir_all(&out_dir).map_err(|e| io_err(&out_dir, e))?;
        let file_name = format!(
            "channel-{}.sealed.json",
            &channel_id[..16.min(channel_id.len())]
        );
        let path = out_dir.join(&file_name);
        std::fs::write(&path, &json).map_err(|e| io_err(&path, e))?;
        Ok(ExportedBundle {
            file_name: path.display().to_string(),
            bytes: json.len() as u64,
            hash: ContentHash::of(&json).to_hex(),
        })
    }
}

fn first_line(text: &str) -> String {
    let line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let mut s: String = line.chars().take(80).collect();
    if line.chars().count() > 80 {
        s.push('…');
    }
    if s.is_empty() {
        "(no text)".to_string()
    } else {
        s
    }
}

/// Overwrite then unlink. Same honest limit as intake's `fsutil::shred`
/// (row S-18): on flash and journaled filesystems the bytes may survive.
fn shred(path: &std::path::Path) -> Result<()> {
    use std::io::Write;
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(io_err(path, e)),
    };
    if meta.is_file() {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .open(path)
            .map_err(|e| io_err(path, e))?;
        let zeros = vec![0u8; 64 * 1024];
        let mut remaining = meta.len() as usize;
        while remaining > 0 {
            let n = remaining.min(zeros.len());
            f.write_all(&zeros[..n]).map_err(|e| io_err(path, e))?;
            remaining -= n;
        }
        f.sync_all().map_err(|e| io_err(path, e))?;
    }
    std::fs::remove_file(path).map_err(|e| io_err(path, e))
}
