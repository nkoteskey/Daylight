/**
 * The one typed interface between the UI and whatever holds the records.
 *
 * `TauriBackend` maps each method onto a Tauri command of the same name in
 * snake_case (src-tauri/src/commands.rs); `FixtureBackend` serves realistic
 * example data so the whole app runs in a browser with `pnpm dev`.
 *
 * Every method returns facts and records. None returns a verdict.
 */
import type {
  AttestationLayer,
  BylineStack,
  ChallengeView,
  CitationView,
  CoverageEntry,
  ForecastView,
  IdentityKind,
  PillarFact,
  PillarKey,
  Score,
  Theme,
  TipTarget,
  TrackRecordData,
  VersionEntry,
} from "@daylight/ui";

export type { AttestationLayer } from "@daylight/ui";

// ---------------------------------------------------------------------------
// Identity and session
// ---------------------------------------------------------------------------

export interface IdentityView {
  identityId: string;
  displayName: string;
  kind: IdentityKind;
  fourWords: string;
  fingerprint: string;
  /** ISO-ish timestamp, ms. */
  issuedAt: number;
  /** Recovery (3-of-5 Shamir) has been set up. */
  recoveryConfigured: boolean;
}

export interface DeviceView {
  agentId: string;
  label: string;
  role: "primary" | "secondary" | "offline";
  fingerprint: string;
  enrolledAt: number;
  lastSeen?: number;
  thisDevice: boolean;
}

export interface Whoami {
  /** Absent for a reader-only install; reporter surfaces stay hidden (ADR-0008). */
  identity?: IdentityView;
  devices: DeviceView[];
  /** The outlet or institution this identity administers, if any. */
  manages?: { identityId: string; displayName: string; kind: "outlet" | "institution" };
  /** Daemon status line for the masthead. */
  mesh: { connected: boolean; peers: number; lastSyncAt?: number };
  /** Data source, so the UI can label example data. */
  source: "fixture" | "tauri";
}

// ---------------------------------------------------------------------------
// Feed
// ---------------------------------------------------------------------------

export type SubscriptionKind = "identity" | "outlet" | "rss" | "topic";

/** How the feed orders admitted publications (Settings → Reading filters). */
export type SortMode = "evidence" | "newest";

export interface Subscription {
  id: string;
  kind: SubscriptionKind;
  /** Identity id, feed URL, or topic string. */
  target: string;
  label: string;
}

export interface FeedItem {
  ref: string;
  title: string;
  summary?: string;
  kind: "article" | "primary_source";
  bylines: { identityId: string; displayName: string; level: number; layers: AttestationLayer[]; bonded: boolean }[];
  outlet?: string;
  publishedAt: number;
  score: Score;
  language: string;
  /** Which subscription would surface it in "Following" — informational
   *  only; every publication is admitted whether or not anything matches
   *  (owner decision, 2026-09-13). `"network"` means none did. */
  via: SubscriptionKind | "network";
  /** Word count, for the reading-time line. */
  words: number;
  /** Cached locally through daylight-storage; readable offline. */
  cached: boolean;
}

/** The reader's last explicit topic-view choice; `null` is automatic. */
export type TopicView = "following" | "everything" | null;

/** Every reader setting: filters, sort, the topic-view lens, and the
 *  theme — one whole-object value persisted through the core, never
 *  `localStorage`/`sessionStorage` (ADR-0005). Mirrors
 *  `daylight_app_core::wire::ReadingPrefs`. */
export interface ReadingPrefs {
  minScore: number;
  requiredPillars: PillarKey[];
  requiredLayers: AttestationLayer[];
  bondedOnly: boolean;
  sortMode: SortMode;
  topicView: TopicView;
  theme: Theme;
  /** The reader dismissed the one-line Score explainer on the feed (§4). */
  scoreExplainerDismissed: boolean;
}

export interface FeedPage {
  /** Evidence-ranked by default; `sort` picks the order. Never boosted
   *  by reads, taps, recency, or following — the Daylight Score is the
   *  only sort key. */
  items: FeedItem[];
  subscriptions: Subscription[];
  /** Block-lists the reader imported or wrote; identity ids. */
  blockList: { id: string; label: string; identityIds: string[] }[];
  /** At least one item on this page is a not-yet-removed sample
   *  publication; drives the "Sample articles" banner. */
  hasSamples: boolean;
}

// ---------------------------------------------------------------------------
// Article
// ---------------------------------------------------------------------------

export interface PublicationView {
  ref: string;
  version: number;
  kind: "article" | "primary_source";
  documentType?: string;
  officialReference?: string;
  title: string;
  summary?: string;
  /** Markdown body. */
  body: string;
  language: string;
  publishedAt: number;
  author: string;
  bylineIds: string[];
  media: MediaView[];
  /** Kicker/section, when the outlet sets one. */
  kicker?: string;
}

export interface MediaView {
  ref: string;
  mime: string;
  bytes: number;
  role: "primary" | "supporting" | "archival" | "illustrative";
  caption?: string;
  manifest: "none" | "present" | "verified" | "failed";
  /** Who signed the manifest, as the honest label ("signed by the reporter's enrolled device"). */
  signedBy?: string;
  /** Data URL or storage-served URL; absent until fetched (text first). */
  src?: string;
  /** Capture tier when one verified (NORTH_STAR §A1). */
  tier?: "apple_reference" | "capture_c2pa" | "software_c2pa";
  /** The reference image this item was derived from (§A2). */
  referencePair?: ReferenceView;
  /** Apple Reference Image state on this platform (§A3, §A5). */
  apple?: AppleView;
  /** The reporter signed a per-asset attestation (§A4). */
  attestedBy?: string;
}

/** A declared step from reference to derivative (protocol `Transform`). */
export type Transform =
  | { type: "crop"; region: Region }
  | { type: "resize"; width: number; height: number }
  | { type: "exposure"; note: string }
  | { type: "redaction"; regions: Region[] }
  | { type: "other"; note: string };

export interface Region {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface ReferenceView {
  state: "published" | "withheld" | "revealed";
  ref?: string;
  mime?: string;
  bytes?: number;
  /** Why it is withheld. */
  reason?: string;
  transforms: Transform[];
  src?: string;
}

export interface AppleView {
  state: "verified" | "revoked" | "unavailable" | "failed" | "withheld" | "no_reference";
  /** Plain-language line, ready to show. */
  label: string;
  platform: string;
  revocationCheckedAt?: number;
  revocationStale?: boolean;
}

/** One event on an identity's ledger (§A8). */
export interface LedgerEvent {
  at: number;
  kind: string;
  ref: string;
  title: string;
  detail: string;
}

// ---------------------------------------------------------------------------
// Civic layer (ADR-0020): a bill as receipts
// ---------------------------------------------------------------------------

export interface BillSponsorView {
  name: string;
  party: string;
  /** `TX-19` for a US House seat, else an Open Civic Data division id. */
  seat?: string;
  /** The source's own ids, by scheme (`bioguide` → `A000375`). */
  personIds: Record<string, string>;
}

export interface BillVersionView {
  label: string;
  code?: string;
  date?: string;
  textHash: string;
  sourceUrl: string;
  stored: boolean;
  signed: boolean;
  linesAdded?: number;
  linesRemoved?: number;
  hunks?: number;
  /** Who signed the government's own copy, verbatim (e.g. "U.S. Government Publishing Office"). */
  officialSigner?: string;
  officialSignedOn?: string;
  officialPdfUrl?: string;
}

/** One change region between a version and the one before it, verbatim. */
export interface BillHunkView {
  /** 1-based line in the earlier version where the region starts. */
  oldStart: number;
  /** 1-based line in this version where the region starts. */
  newStart: number;
  removed: string[];
  added: string[];
  /** The `SEC.` / `TITLE` heading this change falls under, verbatim. */
  section?: string;
}

/** What changed between a text version and the one before it (loaded on demand). */
/** One row of the Civic list (`daylight_app_core::civic_feed::MeasureRowView`). */
export interface MeasureRow {
  route: string;
  /** Open Civic Data division, e.g. `ocd-division/country:us`. */
  division: string;
  citation: string;
  title: string;
  latestActionDate?: string;
  latestActionText?: string;
  sourceUrl: string;
  /** The date this device fetched it. */
  fetchedOn: string;
}

/** An alert worked out on this device from two snapshots. */
export interface CivicAlert {
  route: string;
  citation: string;
  kind: string;
  line: string;
  occurredOn: string;
  sourceUrl: string;
  early: boolean;
}

/** The Civic tab (`daylight_app_core::civic_feed::CivicListView`). */
export interface CivicListView {
  rows: MeasureRow[];
  alerts: CivicAlert[];
  /** When this device last checked, e.g. `2026-11-08`. */
  checkedOn?: string;
  /** Where the bills come from (`govinfo.gov`). */
  source: string;
  sampleRoute: string;
}

export interface CivicRefreshView {
  measures: number;
  problems: string[];
}

export interface BillVersionDiffView {
  fromLabel: string;
  fromHash: string;
  toLabel: string;
  toHash: string;
  linesAdded: number;
  linesRemoved: number;
  hunks: BillHunkView[];
}

export interface BillActionView {
  date: string;
  kind: string;
  text: string;
  committee?: string;
  sourceUrl: string;
}

export interface BillAlertView {
  kind: string;
  headline: string;
  occurredOn: string;
  sourceUrl: string;
  early: boolean;
}

/** Numbers only; never identities. */
export interface DistrictCountView {
  district: string;
  headline: string;
  support: number;
  oppose: number;
  pledgedSupport: number;
  pledgedOppose: number;
  verifiedTotal: number;
  rejectedTotal: number;
  signingPath: string;
}

export interface BillVoteView {
  position: string;
  votedOn: string;
  question: string;
  rollCallUrl: string;
}

export interface BillLedgerRowView {
  who: string;
  text: string;
  madeOn: string;
  sourceUrl: string;
  vote?: BillVoteView;
  /** Absent when there is nothing to compare. A boolean, never an adjective. */
  matched?: boolean;
}

export interface BillPrimarySourceView {
  kind: string;
  title: string;
  url: string;
}

/** A bill rendered as receipts. Mirrors `daylight_app_core::civic::BillView`. */
export interface BillView {
  /** Route tail under `/measure/` (ADR-0023), e.g. `SAMPLE_MEASURE_ROUTE`. */
  id: string;
  /** The Open Civic Data division the measure belongs to. */
  division: string;
  citation: string;
  title: string;
  sponsor?: BillSponsorView;
  policyArea?: string;
  sourceUrl: string;
  score: Score;
  facts: PillarFact[];
  versions: BillVersionView[];
  actions: BillActionView[];
  alerts: BillAlertView[];
  counts: DistrictCountView[];
  ledger: BillLedgerRowView[];
  primarySources: BillPrimarySourceView[];
  notes: string[];
}

/** An identity's public ledger: counts and links, no ranking. */
export interface LedgerView {
  identityId: string;
  displayName: string;
  fourWords: string;
  counts: Record<string, number>;
  /** Newest first. */
  events: LedgerEvent[];
}

/** The Apple revocation list this device holds (§A3). */
export interface RevocationStatus {
  fetchedAt?: number;
  stale: boolean;
  platform: string;
  appleVerificationAvailable: boolean;
}

export interface ArticleView {
  publication: PublicationView;
  /** All versions, newest first. */
  versions: VersionEntry[];
  score: Score;
  pillarFacts: PillarFact[];
  bylineStack: BylineStack[];
  trackRecord: TrackRecordData;
  challenges: ChallengeView[];
  /** Responses are embedded in `challenges[].response`; kept separately too so the count is honest. */
  responses: { ref: string; challengeRef: string; author: string; respondedAt: number }[];
  coverage: CoverageEntry[];
  citations: CitationView[];
  forecasts: ForecastView[];
  tip: TipTarget;
  /** True when every record verified from the local cache without a network. */
  verifiedOffline: boolean;
}

// ---------------------------------------------------------------------------
// Desk (pre-flight and publish)
// ---------------------------------------------------------------------------

export interface DraftMedia {
  localId: string;
  name: string;
  mime: string;
  bytes: number;
  role: MediaView["role"];
  caption?: string;
  /** A C2PA manifest file was attached alongside. */
  manifestAttached: boolean;
  /** The reference image behind this item (§A2). */
  reference?: DraftReference;
  /** Local id of staged Apple Reference Image credential bytes. */
  appleCredentialLocalId?: string;
  /** Sign a per-asset attestation (§A4). Off unless ticked. */
  attest?: boolean;
  /** Link this device in that attestation. */
  linkDevice?: boolean;
  /** Arrived through source intake. */
  fromIntake?: boolean;
  /** The source chose to link their device (default: no). */
  sourceLinksDevice?: boolean;
}

export interface DraftReference {
  localId: string;
  disposition: "publish" | "withhold" | "reveal";
  /** The separate "safe to publish permanently" confirmation. */
  confirmedSafe: boolean;
  transforms: Transform[];
}

export interface DraftCitation {
  claimIndex: number;
  kind: CitationView["kind"];
  target: { type: "url"; url: string; archive: boolean } | { type: "publication"; ref: string } | { type: "asset"; ref: string };
}

export interface DraftSource {
  localId: string;
  /** Named sources carry an identity id when the source has one; anonymous ones carry nothing. */
  named: boolean;
  displayName?: string;
  identityId?: string;
}

export interface Draft {
  title: string;
  summary?: string;
  /** Markdown. */
  body: string;
  language: string;
  /** Sentences the reporter marked as factual claims. */
  claims: string[];
  media: DraftMedia[];
  citations: DraftCitation[];
  sources: DraftSource[];
  /** When editing: the previous version and the typed reason. */
  edit?: { previousRef: string; reason: VersionEntry["reason"]; note: string };
  kind?: PublicationView["kind"];
  documentType?: string;
  officialReference?: string;
  /**
   * The author ticked "nothing here was produced by a generative AI model"
   * (ADR-0015). Signed into the record; publish refuses without it.
   */
  noGeneratedContent?: boolean;
}

/** One line per unlit link: how to prove more. Never what to say. */
export interface PreflightNote {
  pillar: PillarKey;
  /** e.g. "Attach the C2PA manifest for river-bank.jpg (2 of 3 media items are unsigned)." */
  note: string;
  /** Points the note would light, when known. */
  wouldLight?: number;
}

export interface Preflight {
  score: Score;
  facts: PillarFact[];
  notes: PreflightNote[];
  /** Word and claim counts as the score sees them. */
  words: number;
  claims: number;
}

export interface PublishReceipt {
  ref: string;
  /** Storage address when it landed; absent while queued offline. */
  address?: string;
  publishedAt: number;
  queued: boolean;
}

// ---------------------------------------------------------------------------
// Inbox (source channels)
// ---------------------------------------------------------------------------

export type ChannelState = "new" | "open" | "closed" | "burned";

export interface ChannelSummary {
  id: string;
  /** The source's four-word handle for this channel. */
  handle: string;
  subject: string;
  state: ChannelState;
  lastAt: number;
  unread: number;
  /** Continuation channel (durable DM) vs one-shot dead-drop. */
  transport: "dead_drop" | "continuation";
}

export interface ChannelMessage {
  id: string;
  from: "source" | "reporter";
  at: number;
  text: string;
  attachments: { name: string; mime: string; bytes: number; ref: string; manifest: MediaView["manifest"] }[];
}

export interface Submission {
  channel: ChannelSummary;
  messages: ChannelMessage[];
  /** What the transport does and does not hide, stated plainly. */
  transportNote: string;
}

export interface ExportedBundle {
  /** File name the shell wrote or will write. */
  fileName: string;
  bytes: number;
  /** BLAKE3 of the bundle. */
  hash: string;
}

export interface PanicReceipt {
  revokedDevices: number;
  burnedChannels: number;
  /** Content hash of the signed dormancy Revocation. */
  revocationRef: string;
  /** Window in which a recovery quorum can restore, ms since epoch. */
  reversibleUntil: number;
}

// ---------------------------------------------------------------------------
// Attestations, endorsements, challenges, forecasts
// ---------------------------------------------------------------------------

export type LadderStatus = "complete" | "current" | "pending" | "skipped" | "revoked";

export interface LadderRung {
  layer: AttestationLayer;
  index: number;
  status: LadderStatus;
  /** What this layer proves, one sentence. */
  what: string;
  /** Mono detail line. */
  detail?: string;
  at?: number;
  recordRef?: string;
}

export interface AttestationLadder {
  rungs: LadderRung[];
  level: number;
}

export interface EndorsementRequest {
  id: string;
  from: { identityId: string; displayName: string; fourWords: string; level: number; layers: AttestationLayer[] };
  layer: "outlet_endorsement" | "peer_endorsement";
  role?: string;
  beat?: string;
  receivedAt: number;
}

export interface ChallengeInput {
  publicationRef: string;
  claimIndex?: number;
  quote: string;
  basis: string;
  citations: DraftCitation[];
}

export type ResponseInput =
  | { kind: "accepted"; correctionRef: string }
  | { kind: "disputed"; basis: string; citations: DraftCitation[] }
  | { kind: "acknowledged" };

export interface ChallengeToMe {
  challenge: ChallengeView;
  publication: { ref: string; title: string };
}

// ---------------------------------------------------------------------------
// Tipping
// ---------------------------------------------------------------------------

export interface TipIntent {
  articleRef: string;
  amountUsd: number;
}

export interface TipReceipt {
  /** Settlement reference (tx hash) or the external URL opened on iOS. */
  settlement?: string;
  externalUrl?: string;
  amountUsd: number;
  /** Always 0. */
  platformFeeBps: 0;
}

// ---------------------------------------------------------------------------
// Outlet / institution console
// ---------------------------------------------------------------------------

export interface OutletConsoleView {
  identity: IdentityView;
  kind: "outlet" | "institution";
  domain?: string;
  /** The newsroom key fingerprint. */
  newsroomKey: string;
  roster: { identityId: string; displayName: string; role: string; level: number; endorsedAt: number; endorsementRef: string }[];
  endorsementsIssued: { ref: string; subject: string; role: string; issuedAt: number; revoked?: number }[];
  bond?: BylineStack["bond"];
  trackRecord: TrackRecordData;
  /** Recent publications under the newsroom or institutional key. */
  publications: { ref: string; title: string; publishedAt: number; score: Score; kind: "article" | "primary_source" }[];
}

// ---------------------------------------------------------------------------
// The interface
// ---------------------------------------------------------------------------

/** One guardian's recovery share (mirror of daylight_identity::RecoveryShare). */
export interface RecoveryShare {
  v: number;
  kit_id: string;
  identity: string;
  index: number;
  threshold: number;
  share: string;
}

/** Result of "Check an image" (ADR-0016). */
export interface MediaCheckView {
  verdict: "verified_origin" | "declared_ai" | "mixed" | "unknown";
  /** The verdict, with "unknown" refined into "unverified", "broken" or "artwork". */
  state: "verified_origin" | "declared_ai" | "mixed" | "unverified" | "broken" | "artwork" | "unknown";
  label: string;
  evidence: string[];
  acceptedAsEvidence: boolean;
  illustrationOnly: boolean;
  policyReasons: string[];
  blake3: string;
  pdq?: string;
  /** Signed registry claims held on this device that match the file. */
  claims?: { total: number; generatedWeight: number; authenticWeight: number; disputed: number };
}

/** A claim about a checked file, signed by this identity (ADR-0016). */
export interface ContentClaimInput {
  blake3: string;
  pdq?: string;
  assertion: "generated" | "ai_composite" | "synthetic" | "authentic_capture";
  evidence: string;
}

/** An image another app shared to Daylight, exactly as it was shared. */
export interface SharedMedia {
  bytes: Uint8Array;
  mime: string;
  /** The original file name, or "" when the sender gave none. */
  name: string;
}

export interface Backend {
  whoami(): Promise<Whoami>;
  createIdentity(input: { displayName: string; kind: "reporter" | "outlet" | "institution" }): Promise<IdentityView>;

  openFeed(sort?: SortMode): Promise<FeedPage>;
  addSubscription(input: { kind: SubscriptionKind; target: string; label?: string }): Promise<Subscription>;
  removeSubscription(id: string): Promise<void>;
  /** "Remove sample articles" (Settings): tombstones the sample set; a
   *  no-op where there is none (the browser fixture backend). */
  removeSampleArticles(): Promise<void>;

  /** The reader's current reading preferences, loaded once on Shell mount. */
  readingPrefs(): Promise<ReadingPrefs>;
  /** Replace the reader's reading preferences (whole-object set); written
   *  through on every change, debounced in the shell. */
  setReadingPrefs(prefs: ReadingPrefs): Promise<void>;

  getArticle(ref: string): Promise<ArticleView>;
  /** Check a media file on this device (ADR-0016). Nothing is uploaded. */
  checkMedia(bytes: Uint8Array, mime: string): Promise<MediaCheckView>;
  /** "Check this" (NORTH_STAR §A11 item 4): take an image shared from
   *  another app out of the share inbox — the original bytes, deleted as
   *  they are read. Rejects when the id is unknown or already taken. */
  takeSharedMedia(id: string): Promise<SharedMedia>;
  /** The oldest shared image still waiting in the share inbox, or null. */
  pendingSharedMedia(): Promise<string | null>;
  /** Subscribe to shares arriving while the app runs (the
   *  `daylight://check?id=` URL, or the app coming back to the foreground).
   *  Returns an unsubscribe function. */
  onSharedMedia(handler: (id: string) => void): () => void;
  exportBundle(ref: string): Promise<ExportedBundle>;
  /** Save a plain-text record of the story (what it says and what was
   *  checked) that people and agents can read without the app. */
  savePlainRecord(ref: string): Promise<ExportedBundle>;
  tip(intent: TipIntent): Promise<TipReceipt>;

  preflight(draft: Draft): Promise<Preflight>;
  publish(draft: Draft): Promise<PublishReceipt>;
  configureRecovery(): Promise<{ configured: boolean }>;
  /** Recovery shares from the last configureRecovery, handed out once;
   *  a second call returns an empty list. Snake_case fields mirror the Rust
   *  `RecoveryShare` record. */
  takeRecoveryShares(): Promise<RecoveryShare[]>;

  listInbox(): Promise<ChannelSummary[]>;
  openSubmission(channelId: string): Promise<Submission>;
  replyChannel(channelId: string, text: string): Promise<ChannelMessage>;
  burnChannel(channelId: string): Promise<void>;
  exportChannel(channelId: string): Promise<ExportedBundle>;
  panic(): Promise<PanicReceipt>;

  listAttestations(): Promise<AttestationLadder>;
  skipLayer(layer: AttestationLayer): Promise<AttestationLadder>;
  requestAttestation(layer: AttestationLayer, payload: Record<string, string>): Promise<AttestationLadder>;
  listEndorsementRequests(): Promise<EndorsementRequest[]>;
  endorse(requestId: string, decision: "sign" | "decline"): Promise<void>;
  listChallengesToMe(): Promise<ChallengeToMe[]>;
  fileChallenge(input: ChallengeInput): Promise<{ ref: string }>;
  respond(challengeRef: string, input: ResponseInput): Promise<{ ref: string }>;
  forecasts(identityId?: string): Promise<ForecastView[]>;

  outletConsole(): Promise<OutletConsoleView | null>;
  issueEndorsement(input: { subjectId: string; role: string }): Promise<{ ref: string }>;
  revokeEndorsement(ref: string, reason: string): Promise<void>;

  listDevices(): Promise<DeviceView[]>;
  revokeDevice(agentId: string): Promise<void>;
  rotateKey(): Promise<IdentityView>;

  /** Last `lines` lines of the on-device log file; `[]` if none exists yet. */
  diagnosticsTail(lines: number): Promise<string[]>;

  /** Stage the bytes behind a draft media item, its reference image or
   *  its Apple credential, under `localId`. */
  stageMedia(localId: string, bytes: Uint8Array, name: string, mime: string): Promise<void>;
  /** Sign a claim about a checked file (ADR-0016). */
  fileContentClaim(input: ContentClaimInput): Promise<string>;
  /** Pack every claim held into one batch and announce it; null when none. */
  shareClaimBatch(): Promise<string | null>;
  /** Download a claim batch whole; [accepted, rejected]. */
  importClaimBatch(ref: string): Promise<[number, number]>;
  /** An identity's public ledger (§A8). */
  identityLedger(identityId: string): Promise<LedgerView>;
  /** Sign a witness receipt for a version this node received (§A7.4). */
  witnessPublication(ref: string): Promise<string>;
  witnessMode(): Promise<boolean>;
  setWitnessMode(on: boolean): Promise<void>;
  /** The Apple revocation list this device holds. */
  revocationStatus(): Promise<RevocationStatus>;
  /** A measure as receipts (civic layer, ADR-0020/0023); `id` is its route tail (or an old id like `119-hr-1`). */
  bill(id: string): Promise<BillView>;
  /** What changed between version `index` of a bill and the one before it, every line verbatim. */
  billVersionDiff(id: string, index: number): Promise<BillVersionDiffView>;
  /** The Civic tab: bills fetched from govinfo.gov, newest action first, and alerts worked out on this device (ADR-0025). */
  civicList(): Promise<CivicListView>;
  /** Check govinfo.gov for bills that changed and fetch them. */
  civicRefresh(): Promise<CivicRefreshView>;
}
