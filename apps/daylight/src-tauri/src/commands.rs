//! Tauri commands: the names and argument/return types the frontend calls.
//!
//! Each command mirrors one method of `src/backend/Backend.ts` and
//! delegates to the same-named method of `daylight_app_core::AppCore`.
//! The wire types are `daylight_app_core::wire` — the `serde` shapes of
//! the TypeScript view types, in camelCase — re-exported here so there is
//! exactly one definition on the Rust side.
//!
//! Rules that hold for every command here:
//! - Nothing returned is a verdict: counts, records, links, facts.
//! - Article bytes only ever move through `daylight-storage` (ADR-0005).
//! - Signatures are `DST(context, JCS(record))` (ADR-0004); no command
//!   signs anything itself, the core does.
//! - Tipping carries a hardcoded 0% platform fee (`platform_fee_bps: 0`).

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use daylight_app_core::{AppCore, RecoveryShare};
use tauri::State;

pub use daylight_app_core::wire::*;

/// The wired core, managed by Tauri once `setup` opened it.
pub struct AppState {
    /// The core.
    pub core: AppCore,
    /// Recovery shares from the last `configure_recovery`, held in memory
    /// only until `take_recovery_shares` hands them to the guardian flow.
    /// Never written beside the blob: blob + threshold shares = the key.
    pub pending_shares: std::sync::Mutex<Vec<RecoveryShare>>,
    /// Whether the app is currently foregrounded (mobile lifecycle, skill
    /// §3): `true` on boot and `WindowEvent::Resumed`, `false` on
    /// `WindowEvent::Suspended` and mobile `Focused(false)`. The watchdog
    /// only heals the daemon while this is `true`, so it never undoes a
    /// quiesce.
    pub foregrounded: Arc<AtomicBool>,
}

impl AppState {
    /// Wrap an opened core.
    pub fn new(core: AppCore) -> Self {
        Self {
            core,
            pending_shares: std::sync::Mutex::new(Vec::new()),
            foregrounded: Arc::new(AtomicBool::new(true)),
        }
    }
}

impl AppState {
    fn core(&self) -> &AppCore {
        &self.core
    }
}

fn err(e: daylight_app_core::CoreError) -> String {
    e.to_string()
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// Session summary: identity (if any), devices, what it administers, mesh.
#[tauri::command]
pub async fn whoami(state: State<'_, AppState>) -> Result<Whoami, String> {
    state.core().whoami().await.map_err(err)
}

/// Create an identity key sealed in the OS keystore; enrol this device.
#[tauri::command]
pub async fn create_identity(
    state: State<'_, AppState>,
    input: CreateIdentityInput,
) -> Result<IdentityView, String> {
    state.core().create_identity(input).await.map_err(err)
}

/// Every admitted publication, evidence-ranked by default; `sort`
/// (`"evidence"` | `"newest"`) selects the order, read from Settings.
#[tauri::command]
pub async fn open_feed(
    state: State<'_, AppState>,
    sort: Option<String>,
) -> Result<FeedPage, String> {
    state.core().open_feed(sort).await.map_err(err)
}

/// "Remove sample articles" (Settings): tombstone the sample set so it
/// never returns, without touching the reader's own publications.
#[tauri::command]
pub async fn remove_sample_publications(state: State<'_, AppState>) -> Result<(), String> {
    state.core().remove_sample_publications().await.map_err(err)
}

/// The reader's current reading preferences (filters, sort, topic-view
/// lens, theme) — every reader setting, persisted on this device.
#[tauri::command]
pub async fn reading_prefs(state: State<'_, AppState>) -> Result<ReadingPrefs, String> {
    Ok(state.core().reading_prefs().await)
}

/// Replace the reader's reading preferences (whole-object set), written
/// through to disk immediately.
#[tauri::command]
pub async fn set_reading_prefs(
    state: State<'_, AppState>,
    prefs: ReadingPrefs,
) -> Result<(), String> {
    state.core().set_reading_prefs(prefs).await.map_err(err)
}

/// Add a subscription (identity, outlet, RSS, topic).
#[tauri::command]
pub async fn add_subscription(
    state: State<'_, AppState>,
    input: AddSubscriptionInput,
) -> Result<Subscription, String> {
    state.core().add_subscription(input).await.map_err(err)
}

/// Remove a subscription.
#[tauri::command]
pub async fn remove_subscription(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.core().remove_subscription(id).await.map_err(err)
}

/// Check a media file the reader picked (ADR-0016). The file is the raw
/// IPC body (no JSON round-trip for large photos); its MIME type rides in
/// an `x-mime` header. Runs on this device; nothing is uploaded.
#[tauri::command]
pub async fn check_media(
    state: State<'_, AppState>,
    request: tauri::ipc::Request<'_>,
) -> Result<MediaCheckView, String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("expected the file bytes as the request body".into());
    };
    let bytes = bytes.clone();
    let mime = request
        .headers()
        .get("x-mime")
        .and_then(|v| v.to_str().ok())
        .filter(|m| !m.is_empty())
        .map(str::to_string);
    state.core().check_media(bytes, mime).await.map_err(err)
}

/// Stage the bytes behind a draft media item, its reference image, or
/// its Apple credential, so pre-flight and publish can read them (closes
/// S-35). Raw IPC body; `x-local-id`, `x-name`, `x-mime` headers. The
/// bytes stay under the data directory until publish stores them through
/// `daylight-storage` (ADR-0005).
#[tauri::command]
pub async fn stage_media(
    state: State<'_, AppState>,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("expected the file bytes as the request body".into());
    };
    if bytes.len() > daylight_app_core::check::MAX_CHECK_BYTES {
        return Err("the file is larger than 50 MB".into());
    }
    let header = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    };
    let local_id = header("x-local-id").ok_or("missing x-local-id")?;
    state
        .core()
        .stage_media(daylight_app_core::desk::StagedMedia {
            name: header("x-name").unwrap_or_else(|| local_id.clone()),
            mime: header("x-mime").unwrap_or_else(|| "application/octet-stream".into()),
            local_id,
            bytes: bytes.clone(),
            c2pa_manifest: None,
        })
        .await
        .map_err(err)
}

/// Sign a claim about a checked file (ADR-0016).
#[tauri::command]
pub async fn file_content_claim(
    state: State<'_, AppState>,
    input: ContentClaimInput,
) -> Result<String, String> {
    state.core().file_content_claim(input).await.map_err(err)
}

/// Pack every claim held into a batch, store it and announce it.
#[tauri::command]
pub async fn share_claim_batch(state: State<'_, AppState>) -> Result<Option<String>, String> {
    state.core().share_claim_batch().await.map_err(err)
}

/// Download a claim batch whole and index the claims that verify.
/// Returns `[accepted, rejected]`.
#[tauri::command]
pub async fn import_claim_batch(
    state: State<'_, AppState>,
    r#ref: String,
) -> Result<(usize, usize), String> {
    state.core().import_claim_batch(r#ref).await.map_err(err)
}

/// A bill as receipts (civic layer, ADR-0020): one fetched from
/// govinfo.gov, or the sample.
#[tauri::command]
pub async fn bill(
    state: State<'_, AppState>,
    id: String,
) -> Result<daylight_app_core::civic::BillView, String> {
    state.core().bill(id).await.map_err(err)
}

/// What changed between text version `index` of a bill and the one
/// before it, every line verbatim (civic layer, ADR-0020). Loaded only
/// when the reader opens that version.
#[tauri::command]
pub async fn bill_version_diff(
    state: State<'_, AppState>,
    id: String,
    index: usize,
) -> Result<daylight_app_core::civic::VersionDiffView, String> {
    state.core().bill_version_diff(id, index).await.map_err(err)
}

/// The Civic tab: bills fetched from govinfo.gov, newest official
/// action first, and the alerts worked out here (ADR-0025).
#[tauri::command]
pub async fn civic_list(
    state: State<'_, AppState>,
) -> Result<daylight_app_core::civic_feed::CivicListView, String> {
    state.core().civic_list().await.map_err(err)
}

/// Check govinfo.gov for bills that changed and fetch them (ADR-0025).
#[tauri::command]
pub async fn civic_refresh(
    state: State<'_, AppState>,
) -> Result<daylight_app_core::civic_feed::CivicRefreshView, String> {
    state.core().civic_refresh().await.map_err(err)
}

/// An identity's public ledger (NORTH_STAR §A8).
#[tauri::command]
pub async fn identity_ledger(
    state: State<'_, AppState>,
    identity: String,
) -> Result<LedgerView, String> {
    state.core().identity_ledger(identity).await.map_err(err)
}

/// Sign a witness receipt for a version this node received.
#[tauri::command]
pub async fn witness_publication(
    state: State<'_, AppState>,
    r#ref: String,
) -> Result<String, String> {
    state.core().witness_publication(r#ref).await.map_err(err)
}

/// Whether this install witnesses publications the mesh delivers.
#[tauri::command]
pub async fn witness_mode(state: State<'_, AppState>) -> Result<bool, String> {
    Ok(state.core().witness_mode().await)
}

/// Turn witnessing on or off (off by default).
#[tauri::command]
pub async fn set_witness_mode(state: State<'_, AppState>, on: bool) -> Result<(), String> {
    state.core().set_witness_mode(on).await.map_err(err)
}

/// The Apple revocation list this device holds, and whether this
/// platform can verify Apple credentials.
#[tauri::command]
pub async fn revocation_status(state: State<'_, AppState>) -> Result<RevocationStatus, String> {
    Ok(state.core().revocation_status().await)
}

/// The share inbox directory for this app (see [`crate::share`]).
fn share_inbox(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    use tauri::Manager;
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(crate::share::inbox_dir(&data_dir))
}

/// "Check this" (NORTH_STAR §A11 item 4): take the image the reader shared
/// from another app out of the share inbox — the **original bytes**, as the
/// Share Extension / `ACTION_SEND` handler copied them — and delete it.
/// `id` must be a UUID; anything else is refused before a path is built.
/// The raw response body is framed by [`crate::share::frame`]: a 4-byte
/// big-endian length, `{mime, name, ext}` as JSON, then the bytes. Files
/// over `MAX_CHECK_BYTES` (50 MB) are deleted and refused.
#[tauri::command]
pub async fn take_shared_media(
    app: tauri::AppHandle,
    id: String,
) -> Result<tauri::ipc::Response, String> {
    if !crate::share::valid_id(&id) {
        return Err("not a share id".into());
    }
    let dir = share_inbox(&app)?;
    let framed = tauri::async_runtime::spawn_blocking(move || {
        crate::share::take(&dir, &id).and_then(crate::share::frame)
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(tauri::ipc::Response::new(framed))
}

/// The id of the oldest shared image still waiting in the share inbox, or
/// `None`. The frontend asks on start and on resume, so a share is picked
/// up even when the `daylight://check` URL was missed (cold start, an
/// extension that could not open the app, Android).
#[tauri::command]
pub async fn pending_shared_media(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let dir = share_inbox(&app)?;
    tauri::async_runtime::spawn_blocking(move || crate::share::pending(&dir))
        .await
        .map_err(|e| e.to_string())
}

/// Fetch + verify a publication and everything the evidence panel shows.
#[tauri::command]
pub async fn get_article(state: State<'_, AppState>, r#ref: String) -> Result<ArticleView, String> {
    state.core().get_article(r#ref).await.map_err(err)
}

/// Export a publication bundle (records + referenced hashes) as one file.
#[tauri::command]
pub async fn export_bundle(
    state: State<'_, AppState>,
    r#ref: String,
) -> Result<ExportedBundle, String> {
    state.core().export_bundle(r#ref).await.map_err(err)
}

/// Save the plain-text record of a story beside the offline copy.
#[tauri::command]
pub async fn save_plain_record(
    state: State<'_, AppState>,
    r#ref: String,
) -> Result<ExportedBundle, String> {
    state.core().save_plain_record(r#ref).await.map_err(err)
}

/// Tip the byline via x402/USDC at 0%; on iOS return the external URL.
#[tauri::command]
pub async fn tip(state: State<'_, AppState>, intent: TipIntent) -> Result<TipReceipt, String> {
    state.core().tip(intent).await.map_err(err)
}

/// Live score for a draft with one note per unlit link.
#[tauri::command]
pub async fn preflight(state: State<'_, AppState>, draft: Draft) -> Result<Preflight, String> {
    state.core().preflight(draft).await.map_err(err)
}

/// Sign, store through daylight-storage, move the thread pointer, announce.
#[tauri::command]
pub async fn publish(state: State<'_, AppState>, draft: Draft) -> Result<PublishReceipt, String> {
    state.core().publish(draft).await.map_err(err)
}

/// Set up 3-of-5 recovery over the sealed identity blob. The inert blob
/// lands under the data directory; the shares wait in memory for
/// [`take_recovery_shares`] (S-7: hand-out is out of band for now).
#[tauri::command]
pub async fn configure_recovery(state: State<'_, AppState>) -> Result<RecoveryStatus, String> {
    let configured = state.core().configure_recovery().await.map_err(err)?;
    *state
        .pending_shares
        .lock()
        .map_err(|_| "shares lock poisoned".to_string())? = configured.shares;
    Ok(configured.status)
}

/// Take the recovery shares produced by the last `configure_recovery`,
/// once; a second call returns nothing. Not in `Backend.ts` yet: the
/// guardian hand-out screen is the shell's to build.
#[tauri::command]
pub async fn take_recovery_shares(
    state: State<'_, AppState>,
) -> Result<Vec<RecoveryShare>, String> {
    let mut guard = state
        .pending_shares
        .lock()
        .map_err(|_| "shares lock poisoned".to_string())?;
    Ok(std::mem::take(&mut *guard))
}

/// List source channels.
#[tauri::command]
pub async fn list_inbox(state: State<'_, AppState>) -> Result<Vec<ChannelSummary>, String> {
    state.core().list_inbox().await.map_err(err)
}

/// Open a channel; decrypts in the local history scope.
#[tauri::command]
pub async fn open_submission(
    state: State<'_, AppState>,
    channel_id: String,
) -> Result<Submission, String> {
    state.core().open_submission(channel_id).await.map_err(err)
}

/// Reply on a continuation channel.
#[tauri::command]
pub async fn reply_channel(
    state: State<'_, AppState>,
    channel_id: String,
    text: String,
) -> Result<ChannelMessage, String> {
    state
        .core()
        .reply_channel(channel_id, text)
        .await
        .map_err(err)
}

/// Burn: purge local scope, revoke channel key, publish nothing.
#[tauri::command]
pub async fn burn_channel(state: State<'_, AppState>, channel_id: String) -> Result<(), String> {
    state.core().burn_channel(channel_id).await.map_err(err)
}

/// Export a sealed archive of one channel.
#[tauri::command]
pub async fn export_channel(
    state: State<'_, AppState>,
    channel_id: String,
) -> Result<ExportedBundle, String> {
    state.core().export_channel(channel_id).await.map_err(err)
}

/// PANIC: revoke every device, burn every channel, wipe local key material,
/// publish a signed Revocation. Reversible 72 h by the recovery quorum.
#[tauri::command]
pub async fn panic(state: State<'_, AppState>) -> Result<PanicReceipt, String> {
    state.core().panic().await.map_err(err)
}

/// The five-rung ladder for the local identity.
#[tauri::command]
pub async fn list_attestations(state: State<'_, AppState>) -> Result<AttestationLadder, String> {
    state.core().list_attestations().await.map_err(err)
}

/// Skip a layer (never penalised; readers see the resulting stack).
#[tauri::command]
pub async fn skip_layer(
    state: State<'_, AppState>,
    layer: String,
) -> Result<AttestationLadder, String> {
    state.core().skip_layer(layer).await.map_err(err)
}

/// Start or resend a request for one layer.
#[tauri::command]
pub async fn request_attestation(
    state: State<'_, AppState>,
    layer: String,
    payload: serde_json::Value,
) -> Result<AttestationLadder, String> {
    state
        .core()
        .request_attestation(layer, payload)
        .await
        .map_err(err)
}

/// Endorsement requests addressed to the local identity (sealed DMs).
#[tauri::command]
pub async fn list_endorsement_requests(
    state: State<'_, AppState>,
) -> Result<Vec<EndorsementRequest>, String> {
    state.core().list_endorsement_requests().await.map_err(err)
}

/// Sign or decline an endorsement request.
#[tauri::command]
pub async fn endorse(
    state: State<'_, AppState>,
    request_id: String,
    decision: String,
) -> Result<(), String> {
    state
        .core()
        .endorse(request_id, decision)
        .await
        .map_err(err)
}

/// Challenges against the local identity's publications awaiting a response.
#[tauri::command]
pub async fn list_challenges_to_me(
    state: State<'_, AppState>,
) -> Result<Vec<ChallengeToMe>, String> {
    state.core().list_challenges_to_me().await.map_err(err)
}

/// File a signed Challenge against one claim in one publication.
#[tauri::command]
pub async fn file_challenge(
    state: State<'_, AppState>,
    input: ChallengeInput,
) -> Result<RecordRef, String> {
    state.core().file_challenge(input).await.map_err(err)
}

/// Publish a signed Response to a challenge.
#[tauri::command]
pub async fn respond(
    state: State<'_, AppState>,
    challenge_ref: String,
    input: ResponseInput,
) -> Result<RecordRef, String> {
    state
        .core()
        .respond(challenge_ref, input)
        .await
        .map_err(err)
}

/// Forecasts (optionally by identity) with their resolutions.
#[tauri::command]
pub async fn forecasts(
    state: State<'_, AppState>,
    identity_id: Option<String>,
) -> Result<Vec<ForecastView>, String> {
    state.core().forecasts(identity_id).await.map_err(err)
}

/// The outlet/institution console, or `None` when this identity manages none.
#[tauri::command]
pub async fn outlet_console(
    state: State<'_, AppState>,
) -> Result<Option<OutletConsoleView>, String> {
    state.core().outlet_console().await.map_err(err)
}

/// Issue an outlet endorsement under the newsroom key.
#[tauri::command]
pub async fn issue_endorsement(
    state: State<'_, AppState>,
    input: IssueEndorsementInput,
) -> Result<RecordRef, String> {
    state.core().issue_endorsement(input).await.map_err(err)
}

/// Publicly revoke an endorsement.
#[tauri::command]
pub async fn revoke_endorsement(
    state: State<'_, AppState>,
    r#ref: String,
    reason: String,
) -> Result<(), String> {
    state
        .core()
        .revoke_endorsement(r#ref, reason)
        .await
        .map_err(err)
}

/// Enrolled devices.
#[tauri::command]
pub async fn list_devices(state: State<'_, AppState>) -> Result<Vec<DeviceView>, String> {
    state.core().list_devices().await.map_err(err)
}

/// Revoke one device enrolment (public Revocation).
#[tauri::command]
pub async fn revoke_device(state: State<'_, AppState>, agent_id: String) -> Result<(), String> {
    state.core().revoke_device(agent_id).await.map_err(err)
}

/// Rotate the identity key; old signatures stay valid via the rotation chain.
#[tauri::command]
pub async fn rotate_key(state: State<'_, AppState>) -> Result<IdentityView, String> {
    state.core().rotate_key().await.map_err(err)
}

/// The last `lines` lines of the on-device log file (Fix 2: the reader had
/// zero on-screen diagnostics on iOS). `[]` when the file does not exist
/// yet — nothing has rotated in, or the plugin has not written anything.
#[tauri::command]
pub async fn diagnostics_tail(app: tauri::AppHandle, lines: u32) -> Result<Vec<String>, String> {
    use tauri::Manager;
    let dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    let path = dir.join("daylight.log");
    if !path.exists() {
        return Ok(Vec::new());
    }
    let content = tokio::fs::read_to_string(&path)
        .await
        .map_err(|e| e.to_string())?;
    let all: Vec<&str> = content.lines().collect();
    let start = all.len().saturating_sub(lines as usize);
    Ok(all[start..].iter().map(|s| (*s).to_string()).collect())
}
