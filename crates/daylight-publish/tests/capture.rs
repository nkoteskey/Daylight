//! Reference/derivative pairs, the Apple tier with revocation, per-asset
//! attestations, witness receipts and forks (North Star §A1–§A7).

mod common;

use std::collections::BTreeMap;

use async_trait::async_trait;
use common::*;
use daylight_protocol::{
    contexts, CredentialWithholdReason, EditReason, IdentityKind, MediaRole, Publication,
    ReferenceHalf, SigningContext, Transform, WithholdReason,
};
use daylight_publish::capture::*;
use daylight_publish::discourse::{verify_asset_attestation, verify_witness_receipt, witness};
use daylight_publish::index::RecordIndex;
use daylight_publish::{
    fetch, publish, verify_full, NoC2paVerifier, PublishError, StaticIdentityResolver,
    VerifyContext,
};
use daylight_score::{compute, AppleState, CaptureTier, IdentityEvidence};
use daylight_storage::{ContentStore, MemoryStore};

const DERIVATIVE: &[u8] = b"derivative jpeg";
const REFERENCE: &[u8] = b"reference jpeg, bit for bit";

fn photo() -> daylight_publish::MediaInput {
    let mut m = media(DERIVATIVE, MediaRole::Primary);
    m.mime = "image/jpeg".into();
    m
}

fn reference(disposition: ReferenceDisposition) -> ReferenceInput {
    ReferenceInput {
        bytes: REFERENCE.to_vec(),
        mime: "image/jpeg".into(),
        transforms: vec![Transform::Resize {
            width: 1200,
            height: 800,
        }],
        disposition,
    }
}

/// Verifies any credential equal to `b"good"`, as id `cred-1`.
struct FakeApple;

#[async_trait]
impl AppleReferenceVerifier for FakeApple {
    fn platform(&self) -> &str {
        "test-apple"
    }
    async fn verify(&self, reference: &[u8], credential: &[u8]) -> AppleCredentialCheck {
        match (reference == REFERENCE, credential == b"good") {
            (true, true) => AppleCredentialCheck::Verified {
                id: "cred-1".into(),
            },
            _ => AppleCredentialCheck::Failed,
        }
    }
    async fn open_revocation_list(&self, _bytes: &[u8]) -> Option<RevocationList> {
        None
    }
}

async fn report(
    store: &MemoryStore,
    r: &daylight_protocol::ContentRef,
    vctx: &VerifyContext<'_>,
) -> daylight_score::VerificationReport {
    let f = fetch(store, r).await.unwrap();
    verify_full(
        store,
        &f,
        &NoC2paVerifier,
        IdentityEvidence::default(),
        None::<&StaticIdentityResolver>,
        vctx,
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn publishing_a_reference_needs_the_separate_confirmation() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let mut r = req("Flood", "The river rose overnight.");
    let mut m = photo();
    m.reference = Some(reference(ReferenceDisposition::Publish {
        confirmed_safe: false,
    }));
    r.media.push(m);
    let err = publish(&store, &anika, r, 1).await.unwrap_err();
    assert!(matches!(err, PublishError::Invalid(_)), "{err}");

    let mut r = req("Flood", "The river rose overnight.");
    let mut m = photo();
    m.reference = Some(reference(ReferenceDisposition::Publish {
        confirmed_safe: true,
    }));
    r.media.push(m);
    let p = publish(&store, &anika, r, 1).await.unwrap();
    let pair = p.record.record.media[0].reference.clone().unwrap();
    assert!(matches!(pair.reference, ReferenceHalf::Published { .. }));
    assert_eq!(pair.transforms.len(), 1);
    let rep = report(&store, &p.content, &VerifyContext::default()).await;
    // record + derivative + reference
    assert_eq!((rep.refs_total, rep.refs_resolved), (3, 3));
}

#[tokio::test]
async fn withheld_reference_is_disclosed_and_revealable_once() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let salt = [9u8; 32];
    let mut r = req("Protest", "Crowds gathered.");
    let mut m = photo();
    m.reference = Some(reference(ReferenceDisposition::Withhold {
        reason: WithholdReason::SourceSafety,
        salt,
    }));
    m.apple_credential = Some(CredentialInput::Present(b"good".to_vec()));
    r.media.push(m);
    let v1 = publish(&store, &anika, r, 1).await.unwrap();
    let item = &v1.record.record.media[0];
    assert!(matches!(
        item.reference.as_ref().unwrap().reference,
        ReferenceHalf::Withheld { .. }
    ));
    // The credential covers the reference, so it is withheld with it.
    assert!(matches!(
        item.apple_credential,
        Some(daylight_protocol::CredentialSlot::Withheld {
            reason: CredentialWithholdReason::SourceSafety
        })
    ));

    // Reveal with the wrong bytes: refused.
    let mut bad = req("Protest", "Crowds gathered.");
    bad.edit = Some((v1.content.clone(), EditReason::Update, "reveal".into()));
    let mut m = photo();
    let mut wrong = reference(ReferenceDisposition::Reveal { salt });
    wrong.bytes = b"a different image".to_vec();
    m.reference = Some(wrong);
    bad.media.push(m);
    assert!(publish(&store, &anika, bad, 2).await.is_err());

    // Reveal with the committed bytes: accepted, and it verifies.
    let mut ok = req("Protest", "Crowds gathered.");
    ok.edit = Some((v1.content.clone(), EditReason::Update, "reveal".into()));
    let mut m = photo();
    m.reference = Some(reference(ReferenceDisposition::Reveal { salt }));
    ok.media.push(m);
    let v2 = publish(&store, &anika, ok, 3).await.unwrap();
    let rep = report(&store, &v2.content, &VerifyContext::default()).await;
    assert_eq!(rep.edit_signals.reference_violations, 0);

    // Withholding again is not possible for an item already published.
    let mut again = req("Protest", "Crowds gathered.");
    again.edit = Some((v2.content.clone(), EditReason::Update, "hide".into()));
    let mut m = photo();
    m.reference = Some(reference(ReferenceDisposition::Withhold {
        reason: WithholdReason::SourceSafety,
        salt,
    }));
    again.media.push(m);
    let err = publish(&store, &anika, again, 4).await.unwrap_err();
    assert!(matches!(err, PublishError::Invalid(_)), "{err}");
}

#[tokio::test]
async fn a_hand_signed_edit_that_hides_a_reference_is_flagged() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let mut r = req("Flood", "The river rose.");
    let mut m = photo();
    m.reference = Some(reference(ReferenceDisposition::Publish {
        confirmed_safe: true,
    }));
    r.media.push(m);
    let v1 = publish(&store, &anika, r, 1).await.unwrap();

    // Bypass publish(): drop the pair in a signed edit.
    let mut p: Publication = v1.record.record.clone();
    p.media[0].reference = None;
    p.edit = Some(daylight_protocol::EditBasis {
        previous: v1.content.clone(),
        reason: EditReason::Style,
        note: "tidy".into(),
    });
    p.published_at = 2;
    let signed = anika
        .sign(&SigningContext::new(contexts::PUBLICATION).unwrap(), p)
        .unwrap();
    let v2 = store.put(&signed.canonical_bytes().unwrap()).await.unwrap();
    let rep = report(&store, &v2, &VerifyContext::default()).await;
    assert_eq!(rep.edit_signals.reference_violations, 1);
    let clean = report(&store, &v1.content, &VerifyContext::default()).await;
    assert!(compute(&rep).edits < compute(&clean).edits);
}

#[tokio::test]
async fn apple_tier_is_read_time_and_falls_through_on_revocation() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let mut r = req("Fire", "The warehouse burned.");
    let mut m = photo();
    m.reference = Some(reference(ReferenceDisposition::Publish {
        confirmed_safe: true,
    }));
    m.apple_credential = Some(CredentialInput::Present(b"good".to_vec()));
    r.media.push(m);
    let p = publish(&store, &anika, r, 1).await.unwrap();

    // Off Apple: "verify on an Apple device", no tier, no capture points.
    let rep = report(&store, &p.content, &VerifyContext::default()).await;
    let a = rep.media[0].apple.as_ref().unwrap();
    assert_eq!(a.state, AppleState::Unavailable);
    assert_eq!(compute(&rep).capture, 0);

    // On Apple, fresh list, not revoked: tier 1, full capture.
    let mut cache = RevocationCache::new();
    cache.install(RevocationList::default(), 100);
    let apple = FakeApple;
    let vctx = VerifyContext {
        apple: Some(&apple),
        revocations: Some(&cache),
        chain: None,
        now: 200,
    };
    let rep = report(&store, &p.content, &vctx).await;
    assert_eq!(rep.media[0].capture_tier, Some(CaptureTier::AppleReference));
    let a = rep.media[0].apple.as_ref().unwrap();
    assert_eq!(
        (
            a.state.clone(),
            a.platform.as_str(),
            a.revocation_checked_at
        ),
        (AppleState::Verified, "test-apple", Some(100))
    );
    assert_eq!(compute(&rep).capture, 20);

    // Revoked later: same immutable record, lower score.
    let mut cache = RevocationCache::new();
    cache.install(
        RevocationList {
            signed_at: 300,
            revoked: BTreeMap::from([("cred-1".to_string(), 250)]),
        },
        300,
    );
    let vctx = VerifyContext {
        revocations: Some(&cache),
        now: 400,
        ..vctx
    };
    let rep = report(&store, &p.content, &vctx).await;
    assert_eq!(
        rep.media[0].apple.as_ref().unwrap().state,
        AppleState::Revoked { at: 250 }
    );
    assert_eq!(rep.media[0].capture_tier, None);
    assert_eq!(compute(&rep).capture, 0);

    // A stale list is reported as stale, never as fresh.
    let vctx = VerifyContext {
        now: 300 + REVOCATION_REFRESH_MS + 1,
        ..vctx
    };
    let rep = report(&store, &p.content, &vctx).await;
    assert!(rep.media[0].apple.as_ref().unwrap().revocation_stale);
}

#[tokio::test]
async fn per_asset_attestation_is_optional_and_never_scored() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let mut plain = req("Bridge", "The bridge reopened.");
    plain.media.push(photo());
    let a = publish(&store, &anika, plain, 1).await.unwrap();
    assert!(
        a.record.record.media[0].attestation.is_none(),
        "off by default"
    );

    let mut attested = req("Bridge", "The bridge reopened.");
    let mut m = photo();
    m.attest = Some(AttestInput::default());
    attested.media.push(m);
    let b = publish(&store, &anika, attested, 1).await.unwrap();
    let att = b.record.record.media[0].attestation.clone().unwrap();
    let back = verify_asset_attestation(&store, &att).await.unwrap();
    assert_eq!(back.record.record.attester, anika.id());
    assert_eq!(back.record.record.device, None, "device not linked");

    let (ra, rb) = (
        report(&store, &a.content, &VerifyContext::default()).await,
        report(&store, &b.content, &VerifyContext::default()).await,
    );
    assert_eq!(compute(&ra).capture, compute(&rb).capture);
}

#[tokio::test]
async fn witnesses_flag_backdated_versions_and_forks_are_counted() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let witness_id = institution("Witness");
    let outsider = reporter("Outsider");

    // Claimed at t=0, first seen by an independent node 11 minutes later.
    let v1 = article(&store, &anika, "first", 0).await;
    let receipt = witness(&store, &witness_id, &v1.content, 11 * 60 * 1000)
        .await
        .unwrap();
    verify_witness_receipt(&store, &receipt.content)
        .await
        .unwrap();
    assert!(
        witness(&store, &anika, &v1.content, 5).await.is_err(),
        "no self-witnessing"
    );
    let source = daylight_identity::Identity::create("S", IdentityKind::Source, 1).unwrap();
    assert!(witness(&store, &source, &v1.content, 5).await.is_err());

    // Two edits of v1 by the byline: a fork. One by an outsider: not.
    let e1 = edit(&store, &anika, &v1.content, EditReason::Update, "a", 20).await;
    let e2 = edit(&store, &anika, &v1.content, EditReason::Update, "b", 21).await;
    let _x = edit(&store, &outsider, &v1.content, EditReason::Update, "x", 22).await;

    let mut index = RecordIndex::default();
    for p in [&v1, &e1, &e2, &_x] {
        index.ingest(&p.record.canonical_bytes().unwrap()).unwrap();
    }
    index
        .ingest(&serde_json::to_vec(&receipt.raw).unwrap())
        .unwrap();
    assert_eq!(index.witness_receipts(&v1.content.hash).len(), 1);
    assert_eq!(index.children_of(&v1.content.hash).len(), 3);

    let vctx = VerifyContext {
        chain: Some(&index),
        ..VerifyContext::default()
    };
    let rep = report(&store, &e1.content, &vctx).await;
    assert_eq!(rep.edit_signals.forks, 1);
    assert_eq!(rep.edit_signals.time_conflicts, 1);
    let without = report(&store, &e1.content, &VerifyContext::default()).await;
    assert!(compute(&rep).edits < compute(&without).edits);

    // Within tolerance: no conflict.
    let v = article(&store, &anika, "on time", 1_000_000).await;
    let r = witness(&store, &witness_id, &v.content, 1_000_000 + 60_000)
        .await
        .unwrap();
    let mut index = RecordIndex::default();
    index.ingest(&v.record.canonical_bytes().unwrap()).unwrap();
    index.ingest(&serde_json::to_vec(&r.raw).unwrap()).unwrap();
    let rep = report(
        &store,
        &v.content,
        &VerifyContext {
            chain: Some(&index),
            ..VerifyContext::default()
        },
    )
    .await;
    assert_eq!(rep.edit_signals.time_conflicts, 0);
}
