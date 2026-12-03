//! Posting bonds and filing proofs, and verifying both.
//!
//! Every signature is `DST(context, JCS(record))` (ADR-0004). Verifiers
//! check the JSON as received and the signer binding, never just the
//! math: a bond is signed by its `funder`, a proof by its `challenger`.

use daylight_identity::{
    verify_record, verify_signed_json, ExpectedSigner, Identity, SignError, VerifyError,
};
use daylight_protocol::{
    contexts, Bond, CanonicalError, ContentRef, EscrowRef, IdentityId, Offense, SignedRecord,
    SigningContext, SlashProof, UnixMillis, BOND_ASSET_USDC, BOND_VERSION, SLASH_PROOF_VERSION,
};
use serde_json::Value;
use thiserror::Error;

/// Errors from building or verifying accountability records.
#[derive(Debug, Error)]
pub enum RecordError {
    /// Signing failed.
    #[error(transparent)]
    Sign(#[from] SignError),
    /// The signature or signer binding does not hold.
    #[error(transparent)]
    Verify(#[from] VerifyError),
    /// Canonicalization failed.
    #[error(transparent)]
    Canonical(#[from] CanonicalError),
    /// JSON is not a record of the expected shape.
    #[error("malformed record: {0}")]
    Malformed(String),
    /// The record verifies but its content is not acceptable (wrong
    /// version, zero amount, unknown asset, proof filed against a
    /// different bond or identity).
    #[error("binding: {0}")]
    Binding(String),
}

/// Result alias.
pub type Result<T> = std::result::Result<T, RecordError>;

fn ctx(s: &str) -> SigningContext {
    SigningContext::new(s).expect("built-in contexts are valid")
}

/// What a funder puts up. `funder` is the signer and is filled in by
/// [`post_bond`]; when `identity != funder` this is third-party bonding
/// (ADR-0010), allowed in the record format from day one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BondInput {
    /// The identity whose conduct the bond backs.
    pub identity: IdentityId,
    /// Amount in the asset's minor unit (USDC: 6 decimals). Must be > 0.
    pub amount_minor: u64,
    /// Where the funds are held.
    pub escrow: EscrowRef,
    /// The bond cannot be withdrawn before this time.
    pub locked_until: UnixMillis,
    /// When posted, funder-asserted.
    pub posted_at: UnixMillis,
}

/// Sign a [`Bond`] under [`contexts::BOND`] with the funder's key.
pub fn post_bond(funder: &Identity, input: BondInput) -> Result<SignedRecord<Bond>> {
    if input.amount_minor == 0 {
        return Err(RecordError::Binding("bond amount must be > 0".into()));
    }
    let bond = Bond {
        v: BOND_VERSION,
        identity: input.identity,
        funder: funder.id(),
        amount_minor: input.amount_minor,
        asset: BOND_ASSET_USDC.to_string(),
        escrow: input.escrow,
        locked_until: input.locked_until,
        posted_at: input.posted_at,
    };
    Ok(funder.sign(&ctx(contexts::BOND), bond)?)
}

/// What a challenger files. `challenger` is the signer and is filled in
/// by [`file_proof`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofInput {
    /// The bond record the proof is filed against.
    pub bond: ContentRef,
    /// The identity accused; must equal the bond's `identity`.
    pub accused: IdentityId,
    /// The offense and the records that prove it.
    pub offense: Offense,
    /// When filed, challenger-asserted.
    pub filed_at: UnixMillis,
}

/// Sign a [`SlashProof`] under [`contexts::SLASH_PROOF`] with the
/// challenger's key. Filing is cheap and proves nothing by itself; the
/// proof is evaluated by [`crate::evaluate_proof`].
pub fn file_proof(challenger: &Identity, input: ProofInput) -> Result<SignedRecord<SlashProof>> {
    let proof = SlashProof {
        v: SLASH_PROOF_VERSION,
        challenger: challenger.id(),
        bond: input.bond,
        accused: input.accused,
        offense: input.offense,
        filed_at: input.filed_at,
    };
    Ok(challenger.sign(&ctx(contexts::SLASH_PROOF), proof)?)
}

fn bond_content_ok(bond: &Bond) -> Result<()> {
    if bond.v != BOND_VERSION {
        return Err(RecordError::Binding(format!(
            "bond version {} is not {BOND_VERSION}",
            bond.v
        )));
    }
    if bond.amount_minor == 0 {
        return Err(RecordError::Binding("bond amount is zero".into()));
    }
    if bond.asset != BOND_ASSET_USDC {
        return Err(RecordError::Binding(format!(
            "bond asset {:?} is not {BOND_ASSET_USDC}",
            bond.asset
        )));
    }
    Ok(())
}

/// Verify a bond held as a struct: signature under [`contexts::BOND`],
/// signer is `funder`, version and asset are the v1 ones, amount > 0.
///
/// Re-serializes the struct; prefer [`verify_bond_json`] for a record
/// that came from storage or the network.
pub fn verify_bond(bond: &SignedRecord<Bond>) -> Result<()> {
    verify_record(
        bond,
        &ctx(contexts::BOND),
        ExpectedSigner::Identity(&bond.record.funder),
    )?;
    bond_content_ok(&bond.record)
}

/// Verify a bond from its JSON as received and return the parsed record.
pub fn verify_bond_json(raw: &Value) -> Result<SignedRecord<Bond>> {
    let bond: SignedRecord<Bond> =
        serde_json::from_value(raw.clone()).map_err(|e| RecordError::Malformed(e.to_string()))?;
    verify_signed_json(
        raw,
        &ctx(contexts::BOND),
        ExpectedSigner::Identity(&bond.record.funder),
    )?;
    bond_content_ok(&bond.record)?;
    Ok(bond)
}

fn proof_content_ok(proof: &SlashProof) -> Result<()> {
    if proof.v != SLASH_PROOF_VERSION {
        return Err(RecordError::Binding(format!(
            "slash proof version {} is not {SLASH_PROOF_VERSION}",
            proof.v
        )));
    }
    Ok(())
}

/// Verify a proof's signature: under [`contexts::SLASH_PROOF`], signer
/// is `challenger`. Says nothing about whether the offense is proven.
pub fn verify_proof_signature(proof: &SignedRecord<SlashProof>) -> Result<()> {
    verify_record(
        proof,
        &ctx(contexts::SLASH_PROOF),
        ExpectedSigner::Identity(&proof.record.challenger),
    )?;
    proof_content_ok(&proof.record)
}

/// Verify a proof's signature from its JSON as received and return the
/// parsed record.
pub fn verify_proof_signature_json(raw: &Value) -> Result<SignedRecord<SlashProof>> {
    let proof: SignedRecord<SlashProof> =
        serde_json::from_value(raw.clone()).map_err(|e| RecordError::Malformed(e.to_string()))?;
    verify_signed_json(
        raw,
        &ctx(contexts::SLASH_PROOF),
        ExpectedSigner::Identity(&proof.record.challenger),
    )?;
    proof_content_ok(&proof.record)?;
    Ok(proof)
}

/// Bind a proof to the bond it names: `proof.accused == bond.identity`
/// and `proof.bond.hash` is the bond record's content hash. The bond
/// itself must already have passed [`verify_bond`] or
/// [`verify_bond_json`]; this function does not repeat that.
pub fn verify_proof_against_bond(
    proof: &SignedRecord<SlashProof>,
    bond: &SignedRecord<Bond>,
) -> Result<()> {
    if proof.record.accused != bond.record.identity {
        return Err(RecordError::Binding(format!(
            "proof accuses {} but the bond backs {}",
            proof.record.accused, bond.record.identity
        )));
    }
    let bond_hash = bond.content_hash()?;
    if proof.record.bond.hash != bond_hash {
        return Err(RecordError::Binding(format!(
            "proof names bond {} but the bond record hashes to {bond_hash}",
            proof.record.bond.hash
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use daylight_protocol::{ContentHash, IdentityKind};

    fn escrow() -> EscrowRef {
        EscrowRef {
            substrate: "memory".into(),
            reference: "b-1".into(),
        }
    }

    fn bond_input(identity: IdentityId) -> BondInput {
        BondInput {
            identity,
            amount_minor: 1_000_000,
            escrow: escrow(),
            locked_until: 2_000,
            posted_at: 1_000,
        }
    }

    #[test]
    fn bond_verifies_and_binds_the_funder() {
        let funder = Identity::create("F", IdentityKind::Outlet, 1).unwrap();
        let reporter = Identity::create("R", IdentityKind::Reporter, 1).unwrap();
        let bond = post_bond(&funder, bond_input(reporter.id())).unwrap();
        assert_eq!(bond.record.funder, funder.id());
        assert_eq!(bond.record.identity, reporter.id());
        verify_bond(&bond).unwrap();
        let raw = serde_json::to_value(&bond).unwrap();
        assert_eq!(verify_bond_json(&raw).unwrap(), bond);

        // Tampered amount: the signature no longer covers the record.
        let mut tampered = bond.clone();
        tampered.record.amount_minor += 1;
        assert!(matches!(
            verify_bond(&tampered),
            Err(RecordError::Verify(VerifyError::BadSignature))
        ));
        let mut raw_t = raw.clone();
        raw_t["record"]["amount_minor"] = serde_json::json!(5);
        assert!(verify_bond_json(&raw_t).is_err());

        // Re-signed by someone else while keeping `funder`: signer mismatch.
        let mallory = Identity::create("M", IdentityKind::Reporter, 1).unwrap();
        let forged = mallory
            .sign(&ctx(contexts::BOND), bond.record.clone())
            .unwrap();
        assert!(matches!(
            verify_bond(&forged),
            Err(RecordError::Verify(VerifyError::SignerMismatch { .. }))
        ));

        // Signed under the wrong context: refused before the math.
        let wrong_ctx = funder
            .sign(&ctx(contexts::ATTESTATION), bond.record.clone())
            .unwrap();
        assert!(matches!(
            verify_bond(&wrong_ctx),
            Err(RecordError::Verify(VerifyError::ContextMismatch { .. }))
        ));
    }

    #[test]
    fn zero_amount_and_foreign_asset_are_not_bonds() {
        let funder = Identity::create("F", IdentityKind::Outlet, 1).unwrap();
        let mut input = bond_input(funder.id());
        input.amount_minor = 0;
        assert!(matches!(
            post_bond(&funder, input),
            Err(RecordError::Binding(_))
        ));
        let mut record = post_bond(&funder, bond_input(funder.id())).unwrap().record;
        record.asset = "DAYLIGHT".into();
        let signed = funder.sign(&ctx(contexts::BOND), record).unwrap();
        assert!(matches!(verify_bond(&signed), Err(RecordError::Binding(_))));
    }

    #[test]
    fn proof_verifies_and_binds_challenger_and_bond() {
        let funder = Identity::create("F", IdentityKind::Outlet, 1).unwrap();
        let challenger = Identity::create("C", IdentityKind::Reporter, 1).unwrap();
        let bond = post_bond(&funder, bond_input(funder.id())).unwrap();
        let bond_ref = ContentRef::local(bond.content_hash().unwrap());
        let proof = file_proof(
            &challenger,
            ProofInput {
                bond: bond_ref.clone(),
                accused: funder.id(),
                offense: Offense::Equivocation {
                    a: ContentRef::local(ContentHash::of(b"a")),
                    b: ContentRef::local(ContentHash::of(b"b")),
                },
                filed_at: 3,
            },
        )
        .unwrap();
        verify_proof_signature(&proof).unwrap();
        let raw = serde_json::to_value(&proof).unwrap();
        assert_eq!(verify_proof_signature_json(&raw).unwrap(), proof);
        verify_proof_against_bond(&proof, &bond).unwrap();

        // Accusing someone the bond does not back.
        let mut other = proof.clone();
        other.record.accused = challenger.id();
        assert!(matches!(
            verify_proof_against_bond(&other, &bond),
            Err(RecordError::Binding(_))
        ));

        // Naming a different bond.
        let mut wrong_bond = proof.clone();
        wrong_bond.record.bond = ContentRef::local(ContentHash::of(b"other"));
        assert!(matches!(
            verify_proof_against_bond(&wrong_bond, &bond),
            Err(RecordError::Binding(_))
        ));

        // Forged challenger.
        let mut forged = proof.clone();
        forged.record.challenger = funder.id();
        assert!(matches!(
            verify_proof_signature(&forged),
            Err(RecordError::Verify(VerifyError::SignerMismatch { .. }))
        ));
    }
}
