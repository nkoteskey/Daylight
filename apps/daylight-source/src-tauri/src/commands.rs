//! Command table for the source app. Names and types mirror
//! `src/backend/TauriBackend.ts` (`TAURI_COMMANDS`) one-to-one; every field
//! crosses the IPC as camelCase.
//!
//! Every command delegates to [`daylight_source_core::SourceCore`], which the
//! shell builds once in `lib.rs` and hands to Tauri as managed state. The
//! wire types are the core's [`daylight_source_core::wire`] module, re-
//! exported here so this file stays the shell's single IPC reference.
//!
//! What stays a seam in the shell itself:
//!
//! - `scan_invite` — the core has no camera and says so; the production
//!   target is `tauri-plugin-barcode-scanner` on mobile (structured-append
//!   QR, the invite is ~9 KB) and paste on desktop (the `Paste` screen
//!   already exists). Trigger: F-4 shell wiring.
//!
//! Calm timing (`docs/DESIGN_CONTRACT_SOURCE_INTAKE.md`) belongs to the
//! surface; the core is fast and never blocks on the network for `parse`
//! or `seal`.

use daylight_source_core::SourceCore;
use tauri::State;

pub use daylight_source_core::wire::{
    AppState, Attachment, FlushResult, InviteSummary, PasscodeCheck, Passcodes, QueueItem,
    SealedEnvelope, StrippedKind, StrippedReport, Submission, SubmitOutcome,
};

/// Flatten a core error for the IPC. Messages carry no secret.
fn err(e: daylight_source_core::SourceError) -> String {
    e.to_string()
}

/// Current state of the app.
#[tauri::command]
pub fn app_state(core: State<'_, SourceCore>) -> Result<AppState, String> {
    core.app_state().map_err(err)
}

/// Record that the hiding screen was acknowledged.
#[tauri::command]
pub fn acknowledge_hiding(core: State<'_, SourceCore>) -> Result<(), String> {
    core.acknowledge_hiding().map_err(err)
}

/// Open the camera and return the raw invite payload it read.
///
/// SEAM (shell scanner): always an error until the barcode plugin is wired;
/// the surface falls back to paste. See the module docs.
#[tauri::command]
pub fn scan_invite(core: State<'_, SourceCore>) -> Result<String, String> {
    core.scan_invite().map_err(err)
}

/// Decode and verify a base64url invite payload.
#[tauri::command]
pub fn parse_invite(core: State<'_, SourceCore>, payload: String) -> Result<InviteSummary, String> {
    core.parse_invite(&payload).map_err(err)
}

/// Strip metadata, seal to the reporter's identity KEM key, place in the queue.
#[tauri::command]
pub fn seal_submission(
    core: State<'_, SourceCore>,
    invite_payload: String,
    submission: Submission,
) -> Result<SealedEnvelope, String> {
    core.seal_submission(&invite_payload, submission)
        .map_err(err)
}

/// Write one queued envelope to its slot.
#[tauri::command]
pub async fn submit_envelope(
    core: State<'_, SourceCore>,
    envelope_id: String,
) -> Result<SubmitOutcome, String> {
    core.submit_envelope(&envelope_id).await.map_err(err)
}

/// List queued envelopes (ids and sizes only).
#[tauri::command]
pub fn queue_list(core: State<'_, SourceCore>) -> Result<Vec<QueueItem>, String> {
    core.queue_list().map_err(err)
}

/// Write every queued envelope that can be written now.
#[tauri::command]
pub async fn queue_flush(core: State<'_, SourceCore>) -> Result<FlushResult, String> {
    core.queue_flush().await.map_err(err)
}

/// Remove the queue, the passcodes and the acknowledgement. Everything.
#[tauri::command]
pub fn wipe_everything(core: State<'_, SourceCore>) -> Result<(), String> {
    core.wipe_everything().map_err(err)
}

/// Set or remove the passcodes.
#[tauri::command]
pub fn set_passcodes(core: State<'_, SourceCore>, passcodes: Passcodes) -> Result<(), String> {
    core.set_passcodes(passcodes).map_err(err)
}

/// Check a passcode. On the duress passcode the app is emptied first.
#[tauri::command]
pub fn check_passcode(core: State<'_, SourceCore>, code: String) -> Result<PasscodeCheck, String> {
    core.check_passcode(&code).map_err(err)
}
