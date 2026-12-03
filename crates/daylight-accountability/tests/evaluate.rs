//! The driver, end to end: proofs fetched through the storage seam,
//! every predicate slashing on `MemoryEscrow`, and the things that must
//! not.

mod common;

use common::*;
use daylight_accountability::{
    evaluate_proof, evaluate_proof_with, file_proof, Escrow, EvaluateError, EvaluationOptions,
    MemoryEscrow, ProofInput, RecordError, SlashDestination, SlashOutcome, Verdict,
};
use daylight_identity::Identity;
use daylight_protocol::{
    contexts, ArticleBody, Bond, Citation, CitationKind, CitationTarget, ContentHash, ContentRef,
    ForgedItem, LanguageTag, MediaItem, MediaRole, Offense, Publication, PublicationKind,
    SignedRecord, PUBLICATION_VERSION,
};
use daylight_publish::publish;
use daylight_storage::{ContentStore, MemoryStore};

struct World {
    store: MemoryStore,
    escrow: MemoryEscrow,
    anika: Identity,
    challenger: Identity,
    bond: SignedRecord<Bond>,
    bond_ref: ContentRef,
}

async fn world() -> World {
    let store = MemoryStore::new();
    let escrow = MemoryEscrow::new(SlashDestination::Burn);
    let anika = reporter("Anika");
    let challenger = reporter("Challenger");
    let bond = self_bond(&anika);
    let bond_ref = store_record(&store, &bond).await;
    escrow.bond(&bond).await.unwrap();
    World {
        store,
        escrow,
        anika,
        challenger,
        bond,
        bond_ref,
    }
}

impl World {
    fn proof(&self, offense: Offense) -> SignedRecord<daylight_protocol::SlashProof> {
        file_proof(
            &self.challenger,
            ProofInput {
                bond: self.bond_ref.clone(),
                accused: self.anika.id(),
                offense,
                filed_at: 900,
            },
        )
        .unwrap()
    }

    async fn balance(&self) -> u64 {
        self.escrow
            .balance(&daylight_protocol::EscrowRef {
                substrate: MemoryEscrow::SUBSTRATE.into(),
                reference: self.bond.content_hash().unwrap().to_hex(),
            })
            .await
            .unwrap()
    }
}

fn assert_slashed(w: &World, ev: &daylight_accountability::Evaluation) {
    assert_eq!(ev.verdict, Verdict::Proven);
    assert_eq!(ev.accused, w.anika.id());
    assert_eq!(ev.bond, w.bond.content_hash().unwrap());
    match &ev.outcome {
        SlashOutcome::Slashed(r) => {
            assert_eq!(r.amount_minor, 500_000_000);
            assert_eq!(r.destination, SlashDestination::Burn);
            assert_eq!(r.proof, ev.proof);
        }
        other => panic!("expected a slash, got {other:?}"),
    }
}

#[tokio::test]
async fn equivocation_slashes_and_a_second_client_agrees() {
    let w = world().await;
    let root = publish_first(&w.store, &w.anika, 10).await;
    let a = publish_edit(&w.store, &w.anika, &root.content, "a", 20).await;
    let b = publish_edit(&w.store, &w.anika, &root.content, "b", 30).await;
    let proof = w.proof(Offense::Equivocation {
        a: a.content.clone(),
        b: b.content.clone(),
    });

    let ev = evaluate_proof(&w.store, &w.escrow, &proof).await.unwrap();
    assert_slashed(&w, &ev);
    assert_eq!(w.balance().await, 0);

    // The same proof again: same verdict, bond already gone.
    let again = evaluate_proof(&w.store, &w.escrow, &proof).await.unwrap();
    assert_eq!(again.verdict, Verdict::Proven);
    assert_eq!(again.outcome, SlashOutcome::AlreadySlashed);

    // An independent client with its own escrow reaches the same verdict
    // from the same public records.
    let other = MemoryEscrow::new(SlashDestination::Burn);
    other.bond(&w.bond).await.unwrap();
    let theirs = evaluate_proof(&w.store, &other, &proof).await.unwrap();
    assert_eq!(theirs.verdict, ev.verdict);
    assert_eq!(theirs.proof, ev.proof);
    assert!(matches!(theirs.outcome, SlashOutcome::Slashed(_)));
}

#[tokio::test]
async fn equivocation_ancestor_pair_does_not_slash() {
    let w = world().await;
    let root = publish_first(&w.store, &w.anika, 10).await;
    let a = publish_edit(&w.store, &w.anika, &root.content, "a", 20).await;
    let proof = w.proof(Offense::Equivocation {
        a: root.content.clone(),
        b: a.content.clone(),
    });
    let ev = evaluate_proof(&w.store, &w.escrow, &proof).await.unwrap();
    assert!(matches!(ev.verdict, Verdict::NotProven { .. }), "{ev:?}");
    assert_eq!(ev.outcome, SlashOutcome::NotAttempted);
    assert_eq!(w.balance().await, 500_000_000);
}

#[tokio::test]
async fn equivocation_of_key_rotations_slashes() {
    let w = world().await;
    let (_, rot1) = rotate(&w.anika, 50);
    let (_, rot2) = rotate(&w.anika, 60);
    let (r1, r2) = (
        store_record(&w.store, &rot1).await,
        store_record(&w.store, &rot2).await,
    );
    let ev = evaluate_proof(
        &w.store,
        &w.escrow,
        &w.proof(Offense::Equivocation { a: r1, b: r2 }),
    )
    .await
    .unwrap();
    assert_slashed(&w, &ev);
}

#[tokio::test]
async fn equivocation_with_mixed_record_types_does_not_slash() {
    let w = world().await;
    let p = publish_first(&w.store, &w.anika, 10).await;
    let d = store_record(&w.store, w.anika.document()).await;
    let ev = evaluate_proof(
        &w.store,
        &w.escrow,
        &w.proof(Offense::Equivocation {
            a: p.content.clone(),
            b: d,
        }),
    )
    .await
    .unwrap();
    assert!(matches!(ev.verdict, Verdict::NotProven { .. }));
    assert_eq!(w.balance().await, 500_000_000);
}

#[tokio::test]
async fn forgery_of_a_content_ref_slashes() {
    let w = world().await;
    // The bytes at the address are real; the hash Anika signs is not.
    let real = w.store.put(b"the real document").await.unwrap();
    let lie = ContentRef {
        hash: ContentHash::of(b"what she claims it says"),
        address: real.address.clone(),
    };
    let mut r = request("Cites", "cites a document");
    r.citations.push(Citation {
        claim: "the document says so".into(),
        target: CitationTarget::Asset {
            content: lie.clone(),
            mime: None,
        },
        kind: CitationKind::DirectPrimary,
    });
    let p = publish(&w.store, &w.anika, r, 10).await.unwrap();
    let ev = evaluate_proof(
        &w.store,
        &w.escrow,
        &w.proof(Offense::ProvenanceForgery {
            publication: p.content.clone(),
            item: ForgedItem::ContentRef { content: lie },
        }),
    )
    .await
    .unwrap();
    assert_slashed(&w, &ev);

    // An honest ref does not.
    let w2 = world().await;
    let real = w2.store.put(b"the real document").await.unwrap();
    let mut r = request("Cites", "cites a document");
    r.citations.push(Citation {
        claim: "the document says so".into(),
        target: CitationTarget::Asset {
            content: real.clone(),
            mime: None,
        },
        kind: CitationKind::DirectPrimary,
    });
    let p = publish(&w2.store, &w2.anika, r, 10).await.unwrap();
    let ev = evaluate_proof(
        &w2.store,
        &w2.escrow,
        &w2.proof(Offense::ProvenanceForgery {
            publication: p.content.clone(),
            item: ForgedItem::ContentRef { content: real },
        }),
    )
    .await
    .unwrap();
    assert!(matches!(ev.verdict, Verdict::NotProven { .. }));
    assert_eq!(w2.balance().await, 500_000_000);
}

#[tokio::test]
async fn forgery_of_a_manifest_ref_slashes_but_an_uncheckable_one_does_not() {
    let w = world().await;
    let media_ref = w.store.put(&[1u8; 100]).await.unwrap();
    let manifest_ref = w.store.put(b"manifest-bytes").await.unwrap();
    // Anika signs a manifest ref whose hash is not the manifest's.
    let bogus = ContentRef {
        hash: ContentHash::of(b"a manifest that does not exist"),
        address: manifest_ref.address.clone(),
    };
    let sign_pub = |author: &Identity, manifest: ContentRef| {
        author
            .sign(
                &ctx(contexts::PUBLICATION),
                Publication {
                    authorship: None,
                    v: PUBLICATION_VERSION,
                    author: author.id(),
                    byline: vec![author.id()],
                    title: "Photo".into(),
                    summary: None,
                    body: ArticleBody::Markdown {
                        content: "photo".into(),
                    },
                    media: vec![MediaItem {
                        apple_credential: None,
                        attestation: None,
                        reference: None,
                        content: media_ref.clone(),
                        mime: "image/jpeg".into(),
                        bytes: 100,
                        c2pa_manifest: Some(manifest),
                        role: MediaRole::Primary,
                        caption: None,
                    }],
                    citations: vec![],
                    language: LanguageTag("en".into()),
                    translation_of: None,
                    edit: None,
                    published_at: 10,
                    tip_split: None,
                    kind: PublicationKind::Article,
                },
            )
            .unwrap()
    };
    let forged = store_record(&w.store, &sign_pub(&w.anika, bogus)).await;
    let ev = evaluate_proof(
        &w.store,
        &w.escrow,
        &w.proof(Offense::ProvenanceForgery {
            publication: forged,
            item: ForgedItem::Manifest { index: 0 },
        }),
    )
    .await
    .unwrap();
    assert_slashed(&w, &ev);

    // An honest manifest ref with no checker: NotProven (S-3)...
    let w2 = world().await;
    let media_ref2 = w2.store.put(&[1u8; 100]).await.unwrap();
    let manifest_ref2 = w2.store.put(b"manifest-bytes").await.unwrap();
    assert_eq!(media_ref2, media_ref);
    assert_eq!(manifest_ref2, manifest_ref);
    let honest = store_record(&w2.store, &sign_pub(&w2.anika, manifest_ref2)).await;
    let proof = w2.proof(Offense::ProvenanceForgery {
        publication: honest,
        item: ForgedItem::Manifest { index: 0 },
    });
    let ev = evaluate_proof(&w2.store, &w2.escrow, &proof).await.unwrap();
    assert!(matches!(ev.verdict, Verdict::NotProven { .. }), "{ev:?}");
    assert_eq!(w2.balance().await, 500_000_000);

    // ...and with a checker that rejects it, forged.
    let rejects = |_: &[u8], _: &[u8]| Some(false);
    let ev = evaluate_proof_with(
        &w2.store,
        &w2.escrow,
        &proof,
        &EvaluationOptions {
            observed_at: None,
            c2pa: &rejects,
        },
    )
    .await
    .unwrap();
    assert_slashed(&w2, &ev);
}

#[tokio::test]
async fn forgery_of_a_cited_attestation_slashes() {
    let w = world().await;
    let outlet = outlet("Outlet");
    let real = outlet_endorsement(&outlet, w.anika.id(), 5);
    let mut forged_raw = serde_json::to_value(&real).unwrap();
    forged_raw["record"]["issuer"] = serde_json::json!(reporter("Stranger").id().to_hex());
    let forged_ref = w
        .store
        .put(&daylight_protocol::canonical::canonicalize_value(&forged_raw).unwrap())
        .await
        .unwrap();
    let mut r = request("Credentialed", "I am endorsed");
    r.citations.push(Citation {
        claim: "endorsed by Outlet".into(),
        target: CitationTarget::Asset {
            content: forged_ref.clone(),
            mime: None,
        },
        kind: CitationKind::DirectPrimary,
    });
    let p = publish(&w.store, &w.anika, r, 10).await.unwrap();
    let ev = evaluate_proof(
        &w.store,
        &w.escrow,
        &w.proof(Offense::ProvenanceForgery {
            publication: p.content.clone(),
            item: ForgedItem::Attestation {
                attestation: forged_ref,
            },
        }),
    )
    .await
    .unwrap();
    assert_slashed(&w, &ev);
}

#[tokio::test]
async fn sybil_self_endorsement_slashes_and_underwriting_does_not() {
    let w = world().await;
    let bob = reporter("Bob");
    let att = store_record(&w.store, &peer_endorsement(&w.anika, bob.id(), 5)).await;
    let e1 = store_record(&w.store, &enroll(&w.anika, "agent-x", 1)).await;
    let e2 = store_record(&w.store, &enroll(&bob, "agent-x", 2)).await;
    // An unrelated record in the evidence list is ignored.
    let noise = store_record(&w.store, w.anika.document()).await;
    let ev = evaluate_proof(
        &w.store,
        &w.escrow,
        &w.proof(Offense::SybilSelfEndorsement {
            attestation: att.clone(),
            evidence: vec![noise, e1, e2],
        }),
    )
    .await
    .unwrap();
    assert_slashed(&w, &ev);

    // Anika underwriting Bob's bond and endorsing him: allowed.
    let w2 = world().await;
    let att = store_record(&w2.store, &peer_endorsement(&w2.anika, bob.id(), 5)).await;
    let b1 = store_record(&w2.store, &bond_for(&w2.anika, bob.id())).await;
    let ev = evaluate_proof(
        &w2.store,
        &w2.escrow,
        &w2.proof(Offense::SybilSelfEndorsement {
            attestation: att,
            evidence: vec![w2.bond_ref.clone(), b1],
        }),
    )
    .await
    .unwrap();
    assert!(matches!(ev.verdict, Verdict::NotProven { .. }), "{ev:?}");
    assert_eq!(w2.balance().await, 500_000_000);
}

#[tokio::test]
async fn issuer_fraud_slashes_the_issuer() {
    // Here the bonded, accused identity is the credential issuer.
    let store = MemoryStore::new();
    let escrow = MemoryEscrow::new(SlashDestination::Burn);
    let press = issuer("Press");
    let bob = reporter("Bob");
    let challenger = reporter("Challenger");
    let bond = self_bond(&press);
    let bond_ref = store_record(&store, &bond).await;
    escrow.bond(&bond).await.unwrap();

    let att = store_record(&store, &press_credential(&press, bob.id(), 5)).await;
    let e1 = store_record(&store, &enroll(&press, "agent-p", 1)).await;
    let e2 = store_record(&store, &enroll(&bob, "agent-p", 2)).await;
    let proof = file_proof(
        &challenger,
        ProofInput {
            bond: bond_ref,
            accused: press.id(),
            offense: Offense::IssuerFraud {
                attestation: att,
                evidence: vec![e1, e2],
            },
            filed_at: 900,
        },
    )
    .unwrap();
    let ev = evaluate_proof(&store, &escrow, &proof).await.unwrap();
    assert_eq!(ev.verdict, Verdict::Proven);
    assert!(matches!(ev.outcome, SlashOutcome::Slashed(_)));
    assert_eq!(escrow.slashed_total(), 500_000_000);
}

#[tokio::test]
async fn revoked_key_use_needs_an_observed_time_then_slashes() {
    let w = world().await;
    let bob = reporter("Bob");
    let doc_ref = store_record(&w.store, w.anika.document()).await;
    let rev = w
        .anika
        .revoke(
            doc_ref,
            daylight_protocol::RevocationTarget::IdentityDocument,
            "compromised",
            1_000,
        )
        .unwrap();
    let rev_ref = store_record(&w.store, &rev).await;
    let late = store_record(&w.store, &peer_endorsement(&w.anika, bob.id(), 2_000)).await;
    let proof = w.proof(Offense::RevokedKeyUse {
        record: late,
        revocation: rev_ref.clone(),
    });

    // No storage-observed time: fail closed.
    let ev = evaluate_proof(&w.store, &w.escrow, &proof).await.unwrap();
    assert!(matches!(ev.verdict, Verdict::NotProven { .. }), "{ev:?}");
    assert_eq!(w.balance().await, 500_000_000);

    // Observed before the revocation: a clock game, fail closed.
    let opts = |t| EvaluationOptions {
        observed_at: Some(t),
        c2pa: &daylight_accountability::NoC2paCheck,
    };
    let ev = evaluate_proof_with(&w.store, &w.escrow, &proof, &opts(500))
        .await
        .unwrap();
    assert!(matches!(ev.verdict, Verdict::NotProven { .. }), "{ev:?}");

    // Observed after: slashed.
    let ev = evaluate_proof_with(&w.store, &w.escrow, &proof, &opts(2_500))
        .await
        .unwrap();
    assert_slashed(&w, &ev);

    // A record from before the revocation never slashes, whatever the
    // observation says.
    let w2 = world().await;
    let doc_ref = store_record(&w2.store, w2.anika.document()).await;
    let rev = w2
        .anika
        .revoke(
            doc_ref,
            daylight_protocol::RevocationTarget::IdentityDocument,
            "compromised",
            1_000,
        )
        .unwrap();
    let rev_ref = store_record(&w2.store, &rev).await;
    let early = store_record(&w2.store, &peer_endorsement(&w2.anika, bob.id(), 500)).await;
    let proof = w2.proof(Offense::RevokedKeyUse {
        record: early,
        revocation: rev_ref,
    });
    let ev = evaluate_proof_with(&w2.store, &w2.escrow, &proof, &opts(9_000))
        .await
        .unwrap();
    assert!(matches!(ev.verdict, Verdict::NotProven { .. }), "{ev:?}");
    assert_eq!(w2.balance().await, 500_000_000);
}

#[tokio::test]
async fn invalid_proofs_are_errors_not_verdicts() {
    let w = world().await;
    let root = publish_first(&w.store, &w.anika, 10).await;
    let a = publish_edit(&w.store, &w.anika, &root.content, "a", 20).await;
    let b = publish_edit(&w.store, &w.anika, &root.content, "b", 30).await;
    let offense = Offense::Equivocation {
        a: a.content.clone(),
        b: b.content.clone(),
    };

    // Accusing someone the bond does not back.
    let bob = reporter("Bob");
    let wrong_accused = file_proof(
        &w.challenger,
        ProofInput {
            bond: w.bond_ref.clone(),
            accused: bob.id(),
            offense: offense.clone(),
            filed_at: 900,
        },
    )
    .unwrap();
    assert!(matches!(
        evaluate_proof(&w.store, &w.escrow, &wrong_accused).await,
        Err(EvaluateError::Record(RecordError::Binding(_)))
    ));

    // A forged challenger.
    let mut forged = w.proof(offense.clone());
    forged.record.challenger = bob.id();
    assert!(matches!(
        evaluate_proof(&w.store, &w.escrow, &forged).await,
        Err(EvaluateError::Record(RecordError::Verify(_)))
    ));

    // A proof naming a bond that is not in storage.
    let missing = file_proof(
        &w.challenger,
        ProofInput {
            bond: ContentRef {
                hash: ContentHash::of(b"nope"),
                address: Some(daylight_protocol::AutonomiAddress("ff".repeat(32))),
            },
            accused: w.anika.id(),
            offense: offense.clone(),
            filed_at: 900,
        },
    )
    .unwrap();
    assert!(matches!(
        evaluate_proof(&w.store, &w.escrow, &missing).await,
        Err(EvaluateError::Storage(_))
    ));

    // A valid proof against a bond the escrow does not hold.
    let cold = MemoryEscrow::new(SlashDestination::Burn);
    assert!(matches!(
        evaluate_proof(&w.store, &cold, &w.proof(offense.clone())).await,
        Err(EvaluateError::Escrow(_))
    ));

    // Through all of that the real escrow is untouched.
    assert_eq!(w.balance().await, 500_000_000);
}

#[tokio::test]
async fn missing_or_wrong_evidence_is_not_proven() {
    let w = world().await;
    // A referenced record that is not in storage.
    let ghost = ContentRef {
        hash: ContentHash::of(b"ghost"),
        address: Some(daylight_protocol::AutonomiAddress("ab".repeat(32))),
    };
    let p = publish_first(&w.store, &w.anika, 10).await;
    let ev = evaluate_proof(
        &w.store,
        &w.escrow,
        &w.proof(Offense::Equivocation {
            a: p.content.clone(),
            b: ghost.clone(),
        }),
    )
    .await
    .unwrap();
    assert!(matches!(ev.verdict, Verdict::NotProven { .. }), "{ev:?}");

    // A ref whose hash does not match what is stored (corrupt / swapped).
    let swapped = ContentRef {
        hash: ContentHash::of(b"something else"),
        address: p.content.address.clone(),
    };
    let ev = evaluate_proof(
        &w.store,
        &w.escrow,
        &w.proof(Offense::Equivocation {
            a: p.content.clone(),
            b: swapped,
        }),
    )
    .await
    .unwrap();
    assert!(matches!(ev.verdict, Verdict::NotProven { .. }), "{ev:?}");

    // Sybil with evidence that is not enrollments or bonds.
    let bob = reporter("Bob");
    let att = store_record(&w.store, &peer_endorsement(&w.anika, bob.id(), 5)).await;
    let ev = evaluate_proof(
        &w.store,
        &w.escrow,
        &w.proof(Offense::SybilSelfEndorsement {
            attestation: att,
            evidence: vec![p.content.clone()],
        }),
    )
    .await
    .unwrap();
    assert!(matches!(ev.verdict, Verdict::NotProven { .. }), "{ev:?}");
    assert_eq!(ev.outcome, SlashOutcome::NotAttempted);
    assert_eq!(w.balance().await, 500_000_000);
}
