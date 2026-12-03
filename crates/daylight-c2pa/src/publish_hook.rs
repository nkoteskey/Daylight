//! `daylight_publish::C2paVerifier` backed by c2pa-rs. Replaces
//! `NoC2paVerifier` (seam S-3) for score verification.

use async_trait::async_trait;
use daylight_publish::{C2paOutcome, C2paVerifier};
use daylight_score::CaptureTier;

use crate::{sniff_mime, C2paInspector, C2paReport, C2paTier, ManifestState};

/// Verifies C2PA manifests (sidecar or embedded) against the media, with
/// the bundled C2PA trust list by default (ADR-0014).
///
/// `verify` answers "does the chain reach a trusted signer?": trusted is
/// `Some(true)`, broken or tampered is `Some(false)`, and an intact
/// signature from a signer not on the trust list is `None` (present,
/// unverified). A manifest declaring generated content can verify (the
/// signature is sound) but is reported as `declares_generated`, which the
/// Capture pillar never counts (ADR-0015).
#[derive(Debug, Clone, Default)]
pub struct C2paRsVerifier {
    inspector: C2paInspector,
}

impl C2paRsVerifier {
    /// A verifier using this inspector's trust anchors.
    pub fn new(inspector: C2paInspector) -> Self {
        Self { inspector }
    }
}

fn outcome(report: &C2paReport) -> C2paOutcome {
    let declares_generated = report.declares_generated();
    C2paOutcome {
        present: report.state.is_some(),
        verified: match report.state {
            None => None,
            Some(ManifestState::Invalid) => Some(false),
            Some(ManifestState::Valid) => None,
            Some(ManifestState::Trusted) => Some(true),
        },
        tier: report.tier().map(|t| match t {
            C2paTier::Capture => CaptureTier::CaptureC2pa,
            C2paTier::Software => CaptureTier::SoftwareC2pa,
        }),
        declares_generated,
    }
}

#[async_trait]
impl C2paVerifier for C2paRsVerifier {
    async fn verify(&self, media: &[u8], manifest: &[u8]) -> Option<bool> {
        self.check(media, manifest).await.verified
    }

    async fn check(&self, media: &[u8], manifest: &[u8]) -> C2paOutcome {
        let Some(mime) = sniff_mime(media) else {
            return C2paOutcome {
                present: true,
                ..C2paOutcome::default()
            };
        };
        match self.inspector.inspect_with_manifest(media, manifest, mime) {
            Ok(r) => C2paOutcome {
                present: true,
                ..outcome(&r)
            },
            // Unreadable sidecar: present, and it does not verify.
            Err(_) => C2paOutcome {
                present: true,
                verified: Some(false),
                ..C2paOutcome::default()
            },
        }
    }

    async fn check_embedded(&self, media: &[u8]) -> C2paOutcome {
        let Some(mime) = sniff_mime(media) else {
            return C2paOutcome::default();
        };
        match self.inspector.inspect(media, mime) {
            Ok(r) => outcome(&r),
            Err(_) => C2paOutcome {
                present: true,
                verified: Some(false),
                ..C2paOutcome::default()
            },
        }
    }
}
