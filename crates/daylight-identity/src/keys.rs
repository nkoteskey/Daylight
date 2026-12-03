//! PQC keypairs. Thin wrappers over `saorsa-pqc`; Daylight never
//! implements a primitive.
//!
//! - Signing: ML-DSA-65 (FIPS 204), the same algorithm and crate x0xd uses
//!   for agent identity.
//! - Key exchange: ML-KEM-768 (FIPS 203), for sealing source submissions
//!   to a reporter.
//!
//! No hybrid composition and no classical fallback (owner decision
//! 2026-05-14).

use base64::Engine;
use saorsa_pqc::pqc::types::{
    MlDsaPublicKey, MlDsaSecretKey, MlDsaSignature, MlKemCiphertext, MlKemPublicKey,
    MlKemSecretKey, SharedSecret,
};
use saorsa_pqc::pqc::{MlDsa65, MlDsaOperations, MlKem768, MlKemOperations};
use thiserror::Error;
use zeroize::Zeroizing;

/// Errors from key operations.
#[derive(Debug, Error)]
pub enum KeyError {
    /// The underlying PQC library refused an operation.
    #[error("pqc: {0}")]
    Pqc(String),
    /// Key or signature bytes had the wrong length or failed to decode.
    #[error("malformed {what}: {detail}")]
    Malformed {
        /// Which object.
        what: &'static str,
        /// Why.
        detail: String,
    },
}

fn pqc<E: std::fmt::Debug>(e: E) -> KeyError {
    KeyError::Pqc(format!("{e:?}"))
}

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// Base64 (standard, padded) helpers shared by the signing surface.
pub fn b64_encode(bytes: &[u8]) -> String {
    B64.encode(bytes)
}

/// Decode standard base64.
pub fn b64_decode(s: &str, what: &'static str) -> Result<Vec<u8>, KeyError> {
    B64.decode(s).map_err(|e| KeyError::Malformed {
        what,
        detail: e.to_string(),
    })
}

/// An ML-DSA-65 keypair. The secret half zeroizes on drop.
pub struct SigningKeypair {
    public: MlDsaPublicKey,
    secret: MlDsaSecretKey,
}

impl SigningKeypair {
    /// Generate a fresh keypair from the OS CSPRNG.
    pub fn generate() -> Result<Self, KeyError> {
        let (public, secret) = MlDsa65.generate_keypair().map_err(pqc)?;
        Ok(Self { public, secret })
    }

    /// Public key bytes (1952).
    pub fn public_key_bytes(&self) -> &[u8] {
        self.public.as_bytes()
    }

    /// Secret key bytes (4032), zeroized when the guard drops. Only the
    /// keystore should call this.
    pub(crate) fn secret_key_bytes(&self) -> Zeroizing<Vec<u8>> {
        Zeroizing::new(self.secret.as_bytes().to_vec())
    }

    /// Rebuild from stored bytes.
    pub(crate) fn from_bytes(public: &[u8], secret: &[u8]) -> Result<Self, KeyError> {
        let public = MlDsaPublicKey::from_bytes(public).map_err(|e| KeyError::Malformed {
            what: "ml-dsa-65 public key",
            detail: format!("{e:?}"),
        })?;
        let secret = MlDsaSecretKey::from_bytes(secret).map_err(|e| KeyError::Malformed {
            what: "ml-dsa-65 secret key",
            detail: format!("{e:?}"),
        })?;
        Ok(Self { public, secret })
    }

    /// Detached signature over `message` (the caller supplies the full
    /// signing input, see `daylight_protocol::signing`).
    pub fn sign_raw(&self, message: &[u8]) -> Result<Vec<u8>, KeyError> {
        let sig = MlDsa65.sign(&self.secret, message).map_err(pqc)?;
        Ok(sig.as_bytes().to_vec())
    }
}

/// Verify a detached ML-DSA-65 signature. Stateless; usable by any
/// reader without an identity of its own.
///
/// `Ok(false)` means well-formed inputs whose signature does not match.
/// `Err` means the inputs themselves were malformed.
pub fn verify_raw(public_key: &[u8], message: &[u8], signature: &[u8]) -> Result<bool, KeyError> {
    let pk = MlDsaPublicKey::from_bytes(public_key).map_err(|e| KeyError::Malformed {
        what: "ml-dsa-65 public key",
        detail: format!("{e:?}"),
    })?;
    let sig = MlDsaSignature::from_bytes(signature).map_err(|e| KeyError::Malformed {
        what: "ml-dsa-65 signature",
        detail: format!("{e:?}"),
    })?;
    MlDsa65.verify(&pk, message, &sig).map_err(pqc)
}

/// An ML-KEM-768 keypair. The secret half zeroizes on drop.
pub struct KemKeypair {
    public: MlKemPublicKey,
    secret: MlKemSecretKey,
}

impl KemKeypair {
    /// Generate a fresh keypair.
    pub fn generate() -> Result<Self, KeyError> {
        let (public, secret) = MlKem768.generate_keypair().map_err(pqc)?;
        Ok(Self { public, secret })
    }

    /// Public key bytes (1184).
    pub fn public_key_bytes(&self) -> &[u8] {
        self.public.as_bytes()
    }

    pub(crate) fn secret_key_bytes(&self) -> Zeroizing<Vec<u8>> {
        Zeroizing::new(self.secret.as_bytes().to_vec())
    }

    pub(crate) fn from_bytes(public: &[u8], secret: &[u8]) -> Result<Self, KeyError> {
        let public = MlKemPublicKey::from_bytes(public).map_err(|e| KeyError::Malformed {
            what: "ml-kem-768 public key",
            detail: format!("{e:?}"),
        })?;
        let secret = MlKemSecretKey::from_bytes(secret).map_err(|e| KeyError::Malformed {
            what: "ml-kem-768 secret key",
            detail: format!("{e:?}"),
        })?;
        Ok(Self { public, secret })
    }

    /// Recover the shared secret from a ciphertext produced by
    /// [`encapsulate_to`] against this keypair's public key.
    pub fn decapsulate(&self, ciphertext: &[u8]) -> Result<Zeroizing<[u8; 32]>, KeyError> {
        let ct = MlKemCiphertext::from_bytes(ciphertext).map_err(|e| KeyError::Malformed {
            what: "ml-kem-768 ciphertext",
            detail: format!("{e:?}"),
        })?;
        let ss: SharedSecret = MlKem768.decapsulate(&self.secret, &ct).map_err(pqc)?;
        let mut out = Zeroizing::new([0u8; 32]);
        out.copy_from_slice(ss.as_bytes());
        Ok(out)
    }
}

/// Encapsulate to a recipient's ML-KEM-768 public key. Returns
/// `(ciphertext, shared_secret)`.
pub fn encapsulate_to(public_key: &[u8]) -> Result<(Vec<u8>, Zeroizing<[u8; 32]>), KeyError> {
    let pk = MlKemPublicKey::from_bytes(public_key).map_err(|e| KeyError::Malformed {
        what: "ml-kem-768 public key",
        detail: format!("{e:?}"),
    })?;
    let (ct, ss) = MlKem768.encapsulate(&pk).map_err(pqc)?;
    let mut out = Zeroizing::new([0u8; 32]);
    out.copy_from_slice(ss.as_bytes());
    Ok((ct.as_bytes().to_vec(), out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use daylight_protocol::signing::{ML_DSA_65_PUBLIC_KEY_LEN, ML_DSA_65_SIGNATURE_LEN};

    #[test]
    fn sign_verify_round_trip_and_sizes() {
        let kp = SigningKeypair::generate().unwrap();
        assert_eq!(kp.public_key_bytes().len(), ML_DSA_65_PUBLIC_KEY_LEN);
        let sig = kp.sign_raw(b"hello").unwrap();
        assert_eq!(sig.len(), ML_DSA_65_SIGNATURE_LEN);
        assert!(verify_raw(kp.public_key_bytes(), b"hello", &sig).unwrap());
        assert!(!verify_raw(kp.public_key_bytes(), b"hellp", &sig).unwrap());
        let other = SigningKeypair::generate().unwrap();
        assert!(!verify_raw(other.public_key_bytes(), b"hello", &sig).unwrap());
    }

    #[test]
    fn malformed_inputs_error_rather_than_false() {
        assert!(matches!(
            verify_raw(&[0u8; 3], b"x", &[0u8; 3]),
            Err(KeyError::Malformed { .. })
        ));
    }

    #[test]
    fn kem_round_trip() {
        let kp = KemKeypair::generate().unwrap();
        let (ct, ss_sender) = encapsulate_to(kp.public_key_bytes()).unwrap();
        let ss_recipient = kp.decapsulate(&ct).unwrap();
        assert_eq!(*ss_sender, *ss_recipient);
    }

    #[test]
    fn keys_round_trip_through_bytes() {
        let kp = SigningKeypair::generate().unwrap();
        let back =
            SigningKeypair::from_bytes(kp.public_key_bytes(), &kp.secret_key_bytes()).unwrap();
        let sig = back.sign_raw(b"m").unwrap();
        assert!(verify_raw(kp.public_key_bytes(), b"m", &sig).unwrap());

        let kem = KemKeypair::generate().unwrap();
        let back = KemKeypair::from_bytes(kem.public_key_bytes(), &kem.secret_key_bytes()).unwrap();
        let (ct, ss) = encapsulate_to(kem.public_key_bytes()).unwrap();
        assert_eq!(*back.decapsulate(&ct).unwrap(), *ss);
    }
}
