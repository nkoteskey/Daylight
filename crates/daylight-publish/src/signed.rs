//! Parsing any signed Daylight record from raw JSON bytes.
//!
//! The signature's `context` names the record type, so a consumer that
//! is handed opaque bytes — the [`crate::index::RecordIndex`], the
//! [`crate::bundle`] verifier, a gossip subscriber — can dispatch on it.
//! [`parse_any`] does three things for every type it knows, in order:
//!
//! 1. parses the JSON and reads `signature.context`;
//! 2. verifies the signature **over the JSON as received** (ADR-0004)
//!    under that context;
//! 3. binds the embedded key to the record's own signer field
//!    (`Publication.author`, `Challenge.challenger`, `Response.author`,
//!    `Forecast.author`, `ForecastResolution.resolver`,
//!    `IdentityDocument.id`), so a record cannot claim one signer and
//!    carry another's key.
//!
//! What it does **not** do is check references: whether the challenged
//! publication exists, whether the responder is on its byline. Those
//! need a store and live in [`crate::discourse`]; the index re-derives
//! what it can from the records it holds.

use daylight_identity::{verify_identity_document, verify_signed_json, ExpectedSigner};
use daylight_protocol::{
    contexts, to_canonical_bytes, AssetAttestation, Challenge, ContentClaim, ContentHash, Forecast,
    ForecastResolution, IdentityDocument, IdentityId, Publication, Response, SignedRecord,
    SigningContext, WitnessReceipt,
};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{PublishError, Result};

/// The record types this crate knows how to verify from raw bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordKind {
    /// [`Publication`] under `daylight.publication.v1`.
    Publication,
    /// [`Challenge`] under `daylight.challenge.v1`.
    Challenge,
    /// [`Response`] under `daylight.response.v1`.
    Response,
    /// [`Forecast`] under `daylight.forecast.v1`.
    Forecast,
    /// [`ForecastResolution`] under `daylight.forecast-resolution.v1`.
    ForecastResolution,
    /// [`IdentityDocument`] under `daylight.identity-document.v1`.
    IdentityDocument,
    /// [`ContentClaim`] under `daylight.content-claim.v1`.
    ContentClaim,
    /// [`AssetAttestation`] under `daylight.asset-attestation.v1`.
    AssetAttestation,
    /// [`WitnessReceipt`] under `daylight.witness-receipt.v1`.
    WitnessReceipt,
}

impl RecordKind {
    /// The signing context for this kind.
    pub fn context(self) -> &'static str {
        match self {
            RecordKind::Publication => contexts::PUBLICATION,
            RecordKind::Challenge => contexts::CHALLENGE,
            RecordKind::Response => contexts::RESPONSE,
            RecordKind::Forecast => contexts::FORECAST,
            RecordKind::ForecastResolution => contexts::FORECAST_RESOLUTION,
            RecordKind::IdentityDocument => contexts::IDENTITY_DOCUMENT,
            RecordKind::ContentClaim => contexts::CONTENT_CLAIM,
            RecordKind::AssetAttestation => contexts::ASSET_ATTESTATION,
            RecordKind::WitnessReceipt => contexts::WITNESS_RECEIPT,
        }
    }

    /// The kind for a signing context, if this crate handles it.
    pub fn from_context(ctx: &str) -> Option<Self> {
        Some(match ctx {
            contexts::PUBLICATION => RecordKind::Publication,
            contexts::CHALLENGE => RecordKind::Challenge,
            contexts::RESPONSE => RecordKind::Response,
            contexts::FORECAST => RecordKind::Forecast,
            contexts::FORECAST_RESOLUTION => RecordKind::ForecastResolution,
            contexts::IDENTITY_DOCUMENT => RecordKind::IdentityDocument,
            contexts::CONTENT_CLAIM => RecordKind::ContentClaim,
            contexts::ASSET_ATTESTATION => RecordKind::AssetAttestation,
            contexts::WITNESS_RECEIPT => RecordKind::WitnessReceipt,
            _ => return None,
        })
    }
}

/// A parsed, signature-verified record of one known type.
#[derive(Debug, Clone)]
pub enum AnyRecord {
    /// A publication (first version or edit).
    Publication(Box<SignedRecord<Publication>>),
    /// A challenge.
    Challenge(SignedRecord<Challenge>),
    /// A response.
    Response(SignedRecord<Response>),
    /// A forecast.
    Forecast(SignedRecord<Forecast>),
    /// A forecast resolution.
    ForecastResolution(SignedRecord<ForecastResolution>),
    /// An identity document.
    IdentityDocument(SignedRecord<IdentityDocument>),
    /// A content claim.
    ContentClaim(SignedRecord<ContentClaim>),
    /// A per-asset attestation.
    AssetAttestation(SignedRecord<AssetAttestation>),
    /// A witness receipt.
    WitnessReceipt(SignedRecord<WitnessReceipt>),
}

impl AnyRecord {
    /// Which kind this is.
    pub fn kind(&self) -> RecordKind {
        match self {
            AnyRecord::Publication(_) => RecordKind::Publication,
            AnyRecord::Challenge(_) => RecordKind::Challenge,
            AnyRecord::Response(_) => RecordKind::Response,
            AnyRecord::Forecast(_) => RecordKind::Forecast,
            AnyRecord::ForecastResolution(_) => RecordKind::ForecastResolution,
            AnyRecord::IdentityDocument(_) => RecordKind::IdentityDocument,
            AnyRecord::ContentClaim(_) => RecordKind::ContentClaim,
            AnyRecord::AssetAttestation(_) => RecordKind::AssetAttestation,
            AnyRecord::WitnessReceipt(_) => RecordKind::WitnessReceipt,
        }
    }

    /// The identity that signed it (already bound to the embedded key).
    pub fn signer(&self) -> IdentityId {
        match self {
            AnyRecord::Publication(r) => r.record.author,
            AnyRecord::Challenge(r) => r.record.challenger,
            AnyRecord::Response(r) => r.record.author,
            AnyRecord::Forecast(r) => r.record.author,
            AnyRecord::ForecastResolution(r) => r.record.resolver,
            AnyRecord::IdentityDocument(r) => r.record.id,
            AnyRecord::ContentClaim(r) => r.record.claimant,
            AnyRecord::AssetAttestation(r) => r.record.attester,
            AnyRecord::WitnessReceipt(r) => r.record.witness,
        }
    }
}

/// A verified record with the bytes it was verified from.
#[derive(Debug, Clone)]
pub struct Parsed {
    /// Content hash: BLAKE3 of the canonical form of `raw`.
    pub hash: ContentHash,
    /// The record.
    pub record: AnyRecord,
    /// The JSON as received.
    pub raw: Value,
}

/// Parse and verify a signed record of any known type. See the module
/// docs for exactly what is checked. The returned hash is the hash of
/// the **canonical** bytes, which equals the hash of `bytes` when the
/// producer stored canonical JSON (everything in this crate does).
pub fn parse_any(bytes: &[u8]) -> Result<Parsed> {
    let raw: Value =
        serde_json::from_slice(bytes).map_err(|e| PublishError::Malformed(e.to_string()))?;
    parse_any_value(raw)
}

/// [`parse_any`] over an already-parsed JSON value.
pub fn parse_any_value(raw: Value) -> Result<Parsed> {
    let ctx = raw
        .get("signature")
        .and_then(|s| s.get("context"))
        .and_then(Value::as_str)
        .ok_or_else(|| PublishError::Malformed("no signature.context".into()))?;
    let kind = RecordKind::from_context(ctx)
        .ok_or_else(|| PublishError::Invalid(format!("unsupported record context {ctx:?}")))?;
    let hash = ContentHash::of(&daylight_protocol::canonical::canonicalize_value(&raw)?);
    let record = match kind {
        RecordKind::Publication => {
            let r: SignedRecord<Publication> = typed(&raw)?;
            check(&raw, kind, &r.record.author)?;
            if !r.record.byline.contains(&r.record.author) {
                return Err(PublishError::Malformed(
                    "author is not in the byline".into(),
                ));
            }
            AnyRecord::Publication(Box::new(r))
        }
        RecordKind::Challenge => {
            let r: SignedRecord<Challenge> = typed(&raw)?;
            check(&raw, kind, &r.record.challenger)?;
            AnyRecord::Challenge(r)
        }
        RecordKind::Response => {
            let r: SignedRecord<Response> = typed(&raw)?;
            check(&raw, kind, &r.record.author)?;
            AnyRecord::Response(r)
        }
        RecordKind::Forecast => {
            let r: SignedRecord<Forecast> = typed(&raw)?;
            check(&raw, kind, &r.record.author)?;
            if let Some(bps) = r.record.confidence_bps {
                if bps > 10_000 {
                    return Err(PublishError::Malformed("confidence_bps above 10000".into()));
                }
            }
            AnyRecord::Forecast(r)
        }
        RecordKind::ForecastResolution => {
            let r: SignedRecord<ForecastResolution> = typed(&raw)?;
            check(&raw, kind, &r.record.resolver)?;
            AnyRecord::ForecastResolution(r)
        }
        RecordKind::IdentityDocument => {
            let r: SignedRecord<IdentityDocument> = typed(&raw)?;
            check(&raw, kind, &r.record.id)?;
            // Self-certification: the published key must be the signing
            // key. verify_identity_document re-serialises, which is fine
            // for the binding check; the signature over the received
            // bytes was checked above.
            verify_identity_document(&r)?;
            AnyRecord::IdentityDocument(r)
        }
        RecordKind::ContentClaim => {
            let r: SignedRecord<ContentClaim> = typed(&raw)?;
            check(&raw, kind, &r.record.claimant)?;
            AnyRecord::ContentClaim(r)
        }
        RecordKind::AssetAttestation => {
            let r: SignedRecord<AssetAttestation> = typed(&raw)?;
            check(&raw, kind, &r.record.attester)?;
            AnyRecord::AssetAttestation(r)
        }
        RecordKind::WitnessReceipt => {
            let r: SignedRecord<WitnessReceipt> = typed(&raw)?;
            check(&raw, kind, &r.record.witness)?;
            AnyRecord::WitnessReceipt(r)
        }
    };
    Ok(Parsed { hash, record, raw })
}

fn typed<T: DeserializeOwned>(raw: &Value) -> Result<SignedRecord<T>> {
    serde_json::from_value(raw.clone()).map_err(|e| PublishError::Malformed(e.to_string()))
}

fn check(raw: &Value, kind: RecordKind, signer: &IdentityId) -> Result<()> {
    let ctx = SigningContext::new(kind.context()).expect("built-in contexts are valid");
    verify_signed_json(raw, &ctx, ExpectedSigner::Identity(signer))?;
    Ok(())
}

/// Canonical bytes and hash of a signed record, for storing it.
pub fn canonical<T: serde::Serialize>(r: &SignedRecord<T>) -> Result<(Vec<u8>, ContentHash)> {
    let bytes = to_canonical_bytes(r)?;
    let hash = ContentHash::of(&bytes);
    Ok((bytes, hash))
}
