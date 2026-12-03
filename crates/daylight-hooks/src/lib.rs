//! # daylight-hooks
//!
//! Platform hooks for Daylight's open verification toolkit
//! (`docs/DAYLIGHT_NORTH_STAR.md` §A11 item 5, ADR-0016, ADR-0017):
//!
//! - [`mastodon`]: a reply bot. Mention it on a post with images and it
//!   answers with one short line per image.
//! - [`bluesky`]: a labeler. It checks a post's images and publishes
//!   public atproto labels through `com.atproto.label.queryLabels` and
//!   `com.atproto.label.subscribeLabels`.
//!
//! Both run the same engine as the reader's Check screen and the browser
//! extension: [`daylight_verify::Engine`] with
//! [`daylight_c2pa::C2paAdapter`] (C2PA trust list bundled, ADR-0014) and,
//! optionally, a [`daylight_verify::claims::ClaimIndex`].
//!
//! ## What the hooks say
//!
//! The four engine verdicts, with "Unknown" refined into plain facts
//! ([`State`]). A detector hint never produces a label or a line of text.
//! Nothing here calls media "fake" or "true": no provenance means
//! *unknown*, and most platforms remove provenance data on upload.
//!
//! ## The key boundary (ADR-0017)
//!
//! The Bluesky labeler signs with a **classical secp256k1 key**, because
//! atproto requires one. That key:
//!
//! - signs **only** public atproto labels ([`bluesky::sign`]);
//! - is loaded **only** by the `daylight-bsky-labeler` binary;
//! - never signs, derives, wraps or is derived from a Daylight identity,
//!   record, claim or article. This crate does not depend on
//!   `daylight-identity`, `daylight-publish`, `daylight-storage`,
//!   `daylight-x0x` or `saorsa-pqc`, and `tests/boundary.rs` fails the
//!   build if it ever does, or if any other crate picks up `k256`.
//!
//! The claims a label mirrors stay PQC-signed in the claims registry. A
//! label is a public pointer to evidence anyone can re-check, not the
//! evidence itself.
//!
//! ## Privacy
//!
//! Both hooks are stateless: no user database, no profiles, no logs of
//! who asked about what. Replies and labels never quote or re-host media.

#![forbid(unsafe_code)]

pub mod bluesky;
pub mod fetch;
pub mod logging;
pub mod mastodon;
pub mod text;

use daylight_verify::claims::ClaimIndex;
use daylight_verify::fingerprint::Fingerprint;
use daylight_verify::{Engine, Finding, MediaInput, SourceClass, Verdict};
use serde::Serialize;

/// Largest media file either hook downloads or inspects, in bytes.
pub const MAX_MEDIA_BYTES: usize = 50 * 1024 * 1024;

/// What a surface shows for one piece of media: the engine verdict, with
/// "Unknown" refined into the plain facts ADR-0016 allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// A trusted capture signature is intact and nothing declares AI.
    VerifiedOrigin,
    /// The media, or signed claims about it, declare it generated or
    /// AI-edited.
    DeclaredAi,
    /// A trusted capture signature *and* a declared AI edit.
    Mixed,
    /// Unknown: a signature is intact but the signer is not on the
    /// trust list.
    SignedUnverified,
    /// Unknown: provenance data is present but does not validate.
    ProvenanceBroken,
    /// Unknown: the media declares itself non-generative artwork.
    DeclaredArtwork,
    /// Unknown: no provenance found. Not "fake"; unknown.
    NoProvenance,
}

impl State {
    /// Refine the engine verdict from its findings. Detector hints are
    /// ignored, so they can never change the state.
    pub fn from_findings(verdict: Verdict, findings: &[Finding]) -> Self {
        let has = |pred: fn(&Finding) -> bool| findings.iter().any(pred);
        match verdict {
            Verdict::VerifiedOrigin => State::VerifiedOrigin,
            Verdict::DeclaredAi => State::DeclaredAi,
            Verdict::Mixed => State::Mixed,
            Verdict::Unknown if has(|f| matches!(f, Finding::InvalidProvenance { .. })) => {
                State::ProvenanceBroken
            }
            Verdict::Unknown
                if has(|f| {
                    matches!(
                        f,
                        Finding::DeclaresAi {
                            class: SourceClass::NonGenerativeArtwork,
                            ..
                        }
                    )
                }) =>
            {
                State::DeclaredArtwork
            }
            Verdict::Unknown if has(|f| matches!(f, Finding::DeclaresOrigin { .. })) => {
                State::SignedUnverified
            }
            Verdict::Unknown => State::NoProvenance,
        }
    }

    /// Whether this is one of the "Unknown" refinements.
    pub fn is_unknown(self) -> bool {
        matches!(
            self,
            State::SignedUnverified
                | State::ProvenanceBroken
                | State::DeclaredArtwork
                | State::NoProvenance
        )
    }
}

/// The result of checking one piece of media.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MediaVerdict {
    /// The engine's four-state verdict.
    pub verdict: Verdict,
    /// The verdict refined for display.
    pub state: State,
    /// Every adapter's findings (detector hints included, for display
    /// only).
    pub findings: Vec<Finding>,
    /// Exact and perceptual fingerprints.
    pub fingerprint: Fingerprint,
}

impl MediaVerdict {
    /// The signer named by a verified or intact signature, if any.
    pub fn signer(&self) -> Option<&str> {
        self.findings.iter().find_map(|f| match f {
            Finding::VerifiedOrigin { detail, .. } => {
                Some(detail.strip_prefix("signed by ").unwrap_or(detail))
            }
            _ => None,
        })
    }

    /// Whether the declared-AI evidence comes only from signed claims
    /// (the registry), not from the media's own metadata.
    pub fn ai_only_from_claims(&self) -> bool {
        let mut any = false;
        for f in &self.findings {
            if let Finding::DeclaresAi { scheme, class, .. } = f {
                if *class == SourceClass::NonGenerativeArtwork {
                    continue;
                }
                if scheme != daylight_verify::claims::SCHEME {
                    return false;
                }
                any = true;
            }
        }
        any
    }
}

/// A claimant's weight in `0.0..=1.0` (from the caller's trust stack).
pub type WeightFn = Box<dyn Fn(&daylight_protocol::IdentityId) -> f32 + Send + Sync>;

/// Signed claims to consult, with the caller's weighting.
pub struct Claims {
    /// Claims the caller already verified.
    pub index: ClaimIndex,
    /// Claimant weight.
    pub weight: WeightFn,
    /// Combined weight a "generated" claim set needs to count.
    pub threshold: f32,
}

/// The engine plus optional claims. Cheap to build; hold one per hook.
pub struct Inspector {
    engine: Engine,
    claims: Option<Claims>,
}

impl Default for Inspector {
    /// IPTC source type + C2PA against the bundled C2PA trust list. No
    /// claims: registry shards don't exist yet (`docs/ARCHITECTURE.md`
    /// §7 S-49, S-37).
    fn default() -> Self {
        Self {
            engine: Engine::default().with(daylight_c2pa::C2paAdapter::default()),
            claims: None,
        }
    }
}

impl Inspector {
    /// Use this engine instead of the default one.
    pub fn with_engine(engine: Engine) -> Self {
        Self {
            engine,
            claims: None,
        }
    }

    /// Also consult signed claims.
    pub fn with_claims(mut self, claims: Claims) -> Self {
        self.claims = Some(claims);
        self
    }

    /// Check one piece of media. `mime` is sniffed from the bytes when
    /// not given. Pure and CPU-bound: call it from a blocking task.
    pub fn inspect(&self, bytes: &[u8], mime: Option<&str>) -> MediaVerdict {
        let mime = mime
            .filter(|m| !m.is_empty() && *m != "application/octet-stream")
            .or_else(|| daylight_c2pa::sniff_mime(bytes));
        let report = self.engine.inspect(MediaInput { bytes, mime });
        let mut findings = report.findings;
        if let Some(c) = &self.claims {
            findings.extend(
                c.index
                    .findings(&report.fingerprint, &*c.weight, c.threshold),
            );
        }
        let verdict = daylight_verify::verdict(&findings);
        MediaVerdict {
            verdict,
            state: State::from_findings(verdict, &findings),
            findings,
            fingerprint: report.fingerprint,
        }
    }
}

/// Check one piece of media with the default [`Inspector`].
pub fn inspect_media(bytes: &[u8], mime: Option<&str>) -> MediaVerdict {
    Inspector::default().inspect(bytes, mime)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AI_XMP: &[u8] = b"<x:xmpmeta>Iptc4xmpExt:DigitalSourceType=\"http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia\"</x:xmpmeta>";

    #[test]
    fn plain_bytes_have_no_provenance() {
        let v = inspect_media(b"no metadata here", None);
        assert_eq!(
            (v.verdict, v.state),
            (Verdict::Unknown, State::NoProvenance)
        );
        assert!(v.state.is_unknown());
    }

    #[test]
    fn declared_ai_from_metadata() {
        let v = inspect_media(AI_XMP, None);
        assert_eq!(v.state, State::DeclaredAi);
        assert!(!v.ai_only_from_claims());
    }

    /// c2pa-rs's signed sample: an intact signature from a test
    /// certificate that is not on the C2PA trust list.
    const SIGNED: &[u8] =
        include_bytes!("../../daylight-c2pa/tests/fixtures/c2pa-signed-sample.jpg");

    #[test]
    fn real_c2pa_file_is_signed_unverified_and_tampering_breaks_it() {
        let v = inspect_media(SIGNED, None);
        assert_eq!(v.state, State::SignedUnverified, "{:?}", v.findings);
        assert_eq!(v.verdict, Verdict::Unknown);

        let mut tampered = SIGNED.to_vec();
        let i = tampered.len() - 100;
        tampered[i] ^= 0xff;
        let v = inspect_media(&tampered, Some("image/jpeg"));
        assert_eq!(v.state, State::ProvenanceBroken);
    }

    #[test]
    fn signed_claims_can_declare_ai() {
        use daylight_protocol::{
            ClaimAssertion, ContentClaim, ContentHash, GeneratedClass, IdentityId,
            CONTENT_CLAIM_VERSION,
        };
        let bytes = b"re-shared copy with no metadata";
        let claim = ContentClaim {
            v: CONTENT_CLAIM_VERSION,
            claimant: IdentityId::from_bytes([7; 32]),
            subject: (&Fingerprint::of(bytes)).into(),
            assertion: ClaimAssertion::Generated {
                class: GeneratedClass::Generated,
            },
            evidence: vec![],
            issued_at: 1,
        };
        let hash = ContentHash::of(b"claim record");
        let inspector = Inspector::default().with_claims(Claims {
            index: ClaimIndex::new([(hash, claim)]),
            weight: Box::new(|_| 1.0),
            threshold: 1.0,
        });
        let v = inspector.inspect(bytes, None);
        assert_eq!(v.state, State::DeclaredAi);
        assert!(v.ai_only_from_claims());
        assert!(crate::text::line(&v).contains("signed claims"));
        // Without claims the same bytes are simply unknown.
        assert_eq!(inspect_media(bytes, None).state, State::NoProvenance);
    }

    #[test]
    fn refinements_of_unknown() {
        let broken = Finding::InvalidProvenance {
            scheme: "c2pa".into(),
            detail: "x".into(),
        };
        let signed = Finding::DeclaresOrigin {
            scheme: "c2pa".into(),
            detail: "x".into(),
        };
        let hint = Finding::DetectorHint {
            detector: "d".into(),
            probability: 0.99,
            detail: String::new(),
        };
        let s = |f: &[Finding]| State::from_findings(daylight_verify::verdict(f), f);
        assert_eq!(s(std::slice::from_ref(&broken)), State::ProvenanceBroken);
        assert_eq!(s(std::slice::from_ref(&signed)), State::SignedUnverified);
        assert_eq!(s(&[signed, broken]), State::ProvenanceBroken);
        assert_eq!(s(&[hint]), State::NoProvenance, "hints never label");
    }

    #[test]
    fn signer_is_read_from_verified_origin() {
        let v = MediaVerdict {
            verdict: Verdict::VerifiedOrigin,
            state: State::VerifiedOrigin,
            findings: vec![Finding::VerifiedOrigin {
                scheme: "c2pa".into(),
                detail: "signed by Example Camera Co".into(),
            }],
            fingerprint: Fingerprint::of(b""),
        };
        assert_eq!(v.signer(), Some("Example Camera Co"));
    }
}
