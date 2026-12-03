/**
 * TypeScript mirror of `daylight_score::compute` (crates/daylight-score/src/lib.rs)
 * so the Desk can render the chain rule live while a draft changes, with no
 * daemon. Constants are copied from `daylight_score::constants` — they are
 * provisional there (S-5) and this file must track that one. The test
 * vectors in score.test.ts are the Rust unit tests, so drift fails a test.
 *
 * Seam: proposed row for docs/ARCHITECTURE.md §7 (S-23, TS mirror of the score).
 * Production target: the Tauri backend's `preflight` calls the Rust crate;
 * this port then serves only the browser/fixture path.
 */
import type { Score } from "@daylight/ui";

export const constants = {
  CITATION_SATURATION_DENSITY: 1.5,
  SELF_CITATION_WEIGHT: 0.5,
  UNRESOLVED_CITATION_WEIGHT: 0.5,
  ILLUSTRATIVE_MEDIA_WEIGHT: 0.0,
  WORDS_PER_CLAIM_PROXY: 250,
  IDENTITY_REPORTER_MAX: 15.0,
  IDENTITY_SOURCES_MAX: 5.0,
  IDENTITY_LAYER_WEIGHTS: [0.2, 0.2, 0.2, 0.2, 0.2],
  BROKEN_EDIT_LINK_FACTOR: 0.5,
  RETRACTION_FACTOR: 1.0,
  TIER_WEIGHT_APPLE_REFERENCE: 1.0,
  TIER_WEIGHT_CAPTURE_C2PA: 0.8,
  TIER_WEIGHT_SOFTWARE_C2PA: 0.5,
  FORK_FACTOR: 0.75,
  TIME_CONFLICT_FACTOR: 0.75,
  REFERENCE_VIOLATION_FACTOR: 0.5,
} as const;

export type CaptureTier = "apple_reference" | "capture_c2pa" | "software_c2pa";

const TIER_WEIGHT: Record<CaptureTier, number> = {
  apple_reference: constants.TIER_WEIGHT_APPLE_REFERENCE,
  capture_c2pa: constants.TIER_WEIGHT_CAPTURE_C2PA,
  software_c2pa: constants.TIER_WEIGHT_SOFTWARE_C2PA,
};

export const PILLAR_MAX = 20;

export type MediaRole = "primary" | "supporting" | "archival" | "illustrative";
export type EditReason = "correction" | "update" | "retraction" | "rollback" | "style";
export type CitationKind = "direct_primary" | "archival" | "secondary" | "quote_attribution" | "data_source";

export interface MediaCheck {
  bytes: number;
  role: MediaRole;
  manifestPresent: boolean;
  manifestVerified: boolean | null;
  contentResolved: boolean;
  captureTier?: CaptureTier;
  declaresGenerated?: boolean;
  /** Apple credential verified on this platform, not revoked. */
  appleVerified?: boolean;
}
export interface EditSignals {
  forks?: number;
  timeConflicts?: number;
  referenceViolations?: number;
}
export interface CitationCheck {
  kind: CitationKind;
  targetResolved: boolean | null;
  selfCitation: boolean;
}
export interface EditCheck {
  reason: EditReason;
  linkIntact: boolean;
}
export interface LayerStrength {
  layer: number;
  strength: number;
}
export interface IdentityEvidence {
  reporterLayers: LayerStrength[];
  namedSourceBest: number[];
}
export interface VerificationReport {
  signatureValid: boolean;
  bodyWords: number;
  media: MediaCheck[];
  refsTotal: number;
  refsResolved: number;
  edits: EditCheck[];
  citations: CitationCheck[];
  identity: IdentityEvidence;
  editSignals?: EditSignals;
}

const clamp01 = (x: number) => Math.max(0, Math.min(1, x));
/** Rust `f64::round` rounds half away from zero; Math.round rounds half up. Same for positives. */
const scale = (fraction: number) => Math.round(clamp01(fraction) * PILLAR_MAX);

export function compute(r: VerificationReport): Score {
  if (!r.signatureValid) return { capture: 0, storage: 0, identity: 0, edits: 0, citations: 0 };
  return {
    capture: capture(r.media),
    storage: storage(r.refsTotal, r.refsResolved),
    identity: identity(r.identity),
    edits: edits(r.edits, r.editSignals ?? {}),
    citations: citations(r.bodyWords, r.citations),
  };
}

function capture(media: MediaCheck[]): number {
  let total = 0;
  let signed = 0;
  for (const m of media) {
    const w = m.role === "illustrative" ? constants.ILLUSTRATIVE_MEDIA_WEIGHT : 1;
    const b = m.bytes * w;
    total += b;
    if (!m.contentResolved || m.declaresGenerated) continue;
    const apple = m.captureTier === "apple_reference" && m.appleVerified === true;
    if (apple || (m.manifestPresent && m.manifestVerified === true)) {
      signed += b * (m.captureTier ? TIER_WEIGHT[m.captureTier] : 1);
    }
  }
  return total === 0 ? 0 : scale(signed / total);
}

function storage(total: number, resolved: number): number {
  return total === 0 ? 0 : scale(resolved / total);
}

function identity(e: IdentityEvidence): number {
  let reporter = 0;
  for (const l of e.reporterLayers) {
    const w = constants.IDENTITY_LAYER_WEIGHTS[l.layer];
    if (w !== undefined) reporter += w * clamp01(l.strength);
  }
  const reporterPoints = Math.min(reporter, 1) * constants.IDENTITY_REPORTER_MAX;
  const sourcesPoints =
    e.namedSourceBest.length === 0
      ? 0
      : (e.namedSourceBest.reduce((a, s) => a + clamp01(s), 0) / e.namedSourceBest.length) * constants.IDENTITY_SOURCES_MAX;
  return Math.min(Math.round(reporterPoints + sourcesPoints), PILLAR_MAX);
}

function edits(chain: EditCheck[], s: EditSignals): number {
  let factor =
    Math.pow(constants.FORK_FACTOR, s.forks ?? 0) *
    Math.pow(constants.TIME_CONFLICT_FACTOR, s.timeConflicts ?? 0) *
    Math.pow(constants.REFERENCE_VIOLATION_FACTOR, s.referenceViolations ?? 0);
  for (const e of chain) {
    if (!e.linkIntact) factor *= constants.BROKEN_EDIT_LINK_FACTOR;
    if (e.reason === "retraction") factor *= constants.RETRACTION_FACTOR;
  }
  return scale(factor);
}

function citations(bodyWords: number, cites: CitationCheck[]): number {
  if (cites.length === 0) return 0;
  const claims = Math.max(Math.floor(bodyWords / constants.WORDS_PER_CLAIM_PROXY), 1);
  const weighted = cites.reduce((sum, c) => {
    let w = 1;
    if (c.selfCitation) w *= constants.SELF_CITATION_WEIGHT;
    if (c.targetResolved === false) w *= constants.UNRESOLVED_CITATION_WEIGHT;
    return sum + w;
  }, 0);
  return scale(weighted / claims / constants.CITATION_SATURATION_DENSITY);
}

export function wordCount(text: string): number {
  return text.split(/\s+/).filter(Boolean).length;
}
