/**
 * Tauri-backed implementation. Each method invokes the command of the same
 * name in snake_case, defined in src-tauri/src/commands.rs. Argument and
 * return shapes are the serde types there (camelCase on the wire).
 */
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { decodeSharedFrame, isShareId } from "../lib/share";
import type {
  ArticleView,
  AttestationLadder,
  AttestationLayer,
  Backend,
  ChallengeInput,
  ChallengeToMe,
  ChannelMessage,
  ChannelSummary,
  DeviceView,
  Draft,
  EndorsementRequest,
  ExportedBundle,
  FeedPage,
  IdentityView,
  MediaCheckView,
  OutletConsoleView,
  PanicReceipt,
  Preflight,
  PublishReceipt,
  ReadingPrefs,
  ResponseInput,
  SharedMedia,
  SortMode,
  Submission,
  Subscription,
  SubscriptionKind,
  TipIntent,
  TipReceipt,
  Whoami,
  ContentClaimInput,
  LedgerView,
  BillVersionDiffView,
  BillView,
  CivicListView,
  CivicRefreshView,
  RevocationStatus,
} from "./Backend";
import type { RecoveryShare } from "./Backend";
import type { ForecastView } from "@daylight/ui";

/** The command names, in one place so tests and the Rust side can be compared. */
export const COMMANDS = [
  "whoami",
  "create_identity",
  "open_feed",
  "remove_sample_publications",
  "reading_prefs",
  "set_reading_prefs",
  "add_subscription",
  "remove_subscription",
  "get_article",
  "check_media",
  "take_shared_media",
  "pending_shared_media",
  "export_bundle",
  "save_plain_record",
  "tip",
  "preflight",
  "publish",
  "configure_recovery",
  "take_recovery_shares",
  "list_inbox",
  "open_submission",
  "reply_channel",
  "burn_channel",
  "export_channel",
  "panic",
  "list_attestations",
  "skip_layer",
  "request_attestation",
  "list_endorsement_requests",
  "endorse",
  "list_challenges_to_me",
  "file_challenge",
  "respond",
  "forecasts",
  "outlet_console",
  "issue_endorsement",
  "revoke_endorsement",
  "list_devices",
  "revoke_device",
  "rotate_key",
  "diagnostics_tail",
  "stage_media",
  "file_content_claim",
  "share_claim_batch",
  "import_claim_batch",
  "identity_ledger",
  "witness_publication",
  "witness_mode",
  "set_witness_mode",
  "revocation_status",
  "bill",
  "bill_version_diff",
  "civic_list",
  "civic_refresh",
] as const;

export type CommandName = (typeof COMMANDS)[number];

export class TauriBackend implements Backend {
  private call<T>(cmd: CommandName, args?: Record<string, unknown>): Promise<T> {
    return invoke<T>(cmd, args);
  }

  whoami() {
    return this.call<Whoami>("whoami");
  }
  createIdentity(input: { displayName: string; kind: "reporter" | "outlet" | "institution" }) {
    return this.call<IdentityView>("create_identity", { input });
  }
  openFeed(sort?: SortMode) {
    return this.call<FeedPage>("open_feed", { sort: sort ?? null });
  }
  removeSampleArticles() {
    return this.call<void>("remove_sample_publications");
  }
  readingPrefs() {
    return this.call<ReadingPrefs>("reading_prefs");
  }
  setReadingPrefs(prefs: ReadingPrefs) {
    return this.call<void>("set_reading_prefs", { prefs });
  }
  addSubscription(input: { kind: SubscriptionKind; target: string; label?: string }) {
    return this.call<Subscription>("add_subscription", { input });
  }
  removeSubscription(id: string) {
    return this.call<void>("remove_subscription", { id });
  }
  checkMedia(bytes: Uint8Array, mime: string) {
    // Raw body: a photo is sent as bytes, not a JSON number array.
    return invoke<MediaCheckView>("check_media", bytes, { headers: { "x-mime": mime } });
  }
  async takeSharedMedia(id: string): Promise<SharedMedia> {
    // Raw response framed by src-tauri/src/share.rs::frame.
    return decodeSharedFrame(await this.call<ArrayBuffer>("take_shared_media", { id }));
  }
  pendingSharedMedia() {
    return this.call<string | null>("pending_shared_media");
  }
  onSharedMedia(handler: (id: string) => void) {
    let live = true;
    const unlisten: UnlistenFn[] = [];
    const keep = (p: Promise<UnlistenFn>) =>
      void p.then((u) => (live ? unlisten.push(u) : u())).catch(() => undefined);
    // The Share Extension's `daylight://check?id=` URL, re-emitted by lib.rs.
    keep(listen<string>("daylight://share", (e) => live && isShareId(e.payload) && handler(e.payload)));
    // Back in the foreground: a share whose URL was missed is still waiting.
    keep(
      listen("daylight://resumed", () => {
        void this.pendingSharedMedia()
          .then((id) => live && isShareId(id) && handler(id))
          .catch(() => undefined);
      }),
    );
    return () => {
      live = false;
      unlisten.splice(0).forEach((u) => u());
    };
  }
  getArticle(ref: string) {
    return this.call<ArticleView>("get_article", { ref });
  }
  exportBundle(ref: string) {
    return this.call<ExportedBundle>("export_bundle", { ref });
  }
  savePlainRecord(ref: string) {
    return this.call<ExportedBundle>("save_plain_record", { ref });
  }
  tip(intent: TipIntent) {
    return this.call<TipReceipt>("tip", { intent });
  }
  preflight(draft: Draft) {
    return this.call<Preflight>("preflight", { draft });
  }
  publish(draft: Draft) {
    return this.call<PublishReceipt>("publish", { draft });
  }
  configureRecovery() {
    return this.call<{ configured: boolean }>("configure_recovery");
  }
  takeRecoveryShares() {
    return this.call<RecoveryShare[]>("take_recovery_shares");
  }
  listInbox() {
    return this.call<ChannelSummary[]>("list_inbox");
  }
  openSubmission(channelId: string) {
    return this.call<Submission>("open_submission", { channelId });
  }
  replyChannel(channelId: string, text: string) {
    return this.call<ChannelMessage>("reply_channel", { channelId, text });
  }
  burnChannel(channelId: string) {
    return this.call<void>("burn_channel", { channelId });
  }
  exportChannel(channelId: string) {
    return this.call<ExportedBundle>("export_channel", { channelId });
  }
  panic() {
    return this.call<PanicReceipt>("panic");
  }
  listAttestations() {
    return this.call<AttestationLadder>("list_attestations");
  }
  skipLayer(layer: AttestationLayer) {
    return this.call<AttestationLadder>("skip_layer", { layer });
  }
  requestAttestation(layer: AttestationLayer, payload: Record<string, string>) {
    return this.call<AttestationLadder>("request_attestation", { layer, payload });
  }
  listEndorsementRequests() {
    return this.call<EndorsementRequest[]>("list_endorsement_requests");
  }
  endorse(requestId: string, decision: "sign" | "decline") {
    return this.call<void>("endorse", { requestId, decision });
  }
  listChallengesToMe() {
    return this.call<ChallengeToMe[]>("list_challenges_to_me");
  }
  fileChallenge(input: ChallengeInput) {
    return this.call<{ ref: string }>("file_challenge", { input });
  }
  respond(challengeRef: string, input: ResponseInput) {
    return this.call<{ ref: string }>("respond", { challengeRef, input });
  }
  forecasts(identityId?: string) {
    return this.call<ForecastView[]>("forecasts", { identityId: identityId ?? null });
  }
  outletConsole() {
    return this.call<OutletConsoleView | null>("outlet_console");
  }
  issueEndorsement(input: { subjectId: string; role: string }) {
    return this.call<{ ref: string }>("issue_endorsement", { input });
  }
  revokeEndorsement(ref: string, reason: string) {
    return this.call<void>("revoke_endorsement", { ref, reason });
  }
  listDevices() {
    return this.call<DeviceView[]>("list_devices");
  }
  revokeDevice(agentId: string) {
    return this.call<void>("revoke_device", { agentId });
  }
  rotateKey() {
    return this.call<IdentityView>("rotate_key");
  }
  diagnosticsTail(lines: number) {
    return this.call<string[]>("diagnostics_tail", { lines });
  }
  async stageMedia(localId: string, bytes: Uint8Array, name: string, mime: string) {
    // Raw body, like check_media; metadata rides in headers.
    await invoke<void>("stage_media", bytes, { headers: { "x-local-id": localId, "x-name": encodeURIComponent(name), "x-mime": mime } });
  }
  fileContentClaim(input: ContentClaimInput) {
    return this.call<string>("file_content_claim", { input });
  }
  shareClaimBatch() {
    return this.call<string | null>("share_claim_batch");
  }
  importClaimBatch(ref: string) {
    return this.call<[number, number]>("import_claim_batch", { ref });
  }
  identityLedger(identityId: string) {
    return this.call<LedgerView>("identity_ledger", { identity: identityId });
  }
  witnessPublication(ref: string) {
    return this.call<string>("witness_publication", { ref });
  }
  witnessMode() {
    return this.call<boolean>("witness_mode");
  }
  async setWitnessMode(on: boolean) {
    await this.call<void>("set_witness_mode", { on });
  }
  revocationStatus() {
    return this.call<RevocationStatus>("revocation_status");
  }
  bill(id: string) {
    return this.call<BillView>("bill", { id });
  }
  billVersionDiff(id: string, index: number) {
    return this.call<BillVersionDiffView>("bill_version_diff", { id, index });
  }
  civicList() {
    return this.call<CivicListView>("civic_list");
  }
  civicRefresh() {
    return this.call<CivicRefreshView>("civic_refresh");
  }
}
