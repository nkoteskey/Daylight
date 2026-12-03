//! "Check an image" (ADR-0016): run the open verification engine over a
//! file the reader picked. Nothing is uploaded or stored; the check runs
//! on this device.

use daylight_verify::{Engine, Finding, MediaInput, SourceClass, Verdict};

use crate::error::Result;
use crate::wire::MediaCheckView;
use crate::AppCore;

/// Largest file checked, in bytes.
pub const MAX_CHECK_BYTES: usize = 50 * 1024 * 1024;

impl AppCore {
    /// Check one media file: C2PA (against the bundled C2PA trust list,
    /// ADR-0014), IPTC digital source type, and fingerprints. Returns the
    /// label a reader sees, the evidence behind it, and whether Daylight
    /// would accept the file as evidence (ADR-0015).
    pub async fn check_media(
        &self,
        bytes: Vec<u8>,
        mime: Option<String>,
    ) -> Result<MediaCheckView> {
        if bytes.is_empty() {
            return Err(crate::error::CoreError::Invalid("the file is empty".into()));
        }
        if bytes.len() > MAX_CHECK_BYTES {
            return Err(crate::error::CoreError::Invalid(
                "the file is larger than 50 MB".into(),
            ));
        }
        let mut report = tokio::task::spawn_blocking(move || {
            engine().inspect(MediaInput {
                bytes: &bytes,
                mime: mime.as_deref(),
            })
        })
        .await
        .map_err(|e| crate::error::CoreError::Invalid(format!("check failed: {e}")))?;
        // Signed registry claims held on this device (ADR-0016). Looked
        // up locally; nothing about this file leaves the device.
        let (claims, findings) = self.claims_about(&report.fingerprint).await;
        report.findings.extend(findings);
        report.verdict = daylight_verify::verdict(&report.findings);
        let mut v = view_of(report);
        v.claims = claims;
        Ok(v)
    }
}

/// The engine with every adapter that runs without network access.
pub fn engine() -> Engine {
    Engine::default().with(daylight_c2pa::C2paAdapter::default())
}

#[cfg(test)]
fn view(bytes: &[u8], mime: Option<&str>) -> MediaCheckView {
    view_of(engine().inspect(MediaInput { bytes, mime }))
}

fn view_of(report: daylight_verify::Report) -> MediaCheckView {
    let has = |pred: fn(&Finding) -> bool| report.findings.iter().any(pred);
    let state = match report.verdict {
        Verdict::VerifiedOrigin => "verified_origin",
        Verdict::DeclaredAi => "declared_ai",
        Verdict::Mixed => "mixed",
        Verdict::Unknown if has(|f| matches!(f, Finding::InvalidProvenance { .. })) => "broken",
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
            "artwork"
        }
        Verdict::Unknown if has(|f| matches!(f, Finding::DeclaresOrigin { .. })) => "unverified",
        Verdict::Unknown => "unknown",
    };
    let label = match state {
        "verified_origin" => "Signed by a known camera or app",
        "declared_ai" => "The file says AI made it",
        "mixed" => "Camera capture, then an AI edit",
        "unverified" => "Signed, but not by a known signer",
        "broken" => "Its record does not match the file",
        "artwork" => "The file says it is artwork, not AI",
        _ => "No record of how it was made",
    };
    let mut refusals = Vec::new();
    let mut illustration_only = false;
    let evidence = report
        .findings
        .iter()
        .map(|f| match f {
            Finding::VerifiedOrigin { scheme, detail } => format!("{scheme}: {detail}"),
            Finding::DeclaresAi {
                scheme,
                class,
                detail,
                ..
            } => {
                match class {
                    SourceClass::NonGenerativeArtwork => illustration_only = true,
                    // Claims are attributed statements about the file,
                    // not declarations in it; shown, never an ingest
                    // refusal on their own.
                    _ if scheme == daylight_verify::claims::SCHEME => {}
                    _ => refusals.push(format!("the file says AI made or edited it ({detail})")),
                }
                if scheme == daylight_verify::claims::SCHEME {
                    format!("others say AI made it ({detail})")
                } else {
                    format!("{scheme}: declares {detail}")
                }
            }
            Finding::DeclaresOrigin { scheme, detail } => format!("{scheme}: {detail}"),
            Finding::InvalidProvenance { scheme, detail } => {
                format!("{scheme}: a record is there but does not match the file ({detail})")
            }
            Finding::DetectorHint {
                detector,
                probability,
                ..
            } => format!(
                "{detector}: guesses {:.0}% likely made by AI (a guess, not evidence)",
                probability * 100.0
            ),
        })
        .collect();
    MediaCheckView {
        claims: Default::default(),
        verdict: match report.verdict {
            Verdict::VerifiedOrigin => "verified_origin",
            Verdict::DeclaredAi => "declared_ai",
            Verdict::Mixed => "mixed",
            Verdict::Unknown => "unknown",
        }
        .into(),
        state: state.into(),
        label: label.into(),
        evidence,
        accepted_as_evidence: refusals.is_empty() && !illustration_only,
        illustration_only: refusals.is_empty() && illustration_only,
        policy_reasons: refusals,
        blake3: report.fingerprint.blake3,
        pdq: report.fingerprint.pdq,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared_ai_is_labelled_and_refused() {
        let v = view(
            b"<x:xmpmeta>http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia</x:xmpmeta>",
            None,
        );
        assert_eq!(
            (v.state.as_str(), v.label.as_str()),
            ("declared_ai", "The file says AI made it")
        );
        assert!(!v.accepted_as_evidence);
        assert!(v.policy_reasons[0].contains("trainedAlgorithmicMedia"));
    }

    #[test]
    fn artwork_is_illustration_only() {
        let v = view(
            b"http://cv.iptc.org/newscodes/digitalsourcetype/digitalArt",
            None,
        );
        assert!(!v.accepted_as_evidence && v.illustration_only);
        assert_eq!(v.state, "artwork");
    }

    #[test]
    fn plain_bytes_have_no_provenance() {
        let v = view(b"no metadata", None);
        assert_eq!(v.state, "unknown");
        assert!(v.accepted_as_evidence);
        assert_eq!(v.blake3.len(), 64);
    }
}
