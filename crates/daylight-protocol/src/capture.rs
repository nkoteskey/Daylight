//! Capture records beyond C2PA (`docs/DAYLIGHT_NORTH_STAR.md` §A1–§A4,
//! §A7; ADR-0018, ADR-0019).
//!
//! - [`ReferencePair`]: a media item's reference image (bit-for-bit as
//!   produced under its capture credential) linked to the published
//!   derivative, with the declared transforms. Part of [`MediaItem`], so
//!   the publication signature covers it.
//! - [`ReferenceHalf::Withheld`]: withholding is a public disclosure
//!   with a salted commitment ([`reference_commitment`]), decided only at
//!   first publish, revealable later, never un-revealable.
//! - [`CredentialSlot`]: the Apple Reference Image credential, present
//!   or withheld with its reason.
//! - [`AssetAttestation`]: an optional, standalone reporter signature
//!   over one asset. Never a Score input.
//! - [`WitnessReceipt`]: an independent node's signed "I first saw this
//!   version at T".
//!
//! [`MediaItem`]: crate::MediaItem

use serde::{Deserialize, Serialize};

use crate::records::{AgentId, ContentRef, IdentityId, UnixMillis};

/// Domain for [`reference_commitment`]'s key derivation.
pub const REFERENCE_COMMITMENT_DOMAIN: &str = "daylight.reference-commitment.v1";

/// Salted commitment to a withheld reference:
/// `hex(BLAKE3.keyed_hash(key = BLAKE3.derive_key(DOMAIN, salt), bytes))`.
///
/// The salt (32 random bytes, kept by the reporter) stops anyone who
/// already holds a candidate image from confirming it by hashing; the
/// reporter proves a later reveal by publishing the salt.
pub fn reference_commitment(salt: &[u8; 32], bytes: &[u8]) -> String {
    let key = blake3::derive_key(REFERENCE_COMMITMENT_DOMAIN, salt);
    blake3::keyed_hash(&key, bytes).to_hex().to_string()
}

/// A derivative linked to its reference image (§A2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferencePair {
    /// The reference half.
    pub reference: ReferenceHalf,
    /// How the published derivative was made from the reference, in
    /// order. Empty means "published as captured".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transforms: Vec<Transform>,
}

/// The reference half of a pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ReferenceHalf {
    /// Published alongside the derivative at first publish.
    Published {
        /// The reference bytes.
        content: ContentRef,
        /// MIME type.
        mime: String,
        /// Size in bytes.
        bytes: u64,
    },
    /// Withheld, publicly, with a commitment to reveal against.
    Withheld {
        /// Why.
        reason: WithholdReason,
        /// [`reference_commitment`] of the reference bytes, 64 lowercase
        /// hex.
        commitment: String,
    },
    /// A reference withheld at first publish and revealed by a later
    /// version. `salt` opens the earlier commitment.
    Revealed {
        /// The reference bytes.
        content: ContentRef,
        /// MIME type.
        mime: String,
        /// Size in bytes.
        bytes: u64,
        /// The commitment salt, 64 lowercase hex.
        salt: String,
    },
}

impl ReferenceHalf {
    /// The reference bytes' ref, when public.
    pub fn content(&self) -> Option<&ContentRef> {
        match self {
            ReferenceHalf::Published { content, .. } | ReferenceHalf::Revealed { content, .. } => {
                Some(content)
            }
            ReferenceHalf::Withheld { .. } => None,
        }
    }
}

/// Reasons a reference or credential may be withheld.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WithholdReason {
    /// Publishing it could endanger a source. The only reason in v1.
    SourceSafety,
}

/// A rectangle in the reference's pixel space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Region {
    /// Left edge.
    pub x: u32,
    /// Top edge.
    pub y: u32,
    /// Width.
    pub w: u32,
    /// Height.
    pub h: u32,
}

/// One declared step from reference to derivative.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Transform {
    /// Cropped to this region of the reference.
    Crop {
        /// The kept region.
        region: Region,
    },
    /// Scaled to these dimensions.
    Resize {
        /// Width in pixels.
        width: u32,
        /// Height in pixels.
        height: u32,
    },
    /// Global tone or exposure adjustment.
    Exposure {
        /// What was done, in plain words.
        note: String,
    },
    /// Regions obscured for safety or privacy. Outlined in the compare
    /// view.
    Redaction {
        /// The obscured regions.
        regions: Vec<Region>,
    },
    /// Any other declared step.
    Other {
        /// What was done, in plain words.
        note: String,
    },
}

/// A capture credential that is either published or disclosed as
/// withheld.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum CredentialSlot {
    /// The credential bytes, stored separately.
    Present {
        /// The credential.
        credential: ContentRef,
    },
    /// Withheld, publicly. The asset scores at its next tier.
    Withheld {
        /// Why.
        reason: CredentialWithholdReason,
    },
}

/// Why a capture credential was withheld (§A4, §A7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CredentialWithholdReason {
    /// The reference half is withheld for source safety, and the
    /// credential covers the reference.
    SourceSafety,
    /// The image supplier chose not to link their device, and the
    /// credential cannot be separated from device identity.
    DeviceNotLinked,
}

/// Current [`AssetAttestation`] version.
pub const ASSET_ATTESTATION_VERSION: u16 = 1;

/// A reporter's optional, standalone signature over one asset (§A4):
/// "I handled these exact bytes". Signed under
/// [`crate::signing::contexts::ASSET_ATTESTATION`] by `attester`.
///
/// Permanent and publicly verifiable, so it links every asset the same
/// key signs. Off by default; never a Score input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetAttestation {
    /// Record version, [`ASSET_ATTESTATION_VERSION`].
    pub v: u16,
    /// The signer. Any kind except `Source` and `Reader`.
    pub attester: IdentityId,
    /// The asset bytes (the published derivative).
    pub asset: ContentRef,
    /// The reference image, when the attester also vouches for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<ContentRef>,
    /// The capturing device, when the attester chooses to link it: an
    /// x0xd agent id with a device enrollment by `attester`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<AgentId>,
    /// When signed.
    pub attested_at: UnixMillis,
}

/// Current [`WitnessReceipt`] version.
pub const WITNESS_RECEIPT_VERSION: u16 = 1;

/// An independent node's signed first sighting of a publication version
/// (§A7.4). Signed under [`crate::signing::contexts::WITNESS_RECEIPT`]
/// by `witness`.
///
/// Readers compare the version's claimed `published_at` against the
/// earliest receipt from witnesses outside its byline. Receipts record
/// when a node's mesh delivered the version, never that anyone read it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WitnessReceipt {
    /// Record version, [`WITNESS_RECEIPT_VERSION`].
    pub v: u16,
    /// The witness. Any kind except `Source` and `Reader`.
    pub witness: IdentityId,
    /// The publication version seen.
    pub subject: ContentRef,
    /// When the witness's node first received it.
    pub first_seen_at: UnixMillis,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commitment_depends_on_salt_and_bytes() {
        let a = reference_commitment(&[1; 32], b"img");
        assert_eq!(a.len(), 64);
        assert_ne!(a, reference_commitment(&[2; 32], b"img"));
        assert_ne!(a, reference_commitment(&[1; 32], b"other"));
        assert_ne!(a, blake3::hash(b"img").to_hex().to_string(), "salted");
    }

    #[test]
    fn halves_serialize_tagged() {
        let w = ReferenceHalf::Withheld {
            reason: WithholdReason::SourceSafety,
            commitment: "00".repeat(32),
        };
        let v = serde_json::to_value(&w).unwrap();
        assert_eq!(v["state"], "withheld");
        assert_eq!(v["reason"], "source_safety");
        let t = serde_json::to_value(Transform::Crop {
            region: Region {
                x: 1,
                y: 2,
                w: 3,
                h: 4,
            },
        })
        .unwrap();
        assert_eq!(t["type"], "crop");
    }
}
