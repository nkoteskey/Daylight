//! # daylight-score
//!
//! Turns a [`VerificationReport`] — the facts a verifier established
//! about a publication — into a [`Score`]. Nothing here fetches, signs,
//! or judges; every input is a checked fact and every output is
//! recomputable offline by anyone holding the bundle (`daylight score
//! <ref>` gives the same number everywhere).
//!
//! ## Provisional constants
//!
//! The pillar *shapes* come from the prototype contract
//! (`docs/DESIGN_CONTRACT_SCORE.md`); the numeric constants in
//! [`constants`] are provisional and flagged for owner sign-off. They are
//! all in one place so ratifying them is a one-file change.
//!
//! ## What the report must contain
//!
//! The report is produced by `daylight-publish::verify_publication`. It
//! is a plain, serializable record so the reporter app, the reader app,
//! and the embed can all show *why* a pillar has the value it has —
//! "Capture chain verified: 4 of 5 media items", never "trustworthy".

#![forbid(unsafe_code)]

use daylight_protocol::{CitationKind, EditReason, MediaRole, Score, PILLAR_MAX};
use serde::{Deserialize, Serialize};

/// Provisional numeric constants. **Owner sign-off pending** for every
/// value here (open owner question, Conflict 7).
pub mod constants {
    /// Citation density (citations per claim) at which the Citation
    /// Density pillar saturates. Prototype: "density above 1.5
    /// citations/claim does not meaningfully raise the score".
    pub const CITATION_SATURATION_DENSITY: f64 = 1.5;
    /// Weight of a citation whose target is another publication by the
    /// same author (self-citation discount).
    pub const SELF_CITATION_WEIGHT: f64 = 0.5;
    /// Weight of a citation whose target could not be resolved at
    /// verification time.
    pub const UNRESOLVED_CITATION_WEIGHT: f64 = 0.5;
    /// Weight of an illustrative-role media item in the capture pillar
    /// (illustrations are never evidence).
    pub const ILLUSTRATIVE_MEDIA_WEIGHT: f64 = 0.0;
    /// Until claim markup exists, a "claim" is approximated as this many
    /// words of body text. Replaced by explicit claim annotations in the
    /// ingest contract (F-5).
    pub const WORDS_PER_CLAIM_PROXY: usize = 250;
    /// Reporter attestation stack: maximum contribution to the identity
    /// pillar (of 20). The remaining points come from named sources.
    pub const IDENTITY_REPORTER_MAX: f64 = 15.0;
    /// Named-source attestations: maximum contribution to the identity
    /// pillar. Anonymous sources contribute nothing and cost nothing.
    pub const IDENTITY_SOURCES_MAX: f64 = 5.0;
    /// Per-layer weights inside the reporter stack, in layer order
    /// (domain, cross-platform, press credential, outlet, peer). Equal
    /// weights until ratified; they sum to 1.0.
    pub const IDENTITY_LAYER_WEIGHTS: [f64; 5] = [0.2, 0.2, 0.2, 0.2, 0.2];
    /// Edit Integrity: each broken link in the edit chain multiplies the
    /// pillar by this factor.
    pub const BROKEN_EDIT_LINK_FACTOR: f64 = 0.5;
    /// Edit Integrity: a retraction is disclosed and public; it is
    /// neutral by contract, so it does not reduce the pillar.
    pub const RETRACTION_FACTOR: f64 = 1.0;
    /// Capture Provenance: weight of a verified item by capture tier
    /// (ADR-0014). Tier 1 is an Apple Reference Image, tier 2 a trusted
    /// C2PA capture, tier 3 a trusted C2PA signature from editing or
    /// other software. An item with no tier (older reports, or a verifier
    /// that doesn't classify) keeps the pre-tier rule: verified = 1.0.
    pub const TIER_WEIGHT_APPLE_REFERENCE: f64 = 1.0;
    /// Tier 2 weight. See [`TIER_WEIGHT_APPLE_REFERENCE`].
    pub const TIER_WEIGHT_CAPTURE_C2PA: f64 = 0.8;
    /// Tier 3 weight. See [`TIER_WEIGHT_APPLE_REFERENCE`].
    pub const TIER_WEIGHT_SOFTWARE_C2PA: f64 = 0.5;
    /// Edit Integrity: each fork (two versions by the byline naming the
    /// same parent) multiplies the pillar by this factor (§A7.5).
    pub const FORK_FACTOR: f64 = 0.75;
    /// Edit Integrity: each version whose claimed time precedes its
    /// earliest independent sighting by more than
    /// [`CLAIMED_TIME_TOLERANCE_MS`] multiplies the pillar by this factor
    /// (§A7.4).
    pub const TIME_CONFLICT_FACTOR: f64 = 0.75;
    /// How far a version's signed `published_at` may precede the earliest
    /// witness receipt before it is flagged. Covers offline publishing
    /// queues (open owner question, Conflict 14, proposed default).
    pub const CLAIMED_TIME_TOLERANCE_MS: u64 = 10 * 60 * 1000;
    /// Edit Integrity: each edit that breaks the reference-pair rules
    /// (a published reference turned withheld or removed, a reveal that
    /// does not open its commitment) multiplies the pillar by this factor
    /// (§A7.1–2).
    pub const REFERENCE_VIOLATION_FACTOR: f64 = 0.5;
}

/// How strongly a media item's capture is proven (ADR-0014). Strongest
/// first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureTier {
    /// Apple Reference Image credential, verified and not revoked.
    AppleReference,
    /// Trusted C2PA signature declaring a camera or phone capture.
    CaptureC2pa,
    /// Trusted C2PA signature from editing or other software.
    SoftwareC2pa,
}

impl CaptureTier {
    /// The tier's weight in the Capture Provenance pillar.
    pub fn weight(self) -> f64 {
        match self {
            CaptureTier::AppleReference => constants::TIER_WEIGHT_APPLE_REFERENCE,
            CaptureTier::CaptureC2pa => constants::TIER_WEIGHT_CAPTURE_C2PA,
            CaptureTier::SoftwareC2pa => constants::TIER_WEIGHT_SOFTWARE_C2PA,
        }
    }
}

/// One media item as verified.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaCheck {
    /// Size in bytes.
    pub bytes: u64,
    /// Editorial role.
    pub role: MediaRole,
    /// A C2PA manifest is attached.
    pub manifest_present: bool,
    /// The manifest's chain verified (`None` = no verifier available).
    pub manifest_verified: Option<bool>,
    /// The bytes resolved from storage and matched their hash.
    pub content_resolved: bool,
    /// Capture tier when the verifier classifies it (ADR-0014). Absent in
    /// older reports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capture_tier: Option<CaptureTier>,
    /// The provenance declares the media generated or AI-edited
    /// (ADR-0015). Such media never counts toward Capture Provenance.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub declares_generated: bool,
    /// Apple Reference Image result, when the item carries or discloses
    /// a credential (§A1, §A3, §A5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apple: Option<AppleCaptureCheck>,
}

impl MediaCheck {
    /// Verified capture that counts toward Capture Provenance: a valid
    /// Apple credential, or a verified C2PA manifest; never media that
    /// declares itself generated.
    pub fn capture_verified(&self) -> bool {
        if !self.content_resolved || self.declares_generated {
            return false;
        }
        let apple = self.capture_tier == Some(CaptureTier::AppleReference)
            && self
                .apple
                .as_ref()
                .is_some_and(|a| a.state == AppleState::Verified);
        apple || (self.manifest_present && self.manifest_verified == Some(true))
    }
}

/// What the reader's platform could establish about an Apple Reference
/// Image credential.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppleCaptureCheck {
    /// The outcome.
    pub state: AppleState,
    /// Where the check ran (`"iOS"`, `"macOS"`, `"web"`, …). Surfaces
    /// say so: the same article can read differently per platform until
    /// Apple publishes its roots (§A5).
    pub platform: String,
    /// When the revocation list used was fetched; absent when none is
    /// held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revocation_checked_at: Option<u64>,
    /// The revocation list is older than the refresh interval; the
    /// result is "as of" `revocation_checked_at`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub revocation_stale: bool,
}

/// Apple credential states. Only [`AppleState::Verified`] earns tier 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum AppleState {
    /// Verified on this platform and not on the revocation list held.
    Verified,
    /// Apple revoked the credential. The item falls to its next tier.
    Revoked {
        /// When Apple revoked it.
        at: u64,
    },
    /// This platform cannot verify Apple credentials ("verify on an
    /// Apple device").
    Unavailable,
    /// The credential did not verify against the reference.
    Failed,
    /// The credential is disclosed as withheld.
    Withheld {
        /// `source_safety` or `device_not_linked`.
        reason: String,
    },
    /// A credential is present but the reference half is not public,
    /// so it cannot be checked.
    NoReference,
}

/// One citation as verified.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CitationCheck {
    /// Relationship kind.
    pub kind: CitationKind,
    /// The target resolved (`None` = not checked, e.g. offline).
    pub target_resolved: Option<bool>,
    /// The target is another publication by the same author.
    pub self_citation: bool,
}

/// One link in the edit chain, newest first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditCheck {
    /// Why the edit was made.
    pub reason: EditReason,
    /// The previous version resolved and verified, and its author matches
    /// (or is a co-byline of) this version's author.
    pub link_intact: bool,
}

/// An attestation layer's strength for one identity, 0.0..=1.0 after
/// decay. Layer index 0..5 in stack order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerStrength {
    /// 0 = domain, 1 = cross-platform, 2 = press credential, 3 = outlet,
    /// 4 = peer.
    pub layer: u8,
    /// Strength after decay.
    pub strength: f64,
}

/// Identity evidence gathered from the directory and attestation records.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct IdentityEvidence {
    /// The author's verified layers (best strength per layer).
    pub reporter_layers: Vec<LayerStrength>,
    /// For each named source, the strongest verified layer strength.
    /// Anonymous sources are simply absent.
    pub named_source_best: Vec<f64>,
}

/// Everything the score needs. Produced by the verifier; consumed here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VerificationReport {
    /// The publication's own signature verified and the author is in the
    /// byline. If false, nothing else matters: the score is all zeros.
    pub signature_valid: bool,
    /// Word count of the body, for the claim proxy.
    pub body_words: usize,
    /// Media checks.
    pub media: Vec<MediaCheck>,
    /// Content refs the publication makes (record, media, manifests,
    /// archived citations) and how many resolved with matching hashes.
    pub refs_total: usize,
    /// Resolved subset.
    pub refs_resolved: usize,
    /// Edit chain, newest first; empty for a first publication.
    pub edits: Vec<EditCheck>,
    /// Citation checks.
    pub citations: Vec<CitationCheck>,
    /// Identity evidence.
    pub identity: IdentityEvidence,
    /// History facts beyond the chain links: forks, witnessed-time
    /// conflicts, reference-pair violations (§A7). Absent in older
    /// reports.
    #[serde(default, skip_serializing_if = "EditSignals::is_empty")]
    pub edit_signals: EditSignals,
}

/// History facts that lower Edit Integrity (§A7.6). Counts only; a
/// withheld reference or an honest correction is not among them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditSignals {
    /// Versions on this thread with two or more children by the byline.
    #[serde(default)]
    pub forks: u32,
    /// Versions whose claimed time precedes their earliest independent
    /// sighting by more than the tolerance.
    #[serde(default)]
    pub time_conflicts: u32,
    /// Edits that broke the reference-pair rules.
    #[serde(default)]
    pub reference_violations: u32,
}

impl EditSignals {
    /// Nothing to report.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Compute the score.
pub fn compute(r: &VerificationReport) -> Score {
    if !r.signature_valid {
        return Score {
            capture: 0,
            storage: 0,
            identity: 0,
            edits: 0,
            citations: 0,
        };
    }
    Score {
        capture: capture(&r.media),
        storage: storage(r.refs_total, r.refs_resolved),
        identity: identity(&r.identity),
        edits: edits(&r.edits, &r.edit_signals),
        citations: citations(r.body_words, &r.citations),
    }
}

fn scale(fraction: f64) -> u8 {
    (fraction.clamp(0.0, 1.0) * PILLAR_MAX as f64).round() as u8
}

/// Capture Provenance: verified-signed bytes over evidentiary bytes.
/// Media whose manifest could not be checked counts as unsigned.
fn capture(media: &[MediaCheck]) -> u8 {
    let mut total = 0.0;
    let mut signed = 0.0;
    for m in media {
        let w = if m.role == MediaRole::Illustrative {
            constants::ILLUSTRATIVE_MEDIA_WEIGHT
        } else {
            1.0
        };
        let b = m.bytes as f64 * w;
        total += b;
        if m.capture_verified() {
            signed += b * m.capture_tier.map_or(1.0, CaptureTier::weight);
        }
    }
    if total == 0.0 {
        0
    } else {
        scale(signed / total)
    }
}

/// Storage Integrity: fraction of content refs that resolved and matched
/// their hash. Replication depth is added when the Autonomi backend can
/// report it.
fn storage(total: usize, resolved: usize) -> u8 {
    if total == 0 {
        0
    } else {
        scale(resolved as f64 / total as f64)
    }
}

/// Identity Verification: weighted reporter stack plus named sources.
fn identity(e: &IdentityEvidence) -> u8 {
    let mut reporter = 0.0;
    for l in &e.reporter_layers {
        if let Some(w) = constants::IDENTITY_LAYER_WEIGHTS.get(l.layer as usize) {
            reporter += w * l.strength.clamp(0.0, 1.0);
        }
    }
    let reporter_points = reporter.min(1.0) * constants::IDENTITY_REPORTER_MAX;
    let sources_points = if e.named_source_best.is_empty() {
        0.0
    } else {
        let mean = e
            .named_source_best
            .iter()
            .map(|s| s.clamp(0.0, 1.0))
            .sum::<f64>()
            / e.named_source_best.len() as f64;
        mean * constants::IDENTITY_SOURCES_MAX
    };
    ((reporter_points + sources_points).round() as u8).min(PILLAR_MAX)
}

/// Edit Integrity: intact public chain scores full; every broken link
/// halves it; forks, witnessed-time conflicts and reference-pair
/// violations reduce it (§A7.6). Corrections and updates are transparent by construction in
/// Daylight (a silent overwrite cannot exist), so they never reduce it.
fn edits(chain: &[EditCheck], signals: &EditSignals) -> u8 {
    let mut factor = constants::FORK_FACTOR.powi(signals.forks as i32)
        * constants::TIME_CONFLICT_FACTOR.powi(signals.time_conflicts as i32)
        * constants::REFERENCE_VIOLATION_FACTOR.powi(signals.reference_violations as i32);
    for e in chain {
        if !e.link_intact {
            factor *= constants::BROKEN_EDIT_LINK_FACTOR;
        }
        if e.reason == EditReason::Retraction {
            factor *= constants::RETRACTION_FACTOR;
        }
    }
    scale(factor)
}

/// Citation Density: weighted citations per claim, saturating.
fn citations(body_words: usize, cites: &[CitationCheck]) -> u8 {
    if cites.is_empty() {
        return 0;
    }
    let claims = (body_words / constants::WORDS_PER_CLAIM_PROXY).max(1) as f64;
    let weighted: f64 = cites
        .iter()
        .map(|c| {
            let mut w = 1.0;
            if c.self_citation {
                w *= constants::SELF_CITATION_WEIGHT;
            }
            if c.target_resolved == Some(false) {
                w *= constants::UNRESOLVED_CITATION_WEIGHT;
            }
            w
        })
        .sum();
    let density = weighted / claims;
    scale(density / constants::CITATION_SATURATION_DENSITY)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn media(tier: Option<CaptureTier>, generated: bool) -> MediaCheck {
        MediaCheck {
            apple: None,
            bytes: 1000,
            role: MediaRole::Primary,
            manifest_present: true,
            manifest_verified: Some(true),
            content_resolved: true,
            capture_tier: tier,
            declares_generated: generated,
        }
    }

    #[test]
    fn capture_weighs_items_by_tier() {
        let score = |items: Vec<MediaCheck>| {
            let mut r = base();
            r.media = items;
            compute(&r).capture
        };
        assert_eq!(
            score(vec![media(Some(CaptureTier::AppleReference), false)]),
            20
        );
        assert_eq!(
            score(vec![media(Some(CaptureTier::CaptureC2pa), false)]),
            16
        );
        assert_eq!(
            score(vec![media(Some(CaptureTier::SoftwareC2pa), false)]),
            10
        );
        // No tier: the pre-tier rule, verified counts fully.
        assert_eq!(score(vec![media(None, false)]), 20);
        // Declared generated never counts, even with a trusted signature.
        assert_eq!(score(vec![media(Some(CaptureTier::CaptureC2pa), true)]), 0);
    }

    #[test]
    fn older_reports_without_tier_fields_still_parse() {
        let json = r#"{"bytes":5,"role":"primary","manifest_present":true,"manifest_verified":true,"content_resolved":true}"#;
        let m: MediaCheck = serde_json::from_str(json).unwrap();
        assert_eq!((m.capture_tier, m.declares_generated), (None, false));
    }

    fn base() -> VerificationReport {
        VerificationReport {
            edit_signals: Default::default(),
            signature_valid: true,
            body_words: 500,
            media: vec![],
            refs_total: 1,
            refs_resolved: 1,
            edits: vec![],
            citations: vec![],
            identity: IdentityEvidence::default(),
        }
    }

    #[test]
    fn invalid_signature_is_all_zero() {
        let mut r = base();
        r.signature_valid = false;
        assert_eq!(compute(&r).aggregate(), 0);
    }

    #[test]
    fn capture_counts_verified_bytes_only() {
        let mut r = base();
        r.media = vec![
            MediaCheck {
                apple: None,
                bytes: 300,
                role: MediaRole::Primary,
                manifest_present: true,
                manifest_verified: Some(true),
                content_resolved: true,
                capture_tier: None,
                declares_generated: false,
            },
            MediaCheck {
                apple: None,
                bytes: 100,
                role: MediaRole::Supporting,
                manifest_present: true,
                manifest_verified: None,
                content_resolved: true,
                capture_tier: None,
                declares_generated: false,
            },
            MediaCheck {
                apple: None,
                bytes: 1000,
                role: MediaRole::Illustrative,
                manifest_present: false,
                manifest_verified: None,
                content_resolved: true,
                capture_tier: None,
                declares_generated: false,
            },
        ];
        assert_eq!(compute(&r).capture, 15); // 300/400 of evidentiary bytes
    }

    #[test]
    fn storage_is_resolved_fraction() {
        let mut r = base();
        r.refs_total = 4;
        r.refs_resolved = 3;
        assert_eq!(compute(&r).storage, 15);
    }

    #[test]
    fn identity_full_stack_and_sources() {
        let mut r = base();
        r.identity.reporter_layers = (0..5)
            .map(|l| LayerStrength {
                layer: l,
                strength: 1.0,
            })
            .collect();
        r.identity.named_source_best = vec![1.0, 0.5];
        assert_eq!(compute(&r).identity, 19); // 15 + 0.75*5 = 18.75 → 19
        r.identity.named_source_best.clear();
        assert_eq!(compute(&r).identity, 15);
    }

    #[test]
    fn edits_intact_full_broken_halves() {
        let mut r = base();
        assert_eq!(compute(&r).edits, 20);
        r.edits = vec![EditCheck {
            reason: EditReason::Correction,
            link_intact: true,
        }];
        assert_eq!(compute(&r).edits, 20);
        r.edits.push(EditCheck {
            reason: EditReason::Update,
            link_intact: false,
        });
        assert_eq!(compute(&r).edits, 10);
    }

    #[test]
    fn edit_signals_reduce_edit_integrity() {
        let mut r = base();
        r.edit_signals = EditSignals {
            forks: 1,
            time_conflicts: 0,
            reference_violations: 0,
        };
        assert_eq!(compute(&r).edits, 15); // 0.75
        r.edit_signals.time_conflicts = 1;
        assert_eq!(compute(&r).edits, 11); // 0.5625 → 11.25
        r.edit_signals = EditSignals {
            reference_violations: 1,
            ..Default::default()
        };
        assert_eq!(compute(&r).edits, 10);
    }

    #[test]
    fn apple_tier_counts_only_when_verified() {
        let apple = |state| AppleCaptureCheck {
            state,
            platform: "iOS".into(),
            revocation_checked_at: Some(1),
            revocation_stale: false,
        };
        let mut m = media(Some(CaptureTier::AppleReference), false);
        m.manifest_present = false;
        m.manifest_verified = None;
        m.apple = Some(apple(AppleState::Verified));
        assert!(m.capture_verified());
        m.apple = Some(apple(AppleState::Unavailable));
        assert!(!m.capture_verified());
        m.apple = Some(apple(AppleState::Revoked { at: 5 }));
        assert!(!m.capture_verified());
    }

    #[test]
    fn citations_saturate_and_discount() {
        let mut r = base(); // 500 words → 2 claims
        let c = |self_citation, resolved| CitationCheck {
            kind: CitationKind::DirectPrimary,
            target_resolved: resolved,
            self_citation,
        };
        r.citations = vec![
            c(false, Some(true)),
            c(false, Some(true)),
            c(false, Some(true)),
        ];
        assert_eq!(compute(&r).citations, 20); // density 1.5
        r.citations = vec![c(true, Some(true)), c(false, Some(false))];
        assert_eq!(compute(&r).citations, 7); // (0.5+0.5)/2/1.5 = 0.333 → 6.67 → 7
    }
}
