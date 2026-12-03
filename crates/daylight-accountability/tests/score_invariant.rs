//! ADR-0010: bonds are never an input to the Score. A bonded, an
//! unbonded, and a slashed identity with identical records get
//! byte-identical Scores.

mod common;

use common::*;
use daylight_accountability::{
    file_proof, Escrow, MemoryEscrow, ProofInput, SlashDestination, Verdict,
};
use daylight_protocol::{CitationKind, ContentHash, ContentRef, EditReason, MediaRole, Offense};
use daylight_score::{
    compute, CitationCheck, EditCheck, IdentityEvidence, LayerStrength, MediaCheck,
    VerificationReport,
};

fn report() -> VerificationReport {
    VerificationReport {
        edit_signals: Default::default(),
        signature_valid: true,
        body_words: 750,
        media: vec![MediaCheck {
            apple: None,
            bytes: 1_000,
            role: MediaRole::Primary,
            manifest_present: true,
            manifest_verified: Some(true),
            content_resolved: true,
            capture_tier: None,
            declares_generated: false,
        }],
        refs_total: 4,
        refs_resolved: 4,
        edits: vec![EditCheck {
            reason: EditReason::Correction,
            link_intact: true,
        }],
        citations: vec![
            CitationCheck {
                kind: CitationKind::DirectPrimary,
                target_resolved: Some(true),
                self_citation: false,
            },
            CitationCheck {
                kind: CitationKind::Secondary,
                target_resolved: Some(true),
                self_citation: false,
            },
        ],
        identity: IdentityEvidence {
            reporter_layers: vec![
                LayerStrength {
                    layer: 0,
                    strength: 1.0,
                },
                LayerStrength {
                    layer: 3,
                    strength: 0.8,
                },
            ],
            named_source_best: vec![0.5],
        },
    }
}

#[tokio::test]
async fn bonded_unbonded_and_slashed_identities_score_identically() {
    let unbonded = compute(&report());
    let unbonded_json = serde_json::to_vec(&unbonded).unwrap();

    // Bond Anika.
    let anika = reporter("Anika");
    let escrow = MemoryEscrow::new(SlashDestination::Burn);
    let bond = self_bond(&anika);
    escrow.bond(&bond).await.unwrap();
    let bonded = compute(&report());
    assert_eq!(bonded, unbonded);
    assert_eq!(serde_json::to_vec(&bonded).unwrap(), unbonded_json);

    // Slash her.
    let proof = file_proof(
        &reporter("Challenger"),
        ProofInput {
            bond: ContentRef::local(bond.content_hash().unwrap()),
            accused: anika.id(),
            offense: Offense::Equivocation {
                a: ContentRef::local(ContentHash::of(b"a")),
                b: ContentRef::local(ContentHash::of(b"b")),
            },
            filed_at: 1,
        },
    )
    .unwrap();
    escrow.slash(&bond, &proof, Verdict::Proven).await.unwrap();
    let slashed = compute(&report());
    assert_eq!(slashed, unbonded);
    assert_eq!(serde_json::to_vec(&slashed).unwrap(), unbonded_json);

    // And the report has nowhere to put a bond: no field mentions one.
    let report_json = serde_json::to_string(&report()).unwrap().to_lowercase();
    for word in ["bond", "slash", "escrow", "verdict"] {
        assert!(
            !report_json.contains(word),
            "VerificationReport carries {word:?}"
        );
    }
}
