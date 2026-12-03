//! Content hashing.
//!
//! A [`ContentHash`] is the BLAKE3 digest of a record's canonical bytes
//! (or of a media file's raw bytes). It is the offline-verifiable half of a
//! [`crate::ContentRef`]; the Autonomi address is the network-locator half.
//! Anyone holding the bytes can recompute the hash without a network.

use serde::{Deserialize, Serialize};
use std::fmt;

/// 32-byte BLAKE3 digest, serialized as 64 lowercase hex characters.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ContentHash([u8; 32]);

impl ContentHash {
    /// Hash arbitrary bytes.
    pub fn of(bytes: &[u8]) -> Self {
        Self(*blake3::hash(bytes).as_bytes())
    }

    /// Raw digest bytes.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Construct from raw bytes.
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Lowercase hex.
    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }

    /// Parse 64 hex characters.
    pub fn from_hex(s: &str) -> Result<Self, HashParseError> {
        let v = hex::decode(s).map_err(|_| HashParseError)?;
        let arr: [u8; 32] = v.try_into().map_err(|_| HashParseError)?;
        Ok(Self(arr))
    }
}

/// The string was not 64 hex characters.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("content hash must be 64 hex characters")]
pub struct HashParseError;

impl fmt::Debug for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ContentHash({})", self.to_hex())
    }
}

impl fmt::Display for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl Serialize for ContentHash {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for ContentHash {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Self::from_hex(&s).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        let h = ContentHash::of(b"daylight");
        let back = ContentHash::from_hex(&h.to_hex()).unwrap();
        assert_eq!(h, back);
        assert_eq!(
            serde_json::to_string(&h).unwrap(),
            format!("\"{}\"", h.to_hex())
        );
    }

    #[test]
    fn rejects_bad_hex() {
        assert_eq!(ContentHash::from_hex("zz"), Err(HashParseError));
    }
}
