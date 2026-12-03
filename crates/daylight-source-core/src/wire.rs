//! The wire types the source shell exchanges with its surface.
//!
//! These are the exact shapes `apps/daylight-source/src/backend/Backend.ts`
//! declares and `TauriBackend.ts` sends; the Tauri shell re-exports them
//! from here so the IPC contract has one definition. Every field crosses
//! the IPC as camelCase.

use serde::{Deserialize, Serialize};

/// What the surface may know about an invite. Keys stay inside the payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteSummary {
    /// The reporter's display name or handle, as carried in the invite.
    /// An invite carries no name (ADR-0009: a byline is a key), so this is
    /// the reporter's four-word address — the same words published with
    /// the article.
    pub recipient: String,
    /// BLAKE3 fingerprint of the reporter's signing key, four hex groups of
    /// four, joined by ` · `, e.g. `4f9c · b21e · 8a30 · ee04`.
    pub fingerprint: String,
    /// Opaque dead-drop slot identifier (ADR-0009 option c).
    pub slot: String,
    /// Which store the slot lives in, if the invite says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store_hint: Option<String>,
    /// RFC 3339 issue time. Displayed, never enforced (no timers).
    pub issued_at: String,
}

/// One attachment, as picked on the device. Bytes cross the IPC as an array.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    /// File name as picked.
    pub name: String,
    /// MIME type as reported by the picker.
    pub mime: String,
    /// Raw bytes.
    pub bytes: Vec<u8>,
}

/// What the source composed. Plaintext; exists only until `seal_submission`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Submission {
    /// The message text.
    pub text: String,
    /// Attached files.
    pub attachments: Vec<Attachment>,
}

/// Metadata kind the stripper removes.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum StrippedKind {
    /// EXIF blocks (JPEG APP1/Exif, PNG eXIf).
    Exif,
    /// XMP packets (JPEG APP1/XMP and extended XMP, PNG iTXt XML:com.adobe.xmp).
    Xmp,
}

/// What the stripper removed from one attachment.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StrippedReport {
    /// File name as picked.
    pub name: String,
    /// Empty when the file type is passed through untouched — and also
    /// when a handled type carried nothing to remove. Never claims more
    /// than was actually cut out of the bytes.
    pub removed: Vec<StrippedKind>,
}

/// A sealed envelope as the surface may describe it. Never plaintext.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SealedEnvelope {
    /// Queue id: the sealed envelope's id in the offline queue, where it
    /// waits (ciphertext only) until `submit_envelope` or `queue_flush`
    /// writes it to its slot.
    pub id: String,
    /// Sealed size in bytes.
    pub bytes: u64,
    /// Per-attachment stripping report.
    pub stripped: Vec<StrippedReport>,
}

/// Result of one submit attempt.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SubmitOutcome {
    /// Written to the slot and removed from the queue.
    Sent,
    /// No store reachable; still sealed in the queue.
    Queued,
}

/// A queued sealed envelope: an id and a size, nothing else.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueItem {
    /// Queue id.
    pub id: String,
    /// Sealed size in bytes.
    pub bytes: u64,
}

/// Result of a queue flush.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlushResult {
    /// Envelopes written.
    pub sent: u64,
    /// Envelopes still waiting.
    pub remaining: u64,
}

/// What the surface needs to choose its first screen.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    /// "What is hidden, and what is not" was acknowledged once.
    pub understood: bool,
    /// A passcode is set.
    pub locked: bool,
    /// A duress passcode is set. Never revealed at the lock screen.
    pub duress_set: bool,
    /// Sealed envelopes waiting.
    pub queued: u64,
    /// A store is reachable right now.
    pub online: bool,
}

/// Result of a passcode check.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PasscodeCheck {
    /// The passcode. Open.
    Open,
    /// The duress passcode. The app has been emptied; open as new, say nothing.
    Wiped,
    /// Neither.
    Wrong,
}

/// Passcode settings. `passcode: None` removes both.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Passcodes {
    /// The passcode; `None` removes it and the duress passcode.
    pub passcode: Option<String>,
    /// The duress passcode; requires `passcode`; must differ from it.
    pub duress: Option<String>,
}

impl From<Submission> for daylight_intake::Submission {
    /// Move the plaintext into the intake type, which zeroizes on drop.
    /// Nothing is copied: the wire strings and byte vectors are moved.
    fn from(s: Submission) -> Self {
        daylight_intake::Submission {
            text: s.text,
            attachments: s
                .attachments
                .into_iter()
                .map(|a| daylight_intake::Attachment {
                    name: a.name,
                    mime: a.mime,
                    bytes: a.bytes,
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_is_camel_case_and_lowercase_enums() {
        let s = serde_json::to_string(&AppState {
            understood: true,
            locked: false,
            duress_set: true,
            queued: 2,
            online: false,
        })
        .unwrap();
        assert!(s.contains("\"duressSet\":true"), "{s}");
        assert_eq!(
            serde_json::to_string(&SubmitOutcome::Queued).unwrap(),
            "\"queued\""
        );
        assert_eq!(
            serde_json::to_string(&PasscodeCheck::Wiped).unwrap(),
            "\"wiped\""
        );
        assert_eq!(
            serde_json::to_string(&StrippedKind::Exif).unwrap(),
            "\"exif\""
        );
        let summary: InviteSummary = serde_json::from_str(
            r#"{"recipient":"a-b-c-d","fingerprint":"f","slot":"s","issuedAt":"t"}"#,
        )
        .unwrap();
        assert!(summary.store_hint.is_none());
        let p: Passcodes = serde_json::from_str(r#"{"passcode":"1","duress":null}"#).unwrap();
        assert_eq!(p.passcode.as_deref(), Some("1"));
        assert!(p.duress.is_none());
    }
}
