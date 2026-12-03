//! Signing and verifying protocol records.
//!
//! `sign_record` produces a [`SignedRecord`] whose signature covers
//! `DST(context, canonical_json(record))` (see
//! `daylight_protocol::signing`). `verify_record` is the single verifier
//! for every Daylight signature, identity-key or device-key alike, and
//! it always checks three things:
//!
//! 1. the scheme and context are the ones expected for this record type;
//! 2. the ML-DSA-65 signature verifies under the embedded public key;
//! 3. **the embedded public key is the key the caller expected** — either
//!    by identity id (derived from the key) or by raw device key bytes.
//!
//! Step 3 is what stops an attacker substituting their own key and
//! signature on an otherwise valid record. A verifier that skips it has
//! checked math, not provenance.

use daylight_protocol::signing::{ML_DSA_65_PUBLIC_KEY_LEN, ML_DSA_65_SIGNATURE_LEN};
use daylight_protocol::{
    to_canonical_bytes, CanonicalError, IdentityId, Signature, SignedRecord, SigningContext,
    SIGNATURE_SCHEME,
};
use serde::Serialize;
use thiserror::Error;

use crate::id::identity_id_for;
use crate::keys::{b64_decode, b64_encode, verify_raw, KeyError, SigningKeypair};

/// Verification failures. `Err` always means "reject the record".
#[derive(Debug, Error)]
pub enum VerifyError {
    /// The record could not be canonicalized.
    #[error("canonicalize: {0}")]
    Canonical(#[from] CanonicalError),
    /// Scheme string is not one this verifier knows.
    #[error("unsupported signature scheme {0:?}")]
    UnsupportedScheme(String),
    /// The signature was made under a different context than this record
    /// type requires (cross-type replay attempt or a bug).
    #[error("signature context {found:?} does not match expected {expected:?}")]
    ContextMismatch {
        /// What the signature says.
        found: String,
        /// What this record type requires.
        expected: String,
    },
    /// Key or signature bytes malformed.
    #[error(transparent)]
    Key(#[from] KeyError),
    /// The embedded key is not the expected signer's key.
    #[error("signer mismatch: signature carries key for {found}, expected {expected}")]
    SignerMismatch {
        /// Identity id derived from the embedded key.
        found: IdentityId,
        /// The id the caller required.
        expected: IdentityId,
    },
    /// The embedded key is not the expected device key.
    #[error("device key mismatch")]
    DeviceKeyMismatch,
    /// Well-formed inputs; the math says no.
    #[error("signature does not verify")]
    BadSignature,
    /// JSON is missing `record` or `signature`.
    #[error("signed record JSON missing field {0:?}")]
    MissingField(&'static str),
    /// Signature JSON malformed.
    #[error("signature malformed: {0}")]
    Malformed(String),
}

/// Sign a record with an identity's signing key.
pub fn sign_record<T: Serialize>(
    keypair: &SigningKeypair,
    context: &SigningContext,
    record: T,
) -> Result<SignedRecord<T>, SignError> {
    let payload = to_canonical_bytes(&record)?;
    let input = context.signing_input(&payload);
    let sig = keypair.sign_raw(&input)?;
    Ok(SignedRecord {
        record,
        signature: Signature {
            scheme: SIGNATURE_SCHEME.to_string(),
            context: context.clone(),
            public_key: b64_encode(keypair.public_key_bytes()),
            signature: b64_encode(&sig),
        },
    })
}

/// Signing failures.
#[derive(Debug, Error)]
pub enum SignError {
    /// The record could not be canonicalized.
    #[error("canonicalize: {0}")]
    Canonical(#[from] CanonicalError),
    /// The key refused.
    #[error(transparent)]
    Key(#[from] KeyError),
}

/// Who a signature must come from.
#[derive(Debug, Clone, Copy)]
pub enum ExpectedSigner<'a> {
    /// A Daylight identity: the embedded key must derive to this id.
    Identity(&'a IdentityId),
    /// A device agent key: the embedded key must equal these bytes.
    DeviceKey(&'a [u8]),
    /// Any key. Only for records whose signer binding is checked by the
    /// caller afterwards (for example, an identity document, whose `id`
    /// field is checked against the key by `verify_identity_document`).
    Any,
}

/// The identity id the signature's embedded key derives to.
pub fn signer_of(sig: &Signature) -> Result<IdentityId, VerifyError> {
    let pk = decode_public_key(sig)?;
    Ok(identity_id_for(&pk))
}

fn decode_public_key(sig: &Signature) -> Result<Vec<u8>, VerifyError> {
    let pk = b64_decode(&sig.public_key, "signature.public_key")?;
    if pk.len() != ML_DSA_65_PUBLIC_KEY_LEN {
        return Err(KeyError::Malformed {
            what: "ml-dsa-65 public key",
            detail: format!(
                "expected {ML_DSA_65_PUBLIC_KEY_LEN} bytes, got {}",
                pk.len()
            ),
        }
        .into());
    }
    Ok(pk)
}

/// Verify a signed record. See the module docs for what is checked.
///
/// Prefer [`verify_signed_json`] when the record arrived as JSON from
/// storage or the network: it verifies over the bytes as received, so a
/// record written by a newer client with fields this build does not know
/// still verifies. This function re-serializes `T`, which is correct only
/// when `T` is the complete record.
pub fn verify_record<T: Serialize>(
    signed: &SignedRecord<T>,
    expected_context: &SigningContext,
    expected_signer: ExpectedSigner<'_>,
) -> Result<(), VerifyError> {
    let payload = to_canonical_bytes(&signed.record)?;
    verify_payload(
        &signed.signature,
        &payload,
        expected_context,
        expected_signer,
    )
}

/// Verify a signed record given as parsed JSON (`{"record": …,
/// "signature": …}`). The canonical bytes are computed from the JSON
/// value as received, never from a re-serialized struct.
pub fn verify_signed_json(
    value: &serde_json::Value,
    expected_context: &SigningContext,
    expected_signer: ExpectedSigner<'_>,
) -> Result<(), VerifyError> {
    let record = value
        .get("record")
        .ok_or(VerifyError::MissingField("record"))?;
    let sig_value = value
        .get("signature")
        .ok_or(VerifyError::MissingField("signature"))?;
    let signature: Signature = serde_json::from_value(sig_value.clone())
        .map_err(|e| VerifyError::Malformed(e.to_string()))?;
    let payload = daylight_protocol::canonical::canonicalize_value(record)?;
    verify_payload(&signature, &payload, expected_context, expected_signer)
}

fn verify_payload(
    sig: &Signature,
    payload: &[u8],
    expected_context: &SigningContext,
    expected_signer: ExpectedSigner<'_>,
) -> Result<(), VerifyError> {
    if sig.scheme != SIGNATURE_SCHEME {
        return Err(VerifyError::UnsupportedScheme(sig.scheme.clone()));
    }
    if &sig.context != expected_context {
        return Err(VerifyError::ContextMismatch {
            found: sig.context.as_str().to_string(),
            expected: expected_context.as_str().to_string(),
        });
    }
    let pk = decode_public_key(sig)?;
    match expected_signer {
        ExpectedSigner::Identity(expected) => {
            let found = identity_id_for(&pk);
            if &found != expected {
                return Err(VerifyError::SignerMismatch {
                    found,
                    expected: *expected,
                });
            }
        }
        ExpectedSigner::DeviceKey(bytes) => {
            if pk.as_slice() != bytes {
                return Err(VerifyError::DeviceKeyMismatch);
            }
        }
        ExpectedSigner::Any => {}
    }
    let sig_bytes = b64_decode(&sig.signature, "signature.signature")?;
    if sig_bytes.len() != ML_DSA_65_SIGNATURE_LEN {
        return Err(KeyError::Malformed {
            what: "ml-dsa-65 signature",
            detail: format!(
                "expected {ML_DSA_65_SIGNATURE_LEN} bytes, got {}",
                sig_bytes.len()
            ),
        }
        .into());
    }
    let input = sig.context.signing_input(payload);
    if verify_raw(&pk, &input, &sig_bytes)? {
        Ok(())
    } else {
        Err(VerifyError::BadSignature)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use daylight_protocol::contexts;

    #[derive(Serialize, serde::Deserialize, PartialEq, Debug, Clone)]
    struct Note {
        text: String,
        n: u32,
    }

    #[test]
    fn sign_then_verify_binds_context_and_signer() {
        let kp = SigningKeypair::generate().unwrap();
        let me = identity_id_for(kp.public_key_bytes());
        let ctx = SigningContext::new(contexts::ATTESTATION).unwrap();
        let signed = sign_record(
            &kp,
            &ctx,
            Note {
                text: "hi".into(),
                n: 1,
            },
        )
        .unwrap();

        verify_record(&signed, &ctx, ExpectedSigner::Identity(&me)).unwrap();
        verify_record(
            &signed,
            &ctx,
            ExpectedSigner::DeviceKey(kp.public_key_bytes()),
        )
        .unwrap();
        verify_record(&signed, &ctx, ExpectedSigner::Any).unwrap();
        assert_eq!(signer_of(&signed.signature).unwrap(), me);

        // Wrong context → replay across record types is refused before math.
        let other_ctx = SigningContext::new(contexts::PUBLICATION).unwrap();
        assert!(matches!(
            verify_record(&signed, &other_ctx, ExpectedSigner::Any),
            Err(VerifyError::ContextMismatch { .. })
        ));

        // Wrong expected signer.
        let stranger = identity_id_for(&[9u8; 1952]);
        assert!(matches!(
            verify_record(&signed, &ctx, ExpectedSigner::Identity(&stranger)),
            Err(VerifyError::SignerMismatch { .. })
        ));

        // Tampered record.
        let mut tampered = signed.clone();
        tampered.record.n = 2;
        assert!(matches!(
            verify_record(&tampered, &ctx, ExpectedSigner::Identity(&me)),
            Err(VerifyError::BadSignature)
        ));

        // Key substitution: attacker re-signs with their own key.
        let attacker = SigningKeypair::generate().unwrap();
        let forged = sign_record(&attacker, &ctx, signed.record.clone()).unwrap();
        assert!(matches!(
            verify_record(&forged, &ctx, ExpectedSigner::Identity(&me)),
            Err(VerifyError::SignerMismatch { .. })
        ));
    }

    #[test]
    fn verify_signed_json_tolerates_fields_this_build_does_not_know() {
        let kp = SigningKeypair::generate().unwrap();
        let me = identity_id_for(kp.public_key_bytes());
        let ctx = SigningContext::new(contexts::PUBLICATION).unwrap();
        // A "newer" record with an extra field, signed by its author.
        let newer = serde_json::json!({"text": "t", "n": 1, "future_field": {"x": [1, 2]}});
        let signed = sign_record(&kp, &ctx, newer).unwrap();
        let as_json = serde_json::to_value(&signed).unwrap();
        verify_signed_json(&as_json, &ctx, ExpectedSigner::Identity(&me)).unwrap();
        // Parsing into this build's narrower struct then re-serializing
        // would drop `future_field` and fail — which is why readers verify
        // the JSON as received.
        let narrowed: SignedRecord<Note> = serde_json::from_value(as_json.clone()).unwrap();
        assert!(matches!(
            verify_record(&narrowed, &ctx, ExpectedSigner::Identity(&me)),
            Err(VerifyError::BadSignature)
        ));
        // Tampering the JSON is caught.
        let mut bad = as_json;
        bad["record"]["n"] = serde_json::json!(2);
        assert!(matches!(
            verify_signed_json(&bad, &ctx, ExpectedSigner::Identity(&me)),
            Err(VerifyError::BadSignature)
        ));
    }

    #[test]
    fn signature_json_shape() {
        let kp = SigningKeypair::generate().unwrap();
        let ctx = SigningContext::new(contexts::PUBLICATION).unwrap();
        let signed = sign_record(
            &kp,
            &ctx,
            Note {
                text: "t".into(),
                n: 0,
            },
        )
        .unwrap();
        let v = serde_json::to_value(&signed).unwrap();
        assert_eq!(v["signature"]["scheme"], SIGNATURE_SCHEME);
        assert_eq!(v["signature"]["context"], contexts::PUBLICATION);
        assert!(v["signature"]["public_key"].is_string());
        assert!(v["signature"]["signature"].is_string());
        assert_eq!(v["record"]["text"], "t");
    }
}
