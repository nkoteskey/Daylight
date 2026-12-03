//! Pure predicate tests: for each offense a true positive and the
//! mutations that must not prove. No escrow here; see `evaluate.rs` for
//! the same cases driven end to end with a slash.

mod common;

use common::*;
use daylight_accountability::{
    equivocation, issuer_fraud, provenance_forgery, revoked_key_use, sybil_self_endorsement,
    EquivocationInput, EvidenceRecord, ForgeryEvidence, Loaded, NoC2paCheck, PredicateError,
    RevokedKeyUseInput, Verdict,
};
use daylight_protocol::{
    contexts, Citation, CitationKind, CitationTarget, ContentHash, ContentRef, ForgedItem,
    Publication, RevocationTarget,
};
use daylight_publish::publish;
use daylight_storage::{ContentStore, MemoryStore};

fn not_proven(v: &Verdict) -> bool {
    matches!(v, Verdict::NotProven { .. })
}

// ---------------------------------------------------------------------------
// Equivocation — publications
// ---------------------------------------------------------------------------

#[tokio::test]
async fn equivocation_two_heads_forked_from_one_root_is_proven() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let root = publish_first(&store, &anika, 10).await;
    let a = publish_edit(&store, &anika, &root.content, "version a", 20).await;
    let b = publish_edit(&store, &anika, &root.content, "version b", 30).await;
    let (ca, cb) = (
        chain(&store, &a.content).await,
        chain(&store, &b.content).await,
    );
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::Publications { a: &ca, b: &cb },
    )
    .unwrap();
    assert_eq!(v, Verdict::Proven);
    // Symmetric.
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::Publications { a: &cb, b: &ca },
    )
    .unwrap();
    assert_eq!(v, Verdict::Proven);
}

#[tokio::test]
async fn equivocation_deep_fork_is_proven_but_ancestor_is_not() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let root = publish_first(&store, &anika, 10).await;
    let e1 = publish_edit(&store, &anika, &root.content, "e1", 20).await;
    let a = publish_edit(&store, &anika, &e1.content, "a", 30).await;
    let b = publish_edit(&store, &anika, &root.content, "b", 40).await;
    let (ca, cb, ce1) = (
        chain(&store, &a.content).await,
        chain(&store, &b.content).await,
        chain(&store, &e1.content).await,
    );
    assert_eq!(
        equivocation(
            &anika.id(),
            &EquivocationInput::Publications { a: &ca, b: &cb }
        )
        .unwrap(),
        Verdict::Proven
    );
    // e1 is an ancestor of a: a normal edit, not equivocation.
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::Publications { a: &ca, b: &ce1 },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::Publications { a: &ce1, b: &ca },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");
}

#[tokio::test]
async fn equivocation_root_and_its_edit_is_not_proven() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let root = publish_first(&store, &anika, 10).await;
    let a = publish_edit(&store, &anika, &root.content, "a", 20).await;
    let (cr, ca) = (
        chain(&store, &root.content).await,
        chain(&store, &a.content).await,
    );
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::Publications { a: &cr, b: &ca },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");
    // The same record twice is nothing.
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::Publications { a: &ca, b: &ca },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");
}

#[tokio::test]
async fn equivocation_on_different_threads_is_not_proven() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let one = publish(&store, &anika, request("One", "body one"), 10)
        .await
        .unwrap();
    let two = publish(&store, &anika, request("Two", "body two"), 20)
        .await
        .unwrap();
    let (c1, c2) = (
        chain(&store, &one.content).await,
        chain(&store, &two.content).await,
    );
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::Publications { a: &c1, b: &c2 },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");
}

#[tokio::test]
async fn equivocation_needs_both_heads_signed_by_the_accused() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let mallory = reporter("Mallory");
    let root = publish_first(&store, &anika, 10).await;
    let a = publish_edit(&store, &anika, &root.content, "a", 20).await;
    // Mallory forks Anika's thread; that is Mallory's record, not Anika's.
    let b = publish_edit(&store, &mallory, &root.content, "hijack", 30).await;
    let (ca, cb) = (
        chain(&store, &a.content).await,
        chain(&store, &b.content).await,
    );
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::Publications { a: &ca, b: &cb },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");
    let v = equivocation(
        &mallory.id(),
        &EquivocationInput::Publications { a: &ca, b: &cb },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");
}

#[tokio::test]
async fn equivocation_rejects_tampered_head_and_broken_chain() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let root = publish_first(&store, &anika, 10).await;
    let a = publish_edit(&store, &anika, &root.content, "a", 20).await;
    let b = publish_edit(&store, &anika, &root.content, "b", 30).await;
    let ca = chain(&store, &a.content).await;
    let mut cb = chain(&store, &b.content).await;

    // Tampered head JSON: the signature no longer covers it.
    let mut tampered = cb.clone();
    tampered[0].raw["record"]["title"] = serde_json::json!("changed");
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::Publications {
            a: &ca,
            b: &tampered,
        },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Broken link: the chain's root swapped for another root by Anika.
    let other = publish(&store, &anika, request("Other", "other"), 5)
        .await
        .unwrap();
    let other_loaded: Loaded<Publication> = loaded(&other.record);
    cb[1] = other_loaded;
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::Publications { a: &ca, b: &cb },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Truncated chain (does not reach a root).
    let short = &chain(&store, &b.content).await[..1];
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::Publications { a: &ca, b: short },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Empty chain is a caller bug, and still not a slash.
    assert!(matches!(
        equivocation(
            &anika.id(),
            &EquivocationInput::Publications { a: &ca, b: &[] }
        ),
        Err(PredicateError::Malformed(_))
    ));
}

// ---------------------------------------------------------------------------
// Equivocation — key rotations
// ---------------------------------------------------------------------------

#[test]
fn equivocation_two_rotations_from_one_key_is_proven() {
    let anika = reporter("Anika");
    let (_, r1) = rotate(&anika, 50);
    let (_, r2) = rotate(&anika, 60);
    assert_eq!(r1.record.from, r2.record.from);
    assert_ne!(r1.record.to, r2.record.to);
    let (l1, l2) = (loaded(&r1), loaded(&r2));
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::KeyRotations { a: &l1, b: &l2 },
    )
    .unwrap();
    assert_eq!(v, Verdict::Proven);
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::KeyRotations { a: &l2, b: &l1 },
    )
    .unwrap();
    assert_eq!(v, Verdict::Proven);
}

#[test]
fn equivocation_key_rotation_mutations_are_not_proven() {
    let anika = reporter("Anika");
    let mallory = reporter("Mallory");
    let (successor, r1) = rotate(&anika, 50);
    let l1 = loaded(&r1);
    let from = r1.record.from.clone();

    // One honest rotation, then the successor rotating again: a chain,
    // not a fork (different `from`, different signer).
    let (_, r_next) = rotate(&successor, 70);
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::KeyRotations {
            a: &l1,
            b: &loaded(&r_next),
        },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");
    let v = equivocation(
        &successor.id(),
        &EquivocationInput::KeyRotations {
            a: &l1,
            b: &loaded(&r_next),
        },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Same record twice.
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::KeyRotations { a: &l1, b: &l1 },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Same `from`, same `to`, only the timestamp differs: one successor,
    // re-announced. Not two successors.
    let (to_identity, to) = (r1.record.to_identity, r1.record.to.clone());
    let dup = rotation_record(&anika, anika.id(), from.clone(), to_identity, to, 99);
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::KeyRotations {
            a: &l1,
            b: &loaded(&dup),
        },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // A second rotation by Anika from a different document.
    let other_from = ContentRef::local(ContentHash::of(b"another document"));
    let (s2, _) = rotate(&anika, 1);
    let diff_from = rotation_record(
        &anika,
        anika.id(),
        other_from,
        s2.id(),
        ContentRef::local(s2.document().content_hash().unwrap()),
        60,
    );
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::KeyRotations {
            a: &l1,
            b: &loaded(&diff_from),
        },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Mallory signs a rotation claiming to be from Anika: not Anika's key.
    let forged = rotation_record(
        &mallory,
        anika.id(),
        from.clone(),
        s2.id(),
        ContentRef::local(s2.document().content_hash().unwrap()),
        60,
    );
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::KeyRotations {
            a: &l1,
            b: &loaded(&forged),
        },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Mallory's own two rotations, with Anika accused.
    let (_, m1) = rotate(&mallory, 50);
    let (_, m2) = rotate(&mallory, 60);
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::KeyRotations {
            a: &loaded(&m1),
            b: &loaded(&m2),
        },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Tampered raw: the `to` hash rewritten after signing.
    let (_, r2) = rotate(&anika, 60);
    let mut t = loaded(&r2);
    t.raw["record"]["to"]["hash"] = serde_json::json!(ContentHash::of(b"x").to_hex());
    t.record.record.to.hash = ContentHash::of(b"x");
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::KeyRotations { a: &l1, b: &t },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // A rotation that does not change key at all.
    let noop = rotation_record(&anika, anika.id(), from.clone(), anika.id(), from, 60);
    let v = equivocation(
        &anika.id(),
        &EquivocationInput::KeyRotations {
            a: &l1,
            b: &loaded(&noop),
        },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");
}

// ---------------------------------------------------------------------------
// Provenance forgery
// ---------------------------------------------------------------------------

async fn publication_with_media(
    store: &MemoryStore,
    author: &daylight_identity::Identity,
    extra_citation: Option<Citation>,
) -> Loaded<Publication> {
    let mut r = request("Media", "body with a photo");
    r.media
        .push(media(vec![1u8; 100], Some(b"manifest-bytes".to_vec())));
    if let Some(c) = extra_citation {
        r.citations.push(c);
    }
    let p = publish(store, author, r, 10).await.unwrap();
    loaded(&p.record)
}

#[tokio::test]
async fn forgery_content_ref_whose_bytes_hash_differently_is_proven() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let p = publication_with_media(&store, &anika, None).await;
    let content = p.record.record.media[0].content.clone();
    let item = ForgedItem::ContentRef {
        content: content.clone(),
    };
    let v = provenance_forgery(
        &anika.id(),
        &p,
        &item,
        &ForgeryEvidence::ContentRef {
            fetched: b"not the photo",
        },
    )
    .unwrap();
    assert_eq!(v, Verdict::Proven);

    // Matching bytes: nothing forged.
    let v = provenance_forgery(
        &anika.id(),
        &p,
        &item,
        &ForgeryEvidence::ContentRef {
            fetched: &[1u8; 100],
        },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // A ref the publication never made.
    let stranger = ForgedItem::ContentRef {
        content: ContentRef::local(ContentHash::of(b"unrelated")),
    };
    let v = provenance_forgery(
        &anika.id(),
        &p,
        &stranger,
        &ForgeryEvidence::ContentRef { fetched: b"x" },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Wrong accused.
    let mallory = reporter("Mallory");
    let v = provenance_forgery(
        &mallory.id(),
        &p,
        &item,
        &ForgeryEvidence::ContentRef { fetched: b"x" },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Tampered publication JSON.
    let mut t = p.clone();
    t.raw["record"]["title"] = serde_json::json!("changed");
    let v = provenance_forgery(
        &anika.id(),
        &t,
        &item,
        &ForgeryEvidence::ContentRef { fetched: b"x" },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Evidence of the wrong shape is a caller bug, never a slash.
    assert!(matches!(
        provenance_forgery(
            &anika.id(),
            &p,
            &item,
            &ForgeryEvidence::Attestation {
                attestation: &serde_json::json!({})
            }
        ),
        Err(PredicateError::Malformed(_))
    ));
}

#[tokio::test]
async fn forgery_manifest_cases() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let p = publication_with_media(&store, &anika, None).await;
    let item = ForgedItem::Manifest { index: 0 };
    let media_bytes = [1u8; 100];

    // Manifest bytes do not hash to the signed manifest ref: forged.
    let v = provenance_forgery(
        &anika.id(),
        &p,
        &item,
        &ForgeryEvidence::Manifest {
            media: &media_bytes,
            manifest: b"some other manifest",
            check: &NoC2paCheck,
        },
    )
    .unwrap();
    assert_eq!(v, Verdict::Proven);

    // Bytes hash correctly and nobody can check the manifest: S-3.
    let v = provenance_forgery(
        &anika.id(),
        &p,
        &item,
        &ForgeryEvidence::Manifest {
            media: &media_bytes,
            manifest: b"manifest-bytes",
            check: &NoC2paCheck,
        },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // A checker that says the manifest fails: forged.
    let fails = |_: &[u8], _: &[u8]| Some(false);
    let v = provenance_forgery(
        &anika.id(),
        &p,
        &item,
        &ForgeryEvidence::Manifest {
            media: &media_bytes,
            manifest: b"manifest-bytes",
            check: &fails,
        },
    )
    .unwrap();
    assert_eq!(v, Verdict::Proven);

    // A checker that says it verifies.
    let passes = |_: &[u8], _: &[u8]| Some(true);
    let v = provenance_forgery(
        &anika.id(),
        &p,
        &item,
        &ForgeryEvidence::Manifest {
            media: &media_bytes,
            manifest: b"manifest-bytes",
            check: &passes,
        },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Media bytes do not match the media ref: that is a content_ref
    // case, and a failing checker over the wrong media proves nothing.
    let v = provenance_forgery(
        &anika.id(),
        &p,
        &item,
        &ForgeryEvidence::Manifest {
            media: b"wrong media",
            manifest: b"manifest-bytes",
            check: &fails,
        },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // No such media item.
    let v = provenance_forgery(
        &anika.id(),
        &p,
        &ForgedItem::Manifest { index: 7 },
        &ForgeryEvidence::Manifest {
            media: &media_bytes,
            manifest: b"x",
            check: &fails,
        },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // A media item that claims no manifest cannot have a forged one.
    let mut r = request("Plain", "no manifest");
    r.media.push(media(vec![2u8; 10], None));
    let plain = loaded(&publish(&store, &anika, r, 11).await.unwrap().record);
    let v = provenance_forgery(
        &anika.id(),
        &plain,
        &item,
        &ForgeryEvidence::Manifest {
            media: &[2u8; 10],
            manifest: b"x",
            check: &fails,
        },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");
}

#[tokio::test]
async fn forgery_attestation_cases() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let outlet = outlet("Outlet");

    // A forged attestation: Outlet's endorsement with the issuer field
    // rewritten to a stranger, so it verifies for nobody.
    let real = outlet_endorsement(&outlet, anika.id(), 5);
    let mut forged_raw = serde_json::to_value(&real).unwrap();
    forged_raw["record"]["issuer"] = serde_json::json!(reporter("Stranger").id().to_hex());
    let forged_ref = store
        .put(&daylight_protocol::canonical::canonicalize_value(&forged_raw).unwrap())
        .await
        .unwrap();
    let real_ref = store_record(&store, &real).await;

    let cite = |r: &ContentRef| Citation {
        claim: "credentialed".into(),
        target: CitationTarget::Asset {
            content: r.clone(),
            mime: None,
        },
        kind: CitationKind::DirectPrimary,
    };

    // Anika signs a publication citing the forged attestation.
    let p = publication_with_media(&store, &anika, Some(cite(&forged_ref))).await;
    let item = ForgedItem::Attestation {
        attestation: forged_ref.clone(),
    };
    let v = provenance_forgery(
        &anika.id(),
        &p,
        &item,
        &ForgeryEvidence::Attestation {
            attestation: &forged_raw,
        },
    )
    .unwrap();
    assert_eq!(v, Verdict::Proven);

    // Supplying different JSON than the ref names proves nothing.
    let real_raw = serde_json::to_value(&real).unwrap();
    let v = provenance_forgery(
        &anika.id(),
        &p,
        &item,
        &ForgeryEvidence::Attestation {
            attestation: &real_raw,
        },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // A publication citing a real, valid attestation.
    let p_ok = publication_with_media(&store, &anika, Some(cite(&real_ref))).await;
    let v = provenance_forgery(
        &anika.id(),
        &p_ok,
        &ForgedItem::Attestation {
            attestation: real_ref.clone(),
        },
        &ForgeryEvidence::Attestation {
            attestation: &real_raw,
        },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");

    // A publication that never referenced the forged attestation.
    let v = provenance_forgery(
        &anika.id(),
        &p_ok,
        &item,
        &ForgeryEvidence::Attestation {
            attestation: &forged_raw,
        },
    )
    .unwrap();
    assert!(not_proven(&v), "{v:?}");
}

// ---------------------------------------------------------------------------
// Sybil self-endorsement
// ---------------------------------------------------------------------------

#[test]
fn sybil_shared_device_is_proven_for_either_party() {
    let anika = reporter("Anika");
    let bob = reporter("Bob");
    let att = loaded(&peer_endorsement(&anika, bob.id(), 5));
    let evidence = vec![
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&anika, "agent-x", 1))),
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&bob, "agent-x", 2))),
    ];
    assert_eq!(
        sybil_self_endorsement(&anika.id(), &att, &evidence).unwrap(),
        Verdict::Proven
    );
    assert_eq!(
        sybil_self_endorsement(&bob.id(), &att, &evidence).unwrap(),
        Verdict::Proven
    );
    // Outlet endorsements count too.
    let outlet = outlet("Outlet");
    let att = loaded(&outlet_endorsement(&outlet, bob.id(), 5));
    let evidence = vec![
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&outlet, "agent-y", 1))),
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&bob, "agent-y", 2))),
    ];
    assert_eq!(
        sybil_self_endorsement(&outlet.id(), &att, &evidence).unwrap(),
        Verdict::Proven
    );
}

#[test]
fn sybil_endorsee_funding_endorser_is_proven_but_underwriting_is_not() {
    let anika = reporter("Anika");
    let bob = reporter("Bob");
    let att = loaded(&peer_endorsement(&anika, bob.id(), 5));

    // Bob (the subject) funds his own bond and Anika's (the issuer's).
    let evidence = vec![
        EvidenceRecord::Bond(loaded(&self_bond(&bob))),
        EvidenceRecord::Bond(loaded(&bond_for(&bob, anika.id()))),
    ];
    assert_eq!(
        sybil_self_endorsement(&anika.id(), &att, &evidence).unwrap(),
        Verdict::Proven
    );

    // Anika (the issuer) funds her own bond and Bob's: third-party
    // bonding, which ADR-0010 allows. Never a slash.
    let evidence = vec![
        EvidenceRecord::Bond(loaded(&self_bond(&anika))),
        EvidenceRecord::Bond(loaded(&bond_for(&anika, bob.id()))),
    ];
    let v = sybil_self_endorsement(&anika.id(), &att, &evidence).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Only one of the two bonds.
    let evidence = vec![EvidenceRecord::Bond(loaded(&bond_for(&bob, anika.id())))];
    let v = sybil_self_endorsement(&anika.id(), &att, &evidence).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // A third party funding both (an outlet backing two of its reporters).
    let outlet = outlet("Outlet");
    let evidence = vec![
        EvidenceRecord::Bond(loaded(&bond_for(&outlet, anika.id()))),
        EvidenceRecord::Bond(loaded(&bond_for(&outlet, bob.id()))),
    ];
    let v = sybil_self_endorsement(&anika.id(), &att, &evidence).unwrap();
    assert!(not_proven(&v), "{v:?}");
}

#[test]
fn sybil_mutations_are_not_proven() {
    let anika = reporter("Anika");
    let bob = reporter("Bob");
    let carol = reporter("Carol");
    let att = loaded(&peer_endorsement(&anika, bob.id(), 5));

    // No intersection.
    let evidence = vec![
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&anika, "agent-a", 1))),
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&bob, "agent-b", 2))),
    ];
    let v = sybil_self_endorsement(&anika.id(), &att, &evidence).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Tampered enrollment claiming the shared device: signature fails.
    let mut t = loaded(&enroll(&bob, "agent-b", 2));
    t.raw["record"]["agent_id"] = serde_json::json!("agent-a");
    t.record.record.agent_id = daylight_protocol::AgentId("agent-a".into());
    let evidence = vec![
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&anika, "agent-a", 1))),
        EvidenceRecord::DeviceEnrollment(t),
    ];
    let v = sybil_self_endorsement(&anika.id(), &att, &evidence).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Intersection between the issuer and a third identity, not the subject.
    let evidence = vec![
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&anika, "agent-a", 1))),
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&carol, "agent-a", 2))),
    ];
    let v = sybil_self_endorsement(&anika.id(), &att, &evidence).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Accused is neither party.
    let evidence = vec![
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&anika, "agent-x", 1))),
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&bob, "agent-x", 2))),
    ];
    let v = sybil_self_endorsement(&carol.id(), &att, &evidence).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Wrong layer: a press credential is issuer fraud, not sybil.
    let cred = loaded(&press_credential(&issuer("Press"), bob.id(), 5));
    let v = sybil_self_endorsement(&bob.id(), &cred, &evidence).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Forged attestation (issuer rewritten).
    let mut forged = att.clone();
    forged.raw["record"]["issuer"] = serde_json::json!(carol.id().to_hex());
    forged.record.record.issuer = carol.id();
    let evidence = vec![
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&carol, "agent-x", 1))),
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&bob, "agent-x", 2))),
    ];
    let v = sybil_self_endorsement(&carol.id(), &forged, &evidence).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // No evidence at all.
    let v = sybil_self_endorsement(&anika.id(), &att, &[]).unwrap();
    assert!(not_proven(&v), "{v:?}");
}

// ---------------------------------------------------------------------------
// Issuer fraud
// ---------------------------------------------------------------------------

#[test]
fn issuer_fraud_credential_for_own_sybil_is_proven() {
    let press = issuer("Press");
    let bob = reporter("Bob");
    let cred = loaded(&press_credential(&press, bob.id(), 5));
    let evidence = vec![
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&press, "agent-p", 1))),
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&bob, "agent-p", 2))),
    ];
    assert_eq!(
        issuer_fraud(&press.id(), &cred, &evidence).unwrap(),
        Verdict::Proven
    );
    // Funding direction: the credentialed identity funds the issuer.
    let evidence = vec![
        EvidenceRecord::Bond(loaded(&self_bond(&bob))),
        EvidenceRecord::Bond(loaded(&bond_for(&bob, press.id()))),
    ];
    assert_eq!(
        issuer_fraud(&press.id(), &cred, &evidence).unwrap(),
        Verdict::Proven
    );
}

#[test]
fn issuer_fraud_mutations_are_not_proven() {
    let press = issuer("Press");
    let bob = reporter("Bob");
    let anika = reporter("Anika");
    let cred = loaded(&press_credential(&press, bob.id(), 5));

    // No intersection.
    let evidence = vec![
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&press, "agent-p", 1))),
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&bob, "agent-b", 2))),
    ];
    let v = issuer_fraud(&press.id(), &cred, &evidence).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Wrong layer.
    let peer = loaded(&peer_endorsement(&anika, bob.id(), 5));
    let evidence = vec![
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&anika, "agent-x", 1))),
        EvidenceRecord::DeviceEnrollment(loaded(&enroll(&bob, "agent-x", 2))),
    ];
    let v = issuer_fraud(&anika.id(), &peer, &evidence).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Issuer underwriting the credentialed reporter: allowed.
    let evidence = vec![
        EvidenceRecord::Bond(loaded(&self_bond(&press))),
        EvidenceRecord::Bond(loaded(&bond_for(&press, bob.id()))),
    ];
    let v = issuer_fraud(&press.id(), &cred, &evidence).unwrap();
    assert!(not_proven(&v), "{v:?}");
}

// ---------------------------------------------------------------------------
// Revoked key use
// ---------------------------------------------------------------------------

#[test]
fn revoked_key_use_after_public_revocation_is_proven() {
    let anika = reporter("Anika");
    let bob = reporter("Bob");
    let rev = loaded(&revoke_document(&anika, 1_000));
    let doc = loaded(anika.document());
    // Anika's key signs an attestation dated after the revocation.
    let late = serde_json::to_value(peer_endorsement(&anika, bob.id(), 2_000)).unwrap();
    let v = revoked_key_use(
        &anika.id(),
        &RevokedKeyUseInput {
            record: &late,
            observed_at: Some(2_500),
            revocation: &rev,
            revoked_document: &doc,
        },
    )
    .unwrap();
    assert_eq!(v, Verdict::Proven);
}

#[tokio::test]
async fn revoked_key_use_dates_any_record_type_by_its_at_fields() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let rev = loaded(&revoke_document(&anika, 1_000));
    let doc = loaded(anika.document());
    let p = publish_first(&store, &anika, 2_000).await;
    let raw = serde_json::to_value(&p.record).unwrap();
    let v = revoked_key_use(
        &anika.id(),
        &RevokedKeyUseInput {
            record: &raw,
            observed_at: Some(2_001),
            revocation: &rev,
            revoked_document: &doc,
        },
    )
    .unwrap();
    assert_eq!(v, Verdict::Proven);
}

#[test]
fn revoked_key_use_mutations_are_not_proven() {
    let anika = reporter("Anika");
    let bob = reporter("Bob");
    let mallory = reporter("Mallory");
    let rev = loaded(&revoke_document(&anika, 1_000));
    let doc = loaded(anika.document());
    let late = serde_json::to_value(peer_endorsement(&anika, bob.id(), 2_000)).unwrap();
    let input = |record, observed_at, revocation, revoked_document| RevokedKeyUseInput {
        record,
        observed_at,
        revocation,
        revoked_document,
    };

    // Asserted before the revocation (a record that predates it).
    let early = serde_json::to_value(peer_endorsement(&anika, bob.id(), 500)).unwrap();
    let v = revoked_key_use(&anika.id(), &input(&early, Some(2_500), &rev, &doc)).unwrap();
    assert!(not_proven(&v), "{v:?}");
    // At the revocation instant is not after it.
    let at = serde_json::to_value(peer_endorsement(&anika, bob.id(), 1_000)).unwrap();
    let v = revoked_key_use(&anika.id(), &input(&at, Some(2_500), &rev, &doc)).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Asserted late but observed early: the timestamp is a clock game.
    let v = revoked_key_use(&anika.id(), &input(&late, Some(900), &rev, &doc)).unwrap();
    assert!(not_proven(&v), "{v:?}");
    // No observation time at all.
    let v = revoked_key_use(&anika.id(), &input(&late, None, &rev, &doc)).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Signed by someone else's key.
    let bobs = serde_json::to_value(peer_endorsement(&bob, anika.id(), 2_000)).unwrap();
    let v = revoked_key_use(&anika.id(), &input(&bobs, Some(2_500), &rev, &doc)).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Tampered record JSON.
    let mut t = late.clone();
    t["record"]["issued_at"] = serde_json::json!(3_000);
    let v = revoked_key_use(&anika.id(), &input(&t, Some(2_500), &rev, &doc)).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // A record with no `*_at` field cannot be dated.
    let undated = serde_json::to_value(
        anika
            .sign(&ctx(contexts::CHALLENGE), serde_json::json!({"note": "x"}))
            .unwrap(),
    )
    .unwrap();
    let v = revoked_key_use(&anika.id(), &input(&undated, Some(2_500), &rev, &doc)).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Revocation issued by someone else, even if it names Anika's document.
    let mallory_rev = loaded(
        &mallory
            .revoke(
                ContentRef::local(anika.document().content_hash().unwrap()),
                RevocationTarget::IdentityDocument,
                "not mine to revoke",
                1_000,
            )
            .unwrap(),
    );
    let v = revoked_key_use(&anika.id(), &input(&late, Some(2_500), &mallory_rev, &doc)).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Revocation of something other than the identity document.
    let att_rev = loaded(
        &anika
            .revoke(
                ContentRef::local(anika.document().content_hash().unwrap()),
                RevocationTarget::Attestation,
                "wrong kind",
                1_000,
            )
            .unwrap(),
    );
    let v = revoked_key_use(&anika.id(), &input(&late, Some(2_500), &att_rev, &doc)).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // The supplied document is not the revocation's target.
    let bob_doc = loaded(bob.document());
    let v = revoked_key_use(&anika.id(), &input(&late, Some(2_500), &rev, &bob_doc)).unwrap();
    assert!(not_proven(&v), "{v:?}");

    // Tampered revocation time.
    let mut trev = rev.clone();
    trev.raw["record"]["revoked_at"] = serde_json::json!(10);
    trev.record.record.revoked_at = 10;
    let v = revoked_key_use(&anika.id(), &input(&late, Some(2_500), &trev, &doc)).unwrap();
    assert!(not_proven(&v), "{v:?}");
}
