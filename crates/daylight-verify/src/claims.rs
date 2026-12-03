//! The signed claims registry (ADR-0016, `DAYLIGHT_NORTH_STAR.md` §A11).
//!
//! Anyone with a Daylight identity can sign a
//! [`ContentClaim`](daylight_protocol::ContentClaim) about media anywhere
//! on the internet: "this is generated", "this is an authentic capture",
//! or "I dispute that claim". Claims are keyed by fingerprint, so
//! re-encoded copies still match. Readers look claims up locally in a
//! downloaded shard; nobody asks a server about a specific item.
//!
//! Rules that keep claims from becoming a weapon:
//! - A claim is an attributed statement, never an anonymous verdict.
//! - Weight comes from the claimant's attestation stack
//!   (`daylight-trust`), supplied by the caller as a function.
//! - Verified provenance outranks claims: a "generated" claim on media
//!   with a verified capture chain yields [`crate::Verdict::Mixed`],
//!   shown with both facts, never a silent downgrade.
//! - A disputed claim carries no weight. Disputes are shown, not
//!   resolved, and nothing is taken down.
//!
//! Shard distribution is not built yet: the index holds only claims the
//! caller already has (`docs/ARCHITECTURE.md` §7, S-37).
//!
//! This module never checks signatures: callers build a [`ClaimIndex`]
//! from claims `daylight_publish::discourse::verify_content_claim` (or
//! an equivalent verifier) already accepted.

use std::collections::BTreeSet;

use daylight_protocol::{
    ClaimAssertion, ContentClaim, ContentFingerprint, ContentHash, GeneratedClass, IdentityId,
};
use serde::Serialize;

use crate::fingerprint::Fingerprint;
use crate::{Finding, SourceClass, Strength};

/// Adapter name the registry's findings carry.
pub const SCHEME: &str = "daylight-claims";

impl From<&ContentFingerprint> for Fingerprint {
    fn from(fp: &ContentFingerprint) -> Self {
        Fingerprint {
            blake3: fp.blake3.clone(),
            pdq: fp.pdq.clone(),
        }
    }
}

impl From<&Fingerprint> for ContentFingerprint {
    fn from(fp: &Fingerprint) -> Self {
        ContentFingerprint {
            blake3: fp.blake3.clone(),
            pdq: fp.pdq.clone(),
        }
    }
}

impl From<GeneratedClass> for SourceClass {
    fn from(c: GeneratedClass) -> Self {
        match c {
            GeneratedClass::Generated => SourceClass::Generated,
            GeneratedClass::AiComposite => SourceClass::AiComposite,
            GeneratedClass::Synthetic => SourceClass::Synthetic,
        }
    }
}

/// Claims about one piece of media, weighed.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ClaimSummary {
    /// Sum of weights of undisputed "generated" claims.
    pub generated_weight: f32,
    /// Sum of weights of undisputed "authentic capture" claims.
    pub authentic_weight: f32,
    /// Matching claims that at least one dispute targets.
    pub disputed: Vec<ContentHash>,
    /// Every matching claim, for display.
    pub claims: Vec<ContentHash>,
}

/// An in-memory index over verified claims.
#[derive(Debug, Default, Clone)]
pub struct ClaimIndex {
    claims: Vec<(ContentHash, ContentClaim)>,
    disputed: BTreeSet<ContentHash>,
}

impl ClaimIndex {
    /// Build from claims the caller already verified, each with the
    /// content hash of its signed record.
    pub fn new(verified: impl IntoIterator<Item = (ContentHash, ContentClaim)>) -> Self {
        let claims: Vec<_> = verified.into_iter().collect();
        let disputed = claims
            .iter()
            .filter_map(|(_, c)| match &c.assertion {
                ClaimAssertion::Dispute { claim } => Some(claim.hash),
                _ => None,
            })
            .collect();
        Self { claims, disputed }
    }

    /// Number of claims.
    pub fn len(&self) -> usize {
        self.claims.len()
    }

    /// No claims.
    pub fn is_empty(&self) -> bool {
        self.claims.is_empty()
    }

    /// Claims whose subject matches `fp`, exactly or perceptually.
    pub fn lookup<'a>(
        &'a self,
        fp: &'a Fingerprint,
    ) -> impl Iterator<Item = &'a (ContentHash, ContentClaim)> + 'a {
        self.claims
            .iter()
            .filter(move |(_, c)| Fingerprint::from(&c.subject).matches(fp))
    }

    /// Whether any dispute targets this claim.
    pub fn is_disputed(&self, claim: &ContentHash) -> bool {
        self.disputed.contains(claim)
    }

    /// Weigh the claims about `fp`. `weight(claimant)` returns the
    /// claimant's weight in `0.0..=1.0`; values outside are clamped.
    pub fn summarize(&self, fp: &Fingerprint, weight: &dyn Fn(&IdentityId) -> f32) -> ClaimSummary {
        let mut s = ClaimSummary::default();
        for (hash, c) in self.lookup(fp) {
            s.claims.push(*hash);
            if self.is_disputed(hash) {
                s.disputed.push(*hash);
                continue;
            }
            let w = weight(&c.claimant).clamp(0.0, 1.0);
            match c.assertion {
                ClaimAssertion::Generated { .. } => s.generated_weight += w,
                ClaimAssertion::AuthenticCapture => s.authentic_weight += w,
                ClaimAssertion::Dispute { .. } => {}
            }
        }
        s
    }

    /// Findings for the engine: undisputed "generated" claims whose
    /// combined weight reaches `threshold` become one declared-AI
    /// finding. Claims never produce a verified origin; only signatures
    /// over the media do.
    pub fn findings(
        &self,
        fp: &Fingerprint,
        weight: &dyn Fn(&IdentityId) -> f32,
        threshold: f32,
    ) -> Vec<Finding> {
        let summary = self.summarize(fp, weight);
        if summary.generated_weight <= 0.0 || summary.generated_weight < threshold {
            return vec![];
        }
        let class = self
            .lookup(fp)
            .find_map(|(hash, c)| match c.assertion {
                ClaimAssertion::Generated { class } if !self.is_disputed(hash) => Some(class),
                _ => None,
            })
            .map_or(SourceClass::Generated, SourceClass::from);
        vec![Finding::DeclaresAi {
            scheme: SCHEME.into(),
            class,
            strength: Strength::Declared,
            detail: format!(
                "{} signed {}, combined weight {:.2}",
                summary.claims.len(),
                if summary.claims.len() == 1 {
                    "claim"
                } else {
                    "claims"
                },
                summary.generated_weight
            ),
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use daylight_protocol::{ClaimEvidence, ContentRef, CONTENT_CLAIM_VERSION};

    fn id(b: u8) -> IdentityId {
        IdentityId::from_bytes([b; 32])
    }

    fn claim(
        subject: &[u8],
        assertion: ClaimAssertion,
        claimant: u8,
    ) -> (ContentHash, ContentClaim) {
        let c = ContentClaim {
            v: CONTENT_CLAIM_VERSION,
            claimant: id(claimant),
            subject: (&Fingerprint::of(subject)).into(),
            assertion,
            evidence: vec![ClaimEvidence {
                description: "generator watermark found".into(),
                content: None,
            }],
            issued_at: 1,
        };
        let hash = ContentHash::of(&serde_json::to_vec(&c).unwrap());
        (hash, c)
    }

    fn generated() -> ClaimAssertion {
        ClaimAssertion::Generated {
            class: GeneratedClass::AiComposite,
        }
    }

    fn full(_: &IdentityId) -> f32 {
        1.0
    }

    #[test]
    fn weighs_matching_claims_by_claimant() {
        let a = claim(b"img", generated(), 1);
        let b = claim(b"img", ClaimAssertion::AuthenticCapture, 2);
        let other = claim(b"other", generated(), 3);
        let index = ClaimIndex::new([a, b, other]);
        let fp = Fingerprint::of(b"img");
        let half_for_1 = |who: &IdentityId| if *who == id(1) { 0.5 } else { 2.0 };
        let s = index.summarize(&fp, &half_for_1);
        assert_eq!(s.claims.len(), 2);
        assert_eq!(s.generated_weight, 0.5);
        assert_eq!(s.authentic_weight, 1.0, "clamped to 1.0");
    }

    #[test]
    fn disputed_claims_carry_no_weight() {
        let a = claim(b"img", generated(), 1);
        let dispute = claim(
            b"img",
            ClaimAssertion::Dispute {
                claim: ContentRef::local(a.0),
            },
            2,
        );
        let index = ClaimIndex::new([a.clone(), dispute]);
        let fp = Fingerprint::of(b"img");
        let s = index.summarize(&fp, &full);
        assert_eq!(s.generated_weight, 0.0);
        assert_eq!(s.disputed, [a.0]);
        assert!(index.findings(&fp, &full, 0.5).is_empty());
    }

    #[test]
    fn findings_need_the_threshold_and_never_verify_origin() {
        let index = ClaimIndex::new([claim(b"img", generated(), 1)]);
        let fp = Fingerprint::of(b"img");
        assert!(index.findings(&fp, &full, 1.5).is_empty());
        let f = index.findings(&fp, &full, 1.0);
        assert!(matches!(
            &f[..],
            [Finding::DeclaresAi {
                class: SourceClass::AiComposite,
                strength: Strength::Declared,
                ..
            }]
        ));
        assert!(index.findings(&fp, &|_| 0.0, 0.0).is_empty(), "zero weight");
    }
}
