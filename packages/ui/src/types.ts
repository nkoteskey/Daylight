/**
 * Shared view types for Daylight surfaces. These mirror the wire records in
 * `crates/daylight-protocol` (records.rs, discourse.rs, accountability.rs)
 * after a verifier has turned them into facts a screen can show. Nothing in
 * here is a verdict: every field is a count, a record, or a link to one.
 */

/** The five pillars, locked order (`daylight_protocol::Pillar`). */
export type PillarKey = "capture" | "storage" | "identity" | "edits" | "citations";

export interface PillarMeta {
  key: PillarKey;
  /** Full name, the public contract. */
  name: string;
  /** Short label used in compact renderings. */
  short: string;
  /**
   * One plain sentence saying what the pillar checks — never what the result
   * means. Mirrored in `packages/embed/src/score.ts` (PILLAR_EXPLAIN) and
   * listed in `docs/PLAIN_WORDS.md`; a test keeps the copies equal.
   */
  explain: string;
}

export const PILLARS: readonly PillarMeta[] = [
  { key: "capture", name: "Capture Provenance", short: "Capture", explain: "Checks whether photos and video carry a signed record of how they were made." },
  { key: "storage", name: "Storage Integrity", short: "Storage", explain: "Checks whether each file is kept at a permanent address tied to its exact contents." },
  { key: "identity", name: "Identity Verification", short: "Identity", explain: "Counts who has vouched for the people named in the byline." },
  { key: "edits", name: "Edit Integrity", short: "Edits", explain: "Checks whether every change since publishing is signed and listed in public." },
  { key: "citations", name: "Citation Density", short: "Citations", explain: "Counts the claims that link to the documents they rest on." },
] as const;

/**
 * What each pillar checks when the record is a bill rather than a story
 * (ADR-0021 §2 maps the same five pillars onto government documents).
 * Same rule as `explain`: what is checked, never what the result means.
 * Listed in `docs/PLAIN_WORDS.md`.
 */
export const BILL_PILLAR_EXPLAIN: Readonly<Record<PillarKey, string>> = {
  capture: "Checks whether each draft was copied straight from the official record and still matches it word for word.",
  storage: "Checks whether each draft is kept at a permanent address tied to its exact text.",
  identity: "Checks whether the sponsors are listed in Congress's own records and linked to their campaign filings.",
  edits: "Checks whether every draft is signed, so each change from one draft to the next can be traced.",
  citations: "Counts the official documents linked to the bill: reports, votes, cost estimates.",
};

/** Maximum points per pillar (`daylight_protocol::PILLAR_MAX`). */
export const PILLAR_MAX = 20;

/** `daylight_protocol::Score`: five values 0..=20, aggregate 0..=100. */
export interface Score {
  capture: number;
  storage: number;
  identity: number;
  edits: number;
  citations: number;
}

export function aggregate(s: Score): number {
  return s.capture + s.storage + s.identity + s.edits + s.citations;
}

export function pillarValue(s: Score, p: PillarKey): number {
  return s[p];
}

/** "Capture: 4 of 5 media items verified" — the copy under one link. */
export interface PillarFact {
  pillar: PillarKey;
  /** One sentence stating what is known. Never a verdict. */
  fact: string;
  /** Optional supporting lines (one per checked item). */
  details?: string[];
}

/** The five attestation layers, stack order (`AttestationClaim`). */
export type AttestationLayer =
  | "domain_verified"
  | "cross_platform_link"
  | "press_credential"
  | "outlet_endorsement"
  | "peer_endorsement";

export const ATTESTATION_LAYERS: readonly { layer: AttestationLayer; label: string; index: number }[] = [
  { layer: "domain_verified", label: "Domain verified", index: 0 },
  { layer: "cross_platform_link", label: "Cross-platform link", index: 1 },
  { layer: "press_credential", label: "Press credential", index: 2 },
  { layer: "outlet_endorsement", label: "Outlet endorsement", index: 3 },
  { layer: "peer_endorsement", label: "Peer endorsements", index: 4 },
] as const;

/** One chip on a byline. Text only, no glyphs (DESIGN_CONTRACT_VERIFICATION §Rendering rules). */
export interface AttestationChipData {
  layer: AttestationLayer;
  /** The chip text: a domain, an issuer name, an outlet, "3 platforms", "12 peers". */
  label: string;
  /** Issuer display name when the issuer is not the subject. */
  issuer?: string;
  /** Content hash of the attestation record. */
  recordRef: string;
  issuedAt: number;
  expiresAt?: number;
  /** Strength after decay, 0..1. Shown as a fact, never as a colour. */
  strength?: number;
  /** ADR-0007: agents may attest; their chips read "Automated check: …". */
  machine?: boolean;
  /** Extra line shown when the chip is expanded. */
  detail?: string;
}

/** The accountability bond chip (ADR-0010). Absent when unbonded. */
export interface BondChipData {
  amountMinor: number;
  asset: string;
  lockedUntil: number;
  status: "never_slashed" | "slashed";
  /** Content hash of the slash proof when slashed. */
  proofRef?: string;
  /** Third-party bonding: the funder is not the identity. */
  funder?: string;
  recordRef: string;
}

export type IdentityKind =
  | "reporter"
  | "outlet"
  | "credential_issuer"
  | "institution"
  | "source"
  | "reader";

/** The byline stack for one identity: what the reader sees next to a name. */
export interface BylineStack {
  identityId: string;
  displayName: string;
  kind: IdentityKind;
  /** Four-word address over the identity id. */
  fourWords: string;
  /** `4f9c · b21e · 8a30 · ee04`, display only. */
  fingerprint: string;
  /** L0..L5 = number of completed layers. */
  level: number;
  chips: AttestationChipData[];
  /** Machine attestations are shown separately and labelled. */
  machineAttestations: AttestationChipData[];
  bond?: BondChipData;
  /** Outlet display name when endorsed, for the byline line. */
  outlet?: string;
}

/** A link to a signed record, for the track record's counts. */
export interface RecordLink {
  label: string;
  /** Content hash of the record. */
  ref: string;
  /** Route the app resolves it to (article, challenge, forecast). */
  href?: string;
  at: number;
}

/** Counts, not scores. Each list's length is the count; each entry is a link. */
export interface TrackRecordData {
  corrections: RecordLink[];
  retractions: RecordLink[];
  challengesOpen: RecordLink[];
  challengesClosed: RecordLink[];
  forecastsResolved: RecordLink[];
  forecastsOpen: RecordLink[];
  /** Median hours from challenge to response, when any response exists. */
  medianHoursToResponse?: number;
}

export type EditReason = "correction" | "update" | "retraction" | "rollback" | "style";

export interface DiffLine {
  tag: "+" | "-" | "=";
  text: string;
}

/** One version in the edit chain, newest first. */
export interface VersionEntry {
  ref: string;
  /** 1-based version number. */
  version: number;
  author: string;
  publishedAt: number;
  /** Absent on the first version. */
  reason?: EditReason;
  /** The signed note, shown verbatim. */
  note?: string;
  /** Diff against the previous version; empty on the first. */
  diff: DiffLine[];
  /** True when the `edit.previous` link verified. */
  linkIntact: boolean;
  /** The version this one edits. */
  parentRef?: string;
  /** Not on the line to the newest version: a branch of a fork. */
  branch?: boolean;
  /** Its parent has two or more versions by the byline (§A7.5). */
  forked?: boolean;
  /** Earliest sighting by a witness outside the byline, ms. */
  witnessedAt?: number;
  /** Independent witness receipts held. */
  witnessCount?: number;
  /** Claimed time precedes the first sighting by more than the tolerance. */
  timeConflict?: boolean;
  /** `reference_withheld` / `reference_revealed`. */
  referenceEvents?: string[];
}

export type CitationKind =
  | "direct_primary"
  | "archival"
  | "secondary"
  | "quote_attribution"
  | "data_source";

/** What a citation resolved to, and which it is. */
export type CitationResolution =
  | { type: "signed_primary"; ref: string; publisher: string; publisherFourWords: string; title: string; href?: string }
  | { type: "signed_publication"; ref: string; title: string; byline: string; href?: string }
  | { type: "archived_hash"; url: string; ref: string }
  | { type: "asset_hash"; ref: string; mime?: string }
  | { type: "url_only"; url: string };

export interface CitationView {
  index: number;
  claim: string;
  kind: CitationKind;
  resolution: CitationResolution;
  /** null when not checked (offline). */
  resolved: boolean | null;
  selfCitation: boolean;
}

export type Disposition =
  | { kind: "accepted"; correctionRef: string; correctionHref?: string }
  | { kind: "disputed"; basis: string; citationCount: number }
  | { kind: "acknowledged" };

export interface ChallengeView {
  ref: string;
  challenger: { displayName: string; fourWords: string; kind: IdentityKind };
  claimIndex?: number;
  quote: string;
  basis: string;
  citationCount: number;
  filedAt: number;
  response?: { ref: string; author: string; disposition: Disposition; respondedAt: number };
}

export interface CoverageEntry {
  primarySource: { ref: string; title: string; publisher: string; href?: string };
  citedBy: { ref: string; title: string; byline: string; outlet?: string; href?: string }[];
}

export interface TipRecipient {
  identityId: string;
  displayName: string;
  /** Abbreviated wallet address, `0x7c81…c41e`. */
  wallet: string;
  /** Basis points of the tip; sums to 10000 across recipients. */
  shareBps: number;
}

export interface TipTarget {
  articleRef: string;
  recipients: TipRecipient[];
}

export interface ForecastView {
  ref: string;
  author: string;
  statement: string;
  resolvesAt: number;
  madeAt: number;
  confidenceBps?: number;
  resolutionSource: string;
  resolution?: { outcome: "true" | "false" | "ambiguous" | "void"; resolvedAt: number; resolver: string; evidenceCount: number; ref: string };
}
