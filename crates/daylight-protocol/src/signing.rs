//! Signing input construction and the wire form of a signature.
//!
//! ## One signing-input layout for every key
//!
//! Daylight has two kinds of signer:
//!
//! - **Daylight identities** (reporters, outlets, credential issuers,
//!   sources' ephemeral identities). Their ML-DSA-65 keys live in
//!   `daylight-identity` and sign in-process.
//! - **x0xd device agents.** Each device's mesh daemon has its own
//!   ML-DSA-65 key and signs through `POST /agent/sign`.
//!
//! Both produce signatures over the **same byte layout**, the external
//! signing DST that x0xd defines (x0x ADR-0054, `x0x::api::agent_signing`):
//!
//! ```text
//! [0xF0] || b"x0x.external-agent-sign.v1" || len(context) as u32 BE || context || payload
//! ```
//!
//! where `payload` is the record's RFC 8785 canonical JSON and `context`
//! is a Daylight [`SigningContext`] such as `daylight.publication.v1`.
//!
//! Sharing the layout means one verifier handles every Daylight signature,
//! a device-key signature made by x0xd is indistinguishable in format from
//! an identity-key signature, and `POST /agent/verify` on any x0xd can check
//! any Daylight signature given the public key. The layout is provably
//! disjoint from every internal x0x signing input, so a Daylight record can
//! never be replayed as an x0x announcement, certificate or group message,
//! and the length-prefixed context prevents one Daylight record type from
//! being replayed as another.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Reserved leading byte of the external-signing namespace (x0x ADR-0054).
pub const DST_NAMESPACE_TAG: u8 = 0xF0;

/// Magic pinning the DST byte layout (x0x ADR-0054).
pub const DST_MAGIC: &[u8] = b"x0x.external-agent-sign.v1";

/// Scheme identifier carried on every Daylight signature.
pub const SIGNATURE_SCHEME: &str = "daylight.sig.v1.ml-dsa-65";

/// Byte length of an ML-DSA-65 public key.
pub const ML_DSA_65_PUBLIC_KEY_LEN: usize = 1952;

/// Byte length of an ML-DSA-65 signature.
pub const ML_DSA_65_SIGNATURE_LEN: usize = 3309;

/// A validated domain-separation context: `[a-z0-9._-]{1,64}` per x0xd's
/// grammar, so the same string is accepted by `POST /agent/sign`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SigningContext(String);

/// The context string violates `[a-z0-9._-]{1,64}`.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("signing context must match [a-z0-9._-]{{1,64}}, got {0:?}")]
pub struct InvalidContext(pub String);

impl SigningContext {
    /// Validate and wrap a context string.
    pub fn new(s: &str) -> Result<Self, InvalidContext> {
        let ok = !s.is_empty()
            && s.len() <= 64
            && s.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_' || b == b'-'
            });
        if ok {
            Ok(Self(s.to_string()))
        } else {
            Err(InvalidContext(s.to_string()))
        }
    }

    /// The validated string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Build the full signing input for `payload` under this context.
    pub fn signing_input(&self, payload: &[u8]) -> Vec<u8> {
        let ctx = self.0.as_bytes();
        let mut out = Vec::with_capacity(1 + DST_MAGIC.len() + 4 + ctx.len() + payload.len());
        out.push(DST_NAMESPACE_TAG);
        out.extend_from_slice(DST_MAGIC);
        out.extend_from_slice(&(ctx.len() as u32).to_be_bytes());
        out.extend_from_slice(ctx);
        out.extend_from_slice(payload);
        out
    }
}

impl fmt::Display for SigningContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The signing contexts Daylight uses. One per record type; adding a
/// record type means adding a context here so no two record types can
/// ever share signing input.
pub mod contexts {
    /// A [`crate::Publication`] (article or edit).
    pub const PUBLICATION: &str = "daylight.publication.v1";
    /// An [`crate::IdentityDocument`].
    pub const IDENTITY_DOCUMENT: &str = "daylight.identity-document.v1";
    /// A [`crate::DeviceEnrollment`].
    pub const DEVICE_ENROLLMENT: &str = "daylight.device-enrollment.v1";
    /// A [`crate::Attestation`].
    pub const ATTESTATION: &str = "daylight.attestation.v1";
    /// A [`crate::Revocation`].
    pub const REVOCATION: &str = "daylight.revocation.v1";
    /// A device-key counter-signature over a publication, produced by the
    /// device's x0xd through `POST /agent/sign`.
    pub const DEVICE_COUNTERSIGN: &str = "daylight.device-countersign.v1";
    /// A [`crate::Challenge`].
    pub const CHALLENGE: &str = "daylight.challenge.v1";
    /// A [`crate::Response`].
    pub const RESPONSE: &str = "daylight.response.v1";
    /// A [`crate::Forecast`].
    pub const FORECAST: &str = "daylight.forecast.v1";
    /// A [`crate::ForecastResolution`].
    pub const FORECAST_RESOLUTION: &str = "daylight.forecast-resolution.v1";
    /// A [`crate::Bond`].
    pub const BOND: &str = "daylight.bond.v1";
    /// A [`crate::SlashProof`].
    pub const SLASH_PROOF: &str = "daylight.slash-proof.v1";
    /// A sealed source submission envelope (`daylight-intake`), signed by
    /// the source's ephemeral identity.
    pub const INTAKE_ENVELOPE: &str = "daylight.intake-envelope.v1";
    /// A dead-drop invite (`daylight-intake`), signed by the reporter.
    pub const INTAKE_INVITE: &str = "daylight.intake-invite.v1";
    /// A [`crate::KeyRotation`], signed by the retiring key.
    pub const KEY_ROTATION: &str = "daylight.key-rotation.v1";
    /// A [`crate::ContentClaim`] (ADR-0016).
    pub const CONTENT_CLAIM: &str = "daylight.content-claim.v1";
    /// A [`crate::AssetAttestation`] (§A4).
    pub const ASSET_ATTESTATION: &str = "daylight.asset-attestation.v1";
    /// A [`crate::WitnessReceipt`] (§A7).
    pub const WITNESS_RECEIPT: &str = "daylight.witness-receipt.v1";
    /// A civic-layer bill text version captured from the official record
    /// (`daylight-civic::bill::BillVersionRecord`, ADR-0020).
    pub const CIVIC_BILL_VERSION: &str = "daylight.civic.bill-version.v1";
    /// A civic-layer plain-language breakdown of a bill version, signed by
    /// its human author (`daylight-civic::bill::Breakdown`, ADR-0021).
    pub const CIVIC_BREAKDOWN: &str = "daylight.civic.breakdown.v1";
    /// "This identity is a verified constituent of this district", signed
    /// by the issuer (`daylight-civic::constituent::DistrictAttestation`).
    pub const CIVIC_DISTRICT_ATTESTATION: &str = "daylight.civic.district-attestation.v1";
    /// A constituent's signed position on a bill
    /// (`daylight-civic::constituent::Stance`).
    pub const CIVIC_STANCE: &str = "daylight.civic.stance.v1";
    /// A bridging context note (`daylight-civic::context_notes::ContextNote`).
    pub const CIVIC_CONTEXT_NOTE: &str = "daylight.civic.context-note.v1";
    /// A reader's rating of a context note
    /// (`daylight-civic::context_notes::Rating`).
    pub const CIVIC_NOTE_RATING: &str = "daylight.civic.note-rating.v1";
    /// One measure as its fetcher holds it, version texts stored apart and
    /// pinned by hash (`daylight-civic::delivery::MeasureSnapshot`). What
    /// the mesh carries a pointer to (S-50).
    pub const CIVIC_MEASURE_SNAPSHOT: &str = "daylight.civic.measure-snapshot.v1";
    /// A fetcher's newest-first list of the snapshots it holds
    /// (`daylight-civic::delivery::MeasureIndex`).
    pub const CIVIC_MEASURE_INDEX: &str = "daylight.civic.measure-index.v1";

    /// Every context, for exhaustiveness tests and the open spec.
    pub const ALL: [&str; 26] = [
        PUBLICATION,
        IDENTITY_DOCUMENT,
        DEVICE_ENROLLMENT,
        ATTESTATION,
        REVOCATION,
        DEVICE_COUNTERSIGN,
        CHALLENGE,
        RESPONSE,
        FORECAST,
        FORECAST_RESOLUTION,
        BOND,
        SLASH_PROOF,
        INTAKE_ENVELOPE,
        INTAKE_INVITE,
        KEY_ROTATION,
        CONTENT_CLAIM,
        ASSET_ATTESTATION,
        WITNESS_RECEIPT,
        CIVIC_BILL_VERSION,
        CIVIC_BREAKDOWN,
        CIVIC_DISTRICT_ATTESTATION,
        CIVIC_STANCE,
        CIVIC_CONTEXT_NOTE,
        CIVIC_NOTE_RATING,
        CIVIC_MEASURE_SNAPSHOT,
        CIVIC_MEASURE_INDEX,
    ];
}

/// A detached ML-DSA-65 signature plus everything a verifier needs.
///
/// Self-contained: the public key travels with the signature so records
/// pulled from Autonomi years later verify without any directory lookup.
/// The verifier must still bind `public_key` to the claimed signer id
/// (`daylight-identity` derives the id from the key and checks it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signature {
    /// Scheme identifier; always [`SIGNATURE_SCHEME`] today.
    pub scheme: String,
    /// The context the signature was made under. Verifiers rebuild the
    /// DST from this and the record's canonical bytes.
    pub context: SigningContext,
    /// Base64 (standard, padded) ML-DSA-65 public key, 1952 bytes.
    pub public_key: String,
    /// Base64 (standard, padded) detached signature, 3309 bytes.
    pub signature: String,
}

/// A record together with the signature over its canonical bytes.
///
/// The content hash of a signed record is the hash of the canonical bytes
/// of the whole `SignedRecord` (record + signature), so a content address
/// pins both what was said and who said it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedRecord<T> {
    /// The signed payload.
    pub record: T,
    /// The signature over `record`'s canonical bytes under the record
    /// type's context.
    pub signature: Signature,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_grammar() {
        assert!(SigningContext::new("daylight.publication.v1").is_ok());
        assert!(SigningContext::new("").is_err());
        assert!(SigningContext::new("Daylight").is_err());
        assert!(SigningContext::new("a b").is_err());
        assert!(SigningContext::new(&"a".repeat(65)).is_err());
        for c in contexts::ALL {
            assert!(SigningContext::new(c).is_ok(), "{c}");
        }
        let mut sorted = contexts::ALL.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), contexts::ALL.len(), "contexts must be unique");
    }

    #[test]
    fn dst_layout_matches_x0x_adr_0054() {
        let ctx = SigningContext::new("daylight.publication.v1").unwrap();
        let input = ctx.signing_input(b"{}");
        let mut expected = vec![0xF0u8];
        expected.extend_from_slice(b"x0x.external-agent-sign.v1");
        expected.extend_from_slice(&23u32.to_be_bytes());
        expected.extend_from_slice(b"daylight.publication.v1");
        expected.extend_from_slice(b"{}");
        assert_eq!(input, expected);
    }

    #[test]
    fn distinct_contexts_give_distinct_input() {
        let a = SigningContext::new("daylight.a")
            .unwrap()
            .signing_input(b"x");
        let b = SigningContext::new("daylight.b")
            .unwrap()
            .signing_input(b"x");
        assert_ne!(a, b);
        // Length prefix prevents boundary smuggling.
        let c = SigningContext::new("daylight.ax")
            .unwrap()
            .signing_input(b"");
        let d = SigningContext::new("daylight.a")
            .unwrap()
            .signing_input(b"x");
        assert_ne!(c, d);
    }
}
