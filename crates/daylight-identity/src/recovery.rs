//! Social recovery: 3-of-5 Shamir shares over a sealed copy of the
//! identity (seam S-7, F-3).
//!
//! ## Shape
//!
//! A [`RecoveryKit`] is built from a live [`Identity`]:
//!
//! 1. A random 32-byte **recovery key** seals the identity's key material
//!    exactly as the keystore does (same envelope, different AAD), giving
//!    the [`RecoveryBlob`]. The blob is inert without the key and may be
//!    kept anywhere, including on Autonomi.
//! 2. The recovery key is split with Shamir's scheme over GF(256) into
//!    `total` [`RecoveryShare`]s, any `threshold` of which reconstruct it.
//!    Shares go to guardians (people, or the reporter's own offline
//!    devices), one each, sealed to the guardian's KEM key in transit by
//!    the caller.
//!
//! Recovery is [`RecoveryKit::recover`]: `threshold` shares plus the blob
//! give back the identical [`Identity`]; the document inside is re-verified
//! against the keys, so a corrupted or substituted blob fails closed.
//!
//! ## What a share reveals
//!
//! A share carries the identity id, the kit id, its index and the
//! threshold, so a guardian knows what they hold. It reveals nothing about
//! the key below the threshold: Shamir is information-theoretically
//! hiding, so `threshold - 1` shares are exactly as useful as none.
//!
//! ## Rotation
//!
//! A recovered identity is the same key, not a new one. Recovery is for
//! *loss*; for *compromise* the reporter rotates (a new document with
//! `previous`) and publishes a revocation, then builds a fresh kit.
//!
//! The Shamir arithmetic comes from the `sharks` crate; this module
//! composes it and implements no field math itself.

use serde::{Deserialize, Serialize};
use sharks::{Share, Sharks};
use thiserror::Error;
use zeroize::Zeroizing;

use daylight_protocol::{ContentHash, IdentityId, UnixMillis};

use crate::identity::Identity;
use crate::keys::{b64_decode, b64_encode, KeyError};
use crate::keystore::{seal_identity, unseal_identity, KeystoreError, SealedBlob};

/// Recovery kit record version.
pub const RECOVERY_VERSION: u16 = 1;
/// Default threshold.
pub const DEFAULT_THRESHOLD: u8 = 3;
/// Default share count.
pub const DEFAULT_TOTAL: u8 = 5;

/// Recovery errors.
#[derive(Debug, Error)]
pub enum RecoveryError {
    /// Threshold or total out of range.
    #[error("invalid parameters: threshold {threshold} of {total}")]
    Parameters {
        /// Requested threshold.
        threshold: u8,
        /// Requested total.
        total: u8,
    },
    /// Fewer valid shares than the threshold.
    #[error("need {needed} shares, have {have}")]
    NotEnoughShares {
        /// Threshold.
        needed: u8,
        /// Distinct valid shares supplied.
        have: usize,
    },
    /// A share belongs to a different kit or identity.
    #[error("share {index} does not belong to this kit")]
    ForeignShare {
        /// The share's index.
        index: u8,
    },
    /// Share bytes malformed.
    #[error("malformed share: {0}")]
    Malformed(String),
    /// Sealing / unsealing.
    #[error(transparent)]
    Keystore(#[from] KeystoreError),
    /// Key decoding.
    #[error(transparent)]
    Key(#[from] KeyError),
    /// Randomness unavailable.
    #[error("randomness unavailable: {0}")]
    Random(String),
}

/// The sealed identity, inert without the recovery key.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryBlob {
    /// Record version.
    pub v: u16,
    /// Kit id: BLAKE3 of the canonical JSON of the sealed envelope, so
    /// shares can name the blob they open.
    pub kit_id: ContentHash,
    /// The identity this recovers.
    pub identity: IdentityId,
    /// Threshold.
    pub threshold: u8,
    /// Total shares issued.
    pub total: u8,
    /// When the kit was made.
    pub created_at: UnixMillis,
    /// The sealed key material.
    pub sealed: SealedBlob,
}

/// One guardian's share.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryShare {
    /// Record version.
    pub v: u16,
    /// The kit this share opens.
    pub kit_id: ContentHash,
    /// The identity it recovers.
    pub identity: IdentityId,
    /// Share index, 1-based.
    pub index: u8,
    /// Threshold, repeated so a guardian knows how many are needed.
    pub threshold: u8,
    /// Base64 share bytes (index byte + 32 field elements).
    pub share: String,
}

/// A recovery kit: the blob plus the shares to hand out.
#[derive(Debug)]
pub struct RecoveryKit {
    /// The sealed identity.
    pub blob: RecoveryBlob,
    /// Shares, one per guardian. Hand each out once and drop this.
    pub shares: Vec<RecoveryShare>,
}

impl RecoveryKit {
    /// Build a `threshold`-of-`total` kit for `identity`.
    pub fn create(
        identity: &Identity,
        threshold: u8,
        total: u8,
        now: UnixMillis,
    ) -> Result<Self, RecoveryError> {
        if threshold < 2 || total < threshold || total > 32 {
            return Err(RecoveryError::Parameters { threshold, total });
        }
        let mut key = Zeroizing::new([0u8; 32]);
        getrandom::getrandom(&mut *key).map_err(|e| RecoveryError::Random(e.to_string()))?;

        let aad = recovery_aad(identity.id());
        let sealed = seal_identity(identity, &key, &aad)?;
        let kit_id = ContentHash::of(
            &daylight_protocol::to_canonical_bytes(&sealed)
                .map_err(|e| KeystoreError::Blob(e.to_string()))?,
        );

        let sharks = Sharks(threshold);
        let dealer = sharks.dealer(&*key);
        let shares = dealer
            .take(total as usize)
            .enumerate()
            .map(|(i, share)| RecoveryShare {
                v: RECOVERY_VERSION,
                kit_id,
                identity: identity.id(),
                index: i as u8 + 1,
                threshold,
                share: b64_encode(&Vec::from(&share)),
            })
            .collect();

        Ok(Self {
            blob: RecoveryBlob {
                v: RECOVERY_VERSION,
                kit_id,
                identity: identity.id(),
                threshold,
                total,
                created_at: now,
                sealed,
            },
            shares,
        })
    }

    /// Recover the identity from `blob` and at least `blob.threshold`
    /// shares of the same kit. Extra or duplicate shares are ignored;
    /// foreign shares are rejected.
    pub fn recover(
        blob: &RecoveryBlob,
        shares: &[RecoveryShare],
    ) -> Result<Identity, RecoveryError> {
        let mut seen = std::collections::BTreeSet::new();
        let mut parsed: Vec<Share> = Vec::new();
        for s in shares {
            if s.kit_id != blob.kit_id || s.identity != blob.identity {
                return Err(RecoveryError::ForeignShare { index: s.index });
            }
            if !seen.insert(s.index) {
                continue;
            }
            let bytes = b64_decode(&s.share, "recovery share")?;
            let share = Share::try_from(bytes.as_slice())
                .map_err(|e| RecoveryError::Malformed(e.into()))?;
            parsed.push(share);
        }
        if parsed.len() < blob.threshold as usize {
            return Err(RecoveryError::NotEnoughShares {
                needed: blob.threshold,
                have: parsed.len(),
            });
        }
        let sharks = Sharks(blob.threshold);
        let secret = Zeroizing::new(
            sharks
                .recover(parsed.iter())
                .map_err(|e| RecoveryError::Malformed(e.into()))?,
        );
        let key: [u8; 32] = secret
            .as_slice()
            .try_into()
            .map_err(|_| RecoveryError::Malformed("recovered key is not 32 bytes".into()))?;
        let key = Zeroizing::new(key);
        let identity = unseal_identity(&blob.sealed, &key, &recovery_aad(blob.identity))?;
        if identity.id() != blob.identity {
            return Err(RecoveryError::Keystore(KeystoreError::Unseal));
        }
        Ok(identity)
    }
}

fn recovery_aad(id: IdentityId) -> Vec<u8> {
    let mut aad = b"daylight.recovery.v1:".to_vec();
    aad.extend_from_slice(id.as_bytes());
    aad
}

#[cfg(test)]
mod tests {
    use super::*;
    use daylight_protocol::IdentityKind;

    fn identity() -> Identity {
        Identity::create("Anika", IdentityKind::Reporter, 1).unwrap()
    }

    #[test]
    fn three_of_five_round_trip() {
        let id = identity();
        let kit = RecoveryKit::create(&id, 3, 5, 10).unwrap();
        assert_eq!(kit.shares.len(), 5);
        let picks = [&kit.shares[4], &kit.shares[1], &kit.shares[2]];
        let picks: Vec<RecoveryShare> = picks.into_iter().cloned().collect();
        let back = RecoveryKit::recover(&kit.blob, &picks).unwrap();
        assert_eq!(back.id(), id.id());
        assert_eq!(back.document(), id.document());
        // The recovered key signs identically.
        let msg = b"same key";
        let a = id.signing.sign_raw(msg).unwrap();
        assert!(crate::keys::verify_raw(back.signing.public_key_bytes(), msg, &a).unwrap());
    }

    #[test]
    fn two_shares_are_not_enough_and_duplicates_do_not_count() {
        let id = identity();
        let kit = RecoveryKit::create(&id, 3, 5, 10).unwrap();
        let two = vec![kit.shares[0].clone(), kit.shares[1].clone()];
        assert!(matches!(
            RecoveryKit::recover(&kit.blob, &two),
            Err(RecoveryError::NotEnoughShares { needed: 3, have: 2 })
        ));
        let dup = vec![
            kit.shares[0].clone(),
            kit.shares[1].clone(),
            kit.shares[1].clone(),
        ];
        assert!(matches!(
            RecoveryKit::recover(&kit.blob, &dup),
            Err(RecoveryError::NotEnoughShares { .. })
        ));
    }

    #[test]
    fn foreign_and_tampered_shares_fail_closed() {
        let a = identity();
        let b = identity();
        let ka = RecoveryKit::create(&a, 3, 5, 10).unwrap();
        let kb = RecoveryKit::create(&b, 3, 5, 10).unwrap();
        let mixed = vec![
            ka.shares[0].clone(),
            ka.shares[1].clone(),
            kb.shares[0].clone(),
        ];
        assert!(matches!(
            RecoveryKit::recover(&ka.blob, &mixed),
            Err(RecoveryError::ForeignShare { index: 1 })
        ));
        // A share whose bytes are altered yields a wrong key; AEAD rejects.
        let mut bad = ka.shares[2].clone();
        let mut raw = b64_decode(&bad.share, "s").unwrap();
        raw[5] ^= 0xFF;
        bad.share = b64_encode(&raw);
        let tampered = vec![ka.shares[0].clone(), ka.shares[1].clone(), bad];
        assert!(RecoveryKit::recover(&ka.blob, &tampered).is_err());
    }

    #[test]
    fn parameters_are_checked() {
        let id = identity();
        assert!(RecoveryKit::create(&id, 1, 5, 1).is_err());
        assert!(RecoveryKit::create(&id, 4, 3, 1).is_err());
        assert!(RecoveryKit::create(&id, 3, 40, 1).is_err());
    }

    #[test]
    fn blob_serializes_and_shares_carry_context() {
        let id = identity();
        let kit = RecoveryKit::create(&id, DEFAULT_THRESHOLD, DEFAULT_TOTAL, 1).unwrap();
        let json = serde_json::to_string(&kit.blob).unwrap();
        let blob: RecoveryBlob = serde_json::from_str(&json).unwrap();
        assert_eq!(blob.kit_id, kit.blob.kit_id);
        for (i, s) in kit.shares.iter().enumerate() {
            assert_eq!(s.index as usize, i + 1);
            assert_eq!(s.threshold, 3);
            assert_eq!(s.identity, id.id());
        }
        let back = RecoveryKit::recover(&blob, &kit.shares[..3]).unwrap();
        assert_eq!(back.id(), id.id());
    }
}
