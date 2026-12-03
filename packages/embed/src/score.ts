/**
 * The Daylight Score, ported from `daylight-score` (Rust) operation for
 * operation so `daylight score` and this embed print the same number for
 * the same bundle. The five pillars are locked, in this order:
 * Capture Provenance, Storage Integrity, Identity Verification, Edit
 * Integrity, Citation Density. Each is 0..=20; the aggregate is their sum.
 *
 * The score never says a story is true. It counts what verified.
 *
 * Constants are copies of `daylight_score::constants` and are provisional
 * until the owner ratifies them (`docs/ARCHITECTURE.md` §7, S-5). They
 * are duplicated here because the embed runs where no Rust can; a change
 * on the Rust side must be mirrored (the vectors test pins the outcome).
 */

/** Pillar keys in locked order (`daylight_protocol::Pillar`). */
export const PILLARS = ["capture", "storage", "identity", "edits", "citations"] as const;
/** One pillar key. */
export type PillarKey = (typeof PILLARS)[number];
/** Short labels used in compact renderings (`Pillar::short_label`). */
export const PILLAR_SHORT_LABELS: Readonly<Record<PillarKey, string>> = {
  capture: "Capture",
  storage: "Storage",
  identity: "Identity",
  edits: "Edits",
  citations: "Citations",
};
/** Full pillar names. */
export const PILLAR_NAMES: Readonly<Record<PillarKey, string>> = {
  capture: "Capture Provenance",
  storage: "Storage Integrity",
  identity: "Identity Verification",
  edits: "Edit Integrity",
  citations: "Citation Density",
};
/**
 * One plain sentence per pillar saying what it checks, never what the result
 * means. Mirrors `PILLARS[].explain` in `packages/ui/src/types.ts` (a test
 * keeps them equal) and `docs/PLAIN_WORDS.md`.
 */
export const PILLAR_EXPLAIN: Readonly<Record<PillarKey, string>> = {
  capture: "Checks whether photos and video carry a signed record of how they were made.",
  storage: "Checks whether each file is kept at a permanent address tied to its exact contents.",
  identity: "Counts who has vouched for the people named in the byline.",
  edits: "Checks whether every change since publishing is signed and listed in public.",
  citations: "Counts the claims that link to the documents they rest on.",
};
/** Maximum points per pillar. */
export const PILLAR_MAX = 20;

/** Provisional numeric constants — mirror of `daylight_score::constants`. */
export const constants = {
  CITATION_SATURATION_DENSITY: 1.5,
  SELF_CITATION_WEIGHT: 0.5,
  UNRESOLVED_CITATION_WEIGHT: 0.5,
  ILLUSTRATIVE_MEDIA_WEIGHT: 0.0,
  WORDS_PER_CLAIM_PROXY: 250,
  IDENTITY_REPORTER_MAX: 15.0,
  IDENTITY_SOURCES_MAX: 5.0,
  IDENTITY_LAYER_WEIGHTS: [0.2, 0.2, 0.2, 0.2, 0.2] as readonly number[],
  BROKEN_EDIT_LINK_FACTOR: 0.5,
  RETRACTION_FACTOR: 1.0,
  TIER_WEIGHT_APPLE_REFERENCE: 1.0,
  TIER_WEIGHT_CAPTURE_C2PA: 0.8,
  TIER_WEIGHT_SOFTWARE_C2PA: 0.5,
  FORK_FACTOR: 0.75,
  TIME_CONFLICT_FACTOR: 0.75,
  CLAIMED_TIME_TOLERANCE_MS: 10 * 60 * 1000,
  REFERENCE_VIOLATION_FACTOR: 0.5,
} as const;

/** `daylight_score::CaptureTier`. */
export type CaptureTier = "apple_reference" | "capture_c2pa" | "software_c2pa";

/** The tier's weight in the Capture Provenance pillar. */
export function tierWeight(t: CaptureTier): number {
  switch (t) {
    case "apple_reference":
      return constants.TIER_WEIGHT_APPLE_REFERENCE;
    case "capture_c2pa":
      return constants.TIER_WEIGHT_CAPTURE_C2PA;
    case "software_c2pa":
      return constants.TIER_WEIGHT_SOFTWARE_C2PA;
  }
}

/** `daylight_protocol::MediaRole`. */
export type MediaRole = "primary" | "supporting" | "archival" | "illustrative";
/** `daylight_protocol::EditReason`. */
export type EditReason = "correction" | "update" | "retraction" | "rollback" | "style";
/** `daylight_protocol::CitationKind`. */
export type CitationKind = "direct_primary" | "archival" | "secondary" | "quote_attribution" | "data_source";

/** One media item as verified (`daylight_score::MediaCheck`). */
export interface MediaCheck {
  bytes: number;
  role: MediaRole;
  manifest_present: boolean;
  /** `null` = no verifier available. */
  manifest_verified: boolean | null;
  content_resolved: boolean;
  /** Absent in older reports. */
  capture_tier?: CaptureTier;
  /** Media declaring itself generated never counts (ADR-0015). */
  declares_generated?: boolean;
  /** Apple Reference Image result (`daylight_score::AppleCaptureCheck`). */
  apple?: { state: { state: string }; platform: string; revocation_checked_at?: number; revocation_stale?: boolean };
}

/** History facts that lower Edit Integrity (`daylight_score::EditSignals`). */
export interface EditSignals {
  forks?: number;
  time_conflicts?: number;
  reference_violations?: number;
}

/** `MediaCheck::capture_verified` in Rust. */
export function captureVerified(m: MediaCheck): boolean {
  if (!m.content_resolved || m.declares_generated === true) return false;
  const apple = m.capture_tier === "apple_reference" && m.apple?.state.state === "verified";
  return apple || (m.manifest_present && m.manifest_verified === true);
}
/** One citation as verified (`daylight_score::CitationCheck`). */
export interface CitationCheck {
  kind: CitationKind;
  /** `null` = not checked (e.g. a live URL, offline). */
  target_resolved: boolean | null;
  self_citation: boolean;
}
/** One link in the edit chain, newest first (`daylight_score::EditCheck`). */
export interface EditCheck {
  reason: EditReason;
  link_intact: boolean;
}
/** An attestation layer's strength after decay (`daylight_score::LayerStrength`). */
export interface LayerStrength {
  /** 0 = domain, 1 = cross-platform, 2 = press credential, 3 = outlet, 4 = peer. */
  layer: number;
  strength: number;
}
/** Identity evidence (`daylight_score::IdentityEvidence`). */
export interface IdentityEvidence {
  reporter_layers: LayerStrength[];
  named_source_best: number[];
}
/** Everything the score needs (`daylight_score::VerificationReport`). */
export interface VerificationReport {
  signature_valid: boolean;
  body_words: number;
  media: MediaCheck[];
  refs_total: number;
  refs_resolved: number;
  edits: EditCheck[];
  citations: CitationCheck[];
  identity: IdentityEvidence;
  /** Absent in older reports. */
  edit_signals?: EditSignals;
}
/** A computed score (`daylight_protocol::Score`). */
export interface Score {
  capture: number;
  storage: number;
  identity: number;
  edits: number;
  citations: number;
}

/** Empty identity evidence — what an offline bundle verifier has. */
export function emptyIdentityEvidence(): IdentityEvidence {
  return { reporter_layers: [], named_source_best: [] };
}

/** Sum of the pillars, 0..=100. */
export function aggregate(s: Score): number {
  return s.capture + s.storage + s.identity + s.edits + s.citations;
}

/** Pillar values in locked order. */
export function asArray(s: Score): [number, number, number, number, number] {
  return [s.capture, s.storage, s.identity, s.edits, s.citations];
}

/** Rust `f64::round`: half away from zero. Inputs here are never negative. */
function roundHalfAwayFromZero(x: number): number {
  return x < 0 ? -Math.round(-x) : Math.round(x);
}

function clamp01(x: number): number {
  // Rust `f64::clamp(0.0, 1.0)`; NaN cannot occur for the inputs below.
  return x < 0 ? 0 : x > 1 ? 1 : x;
}

function scale(fraction: number): number {
  return roundHalfAwayFromZero(clamp01(fraction) * PILLAR_MAX);
}

/** Compute the score. `compute` in Rust. */
export function compute(r: VerificationReport): Score {
  if (!r.signature_valid) return { capture: 0, storage: 0, identity: 0, edits: 0, citations: 0 };
  return {
    capture: capture(r.media),
    storage: storage(r.refs_total, r.refs_resolved),
    identity: identity(r.identity),
    edits: edits(r.edits, r.edit_signals ?? {}),
    citations: citations(r.body_words, r.citations),
  };
}

/** Capture Provenance: verified-signed bytes over evidentiary bytes. */
function capture(media: MediaCheck[]): number {
  let total = 0.0;
  let signed = 0.0;
  for (const m of media) {
    const w = m.role === "illustrative" ? constants.ILLUSTRATIVE_MEDIA_WEIGHT : 1.0;
    const b = m.bytes * w;
    total += b;
    if (captureVerified(m)) signed += b * (m.capture_tier ? tierWeight(m.capture_tier) : 1.0);
  }
  return total === 0.0 ? 0 : scale(signed / total);
}

/** Storage Integrity: fraction of content refs that resolved and matched. */
function storage(total: number, resolved: number): number {
  return total === 0 ? 0 : scale(resolved / total);
}

/** Identity Verification: weighted reporter stack plus named sources. */
function identity(e: IdentityEvidence): number {
  let reporter = 0.0;
  for (const l of e.reporter_layers) {
    const w = Number.isInteger(l.layer) && l.layer >= 0 ? constants.IDENTITY_LAYER_WEIGHTS[l.layer] : undefined;
    if (w !== undefined) reporter += w * clamp01(l.strength);
  }
  const reporterPoints = Math.min(reporter, 1.0) * constants.IDENTITY_REPORTER_MAX;
  let sourcesPoints = 0.0;
  if (e.named_source_best.length > 0) {
    let sum = 0.0;
    for (const s of e.named_source_best) sum += clamp01(s);
    const mean = sum / e.named_source_best.length;
    sourcesPoints = mean * constants.IDENTITY_SOURCES_MAX;
  }
  return Math.min(roundHalfAwayFromZero(reporterPoints + sourcesPoints), PILLAR_MAX);
}

/** Edit Integrity: intact public chain scores full; every broken link halves it. */
function edits(chain: EditCheck[], s: EditSignals): number {
  let factor =
    Math.pow(constants.FORK_FACTOR, s.forks ?? 0) *
    Math.pow(constants.TIME_CONFLICT_FACTOR, s.time_conflicts ?? 0) *
    Math.pow(constants.REFERENCE_VIOLATION_FACTOR, s.reference_violations ?? 0);
  for (const e of chain) {
    if (!e.link_intact) factor *= constants.BROKEN_EDIT_LINK_FACTOR;
    if (e.reason === "retraction") factor *= constants.RETRACTION_FACTOR;
  }
  return scale(factor);
}

/** Citation Density: weighted citations per claim, saturating. */
function citations(bodyWords: number, cites: CitationCheck[]): number {
  if (cites.length === 0) return 0;
  // Rust integer division then `.max(1)`.
  const claims = Math.max(Math.floor(bodyWords / constants.WORDS_PER_CLAIM_PROXY), 1);
  let weighted = 0.0;
  for (const c of cites) {
    let w = 1.0;
    if (c.self_citation) w *= constants.SELF_CITATION_WEIGHT;
    if (c.target_resolved === false) w *= constants.UNRESOLVED_CITATION_WEIGHT;
    weighted += w;
  }
  const density = weighted / claims;
  return scale(density / constants.CITATION_SATURATION_DENSITY);
}

/**
 * Rust `str::split_whitespace().count()`: splits on Unicode `White_Space`.
 * JS `\s` differs (it includes U+FEFF and lacks U+0085), so the class is
 * spelled out.
 */
export function bodyWordCount(text: string): number {
  const parts = text.split(/[\t\n\v\f\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]+/u);
  let n = 0;
  for (const p of parts) if (p.length > 0) n++;
  return n;
}
