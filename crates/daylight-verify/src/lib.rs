//! # daylight-verify
//!
//! The open verification engine behind Daylight's ingest policy, the
//! reader, the browser extension, and anyone else who embeds it
//! (`docs/DAYLIGHT_NORTH_STAR.md` §A10, §A11).
//!
//! ## Three kinds of evidence, never mixed up
//!
//! | Strength | Kind | Example |
//! |---|---|---|
//! | Strong | Verified origin | A validly signed C2PA capture chain; an Apple Reference Image; a signed Daylight article |
//! | Reliable when present | Declared AI | C2PA / IPTC "trained algorithmic media"; a generator watermark |
//! | Weak | Detector hint | A statistical classifier's guess |
//!
//! Absence of a declaration proves nothing: metadata and most watermarks
//! are stripped by screenshots and re-encoding. So the engine's output
//! is one of four states ([`Verdict`]), and a detector hint alone can
//! never produce "Declared AI".
//!
//! ## Adapters
//!
//! Every provenance or disclosure scheme is an [`Adapter`]. Supporting a
//! new platform's scheme means adding an adapter; nothing else changes.
//! Adapters that need native code or network access (full C2PA
//! signature validation in `daylight-c2pa`, Apple's APIs, identity
//! checks) live outside this crate and plug in through the same trait.

#![forbid(unsafe_code)]

pub mod claims;
pub mod fingerprint;
pub mod source_type;

use serde::{Deserialize, Serialize};

pub use source_type::{DigitalSourceType, SourceClass};

/// Media handed to the engine. Bytes only; the engine never fetches.
#[derive(Debug, Clone, Copy)]
pub struct MediaInput<'a> {
    /// The file's bytes.
    pub bytes: &'a [u8],
    /// MIME type if known (`image/jpeg`, `video/mp4`, ...).
    pub mime: Option<&'a str>,
}

/// How much a finding can be trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Strength {
    /// Statistical guess. Shown with its uncertainty; never decisive.
    Hint,
    /// A declaration found in the media or a signed third-party claim.
    Declared,
    /// Cryptographically verified.
    Verified,
}

/// One thing an adapter found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Finding {
    /// Verified human capture or authorship chain.
    VerifiedOrigin {
        /// Adapter that produced the finding.
        scheme: String,
        /// Plain-language detail (signer, device).
        detail: String,
    },
    /// The media declares itself generated or AI-edited.
    DeclaresAi {
        /// Adapter that produced the finding.
        scheme: String,
        /// What kind of synthetic content is declared.
        class: SourceClass,
        /// How much the declaration can be trusted.
        strength: Strength,
        /// The declared source-type code or other detail.
        detail: String,
    },
    /// The media declares a non-AI origin (e.g. IPTC `digitalCapture`)
    /// without a verified signature. Informational only.
    DeclaresOrigin {
        /// Adapter that produced the finding.
        scheme: String,
        /// Plain-language detail.
        detail: String,
    },
    /// A provenance record exists but failed validation.
    InvalidProvenance {
        /// Adapter that produced the finding.
        scheme: String,
        /// Validation failure codes or reason.
        detail: String,
    },
    /// A statistical detector's estimate that the media is generated.
    DetectorHint {
        /// Detector name and version.
        detector: String,
        /// 0.0..=1.0, as calibrated by the detector's published tests.
        probability: f32,
        /// Plain-language detail.
        detail: String,
    },
}

/// The engine's summary for one piece of media.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Verified origin and nothing declaring AI.
    VerifiedOrigin,
    /// Declared or signed-claimed as generated / AI-edited.
    DeclaredAi,
    /// Provenance is present but conflicting (verified origin *and* an
    /// AI declaration, e.g. an AI edit on a real capture). Shown with
    /// both facts.
    Mixed,
    /// No usable provenance. Not "fake" — unknown.
    Unknown,
}

/// Summarize findings. Detector hints never change the verdict.
pub fn verdict(findings: &[Finding]) -> Verdict {
    let origin = findings
        .iter()
        .any(|f| matches!(f, Finding::VerifiedOrigin { .. }));
    let ai = findings.iter().any(|f| {
        matches!(
            f,
            Finding::DeclaresAi {
                class: SourceClass::Generated | SourceClass::AiComposite | SourceClass::Synthetic,
                ..
            }
        )
    });
    match (origin, ai) {
        (true, true) => Verdict::Mixed,
        (true, false) => Verdict::VerifiedOrigin,
        (false, true) => Verdict::DeclaredAi,
        (false, false) => Verdict::Unknown,
    }
}

/// A provenance or disclosure scheme.
pub trait Adapter: Send + Sync {
    /// Stable identifier, e.g. `iptc-digital-source-type`.
    fn name(&self) -> &'static str;
    /// Everything this scheme can say about the media. Empty when the
    /// scheme has nothing to report.
    fn inspect(&self, media: MediaInput<'_>) -> Vec<Finding>;
}

/// Runs every registered adapter over a piece of media.
pub struct Engine {
    adapters: Vec<Box<dyn Adapter>>,
}

impl Default for Engine {
    /// The built-in, pure-Rust adapters.
    fn default() -> Self {
        Self {
            adapters: vec![Box::new(source_type::SourceTypeScanner)],
        }
    }
}

impl Engine {
    /// An engine with no adapters.
    pub fn empty() -> Self {
        Self { adapters: vec![] }
    }

    /// Add an adapter.
    pub fn with(mut self, adapter: impl Adapter + 'static) -> Self {
        self.adapters.push(Box::new(adapter));
        self
    }

    /// Names of the registered adapters, in run order.
    pub fn adapter_names(&self) -> Vec<&'static str> {
        self.adapters.iter().map(|a| a.name()).collect()
    }

    /// Run every adapter and summarize.
    pub fn inspect(&self, media: MediaInput<'_>) -> Report {
        let findings: Vec<Finding> = self
            .adapters
            .iter()
            .flat_map(|a| a.inspect(media))
            .collect();
        Report {
            verdict: verdict(&findings),
            findings,
            fingerprint: fingerprint::Fingerprint::of(media.bytes),
        }
    }
}

/// Everything the engine knows about one piece of media.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    /// The four-state summary.
    pub verdict: Verdict,
    /// Every adapter's findings.
    pub findings: Vec<Finding>,
    /// Registry keys for this media.
    pub fingerprint: fingerprint::Fingerprint,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declares(class: SourceClass) -> Finding {
        Finding::DeclaresAi {
            scheme: "t".into(),
            class,
            strength: Strength::Declared,
            detail: String::new(),
        }
    }

    #[test]
    fn verdict_states() {
        let origin = Finding::VerifiedOrigin {
            scheme: "c2pa".into(),
            detail: String::new(),
        };
        assert_eq!(verdict(&[]), Verdict::Unknown);
        assert_eq!(
            verdict(std::slice::from_ref(&origin)),
            Verdict::VerifiedOrigin
        );
        assert_eq!(
            verdict(&[declares(SourceClass::Generated)]),
            Verdict::DeclaredAi
        );
        assert_eq!(
            verdict(&[origin, declares(SourceClass::AiComposite)]),
            Verdict::Mixed
        );
    }

    #[test]
    fn detector_hints_never_change_the_verdict() {
        let hint = Finding::DetectorHint {
            detector: "x".into(),
            probability: 0.99,
            detail: String::new(),
        };
        assert_eq!(verdict(&[hint]), Verdict::Unknown);
    }

    #[test]
    fn engine_runs_registered_adapters() {
        let bytes = b"<x:xmpmeta>Iptc4xmpExt:DigitalSourceType=\"http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia\"</x:xmpmeta>";
        let report = Engine::default().inspect(MediaInput { bytes, mime: None });
        assert_eq!(report.verdict, Verdict::DeclaredAi);
        assert_eq!(
            Engine::default().adapter_names(),
            ["iptc-digital-source-type"]
        );
    }
}
