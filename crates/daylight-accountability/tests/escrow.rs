//! MemoryEscrow: funds move only on `Proven`, only once, and only back
//! to the funder after the lock.

mod common;

use common::*;
use daylight_accountability::{
    file_proof, BondState, Escrow, EscrowError, MemoryEscrow, ProofInput, RecordError,
    SlashDestination, Verdict,
};
use daylight_identity::Identity;
use daylight_protocol::{
    contexts, Bond, ContentHash, ContentRef, EscrowRef, Offense, SignedRecord, SlashProof,
};

fn escrow() -> MemoryEscrow {
    MemoryEscrow::new(SlashDestination::PublicInterestFund {
        name: "fiscal-sponsor-fund".into(),
    })
}

fn proof_against(challenger: &Identity, bond: &SignedRecord<Bond>) -> SignedRecord<SlashProof> {
    file_proof(
        challenger,
        ProofInput {
            bond: ContentRef::local(bond.content_hash().unwrap()),
            accused: bond.record.identity,
            offense: Offense::Equivocation {
                a: ContentRef::local(ContentHash::of(b"a")),
                b: ContentRef::local(ContentHash::of(b"b")),
            },
            filed_at: 500,
        },
    )
    .unwrap()
}

#[tokio::test]
async fn bond_balance_slash_receipt() {
    let e = escrow();
    let anika = reporter("Anika");
    let challenger = reporter("Challenger");
    let bond = self_bond(&anika);
    let hash = bond.content_hash().unwrap();

    let r = e.bond(&bond).await.unwrap();
    assert_eq!(r.substrate, MemoryEscrow::SUBSTRATE);
    assert_eq!(r.reference, hash.to_hex());
    assert_eq!(e.balance(&r).await.unwrap(), 500_000_000);
    assert_eq!(e.state(&hash), Some(BondState::Held));

    let proof = proof_against(&challenger, &bond);
    let receipt = e.slash(&bond, &proof, Verdict::Proven).await.unwrap();
    assert_eq!(receipt.bond, hash);
    assert_eq!(receipt.proof, proof.content_hash().unwrap());
    assert_eq!(receipt.accused, anika.id());
    assert_eq!(receipt.amount_minor, 500_000_000);
    assert_eq!(&receipt.destination, e.destination());
    assert_eq!(e.balance(&r).await.unwrap(), 0);
    assert_eq!(e.slashed_total(), 500_000_000);
    assert_eq!(
        e.state(&hash),
        Some(BondState::Slashed {
            proof: receipt.proof
        })
    );
}

#[tokio::test]
async fn slash_requires_a_proven_verdict() {
    let e = escrow();
    let anika = reporter("Anika");
    let challenger = reporter("Challenger");
    let bond = self_bond(&anika);
    let r = e.bond(&bond).await.unwrap();
    let proof = proof_against(&challenger, &bond);
    let err = e
        .slash(
            &bond,
            &proof,
            Verdict::NotProven {
                reason: "no".into(),
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(err, EscrowError::NotProven(_)), "{err}");
    assert_eq!(e.balance(&r).await.unwrap(), 500_000_000);
    assert_eq!(e.slashed_total(), 0);
}

#[tokio::test]
async fn a_bond_cannot_be_slashed_twice() {
    let e = escrow();
    let anika = reporter("Anika");
    let challenger = reporter("Challenger");
    let other = reporter("Other");
    let bond = self_bond(&anika);
    e.bond(&bond).await.unwrap();
    let proof = proof_against(&challenger, &bond);
    e.slash(&bond, &proof, Verdict::Proven).await.unwrap();
    let again = e.slash(&bond, &proof, Verdict::Proven).await.unwrap_err();
    assert!(matches!(again, EscrowError::AlreadySlashed(_)), "{again}");
    // A different, equally valid proof against the same bond too.
    let proof2 = proof_against(&other, &bond);
    let again = e.slash(&bond, &proof2, Verdict::Proven).await.unwrap_err();
    assert!(matches!(again, EscrowError::AlreadySlashed(_)), "{again}");
    assert_eq!(e.slashed_total(), 500_000_000);
}

#[tokio::test]
async fn release_before_lock_is_refused_and_after_lock_returns_to_funder() {
    let e = escrow();
    let outlet = outlet("Outlet");
    let anika = reporter("Anika");
    // Third-party bond: Outlet funds Anika's bond.
    let bond = bond_for(&outlet, anika.id());
    let hash = bond.content_hash().unwrap();
    let r = e.bond(&bond).await.unwrap();

    let err = e.release(&bond, 999_999).await.unwrap_err();
    assert!(
        matches!(
            err,
            EscrowError::Locked {
                until: 1_000_000,
                now: 999_999
            }
        ),
        "{err}"
    );
    assert_eq!(e.balance(&r).await.unwrap(), 500_000_000);

    assert_eq!(e.release(&bond, 1_000_000).await.unwrap(), 500_000_000);
    assert_eq!(e.balance(&r).await.unwrap(), 0);
    // To the funder, never the bonded identity.
    assert_eq!(
        e.state(&hash),
        Some(BondState::Released { to: outlet.id() })
    );

    let err = e.release(&bond, 2_000_000).await.unwrap_err();
    assert!(matches!(err, EscrowError::AlreadyReleased(_)), "{err}");
    // Nothing left to slash.
    let proof = proof_against(&reporter("C"), &bond);
    let err = e.slash(&bond, &proof, Verdict::Proven).await.unwrap_err();
    assert!(matches!(err, EscrowError::AlreadyReleased(_)), "{err}");
}

#[tokio::test]
async fn a_slashed_bond_is_never_released() {
    let e = escrow();
    let anika = reporter("Anika");
    let bond = self_bond(&anika);
    e.bond(&bond).await.unwrap();
    let proof = proof_against(&reporter("C"), &bond);
    e.slash(&bond, &proof, Verdict::Proven).await.unwrap();
    let err = e.release(&bond, 5_000_000).await.unwrap_err();
    assert!(matches!(err, EscrowError::AlreadySlashed(_)), "{err}");
}

#[tokio::test]
async fn escrow_rejects_bad_bonds_and_unbound_proofs() {
    let e = escrow();
    let anika = reporter("Anika");
    let bob = reporter("Bob");
    let bond = self_bond(&anika);

    // Wrong substrate.
    let mut foreign = bond.record.clone();
    foreign.escrow = EscrowRef {
        substrate: "autonomi-tdl".into(),
        reference: "x".into(),
    };
    let foreign = anika.sign(&ctx(contexts::BOND), foreign).unwrap();
    assert!(matches!(
        e.bond(&foreign).await.unwrap_err(),
        EscrowError::WrongSubstrate { .. }
    ));

    // Tampered bond.
    let mut tampered = bond.clone();
    tampered.record.amount_minor = u64::MAX;
    assert!(matches!(
        e.bond(&tampered).await.unwrap_err(),
        EscrowError::Record(RecordError::Verify(_))
    ));

    // Unknown bond.
    let proof = proof_against(&bob, &bond);
    assert!(matches!(
        e.slash(&bond, &proof, Verdict::Proven).await.unwrap_err(),
        EscrowError::UnknownBond(_)
    ));
    assert!(matches!(
        e.release(&bond, 5_000_000).await.unwrap_err(),
        EscrowError::UnknownBond(_)
    ));
    assert!(matches!(
        e.balance(&EscrowRef {
            substrate: MemoryEscrow::SUBSTRATE.into(),
            reference: ContentHash::of(b"nope").to_hex()
        })
        .await
        .unwrap_err(),
        EscrowError::UnknownBond(_)
    ));

    // Duplicate.
    e.bond(&bond).await.unwrap();
    assert!(matches!(
        e.bond(&bond).await.unwrap_err(),
        EscrowError::AlreadyBonded(_)
    ));

    // A proof filed against Bob's bond cannot take Anika's.
    let bobs = self_bond(&bob);
    e.bond(&bobs).await.unwrap();
    let wrong = proof_against(&reporter("C"), &bobs);
    assert!(matches!(
        e.slash(&bond, &wrong, Verdict::Proven).await.unwrap_err(),
        EscrowError::Record(RecordError::Binding(_))
    ));

    // A proof whose challenger signature is forged.
    let mut forged = proof.clone();
    forged.record.challenger = anika.id();
    assert!(matches!(
        e.slash(&bond, &forged, Verdict::Proven).await.unwrap_err(),
        EscrowError::Record(RecordError::Verify(_))
    ));

    // Nothing moved through all of that.
    assert_eq!(e.slashed_total(), 0);
    assert_eq!(
        e.state(&bond.content_hash().unwrap()),
        Some(BondState::Held)
    );
}

#[test]
fn slash_destination_has_no_daylight_variant() {
    // ADR-0010: slashed funds never flow to Daylight operations. The
    // enum's wire form makes that visible.
    let json = serde_json::to_string(&SlashDestination::Burn).unwrap();
    assert_eq!(json, r#"{"type":"burn"}"#);
    let json = serde_json::to_string(&SlashDestination::PublicInterestFund {
        name: "fund".into(),
    })
    .unwrap();
    assert!(!json.to_lowercase().contains("daylight"));
}
