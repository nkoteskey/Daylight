//! Content claims (ADR-0016): signed, attributed, disputable — never a
//! verdict.

mod common;

use common::*;
use daylight_identity::Identity;
use daylight_protocol::{
    contexts, ClaimAssertion, ClaimEvidence, ContentFingerprint, GeneratedClass, IdentityKind,
};
use daylight_publish::discourse::*;
use daylight_publish::index::RecordIndex;
use daylight_publish::PublishError;
use daylight_storage::MemoryStore;

fn subject(b: u8) -> ContentFingerprint {
    ContentFingerprint {
        blake3: format!("{b:02x}").repeat(32),
        pdq: Some("0f".repeat(32)),
    }
}

fn evidence(text: &str) -> Vec<ClaimEvidence> {
    vec![ClaimEvidence {
        description: text.into(),
        content: None,
    }]
}

fn generated(b: u8) -> ContentClaimInput {
    ContentClaimInput {
        subject: subject(b),
        assertion: ClaimAssertion::Generated {
            class: GeneratedClass::Generated,
        },
        evidence: evidence("the generator's watermark verifies"),
        issued_at: 10,
    }
}

#[tokio::test]
async fn claim_and_dispute_verify() {
    let store = MemoryStore::new();
    let desk = institution("Desk");
    let photographer = reporter("Photographer");

    let claim = file_content_claim(&store, &desk, generated(1))
        .await
        .unwrap();
    assert_eq!(
        claim.record.signature.context.as_str(),
        contexts::CONTENT_CLAIM
    );
    let back = verify_content_claim(&store, &claim.content).await.unwrap();
    assert_eq!(back.record, claim.record);

    let dispute = file_content_claim(
        &store,
        &photographer,
        ContentClaimInput {
            subject: subject(1),
            assertion: ClaimAssertion::Dispute {
                claim: claim.content.clone(),
            },
            evidence: evidence("original RAW files and a signed C2PA capture"),
            issued_at: 11,
        },
    )
    .await
    .unwrap();
    verify_content_claim(&store, &dispute.content)
        .await
        .unwrap();

    let mut index = RecordIndex::default();
    for c in [&claim, &dispute] {
        index.ingest(&serde_json::to_vec(&c.raw).unwrap()).unwrap();
    }
    assert_eq!(index.content_claims().len(), 2);
}

#[tokio::test]
async fn claims_need_evidence_and_well_formed_subjects() {
    let store = MemoryStore::new();
    let desk = institution("Desk");

    let mut no_evidence = generated(1);
    no_evidence.evidence.clear();
    let err = file_content_claim(&store, &desk, no_evidence)
        .await
        .unwrap_err();
    assert!(matches!(err, PublishError::Invalid(_)), "{err}");

    let mut blank = generated(1);
    blank.evidence = evidence("  ");
    assert!(file_content_claim(&store, &desk, blank).await.is_err());

    let mut bad_hash = generated(1);
    bad_hash.subject.blake3 = "not-hex".into();
    assert!(file_content_claim(&store, &desk, bad_hash).await.is_err());
}

#[tokio::test]
async fn sources_cannot_claim() {
    let store = MemoryStore::new();
    let source = Identity::create("Source", IdentityKind::Source, 1).unwrap();
    let err = file_content_claim(&store, &source, generated(1))
        .await
        .unwrap_err();
    assert!(matches!(err, PublishError::Invalid(_)), "{err}");
}

#[tokio::test]
async fn disputes_must_target_a_claim_about_the_same_media() {
    let store = MemoryStore::new();
    let desk = institution("Desk");
    let other = reporter("Other");
    let claim = file_content_claim(&store, &desk, generated(1))
        .await
        .unwrap();

    // Wrong subject.
    let err = file_content_claim(
        &store,
        &other,
        ContentClaimInput {
            subject: subject(2),
            assertion: ClaimAssertion::Dispute {
                claim: claim.content.clone(),
            },
            evidence: evidence("different image"),
            issued_at: 12,
        },
    )
    .await
    .unwrap_err();
    assert!(matches!(err, PublishError::Rejected(_)), "{err}");

    // Target is not a content claim.
    let article = article(&store, &desk, "a story", 5).await;
    let err = file_content_claim(
        &store,
        &other,
        ContentClaimInput {
            subject: subject(1),
            assertion: ClaimAssertion::Dispute {
                claim: article.content.clone(),
            },
            evidence: evidence("points at an article"),
            issued_at: 12,
        },
    )
    .await
    .unwrap_err();
    assert!(matches!(err, PublishError::Rejected(_)), "{err}");
}

#[tokio::test]
async fn claim_batches_round_trip_and_drop_bad_entries() {
    use daylight_publish::claims_registry::{load_claim_batch, publish_claim_batch};
    let store = MemoryStore::new();
    let desk = institution("Desk");
    let other = reporter("Other");
    let a = file_content_claim(&store, &desk, generated(1))
        .await
        .unwrap();
    let b = file_content_claim(&store, &other, generated(2))
        .await
        .unwrap();
    let dispute = file_content_claim(
        &store,
        &other,
        ContentClaimInput {
            subject: subject(1),
            assertion: ClaimAssertion::Dispute {
                claim: a.content.clone(),
            },
            evidence: evidence("the original RAW files"),
            issued_at: 12,
        },
    )
    .await
    .unwrap();

    let batch = publish_claim_batch(
        &store,
        &[
            b.raw.clone(),
            a.raw.clone(),
            dispute.raw.clone(),
            a.raw.clone(),
        ],
    )
    .await
    .unwrap();
    let again = publish_claim_batch(&store, &[a.raw.clone(), dispute.raw.clone(), b.raw.clone()])
        .await
        .unwrap();
    assert_eq!(batch.hash, again.hash, "canonical: same set, same address");
    let loaded = load_claim_batch(&store, &batch).await.unwrap();
    assert_eq!((loaded.claims.len(), loaded.rejected), (3, 0));

    // A tampered entry is dropped, not trusted.
    let mut forged = b.raw.clone();
    forged["record"]["issued_at"] = serde_json::json!(99);
    let bytes =
        serde_json::to_vec(&serde_json::json!({ "v": 1, "claims": [a.raw, forged] })).unwrap();
    let r = daylight_storage::ContentStore::put(&store, &bytes)
        .await
        .unwrap();
    let loaded = load_claim_batch(&store, &r).await.unwrap();
    assert_eq!((loaded.claims.len(), loaded.rejected), (1, 1));

    // Only claims go in a batch.
    let article = article(&store, &desk, "a story", 5).await;
    let v = serde_json::to_value(&article.record).unwrap();
    assert!(publish_claim_batch(&store, &[v]).await.is_err());
}
