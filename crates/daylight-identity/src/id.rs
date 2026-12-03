//! Identity ids and their human forms.
//!
//! An [`IdentityId`] is `blake3::derive_key("daylight.identity-id.v1",
//! ml_dsa_65_public_key)`. The domain string keeps it disjoint from x0xd's
//! agent ids (a SHA-256-family hash of the same kind of key) and from any
//! other hash of the key bytes.
//!
//! The **four-word address** is the same 32 bytes run through
//! `four-word-networking`'s `IdentityEncoder`, the encoder x0xd,
//! Communitas and Fae all use, so the words are stable across every
//! implementation that pins the same encoder version. Display only —
//! never a key.

use daylight_protocol::IdentityId;
use four_word_networking::IdentityEncoder;

/// Domain string for id derivation. Changing it changes every id; it is
/// part of the identity-document v1 contract.
pub const IDENTITY_ID_DOMAIN: &str = "daylight.identity-id.v1";

/// Derive the identity id for an ML-DSA-65 public key.
pub fn identity_id_for(signing_public_key: &[u8]) -> IdentityId {
    IdentityId::from_bytes(blake3::derive_key(IDENTITY_ID_DOMAIN, signing_public_key))
}

/// Four-word address for an id: four lowercase words joined by `-`.
pub fn four_word_address(id: &IdentityId) -> String {
    IdentityEncoder::new()
        .encode_agent(id.as_bytes())
        .map(|w| {
            w.to_string()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join("-")
        })
        // The encoder is total over 32-byte input in the pinned version;
        // the fallback keeps this function infallible if that ever changes.
        .unwrap_or_else(|_| id.fingerprint().replace(" · ", "-"))
}

/// Everything a surface needs to show who someone is. Derived, never
/// stored as truth.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct IdentityRef {
    /// The id.
    pub id: IdentityId,
    /// `4f9c · b21e · 8a30 · ee04`.
    pub fingerprint: String,
    /// `silver-dawn-pinion-quark`.
    pub four_word_address: String,
}

impl IdentityRef {
    /// Build the display forms for an id.
    pub fn for_id(id: IdentityId) -> Self {
        Self {
            fingerprint: id.fingerprint(),
            four_word_address: four_word_address(&id),
            id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_is_deterministic_and_domain_separated() {
        let pk = [7u8; 1952];
        let a = identity_id_for(&pk);
        let b = identity_id_for(&pk);
        assert_eq!(a, b);
        assert_ne!(a.as_bytes(), blake3::hash(&pk).as_bytes());
    }

    #[test]
    fn four_words_are_four_lowercase_words() {
        let id = identity_id_for(&[1u8; 1952]);
        let fwa = four_word_address(&id);
        let parts: Vec<&str> = fwa.split('-').collect();
        assert_eq!(parts.len(), 4, "{fwa}");
        assert!(
            parts
                .iter()
                .all(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase())),
            "{fwa}"
        );
        assert_eq!(four_word_address(&id), fwa);
    }
}
