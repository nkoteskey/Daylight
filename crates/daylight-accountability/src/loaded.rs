//! A record as it came out of storage: parsed, plus the JSON it was
//! parsed from and the content hash of that JSON.
//!
//! Predicates never trust the parsed struct alone. Signatures are
//! re-verified over `raw` (the JSON as received, ADR-0004) and hashes are
//! recomputed from `raw`, so a caller who hands a predicate a
//! hand-edited `Loaded` still gets `NotProven`.

use daylight_protocol::canonical::canonicalize_value;
use daylight_protocol::{CanonicalError, ContentHash, SignedRecord};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use thiserror::Error;

/// Why a byte string could not become a [`Loaded`] record.
#[derive(Debug, Error)]
pub enum LoadError {
    /// Not JSON, or not a `{ record, signature }` of the expected type.
    #[error("malformed record: {0}")]
    Malformed(String),
    /// The JSON cannot be canonicalized (non-integer number), so it is
    /// not a Daylight record at all.
    #[error("canonicalize: {0}")]
    Canonical(#[from] CanonicalError),
}

/// A parsed signed record together with its source JSON and hash.
#[derive(Debug, Clone)]
pub struct Loaded<T> {
    /// The parsed record. Convenient; never authoritative.
    pub record: SignedRecord<T>,
    /// The JSON as received. Every signature check runs over this.
    pub raw: Value,
    /// BLAKE3 of the canonical form of `raw`: the record's content hash.
    pub hash: ContentHash,
}

impl<T: DeserializeOwned> Loaded<T> {
    /// Parse from a JSON value.
    pub fn from_json(raw: Value) -> Result<Self, LoadError> {
        let record: SignedRecord<T> =
            serde_json::from_value(raw.clone()).map_err(|e| LoadError::Malformed(e.to_string()))?;
        let hash = hash_of_json(&raw)?;
        Ok(Self { record, raw, hash })
    }

    /// Parse from the bytes a content store returned.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, LoadError> {
        let raw: Value =
            serde_json::from_slice(bytes).map_err(|e| LoadError::Malformed(e.to_string()))?;
        Self::from_json(raw)
    }
}

impl<T: Serialize + DeserializeOwned> Loaded<T> {
    /// Build from an in-memory signed record (tests, or a record this
    /// process just signed). The raw JSON is the record's own
    /// serialization.
    pub fn from_record(record: &SignedRecord<T>) -> Result<Self, LoadError> {
        let raw = serde_json::to_value(record).map_err(|e| LoadError::Malformed(e.to_string()))?;
        Self::from_json(raw)
    }
}

impl TryFrom<daylight_publish::Fetched> for Loaded<daylight_protocol::Publication> {
    type Error = LoadError;

    /// A `Fetched` publication already carries its raw JSON; the hash is
    /// recomputed rather than taken from `Fetched::content`.
    fn try_from(f: daylight_publish::Fetched) -> Result<Self, LoadError> {
        let hash = hash_of_json(&f.raw)?;
        Ok(Self {
            record: f.record,
            raw: f.raw,
            hash,
        })
    }
}

/// Content hash of a JSON value: BLAKE3 over its RFC 8785 form.
pub fn hash_of_json(raw: &Value) -> Result<ContentHash, CanonicalError> {
    Ok(ContentHash::of(&canonicalize_value(raw)?))
}
