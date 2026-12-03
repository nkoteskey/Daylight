//! The wire types every command speaks: the `serde` shapes of the
//! TypeScript view types in `packages/ui/src/types.ts` and
//! `apps/daylight/src/backend/Backend.ts`, in camelCase. The Tauri shell
//! (`apps/daylight/src-tauri`) imports these so there is exactly one
//! definition on the Rust side.
//!
//! Nothing here is a verdict: counts, records, links, facts.

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Shared view types (mirror of packages/ui/src/types.ts)
// ---------------------------------------------------------------------------

/// Five pillars, 0..=20 each (`daylight_protocol::Score`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Score {
    /// Capture Provenance.
    pub capture: u8,
    /// Storage Integrity.
    pub storage: u8,
    /// Identity Verification.
    pub identity: u8,
    /// Edit Integrity.
    pub edits: u8,
    /// Citation Density.
    pub citations: u8,
}

/// Copy under one link of the chain rule.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PillarFact {
    /// `capture` | `storage` | `identity` | `edits` | `citations`.
    pub pillar: String,
    /// One sentence stating what is known.
    pub fact: String,
    /// Optional supporting lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<Vec<String>>,
}

/// One chip on a byline.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttestationChip {
    /// Attestation layer in snake_case (`domain_verified`, …).
    pub layer: String,
    /// Chip text.
    pub label: String,
    /// Issuer display name when not the subject.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer: Option<String>,
    /// Content hash of the attestation record.
    pub record_ref: String,
    /// Issue time, ms.
    pub issued_at: u64,
    /// Expiry, ms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<u64>,
    /// Strength after decay, 0..1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strength: Option<f64>,
    /// ADR-0007: machine attestations are labelled.
    #[serde(default)]
    pub machine: bool,
    /// Expanded detail line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// The bond chip (ADR-0010).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BondChip {
    /// Minor units (USDC: 6 decimals).
    pub amount_minor: u64,
    /// Asset symbol.
    pub asset: String,
    /// Lock-up end, ms.
    pub locked_until: u64,
    /// `never_slashed` | `slashed`.
    pub status: String,
    /// Slash proof ref when slashed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proof_ref: Option<String>,
    /// Third-party funder display name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub funder: Option<String>,
    /// Bond record ref.
    pub record_ref: String,
}

/// The byline stack for one identity.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BylineStack {
    /// Identity id, hex.
    pub identity_id: String,
    /// Display name (a claim).
    pub display_name: String,
    /// Identity kind in snake_case.
    pub kind: String,
    /// Four-word address.
    pub four_words: String,
    /// `4f9c · b21e · 8a30 · ee04`.
    pub fingerprint: String,
    /// L0..L5.
    pub level: u8,
    /// Human attestation chips.
    pub chips: Vec<AttestationChip>,
    /// Machine attestations, labelled.
    pub machine_attestations: Vec<AttestationChip>,
    /// Bond, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bond: Option<BondChip>,
    /// Outlet display name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outlet: Option<String>,
}

/// A link to a signed record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordLink {
    /// Label.
    pub label: String,
    /// Content hash.
    #[serde(rename = "ref")]
    pub reference: String,
    /// App route.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    /// Time, ms.
    pub at: u64,
}

/// Counts, not scores.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackRecord {
    /// Corrections.
    pub corrections: Vec<RecordLink>,
    /// Retractions.
    pub retractions: Vec<RecordLink>,
    /// Open challenges.
    pub challenges_open: Vec<RecordLink>,
    /// Closed challenges.
    pub challenges_closed: Vec<RecordLink>,
    /// Resolved forecasts.
    pub forecasts_resolved: Vec<RecordLink>,
    /// Open forecasts.
    pub forecasts_open: Vec<RecordLink>,
    /// Median hours to respond.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub median_hours_to_response: Option<u32>,
}

/// One diff line.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffLine {
    /// `+`, `-`, or `=`.
    pub tag: String,
    /// The line.
    pub text: String,
}

/// One version in the edit chain.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionEntry {
    /// Content hash.
    #[serde(rename = "ref")]
    pub reference: String,
    /// 1-based.
    pub version: u32,
    /// Author display name.
    pub author: String,
    /// Time, ms.
    pub published_at: u64,
    /// `EditReason` in snake_case; absent on the first version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Signed note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Diff against the previous version.
    pub diff: Vec<DiffLine>,
    /// `edit.previous` verified.
    pub link_intact: bool,
    /// The version this one edits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_ref: Option<String>,
    /// Not on the line to the newest version: a branch of a fork.
    #[serde(default)]
    pub branch: bool,
    /// Its parent has two or more versions by the byline (§A7.5).
    #[serde(default)]
    pub forked: bool,
    /// Earliest sighting by a witness outside the byline, ms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub witnessed_at: Option<u64>,
    /// Independent witness receipts held.
    #[serde(default)]
    pub witness_count: u32,
    /// Claimed time precedes the first sighting by more than the
    /// tolerance.
    #[serde(default)]
    pub time_conflict: bool,
    /// Reference-pair events in this version (`withheld`, `revealed`).
    #[serde(default)]
    pub reference_events: Vec<String>,
}

/// What a citation resolved to; `type` tag matches the TS union.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CitationResolution {
    /// A signed primary source published by an institution.
    SignedPrimary {
        /// Record ref.
        #[serde(rename = "ref")]
        reference: String,
        /// Publisher display name.
        publisher: String,
        /// Publisher four words.
        #[serde(rename = "publisherFourWords")]
        publisher_four_words: String,
        /// Title.
        title: String,
    },
    /// Another signed publication.
    SignedPublication {
        /// Record ref.
        #[serde(rename = "ref")]
        reference: String,
        /// Title.
        title: String,
        /// Byline.
        byline: String,
    },
    /// A web source archived at publication.
    ArchivedHash {
        /// URL.
        url: String,
        /// Archive hash.
        #[serde(rename = "ref")]
        reference: String,
    },
    /// A stored asset.
    AssetHash {
        /// Hash.
        #[serde(rename = "ref")]
        reference: String,
        /// MIME.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mime: Option<String>,
    },
    /// A web source, not archived.
    UrlOnly {
        /// URL.
        url: String,
    },
}

/// A citation as verified.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CitationView {
    /// Index into the publication's citations.
    pub index: u32,
    /// The claim.
    pub claim: String,
    /// `CitationKind` in snake_case.
    pub kind: String,
    /// Where it points and which.
    pub resolution: CitationResolution,
    /// Resolved; `None` = not checked.
    pub resolved: Option<bool>,
    /// Self-citation.
    pub self_citation: bool,
}

/// The author's answer to a challenge.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Disposition {
    /// A correction was published.
    Accepted {
        /// Correction ref.
        #[serde(rename = "correctionRef")]
        correction_ref: String,
        /// Route.
        #[serde(
            rename = "correctionHref",
            default,
            skip_serializing_if = "Option::is_none"
        )]
        correction_href: Option<String>,
    },
    /// The author stands by the claim.
    Disputed {
        /// Why.
        basis: String,
        /// Citation count.
        #[serde(rename = "citationCount")]
        citation_count: u32,
    },
    /// Seen.
    Acknowledged,
}

/// Minimal identity reference on a challenge.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChallengerRef {
    /// Display name.
    pub display_name: String,
    /// Four words.
    pub four_words: String,
    /// Kind.
    pub kind: String,
}

/// A response summary.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponseView {
    /// Record ref.
    #[serde(rename = "ref")]
    pub reference: String,
    /// Responding byline.
    pub author: String,
    /// Disposition.
    pub disposition: Disposition,
    /// Time, ms.
    pub responded_at: u64,
}

/// A challenge with its response, if any.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChallengeView {
    /// Record ref.
    #[serde(rename = "ref")]
    pub reference: String,
    /// Who filed it.
    pub challenger: ChallengerRef,
    /// Cited claim index.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claim_index: Option<u32>,
    /// Verbatim passage.
    pub quote: String,
    /// Objection.
    pub basis: String,
    /// Citation count.
    pub citation_count: u32,
    /// Filed, ms.
    pub filed_at: u64,
    /// Response.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response: Option<ResponseView>,
}

/// A primary source and who else cites it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageEntry {
    /// The primary source.
    pub primary_source: CoverageSource,
    /// Publications citing it.
    pub cited_by: Vec<CoverageCiter>,
}

/// Coverage: the primary source.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoverageSource {
    /// Ref.
    #[serde(rename = "ref")]
    pub reference: String,
    /// Title.
    pub title: String,
    /// Publisher.
    pub publisher: String,
    /// Route.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
}

/// Coverage: a citing publication.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoverageCiter {
    /// Ref.
    #[serde(rename = "ref")]
    pub reference: String,
    /// Title.
    pub title: String,
    /// Byline.
    pub byline: String,
    /// Outlet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outlet: Option<String>,
    /// Route.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
}

/// One tip recipient.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TipRecipient {
    /// Identity id.
    pub identity_id: String,
    /// Display name.
    pub display_name: String,
    /// Abbreviated wallet.
    pub wallet: String,
    /// Basis points; sums to 10000 across recipients. The platform is never here.
    pub share_bps: u32,
}

/// Tip target for an article.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TipTarget {
    /// Article ref.
    pub article_ref: String,
    /// Recipients.
    pub recipients: Vec<TipRecipient>,
}

/// A forecast and its resolution.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForecastView {
    /// Ref.
    #[serde(rename = "ref")]
    pub reference: String,
    /// Author.
    pub author: String,
    /// Statement.
    pub statement: String,
    /// Resolves at, ms.
    pub resolves_at: u64,
    /// Made at, ms.
    pub made_at: u64,
    /// Author-stated confidence, bps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence_bps: Option<u16>,
    /// Resolution source, described.
    pub resolution_source: String,
    /// Resolution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution: Option<ForecastResolutionView>,
}

/// A forecast resolution.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForecastResolutionView {
    /// `true` | `false` | `ambiguous` | `void`.
    pub outcome: String,
    /// Resolved at, ms.
    pub resolved_at: u64,
    /// Resolver display name.
    pub resolver: String,
    /// Evidence count.
    pub evidence_count: u32,
    /// Ref.
    #[serde(rename = "ref")]
    pub reference: String,
}

// ---------------------------------------------------------------------------
// Identity and session
// ---------------------------------------------------------------------------

/// The local identity.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityView {
    /// Identity id, hex.
    pub identity_id: String,
    /// Display name.
    pub display_name: String,
    /// Kind.
    pub kind: String,
    /// Four words.
    pub four_words: String,
    /// Fingerprint.
    pub fingerprint: String,
    /// Issued, ms.
    pub issued_at: u64,
    /// 3-of-5 recovery configured.
    pub recovery_configured: bool,
}

/// An enrolled device.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceView {
    /// x0xd agent id.
    pub agent_id: String,
    /// Label.
    pub label: String,
    /// `primary` | `secondary` | `offline`.
    pub role: String,
    /// Fingerprint.
    pub fingerprint: String,
    /// Enrolled, ms.
    pub enrolled_at: u64,
    /// Last seen, ms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen: Option<u64>,
    /// This device.
    pub this_device: bool,
}

/// What this identity administers.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manages {
    /// Identity id.
    pub identity_id: String,
    /// Display name.
    pub display_name: String,
    /// `outlet` | `institution`.
    pub kind: String,
}

/// Mesh status.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeshStatus {
    /// Connected.
    pub connected: bool,
    /// Peer count.
    pub peers: u32,
    /// Last sync, ms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_sync_at: Option<u64>,
}

/// Session summary.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Whoami {
    /// Absent for a reader-only install.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<IdentityView>,
    /// Devices.
    pub devices: Vec<DeviceView>,
    /// Administered outlet/institution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manages: Option<Manages>,
    /// Mesh.
    pub mesh: MeshStatus,
    /// Always `tauri` from here.
    pub source: String,
}

/// Input to `create_identity`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateIdentityInput {
    /// Display name.
    pub display_name: String,
    /// `reporter` | `outlet` | `institution`.
    pub kind: String,
}

// ---------------------------------------------------------------------------
// Feed
// ---------------------------------------------------------------------------

/// A subscription.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscription {
    /// Id.
    pub id: String,
    /// `identity` | `outlet` | `rss` | `topic`.
    pub kind: String,
    /// Target.
    pub target: String,
    /// Label.
    pub label: String,
}

/// Input to `add_subscription`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddSubscriptionInput {
    /// Kind.
    pub kind: String,
    /// Target.
    pub target: String,
    /// Label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// A byline on a feed item.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedByline {
    /// Identity id.
    pub identity_id: String,
    /// Display name.
    pub display_name: String,
    /// L0..L5.
    pub level: u8,
    /// Layers present.
    pub layers: Vec<String>,
    /// Bonded.
    pub bonded: bool,
}

/// A feed item.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedItem {
    /// Ref.
    #[serde(rename = "ref")]
    pub reference: String,
    /// Title.
    pub title: String,
    /// Summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// `article` | `primary_source`.
    pub kind: String,
    /// Bylines.
    pub bylines: Vec<FeedByline>,
    /// Outlet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outlet: Option<String>,
    /// Published, ms.
    pub published_at: u64,
    /// Score.
    pub score: Score,
    /// Language.
    pub language: String,
    /// Which subscription surfaced it.
    pub via: String,
    /// Word count.
    pub words: u32,
    /// Cached locally.
    pub cached: bool,
}

/// A block-list.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockList {
    /// Id.
    pub id: String,
    /// Label.
    pub label: String,
    /// Identity ids.
    pub identity_ids: Vec<String>,
}

/// The reader's persisted reading preferences: every filter, the sort
/// mode, the topic-view lens, and the theme — one whole-object value
/// stored in `LocalState.reading_prefs` and written through on every
/// change (owner decision, persist all settings).
/// Never in `localStorage`/`sessionStorage` (ADR-0005). Strings stay
/// permissive on this type the same way `open_feed`'s `sort` is: an
/// unrecognised value is treated as the default at the point of use
/// rather than rejected here, so an older or newer build's prefs always
/// load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingPrefs {
    /// Minimum Daylight Score admitted, 0..=100.
    #[serde(default)]
    pub min_score: u8,
    /// Pillar keys (`capture` | `storage` | `identity` | `edits` |
    /// `citations`) that must clear the required-pillar threshold (see
    /// `apps/daylight/src/lib/feedFilters.ts::REQUIRED_PILLAR_MIN`).
    #[serde(default)]
    pub required_pillars: Vec<String>,
    /// Attestation layers a byline must carry at least one of.
    #[serde(default)]
    pub required_layers: Vec<String>,
    /// Only admit items with a bonded byline.
    #[serde(default)]
    pub bonded_only: bool,
    /// `"evidence"` (default) or `"newest"`.
    #[serde(default = "ReadingPrefs::default_sort_mode")]
    pub sort_mode: String,
    /// The reader's last explicit topic-view choice (`"following"` |
    /// `"everything"`); `None` means automatic (following once ≥1 topic
    /// is followed, everything otherwise).
    #[serde(default)]
    pub topic_view: Option<String>,
    /// `"system"` (default) | `"dark"` | `"light"`.
    #[serde(default = "ReadingPrefs::default_theme")]
    pub theme: String,
    /// The reader dismissed the one-line Score explainer under the feed
    /// header (ux-review-2026-10-31 §4). `false` (shown) until they do;
    /// prefs saved before this field existed load as `false`.
    #[serde(default)]
    pub score_explainer_dismissed: bool,
}

impl ReadingPrefs {
    fn default_sort_mode() -> String {
        "evidence".to_string()
    }
    fn default_theme() -> String {
        "system".to_string()
    }
}

impl Default for ReadingPrefs {
    fn default() -> Self {
        Self {
            min_score: 0,
            required_pillars: Vec::new(),
            required_layers: Vec::new(),
            bonded_only: false,
            sort_mode: Self::default_sort_mode(),
            topic_view: None,
            theme: Self::default_theme(),
            score_explainer_dismissed: false,
        }
    }
}

/// The feed page.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedPage {
    /// Items, evidence-ranked by default (`sort` on `open_feed`); "newest"
    /// re-sorts by published date. Never boosted by engagement, reads, or
    /// following (owner decision, 2026-09-13).
    pub items: Vec<FeedItem>,
    /// Subscriptions.
    pub subscriptions: Vec<Subscription>,
    /// Block-lists.
    pub block_list: Vec<BlockList>,
    /// At least one item on this page is a not-yet-removed sample
    /// publication (`seed_sample_publications`). Drives the "Sample
    /// articles" banner.
    pub has_samples: bool,
}

// ---------------------------------------------------------------------------
// Article
// ---------------------------------------------------------------------------

/// A media item as verified.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaView {
    /// Ref.
    #[serde(rename = "ref")]
    pub reference: String,
    /// MIME.
    pub mime: String,
    /// Bytes.
    pub bytes: u64,
    /// Role.
    pub role: String,
    /// Caption.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// `none` | `present` | `verified` | `failed`.
    pub manifest: String,
    /// Honest signer label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_by: Option<String>,
    /// Data or storage URL once fetched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src: Option<String>,
    /// Capture tier, when one verified: `apple_reference`,
    /// `capture_c2pa`, `software_c2pa`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<String>,
    /// The reference half, for the compare view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_pair: Option<ReferenceView>,
    /// Apple Reference Image state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apple: Option<AppleView>,
    /// Per-asset attestation, when the reporter signed one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attested_by: Option<String>,
}

/// A media item's reference half.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceView {
    /// `published`, `withheld`, or `revealed`.
    pub state: String,
    /// Reference ref when public.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "ref")]
    pub reference: Option<String>,
    /// MIME when public.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime: Option<String>,
    /// Bytes when public.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    /// Withholding reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Declared transforms, as in the protocol.
    pub transforms: Vec<daylight_protocol::Transform>,
    /// Data URL once fetched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src: Option<String>,
}

/// Apple Reference Image state as displayed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppleView {
    /// `verified`, `revoked`, `unavailable`, `failed`, `withheld`,
    /// `no_reference`.
    pub state: String,
    /// Plain-language line.
    pub label: String,
    /// Where the check ran.
    pub platform: String,
    /// When the revocation list used was fetched, ms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revocation_checked_at: Option<u64>,
    /// The list is older than six hours.
    #[serde(default)]
    pub revocation_stale: bool,
}

/// One event on an identity's ledger (§A8).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerEvent {
    /// When, ms (claimed time for publications; issue time for claims).
    pub at: u64,
    /// `published`, `edit`, `correction`, `retraction`, `rollback`,
    /// `style`, `update`, `reference_withheld`, `reference_revealed`,
    /// `fork`, `time_conflict`, `claim_flag`.
    pub kind: String,
    /// The record it concerns.
    #[serde(rename = "ref")]
    pub reference: String,
    /// The publication's title.
    pub title: String,
    /// Plain-language detail.
    pub detail: String,
}

/// An identity's public ledger: everything, in time order, as counts
/// and links. No ranking, no grade.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerView {
    /// Identity id.
    pub identity_id: String,
    /// Display name.
    pub display_name: String,
    /// Four-word address.
    pub four_words: String,
    /// Count per event kind.
    pub counts: std::collections::BTreeMap<String, u32>,
    /// Newest first.
    pub events: Vec<LedgerEvent>,
}

/// Signed registry claims matching a checked file (ADR-0016).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaimsSummary {
    /// Matching claims held.
    pub total: u32,
    /// Combined weight of undisputed "generated" claims.
    pub generated_weight: f32,
    /// Combined weight of undisputed "authentic capture" claims.
    pub authentic_weight: f32,
    /// Matching claims under dispute.
    pub disputed: u32,
}

/// A claim about a checked file, signed by this identity (ADR-0016).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentClaimInput {
    /// Hex BLAKE3 of the file, from the check.
    pub blake3: String,
    /// Hex PDQ hash, from the check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pdq: Option<String>,
    /// `generated`, `ai_composite`, `synthetic`, or `authentic_capture`.
    pub assertion: String,
    /// Why, in plain words. Required.
    pub evidence: String,
}

/// The Apple revocation list this device holds.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevocationStatus {
    /// When fetched, ms; absent when none is held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fetched_at: Option<u64>,
    /// Older than the six-hour refresh interval.
    pub stale: bool,
    /// Where Apple credentials are checked on this device.
    pub platform: String,
    /// This platform can verify Apple credentials.
    pub apple_verification_available: bool,
}

/// The publication as displayed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicationView {
    /// Ref.
    #[serde(rename = "ref")]
    pub reference: String,
    /// Version.
    pub version: u32,
    /// Kind.
    pub kind: String,
    /// Document type for primary sources.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_type: Option<String>,
    /// Official reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub official_reference: Option<String>,
    /// Title.
    pub title: String,
    /// Summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Markdown body.
    pub body: String,
    /// Language.
    pub language: String,
    /// Published, ms.
    pub published_at: u64,
    /// Author identity id.
    pub author: String,
    /// Byline ids.
    pub byline_ids: Vec<String>,
    /// Media.
    pub media: Vec<MediaView>,
    /// Kicker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kicker: Option<String>,
}

/// A response summary for `ArticleView.responses`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponseSummary {
    /// Ref.
    #[serde(rename = "ref")]
    pub reference: String,
    /// Challenge ref.
    pub challenge_ref: String,
    /// Author.
    pub author: String,
    /// Responded, ms.
    pub responded_at: u64,
}

/// Everything the article surface needs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleView {
    /// The publication.
    pub publication: PublicationView,
    /// All versions, newest first.
    pub versions: Vec<VersionEntry>,
    /// Score.
    pub score: Score,
    /// Pillar facts.
    pub pillar_facts: Vec<PillarFact>,
    /// Byline stacks.
    pub byline_stack: Vec<BylineStack>,
    /// Track record.
    pub track_record: TrackRecord,
    /// Challenges.
    pub challenges: Vec<ChallengeView>,
    /// Responses.
    pub responses: Vec<ResponseSummary>,
    /// Coverage.
    pub coverage: Vec<CoverageEntry>,
    /// Citations.
    pub citations: Vec<CitationView>,
    /// Forecasts.
    pub forecasts: Vec<ForecastView>,
    /// Tip target.
    pub tip: TipTarget,
    /// Verified from the local cache without a network.
    pub verified_offline: bool,
}

/// A file saved under `<data_dir>/exports/`: an offline copy (bundle) or
/// a plain-text record.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedBundle {
    /// File name.
    pub file_name: String,
    /// Bytes.
    pub bytes: u64,
    /// BLAKE3.
    pub hash: String,
}

/// A tip intent from the reader.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TipIntent {
    /// Article ref.
    pub article_ref: String,
    /// Amount, USD.
    pub amount_usd: f64,
}

/// A tip receipt.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TipReceipt {
    /// Settlement reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settlement: Option<String>,
    /// External URL opened on iOS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_url: Option<String>,
    /// Amount.
    pub amount_usd: f64,
    /// Always 0. Hardcoded; on the Do-Not-Touch list.
    pub platform_fee_bps: u32,
}

// ---------------------------------------------------------------------------
// Desk
// ---------------------------------------------------------------------------

/// Media attached to a draft.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftMedia {
    /// Local id.
    pub local_id: String,
    /// File name.
    pub name: String,
    /// MIME.
    pub mime: String,
    /// Bytes.
    pub bytes: u64,
    /// Role.
    pub role: String,
    /// Caption.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// A C2PA manifest was attached.
    pub manifest_attached: bool,
    /// The reference image behind this item (§A2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<DraftReference>,
    /// Local id of staged Apple Reference Image credential bytes (§A1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apple_credential_local_id: Option<String>,
    /// Sign a per-asset attestation (§A4). Off unless ticked.
    #[serde(default)]
    pub attest: bool,
    /// Link this device in the attestation. The supplier's choice.
    #[serde(default)]
    pub link_device: bool,
    /// The item arrived through source intake.
    #[serde(default)]
    pub from_intake: bool,
    /// The source chose to link their device. Off by default: an Apple
    /// credential that may identify the source's device is withheld.
    #[serde(default)]
    pub source_links_device: bool,
}

/// A draft item's reference image.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftReference {
    /// Local id of the staged reference bytes.
    pub local_id: String,
    /// `publish`, `withhold`, or `reveal`.
    pub disposition: String,
    /// The separate "safe to publish permanently" confirmation.
    #[serde(default)]
    pub confirmed_safe: bool,
    /// Declared transforms, as in the protocol.
    #[serde(default)]
    pub transforms: Vec<daylight_protocol::Transform>,
}

/// A citation target in a draft.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DraftCitationTarget {
    /// A URL, archived at publish when `archive`.
    Url {
        /// URL.
        url: String,
        /// Archive at publish.
        archive: bool,
    },
    /// Another publication.
    Publication {
        /// Ref.
        #[serde(rename = "ref")]
        reference: String,
    },
    /// A stored asset.
    Asset {
        /// Ref.
        #[serde(rename = "ref")]
        reference: String,
    },
}

/// A citation in a draft.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftCitation {
    /// Claim index.
    pub claim_index: u32,
    /// Kind.
    pub kind: String,
    /// Target.
    pub target: DraftCitationTarget,
}

/// A source in a draft.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftSource {
    /// Local id.
    pub local_id: String,
    /// Named.
    pub named: bool,
    /// Display name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// Identity id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity_id: Option<String>,
}

/// The edit basis of a draft.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftEdit {
    /// Previous version ref.
    pub previous_ref: String,
    /// Reason.
    pub reason: String,
    /// Note.
    pub note: String,
}

/// A draft.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    /// Title.
    pub title: String,
    /// Summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Markdown.
    pub body: String,
    /// Language.
    pub language: String,
    /// Marked claims.
    pub claims: Vec<String>,
    /// Media.
    pub media: Vec<DraftMedia>,
    /// Citations.
    pub citations: Vec<DraftCitation>,
    /// Sources.
    pub sources: Vec<DraftSource>,
    /// Edit basis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit: Option<DraftEdit>,
    /// Kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Document type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_type: Option<String>,
    /// Official reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub official_reference: Option<String>,
    /// The author ticked "nothing here was produced by a generative AI
    /// model" (ADR-0015). Publishing is refused without it; preflight
    /// previews as if it were ticked.
    #[serde(default)]
    pub no_generated_content: bool,
}

/// One line per unlit link.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreflightNote {
    /// Pillar key.
    pub pillar: String,
    /// How to prove more. Never what to say.
    pub note: String,
    /// Points it would light.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub would_light: Option<u8>,
}

/// Pre-flight result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preflight {
    /// Score.
    pub score: Score,
    /// Facts.
    pub facts: Vec<PillarFact>,
    /// Notes.
    pub notes: Vec<PreflightNote>,
    /// Words.
    pub words: u32,
    /// Claims.
    pub claims: u32,
}

/// Publish receipt.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishReceipt {
    /// Ref.
    #[serde(rename = "ref")]
    pub reference: String,
    /// Storage address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// Published, ms.
    pub published_at: u64,
    /// Queued offline.
    pub queued: bool,
}

/// Recovery status.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryStatus {
    /// Configured.
    pub configured: bool,
}

// ---------------------------------------------------------------------------
// Inbox
// ---------------------------------------------------------------------------

/// A channel summary.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelSummary {
    /// Id.
    pub id: String,
    /// Source handle.
    pub handle: String,
    /// Subject.
    pub subject: String,
    /// `new` | `open` | `closed` | `burned`.
    pub state: String,
    /// Last activity, ms.
    pub last_at: u64,
    /// Unread.
    pub unread: u32,
    /// `dead_drop` | `continuation`.
    pub transport: String,
}

/// An attachment.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attachment {
    /// Name.
    pub name: String,
    /// MIME.
    pub mime: String,
    /// Bytes.
    pub bytes: u64,
    /// Ref.
    #[serde(rename = "ref")]
    pub reference: String,
    /// Manifest state.
    pub manifest: String,
}

/// A channel message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelMessage {
    /// Id.
    pub id: String,
    /// `source` | `reporter`.
    pub from: String,
    /// Time, ms.
    pub at: u64,
    /// Text.
    pub text: String,
    /// Attachments.
    pub attachments: Vec<Attachment>,
}

/// A submission.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Submission {
    /// Channel.
    pub channel: ChannelSummary,
    /// Messages.
    pub messages: Vec<ChannelMessage>,
    /// What the transport does and does not hide.
    pub transport_note: String,
}

/// PANIC receipt.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanicReceipt {
    /// Devices revoked.
    pub revoked_devices: u32,
    /// Channels burned.
    pub burned_channels: u32,
    /// Revocation ref.
    pub revocation_ref: String,
    /// Reversible until, ms.
    pub reversible_until: u64,
}

// ---------------------------------------------------------------------------
// Attestations, endorsements, challenges
// ---------------------------------------------------------------------------

/// One rung of the ladder.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LadderRung {
    /// Layer.
    pub layer: String,
    /// 0..5.
    pub index: u8,
    /// `complete` | `current` | `pending` | `skipped` | `revoked`.
    pub status: String,
    /// What it proves.
    pub what: String,
    /// Detail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Time, ms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
    /// Record ref.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_ref: Option<String>,
}

/// The ladder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttestationLadder {
    /// Rungs.
    pub rungs: Vec<LadderRung>,
    /// L0..L5.
    pub level: u8,
}

/// Requester summary.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequesterRef {
    /// Identity id.
    pub identity_id: String,
    /// Display name.
    pub display_name: String,
    /// Four words.
    pub four_words: String,
    /// Level.
    pub level: u8,
    /// Layers.
    pub layers: Vec<String>,
}

/// An endorsement request.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EndorsementRequest {
    /// Id.
    pub id: String,
    /// From.
    pub from: RequesterRef,
    /// `outlet_endorsement` | `peer_endorsement`.
    pub layer: String,
    /// Role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Beat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat: Option<String>,
    /// Received, ms.
    pub received_at: u64,
}

/// A challenge input.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChallengeInput {
    /// Publication ref.
    pub publication_ref: String,
    /// Claim index.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claim_index: Option<u32>,
    /// Quote.
    pub quote: String,
    /// Basis.
    pub basis: String,
    /// Citations.
    pub citations: Vec<DraftCitation>,
}

/// A response input.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResponseInput {
    /// Accept; a correction is published.
    Accepted {
        /// Correction ref.
        #[serde(rename = "correctionRef")]
        correction_ref: String,
    },
    /// Dispute.
    Disputed {
        /// Basis.
        basis: String,
        /// Citations.
        citations: Vec<DraftCitation>,
    },
    /// Acknowledge.
    Acknowledged,
}

/// A challenge addressed to the local identity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChallengeToMe {
    /// The challenge.
    pub challenge: ChallengeView,
    /// The publication.
    pub publication: PublicationRef,
}

/// A publication reference.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicationRef {
    /// Ref.
    #[serde(rename = "ref")]
    pub reference: String,
    /// Title.
    pub title: String,
}

/// A record ref result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordRef {
    /// Ref.
    #[serde(rename = "ref")]
    pub reference: String,
}

// ---------------------------------------------------------------------------
// Outlet / institution console
// ---------------------------------------------------------------------------

/// A roster member.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterMember {
    /// Identity id.
    pub identity_id: String,
    /// Display name.
    pub display_name: String,
    /// Role.
    pub role: String,
    /// Level.
    pub level: u8,
    /// Endorsed, ms.
    pub endorsed_at: u64,
    /// Endorsement ref.
    pub endorsement_ref: String,
}

/// An issued endorsement.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssuedEndorsement {
    /// Ref.
    #[serde(rename = "ref")]
    pub reference: String,
    /// Subject.
    pub subject: String,
    /// Role.
    pub role: String,
    /// Issued, ms.
    pub issued_at: u64,
    /// Revoked, ms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked: Option<u64>,
}

/// A console publication row.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsolePublication {
    /// Ref.
    #[serde(rename = "ref")]
    pub reference: String,
    /// Title.
    pub title: String,
    /// Published, ms.
    pub published_at: u64,
    /// Score.
    pub score: Score,
    /// Kind.
    pub kind: String,
}

/// The console.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutletConsoleView {
    /// The outlet/institution identity.
    pub identity: IdentityView,
    /// `outlet` | `institution`.
    pub kind: String,
    /// Domain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    /// Newsroom key fingerprint.
    pub newsroom_key: String,
    /// Roster.
    pub roster: Vec<RosterMember>,
    /// Endorsements issued.
    pub endorsements_issued: Vec<IssuedEndorsement>,
    /// Bond.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bond: Option<BondChip>,
    /// Track record.
    pub track_record: TrackRecord,
    /// Publications.
    pub publications: Vec<ConsolePublication>,
}

/// Input to `issue_endorsement`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueEndorsementInput {
    /// Subject identity id.
    pub subject_id: String,
    /// Role.
    pub role: String,
}

/// Result of "Check an image" (ADR-0016), shaped for display.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaCheckView {
    /// Engine verdict: `verified_origin`, `declared_ai`, `mixed`, `unknown`.
    pub verdict: String,
    /// Display state: the verdict, with `unknown` refined into
    /// `unverified` (signed, signer not trusted), `broken`, or `artwork`
    /// (declared non-generative artwork).
    pub state: String,
    /// Plain-language label for the state.
    pub label: String,
    /// One line per piece of evidence.
    pub evidence: Vec<String>,
    /// Daylight would accept this file as evidence (ADR-0015).
    pub accepted_as_evidence: bool,
    /// Non-generative artwork: allowed only as illustration.
    pub illustration_only: bool,
    /// Why Daylight would refuse it, if it would.
    pub policy_reasons: Vec<String>,
    /// Hex BLAKE3 of the bytes.
    pub blake3: String,
    /// Hex PDQ perceptual hash, for images with enough detail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pdq: Option<String>,
    /// Signed registry claims held locally that match this file.
    #[serde(default)]
    pub claims: ClaimsSummary,
}
