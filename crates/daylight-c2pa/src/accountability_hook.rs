//! `daylight_accountability::predicates::C2paCheck` backed by c2pa-rs.
//! Replaces `NoC2paCheck` (seam S-3) for the forgery predicate.

use daylight_accountability::predicates::C2paCheck;

use crate::{sniff_mime, C2paInspector, ManifestState};

/// Integrity-only C2PA check for accountability. A forgery claim can
/// slash a bond, so this answers only "was the manifest broken?":
/// `Some(false)` when validation fails (tampered or mismatched),
/// `Some(true)` when the signature is intact, whether or not the signer
/// is on a trust list, and `None` when it cannot decide. An untrusted
/// signer is not a forgery.
#[derive(Debug, Clone, Default)]
pub struct C2paIntegrityCheck {
    inspector: C2paInspector,
}

impl C2paCheck for C2paIntegrityCheck {
    fn check(&self, media: &[u8], manifest: &[u8]) -> Option<bool> {
        let mime = sniff_mime(media)?;
        match self.inspector.inspect_with_manifest(media, manifest, mime) {
            Ok(r) => match r.state {
                Some(ManifestState::Invalid) => Some(false),
                Some(ManifestState::Valid | ManifestState::Trusted) => Some(true),
                None => None,
            },
            Err(_) => None,
        }
    }
}
