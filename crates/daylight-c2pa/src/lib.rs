//! # daylight-c2pa
//!
//! C2PA manifest read/verify for capture provenance and AI disclosure.
//! Wraps `c2pa-rs` upstream; never reimplements C2PA primitives.
//!
//! Phases: D-3 (C2PA ingest pipeline) and the §A11 verification
//! toolkit, where [`C2paAdapter`] is the C2PA plug-in for
//! `daylight-verify`'s engine.
//!
//! ## What a report means
//!
//! | Manifest state | Meaning | Engine finding |
//! |---|---|---|
//! | none | No C2PA data (or it was stripped) | nothing |
//! | `Invalid` | Present but broken or tampered | `InvalidProvenance` |
//! | `Valid` | Signature intact, signer not on the trust list | `DeclaresOrigin` (anyone can self-sign) |
//! | `Trusted` | Signature intact, signer chains to a trust anchor | `VerifiedOrigin`, unless the manifest declares fully generated content |
//!
//! A trusted signature on generated content proves which tool made it,
//! not that anyone captured it, so it yields a verified `DeclaresAi`
//! and no `VerifiedOrigin`. A trusted capture with AI edits yields both
//! (the engine's `Mixed` verdict).
//!
//! [`C2paInspector::default`] trusts the C2PA conformance trust list
//! bundled in `trust/` (see `trust/README.md` for source and refresh).
//! Digital-source-type declarations anywhere in the manifest store
//! (including ingredients) become `DeclaresAi` findings, whatever the
//! signature state: an AI declaration is honored even when unsigned.
//!
//! ## Non-negotiables
//!
//! - Use the C2PA standard's verification chain end-to-end. No
//!   partial-verify shortcuts.
//! - No network access: remote manifests are not fetched.
//! - Media items without manifests are not rejected — they contribute
//!   0.0 to the Capture pillar but the article still publishes.

#![forbid(unsafe_code)]

use std::io::Cursor;

use daylight_verify::source_type::{scan, DigitalSourceType};
use daylight_verify::{Adapter, Finding, MediaInput, SourceClass, Strength};
use thiserror::Error;

/// Errors from reading a C2PA manifest store.
#[derive(Debug, Error)]
pub enum C2paError {
    /// The C2PA SDK failed to read the file.
    #[error("c2pa: {0}")]
    C2pa(#[from] c2pa::Error),
    /// The SDK settings (trust anchors) were rejected.
    #[error("settings: {0}")]
    Settings(String),
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, C2paError>;

/// Validation state of a manifest store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManifestState {
    /// Present but broken or tampered.
    Invalid,
    /// Signature intact; signer not on the trust list.
    Valid,
    /// Signature intact; signer chains to a trust anchor.
    Trusted,
}

/// What C2PA says about one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2paReport {
    /// `None` when the file carries no C2PA manifest.
    pub state: Option<ManifestState>,
    /// Signing certificate issuer of the active manifest.
    pub issuer: Option<String>,
    /// Software that produced the active manifest.
    pub claim_generator: Option<String>,
    /// Every digital source type declared anywhere in the store.
    pub source_types: Vec<DigitalSourceType>,
    /// Validation failure codes, for display.
    pub failures: Vec<String>,
}

/// The C2PA conformance trust list, bundled at build time.
pub const C2PA_TRUST_LIST_PEM: &str = include_str!("../trust/C2PA-TRUST-LIST.pem");

/// Inspects files against a set of trust anchors (PEM). Without
/// anchors, intact signatures report `Valid`, never `Trusted`.
#[derive(Debug, Clone)]
pub struct C2paInspector {
    trust_anchors_pem: Option<String>,
}

impl Default for C2paInspector {
    /// Trusts the bundled C2PA conformance trust list.
    fn default() -> Self {
        Self::with_trust_anchors(C2PA_TRUST_LIST_PEM)
    }
}

impl C2paInspector {
    /// No trust anchors at all: nothing can be `Trusted`.
    pub fn untrusting() -> Self {
        Self {
            trust_anchors_pem: None,
        }
    }

    /// Trust these root certificates (e.g. the C2PA trust list, camera
    /// makers' roots, Apple's roots once published).
    pub fn with_trust_anchors(pem: impl Into<String>) -> Self {
        Self {
            trust_anchors_pem: Some(pem.into()),
        }
    }

    fn context(&self) -> Result<c2pa::Context> {
        let mut settings = serde_json::json!({
            "verify": { "remote_manifest_fetch": false }
        });
        if let Some(pem) = &self.trust_anchors_pem {
            settings["trust"] = serde_json::json!({ "trust_anchors": pem });
        }
        c2pa::Context::new()
            .with_settings(settings.to_string().as_str())
            .map_err(|e| C2paError::Settings(e.to_string()))
    }

    /// Read and validate the C2PA manifest store embedded in `bytes`.
    pub fn inspect(&self, bytes: &[u8], mime: &str) -> Result<C2paReport> {
        self.read(bytes, mime, None)
    }

    /// Validate a manifest stored separately from the media (a sidecar,
    /// as `MediaItem.c2pa_manifest` stores it) against the media bytes.
    pub fn inspect_with_manifest(
        &self,
        media: &[u8],
        manifest: &[u8],
        mime: &str,
    ) -> Result<C2paReport> {
        self.read(media, mime, Some(manifest))
    }

    fn read(&self, bytes: &[u8], mime: &str, sidecar: Option<&[u8]>) -> Result<C2paReport> {
        let reader = c2pa::Reader::from_context(self.context()?);
        let read = match sidecar {
            None => reader.with_stream(mime, Cursor::new(bytes)),
            Some(m) => reader.with_manifest_data_and_stream(m, mime, Cursor::new(bytes)),
        };
        let reader = match read {
            Ok(r) => r,
            // No manifest, or a format that can't carry one.
            Err(c2pa::Error::JumbfNotFound)
            | Err(c2pa::Error::ProvenanceMissing)
            | Err(c2pa::Error::UnsupportedType) => {
                return Ok(C2paReport {
                    state: None,
                    issuer: None,
                    claim_generator: None,
                    source_types: vec![],
                    failures: vec![],
                })
            }
            Err(e) => return Err(e.into()),
        };

        let state = Some(match reader.validation_state() {
            c2pa::ValidationState::Invalid => ManifestState::Invalid,
            c2pa::ValidationState::Valid => ManifestState::Valid,
            c2pa::ValidationState::Trusted => ManifestState::Trusted,
        });
        let active = reader.active_manifest();
        let failures = reader
            .validation_results()
            .map(|r| {
                r.active_manifest()
                    .map(|m| m.failure().iter().map(|s| s.code().to_string()).collect())
                    .unwrap_or_default()
            })
            .unwrap_or_default();

        Ok(C2paReport {
            state,
            issuer: active.and_then(|m| m.issuer()),
            claim_generator: active.and_then(|m| m.claim_generator().map(str::to_string)),
            source_types: scan(reader.json().as_bytes()),
            failures,
        })
    }
}

/// Capture tiers C2PA can establish (ADR-0014). Apple Reference Image,
/// tier 1, is verified elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum C2paTier {
    /// Tier 2: trusted signature declaring a camera or phone capture.
    Capture,
    /// Tier 3: trusted signature from editing or other software.
    Software,
}

impl C2paReport {
    /// The manifest declares fully generated, AI-composite or synthetic
    /// content.
    pub fn declares_generated(&self) -> bool {
        self.source_types.iter().any(|t| {
            matches!(
                t.class(),
                SourceClass::Generated | SourceClass::AiComposite | SourceClass::Synthetic
            )
        })
    }

    /// Capture tier (ADR-0014): a trusted signature that declares a
    /// camera or phone capture is tier 2; any other trusted signature is
    /// tier 3. Untrusted, invalid, absent, or generated: no tier.
    ///
    /// Provisional heuristic (`docs/ARCHITECTURE.md` S-36): C2PA
    /// certificates don't say whether the signer is capture hardware, so
    /// the declared source type stands in for it.
    pub fn tier(&self) -> Option<C2paTier> {
        if self.state != Some(ManifestState::Trusted) || self.declares_generated() {
            return None;
        }
        let captured = self
            .source_types
            .iter()
            .any(|t| t.class() == SourceClass::Captured);
        Some(if captured {
            C2paTier::Capture
        } else {
            C2paTier::Software
        })
    }
}

/// Guess a media MIME type from the file header, for callers that only
/// have bytes. `None` for formats C2PA can't carry or that aren't
/// recognized.
pub fn sniff_mime(bytes: &[u8]) -> Option<&'static str> {
    let b = bytes;
    if b.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else if b.starts_with(b"GIF8") {
        Some("image/gif")
    } else if b.starts_with(b"II*\0") || b.starts_with(b"MM\0*") {
        Some("image/tiff")
    } else if b.len() >= 12 && &b[4..8] == b"ftyp" {
        let brand = &b[8..12];
        Some(match brand {
            b"heic" | b"heix" | b"mif1" | b"msf1" => "image/heic",
            b"avif" => "image/avif",
            b"qt  " => "video/quicktime",
            _ => "video/mp4",
        })
    } else if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WAVE" {
        Some("audio/wav")
    } else if b.starts_with(b"ID3") || b.starts_with(&[0xff, 0xfb]) {
        Some("audio/mpeg")
    } else if b.starts_with(b"%PDF") {
        Some("application/pdf")
    } else {
        None
    }
}

#[cfg(feature = "publish")]
mod publish_hook;
#[cfg(feature = "publish")]
pub use publish_hook::C2paRsVerifier;

#[cfg(feature = "accountability")]
mod accountability_hook;
#[cfg(feature = "accountability")]
pub use accountability_hook::C2paIntegrityCheck;

/// C2PA plug-in for the `daylight-verify` engine.
#[derive(Debug, Clone, Default)]
pub struct C2paAdapter {
    inspector: C2paInspector,
}

impl C2paAdapter {
    /// An adapter using this inspector's trust anchors.
    pub fn new(inspector: C2paInspector) -> Self {
        Self { inspector }
    }
}

impl Adapter for C2paAdapter {
    fn name(&self) -> &'static str {
        "c2pa"
    }

    fn inspect(&self, media: MediaInput<'_>) -> Vec<Finding> {
        let mime = media.mime.unwrap_or("image/jpeg");
        let report = match self.inspector.inspect(media.bytes, mime) {
            Ok(r) => r,
            Err(e) => {
                return vec![Finding::InvalidProvenance {
                    scheme: self.name().into(),
                    detail: e.to_string(),
                }]
            }
        };
        let signer = report
            .issuer
            .clone()
            .unwrap_or_else(|| "unknown signer".into());
        let fully_generated = report
            .source_types
            .iter()
            .any(|t| t.class() == SourceClass::Generated);
        let mut out = Vec::new();
        match report.state {
            None => {}
            Some(ManifestState::Invalid) => out.push(Finding::InvalidProvenance {
                scheme: self.name().into(),
                detail: report.failures.join(", "),
            }),
            Some(ManifestState::Valid) => out.push(Finding::DeclaresOrigin {
                scheme: self.name().into(),
                detail: format!("signature intact; signer not on trust list ({signer})"),
            }),
            // A trusted signature on generated content proves the tool,
            // not a capture.
            Some(ManifestState::Trusted) if fully_generated => {}
            Some(ManifestState::Trusted) => out.push(Finding::VerifiedOrigin {
                scheme: self.name().into(),
                detail: format!("signed by {signer}"),
            }),
        }
        for t in report.source_types {
            let class = t.class();
            if class != SourceClass::Captured {
                out.push(Finding::DeclaresAi {
                    scheme: self.name().into(),
                    class,
                    strength: if report.state == Some(ManifestState::Trusted) {
                        Strength::Verified
                    } else {
                        Strength::Declared
                    },
                    detail: t.code().into(),
                });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A C2PA-signed JPEG from c2pa-rs's own test fixtures, signed with
    /// a test certificate (so `Valid`, not `Trusted`).
    const SIGNED: &[u8] = include_bytes!("../tests/fixtures/c2pa-signed-sample.jpg");

    #[test]
    fn signed_sample_is_valid_but_untrusted_without_anchors() {
        let r = C2paInspector::untrusting()
            .inspect(SIGNED, "image/jpeg")
            .unwrap();
        assert_eq!(
            r.state,
            Some(ManifestState::Valid),
            "failures: {:?}",
            r.failures
        );
        let f = C2paAdapter::default().inspect(MediaInput {
            bytes: SIGNED,
            mime: Some("image/jpeg"),
        });
        assert!(matches!(f[0], Finding::DeclaresOrigin { .. }), "{f:?}");
    }

    const TEST_CA: &str = include_str!("../tests/fixtures/test-ca/ca.pem");
    const TEST_CHAIN: &[u8] = include_bytes!("../tests/fixtures/test-ca/chain.pem");
    const TEST_KEY: &[u8] = include_bytes!("../tests/fixtures/test-ca/leaf.pkcs8.key");

    /// Sign a plain JPEG with the test CA, declaring `source_type`.
    fn signed_with_test_ca(source_type: &str) -> Vec<u8> {
        let manifest = serde_json::json!({
            "claim_generator_info": [{ "name": "daylight-tests", "version": "0" }],
            "assertions": [{
                "label": "c2pa.actions",
                "data": { "actions": [{
                    "action": "c2pa.created",
                    "digitalSourceType": format!("http://cv.iptc.org/newscodes/digitalsourcetype/{source_type}")
                }]}
            }]
        });
        let mut builder = c2pa::Builder::from_context(c2pa::Context::new())
            .with_definition(manifest.to_string())
            .unwrap();
        let signer =
            c2pa::create_signer::from_keys(TEST_CHAIN, TEST_KEY, c2pa::SigningAlg::Es256, None)
                .unwrap();
        let mut src = Cursor::new(plain_jpeg());
        let mut dst = Cursor::new(Vec::new());
        builder
            .sign(signer.as_ref(), "image/jpeg", &mut src, &mut dst)
            .unwrap();
        dst.into_inner()
    }

    fn engine_verdict(adapter: &C2paAdapter, bytes: &[u8]) -> daylight_verify::Verdict {
        let findings = adapter.inspect(MediaInput {
            bytes,
            mime: Some("image/jpeg"),
        });
        daylight_verify::verdict(&findings)
    }

    #[test]
    fn trusted_capture_is_verified_origin() {
        let bytes = signed_with_test_ca("digitalCapture");
        let trusting = C2paInspector::with_trust_anchors(TEST_CA);
        let r = trusting.inspect(&bytes, "image/jpeg").unwrap();
        assert_eq!(
            r.state,
            Some(ManifestState::Trusted),
            "failures: {:?}",
            r.failures
        );
        assert_eq!(
            engine_verdict(&C2paAdapter::new(trusting), &bytes),
            daylight_verify::Verdict::VerifiedOrigin
        );
    }

    #[test]
    fn same_signature_is_only_valid_under_the_real_trust_list() {
        let bytes = signed_with_test_ca("digitalCapture");
        let r = C2paInspector::default()
            .inspect(&bytes, "image/jpeg")
            .unwrap();
        assert_eq!(r.state, Some(ManifestState::Valid));
    }

    #[test]
    fn trusted_generator_output_is_declared_ai_not_origin() {
        let bytes = signed_with_test_ca("trainedAlgorithmicMedia");
        let adapter = C2paAdapter::new(C2paInspector::with_trust_anchors(TEST_CA));
        assert_eq!(
            engine_verdict(&adapter, &bytes),
            daylight_verify::Verdict::DeclaredAi
        );
        let f = adapter.inspect(MediaInput {
            bytes: &bytes,
            mime: Some("image/jpeg"),
        });
        assert!(f.iter().any(|f| matches!(
            f,
            Finding::DeclaresAi {
                strength: Strength::Verified,
                ..
            }
        )));
    }

    #[test]
    fn trusted_capture_with_ai_edit_is_mixed() {
        let bytes = signed_with_test_ca("compositeWithTrainedAlgorithmicMedia");
        let adapter = C2paAdapter::new(C2paInspector::with_trust_anchors(TEST_CA));
        assert_eq!(
            engine_verdict(&adapter, &bytes),
            daylight_verify::Verdict::Mixed
        );
    }

    /// Sign `plain_jpeg()` with the test CA without embedding; returns
    /// (media, sidecar manifest).
    fn sidecar_signed(source_type: &str) -> (Vec<u8>, Vec<u8>) {
        let manifest = serde_json::json!({
            "claim_generator_info": [{ "name": "daylight-tests", "version": "0" }],
            "assertions": [{
                "label": "c2pa.actions",
                "data": { "actions": [{
                    "action": "c2pa.created",
                    "digitalSourceType": format!("http://cv.iptc.org/newscodes/digitalsourcetype/{source_type}")
                }]}
            }]
        });
        let mut builder = c2pa::Builder::from_context(c2pa::Context::new())
            .with_definition(manifest.to_string())
            .unwrap();
        builder.set_no_embed(true);
        let signer =
            c2pa::create_signer::from_keys(TEST_CHAIN, TEST_KEY, c2pa::SigningAlg::Es256, None)
                .unwrap();
        let media = plain_jpeg();
        let mut src = Cursor::new(media.clone());
        let mut dst = Cursor::new(Vec::new());
        let sidecar = builder
            .sign(signer.as_ref(), "image/jpeg", &mut src, &mut dst)
            .unwrap();
        (media, sidecar)
    }

    #[test]
    fn sidecar_manifest_validates_against_the_media() {
        let (media, sidecar) = sidecar_signed("digitalCapture");
        let trusting = C2paInspector::with_trust_anchors(TEST_CA);
        let r = trusting
            .inspect_with_manifest(&media, &sidecar, "image/jpeg")
            .unwrap();
        assert_eq!(r.state, Some(ManifestState::Trusted), "{:?}", r.failures);
        assert_eq!(r.tier(), Some(C2paTier::Capture));

        // The same sidecar against different media fails.
        let mut other = media.clone();
        let i = other.len() - 50;
        other[i] ^= 0xff;
        let r = trusting
            .inspect_with_manifest(&other, &sidecar, "image/jpeg")
            .unwrap();
        assert_eq!(r.state, Some(ManifestState::Invalid));
    }

    #[test]
    fn sniffs_common_formats() {
        assert_eq!(sniff_mime(&plain_jpeg()), Some("image/jpeg"));
        assert_eq!(sniff_mime(b"\x89PNG\r\n\x1a\nrest"), Some("image/png"));
        assert_eq!(sniff_mime(b"\0\0\0\x18ftypheic...."), Some("image/heic"));
        assert_eq!(sniff_mime(b"plain text"), None);
    }

    #[cfg(feature = "publish")]
    #[tokio::test]
    async fn publish_hook_reports_tier_and_generated() {
        use daylight_publish::C2paVerifier;
        use daylight_score::CaptureTier;

        let v = C2paRsVerifier::new(C2paInspector::with_trust_anchors(TEST_CA));
        let (media, sidecar) = sidecar_signed("digitalCapture");
        let o = v.check(&media, &sidecar).await;
        assert_eq!(
            (o.present, o.verified, o.tier),
            (true, Some(true), Some(CaptureTier::CaptureC2pa))
        );

        let embedded = signed_with_test_ca("trainedAlgorithmicMedia");
        let o = v.check_embedded(&embedded).await;
        assert!(o.present && o.declares_generated && o.tier.is_none());

        // Untrusted under the real list: present, undecided.
        let o = C2paRsVerifier::default().check(&media, &sidecar).await;
        assert_eq!((o.present, o.verified), (true, None));

        // No manifest at all.
        let o = v.check_embedded(&plain_jpeg()).await;
        assert!(!o.present);
    }

    #[cfg(feature = "accountability")]
    #[test]
    fn integrity_check_only_calls_tampering_forgery() {
        use daylight_accountability::predicates::C2paCheck;

        let (media, sidecar) = sidecar_signed("digitalCapture");
        let check = C2paIntegrityCheck::default(); // real trust list: signer untrusted
        assert_eq!(
            check.check(&media, &sidecar),
            Some(true),
            "untrusted is not forged"
        );
        let mut tampered = media.clone();
        let i = tampered.len() - 50;
        tampered[i] ^= 0xff;
        assert_eq!(check.check(&tampered, &sidecar), Some(false));
    }

    #[test]
    fn bundled_trust_list_parses() {
        assert!(C2PA_TRUST_LIST_PEM.matches("BEGIN CERTIFICATE").count() >= 10);
        C2paInspector::default().context().unwrap();
    }

    #[test]
    fn tampered_pixels_invalidate_the_manifest() {
        let mut bytes = SIGNED.to_vec();
        // Flip a byte near the end of the image data (after the manifest).
        let i = bytes.len() - 100;
        bytes[i] ^= 0xff;
        let r = C2paInspector::untrusting()
            .inspect(&bytes, "image/jpeg")
            .unwrap();
        assert_eq!(r.state, Some(ManifestState::Invalid));
        assert!(!r.failures.is_empty());
    }

    fn plain_jpeg() -> Vec<u8> {
        let img =
            image::RgbImage::from_fn(64, 64, |x, y| image::Rgb([x as u8 * 4, y as u8 * 4, 90]));
        let mut out = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Jpeg)
            .unwrap();
        out
    }

    #[test]
    fn plain_jpeg_has_no_manifest() {
        let jpeg = plain_jpeg();
        let r = C2paInspector::untrusting()
            .inspect(&jpeg, "image/jpeg")
            .unwrap();
        assert_eq!(r.state, None);
        assert!(C2paAdapter::default()
            .inspect(MediaInput {
                bytes: &jpeg,
                mime: Some("image/jpeg"),
            })
            .is_empty());
    }

    #[test]
    fn unsupported_formats_have_no_manifest() {
        let r = C2paInspector::untrusting()
            .inspect(b"plain text", "text/x-unknown")
            .unwrap();
        assert_eq!(r.state, None);
    }
}
