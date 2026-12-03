//! A Daylight identity: the document, the keys, and the records it can
//! issue.

use daylight_protocol::{
    contexts, AgentId, Attestation, AttestationClaim, CanonicalError, ContentRef, DeviceEnrollment,
    DeviceRole, IdentityDocument, IdentityId, IdentityKind, KeyRotation, Revocation,
    RevocationTarget, SignedRecord, SigningContext, UnixMillis, ATTESTATION_VERSION,
    IDENTITY_DOCUMENT_VERSION, KEY_ROTATION_VERSION,
};
use serde::Serialize;
use thiserror::Error;
use zeroize::Zeroizing;

use crate::id::{identity_id_for, IdentityRef};
use crate::keys::{b64_encode, KemKeypair, KeyError, SigningKeypair};
use crate::sign::{sign_record, verify_record, ExpectedSigner, SignError, VerifyError};

/// Errors building or validating an identity.
#[derive(Debug, Error)]
pub enum IdentityError {
    /// Key generation or use failed.
    #[error(transparent)]
    Key(#[from] KeyError),
    /// Signing failed.
    #[error(transparent)]
    Sign(#[from] SignError),
    /// A stored document does not match the keys it was loaded with.
    #[error("identity document does not match key material: {0}")]
    Inconsistent(String),
    /// Verification failed.
    #[error(transparent)]
    Verify(#[from] VerifyError),
    /// Canonicalization failed.
    #[error(transparent)]
    Canonical(#[from] CanonicalError),
}

/// A live identity with its secrets in memory.
pub struct Identity {
    pub(crate) document: SignedRecord<IdentityDocument>,
    pub(crate) signing: SigningKeypair,
    pub(crate) kem: KemKeypair,
}

impl Identity {
    /// Mint a new identity. Generates both keypairs and self-signs the
    /// document.
    pub fn create(
        display_name: &str,
        kind: IdentityKind,
        now: UnixMillis,
    ) -> Result<Self, IdentityError> {
        let signing = SigningKeypair::generate()?;
        let kem = KemKeypair::generate()?;
        let doc = IdentityDocument {
            v: IDENTITY_DOCUMENT_VERSION,
            id: identity_id_for(signing.public_key_bytes()),
            signing_public_key: b64_encode(signing.public_key_bytes()),
            kem_public_key: b64_encode(kem.public_key_bytes()),
            display_name: display_name.to_string(),
            kind,
            issued_at: now,
            previous: None,
        };
        let document = sign_record(&signing, &ctx(contexts::IDENTITY_DOCUMENT), doc)?;
        Ok(Self {
            document,
            signing,
            kem,
        })
    }

    /// Reassemble from stored parts, checking the document against the
    /// keys so a mismatched blob can never masquerade as a valid identity.
    pub(crate) fn from_parts(
        document: SignedRecord<IdentityDocument>,
        signing: SigningKeypair,
        kem: KemKeypair,
    ) -> Result<Self, IdentityError> {
        verify_identity_document(&document)?;
        if document.record.signing_public_key != b64_encode(signing.public_key_bytes()) {
            return Err(IdentityError::Inconsistent("signing key".into()));
        }
        if document.record.kem_public_key != b64_encode(kem.public_key_bytes()) {
            return Err(IdentityError::Inconsistent("kem key".into()));
        }
        Ok(Self {
            document,
            signing,
            kem,
        })
    }

    /// The id.
    pub fn id(&self) -> IdentityId {
        self.document.record.id
    }

    /// Display forms.
    pub fn reference(&self) -> IdentityRef {
        IdentityRef::for_id(self.id())
    }

    /// The signed public document.
    pub fn document(&self) -> &SignedRecord<IdentityDocument> {
        &self.document
    }

    /// Sign any record under a context. Prefer the typed helpers below.
    pub fn sign<T: Serialize>(
        &self,
        context: &SigningContext,
        record: T,
    ) -> Result<SignedRecord<T>, SignError> {
        sign_record(&self.signing, context, record)
    }

    /// Bind an x0xd device agent to this identity.
    pub fn enroll_device(
        &self,
        agent_id: AgentId,
        agent_public_key: &[u8],
        label: &str,
        role: DeviceRole,
        now: UnixMillis,
        expires_at: Option<UnixMillis>,
    ) -> Result<SignedRecord<DeviceEnrollment>, SignError> {
        self.sign(
            &ctx(contexts::DEVICE_ENROLLMENT),
            DeviceEnrollment {
                v: 1,
                identity: self.id(),
                agent_id,
                agent_public_key: b64_encode(agent_public_key),
                label: label.to_string(),
                role,
                enrolled_at: now,
                expires_at,
            },
        )
    }

    /// Issue an attestation about `subject`.
    pub fn attest(
        &self,
        subject: IdentityId,
        claim: AttestationClaim,
        now: UnixMillis,
        expires_at: Option<UnixMillis>,
    ) -> Result<SignedRecord<Attestation>, SignError> {
        self.sign(
            &ctx(contexts::ATTESTATION),
            Attestation {
                v: ATTESTATION_VERSION,
                subject,
                issuer: self.id(),
                claim,
                issued_at: now,
                expires_at,
            },
        )
    }

    /// Revoke a record this identity issued (or its own device/document).
    pub fn revoke(
        &self,
        target: ContentRef,
        target_kind: RevocationTarget,
        reason: &str,
        now: UnixMillis,
    ) -> Result<SignedRecord<Revocation>, SignError> {
        self.sign(
            &ctx(contexts::REVOCATION),
            Revocation {
                v: 1,
                issuer: self.id(),
                target,
                target_kind,
                reason: reason.to_string(),
                revoked_at: now,
            },
        )
    }

    /// Rotate to a fresh keypair. Returns the successor identity (whose
    /// document points at this one through `previous`) and the
    /// [`KeyRotation`] signed by THIS key that authenticates the link.
    /// Publish both, then a [`Revocation`] of the old document if the
    /// rotation is for compromise.
    pub fn rotate(
        &self,
        reason: &str,
        now: UnixMillis,
    ) -> Result<(Identity, SignedRecord<KeyRotation>), IdentityError> {
        let signing = SigningKeypair::generate()?;
        let kem = KemKeypair::generate()?;
        let from = ContentRef::local(self.document.content_hash()?);
        let doc = IdentityDocument {
            v: IDENTITY_DOCUMENT_VERSION,
            id: identity_id_for(signing.public_key_bytes()),
            signing_public_key: b64_encode(signing.public_key_bytes()),
            kem_public_key: b64_encode(kem.public_key_bytes()),
            display_name: self.document.record.display_name.clone(),
            kind: self.document.record.kind,
            issued_at: now,
            previous: Some(from.clone()),
        };
        let document = sign_record(&signing, &ctx(contexts::IDENTITY_DOCUMENT), doc)?;
        let successor = Identity {
            document,
            signing,
            kem,
        };
        let rotation = self.sign(
            &ctx(contexts::KEY_ROTATION),
            KeyRotation {
                v: KEY_ROTATION_VERSION,
                from_identity: self.id(),
                from,
                to_identity: successor.id(),
                to: ContentRef::local(successor.document.content_hash()?),
                reason: reason.to_string(),
                rotated_at: now,
            },
        )?;
        Ok((successor, rotation))
    }

    /// Recover a shared secret sealed to this identity's KEM key.
    pub fn decapsulate(&self, ciphertext: &[u8]) -> Result<Zeroizing<[u8; 32]>, KeyError> {
        self.kem.decapsulate(ciphertext)
    }

    /// The signing public key, base64.
    pub fn signing_public_key_b64(&self) -> String {
        b64_encode(self.signing.public_key_bytes())
    }
}

fn ctx(s: &str) -> SigningContext {
    SigningContext::new(s).expect("built-in contexts are valid")
}

/// Verify an identity document is self-certifying: signed under the
/// document context by the very key it publishes, and `id` derives from
/// that key.
pub fn verify_identity_document(doc: &SignedRecord<IdentityDocument>) -> Result<(), VerifyError> {
    verify_record(
        doc,
        &ctx(contexts::IDENTITY_DOCUMENT),
        ExpectedSigner::Identity(&doc.record.id),
    )?;
    if doc.signature.public_key != doc.record.signing_public_key {
        return Err(VerifyError::SignerMismatch {
            found: crate::sign::signer_of(&doc.signature)?,
            expected: doc.record.id,
        });
    }
    Ok(())
}

/// Verify one link of a rotation chain: `rotation` is signed by the key
/// of `old`, names `old` and `new` by content hash, and `new.previous`
/// points back at `old`. Both documents are verified as self-certifying.
pub fn verify_key_rotation(
    old: &SignedRecord<IdentityDocument>,
    new: &SignedRecord<IdentityDocument>,
    rotation: &SignedRecord<KeyRotation>,
) -> Result<(), VerifyError> {
    verify_identity_document(old)?;
    verify_identity_document(new)?;
    verify_record(
        rotation,
        &ctx(contexts::KEY_ROTATION),
        ExpectedSigner::Identity(&old.record.id),
    )?;
    let r = &rotation.record;
    let old_hash = old.content_hash()?;
    let new_hash = new.content_hash()?;
    let ok = r.from_identity == old.record.id
        && r.to_identity == new.record.id
        && r.from.hash == old_hash
        && r.to.hash == new_hash
        && new.record.previous.as_ref().map(|p| p.hash) == Some(old_hash);
    if !ok {
        return Err(VerifyError::SignerMismatch {
            found: new.record.id,
            expected: old.record.id,
        });
    }
    Ok(())
}

/// Verify a device enrollment was signed by the identity it names.
pub fn verify_device_enrollment(enr: &SignedRecord<DeviceEnrollment>) -> Result<(), VerifyError> {
    verify_record(
        enr,
        &ctx(contexts::DEVICE_ENROLLMENT),
        ExpectedSigner::Identity(&enr.record.identity),
    )
}

/// Verify an attestation was signed by its stated issuer.
pub fn verify_attestation(att: &SignedRecord<Attestation>) -> Result<(), VerifyError> {
    verify_record(
        att,
        &ctx(contexts::ATTESTATION),
        ExpectedSigner::Identity(&att.record.issuer),
    )
}

/// Verify a revocation was signed by its stated issuer.
pub fn verify_revocation(rev: &SignedRecord<Revocation>) -> Result<(), VerifyError> {
    verify_record(
        rev,
        &ctx(contexts::REVOCATION),
        ExpectedSigner::Identity(&rev.record.issuer),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use daylight_protocol::ContentHash;

    #[test]
    fn create_yields_self_certifying_document() {
        let id = Identity::create("Anika Sharma", IdentityKind::Reporter, 1).unwrap();
        verify_identity_document(id.document()).unwrap();
        assert_eq!(
            id.document().record.id,
            identity_id_for(id.signing.public_key_bytes())
        );
        let r = id.reference();
        assert_eq!(r.id, id.id());
        assert_eq!(r.four_word_address.split('-').count(), 4);
    }

    #[test]
    fn rotation_chain_verifies_and_forged_succession_fails() {
        let old = Identity::create("Anika", IdentityKind::Reporter, 1).unwrap();
        let (new, rotation) = old.rotate("scheduled", 2).unwrap();
        assert_ne!(old.id(), new.id());
        assert_eq!(
            new.document().record.previous.as_ref().unwrap().hash,
            old.document().content_hash().unwrap()
        );
        verify_key_rotation(old.document(), new.document(), &rotation).unwrap();

        // An impostor cannot claim succession: their document points at
        // `old` but no rotation signed by `old` names them.
        let impostor = Identity::create("Anika", IdentityKind::Reporter, 3).unwrap();
        assert!(verify_key_rotation(old.document(), impostor.document(), &rotation).is_err());
        // Nor can the rotation be re-pointed by a third party.
        let mut forged = rotation.clone();
        forged.record.to_identity = impostor.id();
        assert!(verify_key_rotation(old.document(), new.document(), &forged).is_err());
    }

    #[test]
    fn tampered_document_id_is_rejected() {
        let id = Identity::create("A", IdentityKind::Reporter, 1).unwrap();
        let mut doc = id.document().clone();
        doc.record.id = IdentityId::from_bytes([0; 32]);
        assert!(verify_identity_document(&doc).is_err());
    }

    #[test]
    fn device_enrollment_attestation_revocation_verify_and_bind_issuer() {
        let reporter = Identity::create("R", IdentityKind::Reporter, 10).unwrap();
        let outlet = Identity::create("O", IdentityKind::Outlet, 10).unwrap();

        let enr = reporter
            .enroll_device(
                AgentId("ab".repeat(32)),
                &[3u8; 1952],
                "phone",
                DeviceRole::Primary,
                11,
                None,
            )
            .unwrap();
        verify_device_enrollment(&enr).unwrap();

        let att = outlet
            .attest(
                reporter.id(),
                AttestationClaim::OutletEndorsement {
                    role: "staff".into(),
                },
                12,
                None,
            )
            .unwrap();
        verify_attestation(&att).unwrap();
        // Forged issuer field is caught because the key must derive to it.
        let mut forged = att.clone();
        forged.record.issuer = reporter.id();
        assert!(verify_attestation(&forged).is_err());

        let rev = outlet
            .revoke(
                ContentRef::local(ContentHash::of(b"att")),
                RevocationTarget::Attestation,
                "left",
                13,
            )
            .unwrap();
        verify_revocation(&rev).unwrap();
    }
}
