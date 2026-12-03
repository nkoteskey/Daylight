//! The local record index: verifies before it indexes, answers with
//! counts and links.

mod common;

use common::*;
use daylight_protocol::{
    contexts, CitationKind, Disposition, EditReason, Outcome, ResolutionSource, SigningContext,
};
use daylight_publish::discourse::*;
use daylight_publish::index::RecordIndex;
use daylight_publish::signed::RecordKind;
use daylight_publish::{IdentityResolver, PublishError};
use daylight_storage::MemoryStore;

fn bytes<T: serde::Serialize>(r: &daylight_protocol::SignedRecord<T>) -> Vec<u8> {
    r.canonical_bytes().unwrap()
}

#[tokio::test]
async fn coverage_returns_every_publication_citing_a_primary_source() {
    let store = MemoryStore::new();
    let court = institution("Court");
    let anika = reporter("Anika");
    let ben = reporter("Ben");
    let ruling = primary_source(&store, &court, 1).await;

    let mut r = req("Anika's report", "a");
    r.citations.push(cite_publication(
        "ruled",
        &ruling.content,
        CitationKind::DirectPrimary,
    ));
    // Citing the same source twice counts the publication once.
    r.citations.push(cite_publication(
        "also ruled",
        &ruling.content,
        CitationKind::DirectPrimary,
    ));
    let a = daylight_publish::publish(&store, &anika, r, 2)
        .await
        .unwrap();
    let mut r = req("Ben's report", "b");
    r.citations.push(cite_publication(
        "ruled",
        &ruling.content,
        CitationKind::DirectPrimary,
    ));
    let b = daylight_publish::publish(&store, &ben, r, 3).await.unwrap();
    let unrelated = article(&store, &ben, "c", 4).await;

    let mut idx = RecordIndex::new();
    for p in [&ruling, &a, &b, &unrelated] {
        let i = idx.ingest(&bytes(&p.record)).unwrap();
        assert!(i.fresh);
        assert_eq!(i.kind, RecordKind::Publication);
    }
    let cov = idx.coverage(&ruling.content.hash);
    assert_eq!(cov.len(), 2);
    assert_eq!(cov[0].hash, a.content.hash);
    assert_eq!(cov[1].hash, b.content.hash);
    assert!(idx.coverage(&unrelated.content.hash).is_empty());
    // Re-ingesting is idempotent.
    assert!(!idx.ingest(&bytes(&a.record)).unwrap().fresh);
    assert_eq!(idx.len(), 4);
}

#[tokio::test]
async fn versions_of_orders_the_thread_from_any_member() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let v1 = article(&store, &anika, "1", 10).await;
    let v2 = edit(&store, &anika, &v1.content, EditReason::Update, "2", 20).await;
    let v3 = edit(&store, &anika, &v2.content, EditReason::Correction, "3", 30).await;
    let mut idx = RecordIndex::new();
    // Out of order on purpose.
    for p in [&v3, &v1, &v2] {
        idx.ingest(&bytes(&p.record)).unwrap();
    }
    for start in [&v1, &v2, &v3] {
        let vs: Vec<_> = idx
            .versions_of(&start.content.hash)
            .iter()
            .map(|e| e.hash)
            .collect();
        assert_eq!(vs, vec![v1.content.hash, v2.content.hash, v3.content.hash]);
    }
    assert!(idx
        .versions_of(&daylight_protocol::ContentHash::of(b"nope"))
        .is_empty());
}

#[tokio::test]
async fn track_record_counts_are_right() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let ben = reporter("Ben");
    let court = institution("Court");
    let hour = 3_600_000u64;

    // Two publications; one corrected after 2 h, then retracted after 4 h.
    let p1 = article(&store, &anika, "one", 0).await;
    let p1c = edit(
        &store,
        &anika,
        &p1.content,
        EditReason::Correction,
        "one fixed",
        2 * hour,
    )
    .await;
    let p1r = edit(
        &store,
        &anika,
        &p1c.content,
        EditReason::Retraction,
        "withdrawn",
        6 * hour,
    )
    .await;
    let p2 = article(&store, &anika, "two", 0).await;
    let p2c = edit(
        &store,
        &anika,
        &p2.content,
        EditReason::Correction,
        "two fixed",
        6 * hour,
    )
    .await;
    // Ben's own article, corrected: not Anika's.
    let b1 = article(&store, &ben, "ben", 0).await;
    let b1c = edit(
        &store,
        &ben,
        &b1.content,
        EditReason::Correction,
        "ben fixed",
        hour,
    )
    .await;

    // Three challenges on p1: accepted (with p1c), disputed, unanswered.
    let mk = |q: &str| ChallengeInput {
        publication: p1.content.clone(),
        claim_index: None,
        quote: q.into(),
        basis: "because".into(),
        citations: vec![],
        filed_at: hour,
    };
    let c_acc = file_challenge(&store, &ben, mk("a")).await.unwrap();
    let c_dis = file_challenge(&store, &ben, mk("b")).await.unwrap();
    let c_none = file_challenge(&store, &ben, mk("c")).await.unwrap();
    // One on p2, acknowledged only.
    let c_ack = file_challenge(
        &store,
        &ben,
        ChallengeInput {
            publication: p2.content.clone(),
            ..mk("d")
        },
    )
    .await
    .unwrap();
    let r_acc = respond(
        &store,
        &anika,
        ResponseInput {
            challenge: c_acc.content.clone(),
            disposition: Disposition::Accepted {
                correction: p1c.content.clone(),
            },
            responded_at: 3 * hour,
        },
    )
    .await
    .unwrap();
    // Acknowledged first, then disputed: the latest counts.
    let r_dis0 = respond(
        &store,
        &anika,
        ResponseInput {
            challenge: c_dis.content.clone(),
            disposition: Disposition::Acknowledged,
            responded_at: 3 * hour,
        },
    )
    .await
    .unwrap();
    let r_dis = respond(
        &store,
        &anika,
        ResponseInput {
            challenge: c_dis.content.clone(),
            disposition: Disposition::Disputed {
                basis: "no".into(),
                citations: vec![],
            },
            responded_at: 4 * hour,
        },
    )
    .await
    .unwrap();
    let r_ack = respond(
        &store,
        &anika,
        ResponseInput {
            challenge: c_ack.content.clone(),
            disposition: Disposition::Acknowledged,
            responded_at: 4 * hour,
        },
    )
    .await
    .unwrap();

    // Forecasts: true, false, void, unresolved; one resolved by the court.
    let fc = |s: &str, resolver| ForecastInput {
        publication: None,
        statement: s.into(),
        resolves_at: 100 * hour,
        resolution_source: ResolutionSource::Described {
            description: "d".into(),
        },
        resolver,
        confidence_bps: None,
        made_at: hour,
    };
    let f_t = make_forecast(&store, &anika, fc("t", None)).await.unwrap();
    let f_f = make_forecast(&store, &anika, fc("f", Some(court.id())))
        .await
        .unwrap();
    let f_v = make_forecast(&store, &anika, fc("v", None)).await.unwrap();
    let f_open = make_forecast(&store, &anika, fc("o", None)).await.unwrap();
    let res = |f: &Stored<daylight_protocol::Forecast>, outcome| ResolutionInput {
        forecast: f.content.clone(),
        outcome,
        evidence: vec![],
        resolved_at: 101 * hour,
    };
    let x_t = resolve_forecast(&store, &anika, res(&f_t, Outcome::True))
        .await
        .unwrap();
    let x_f = resolve_forecast(&store, &court, res(&f_f, Outcome::False))
        .await
        .unwrap();
    let x_v = resolve_forecast(&store, &anika, res(&f_v, Outcome::Void))
        .await
        .unwrap();

    let mut idx = RecordIndex::new();
    for p in [&p1, &p1c, &p1r, &p2, &p2c, &b1, &b1c] {
        idx.ingest(&bytes(&p.record)).unwrap();
    }
    for c in [&c_acc, &c_dis, &c_none, &c_ack] {
        idx.ingest(&bytes(&c.record)).unwrap();
    }
    for r in [&r_acc, &r_dis0, &r_dis, &r_ack] {
        idx.ingest(&bytes(&r.record)).unwrap();
    }
    for f in [&f_t, &f_f, &f_v, &f_open] {
        idx.ingest(&bytes(&f.record)).unwrap();
    }
    for x in [&x_t, &x_f, &x_v] {
        idx.ingest(&bytes(&x.record)).unwrap();
    }

    let tr = idx.track_record(&anika.id());
    assert_eq!(tr.publications, 2);
    assert_eq!(tr.corrections, 2);
    assert_eq!(tr.retractions, 1);
    assert_eq!(tr.challenges_received, 4);
    assert_eq!(tr.challenges_accepted, 1);
    assert_eq!(tr.challenges_disputed, 1);
    assert_eq!(tr.challenges_acknowledged, 1);
    assert_eq!(tr.challenges_unanswered, 1);
    assert_eq!(tr.forecasts_made, 4);
    assert_eq!(tr.forecasts_resolved_true, 1);
    assert_eq!(tr.forecasts_resolved_false, 1);
    assert_eq!(tr.forecasts_ambiguous_or_void, 1);
    // Corrections stood 2 h and 6 h → median 4 h.
    assert_eq!(tr.median_hours_to_correction, Some(4.0));
    assert_eq!(tr.correction_records.len(), 3);
    assert_eq!(tr.challenge_records.len(), 4);
    assert_eq!(tr.forecast_records.len(), 4);
    // Nothing in the record is a score.
    let json = serde_json::to_value(&tr).unwrap();
    assert!(json.get("score").is_none() && json.get("trust").is_none());

    let tb = idx.track_record(&ben.id());
    assert_eq!(tb.publications, 1);
    assert_eq!(tb.corrections, 1);
    assert_eq!(tb.challenges_received, 0);
    assert_eq!(tb.median_hours_to_correction, Some(1.0));

    // Query helpers.
    assert_eq!(idx.challenges_for(&p1.content.hash).len(), 3);
    assert_eq!(idx.responses_for(&c_dis.content.hash).len(), 2);
    assert_eq!(idx.forecasts_by(&anika.id()).len(), 4);
    assert_eq!(
        idx.resolution_for(&f_f.content.hash)
            .unwrap()
            .record
            .record
            .outcome,
        Outcome::False
    );
    assert!(idx.resolution_for(&f_open.content.hash).is_none());
}

#[tokio::test]
async fn index_rejects_bad_signatures_and_wrong_bindings() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let mallory = reporter("Mallory");
    let p = article(&store, &anika, "x", 1).await;
    let mut idx = RecordIndex::new();

    // Tampered body.
    let mut raw: serde_json::Value = serde_json::from_slice(&bytes(&p.record)).unwrap();
    raw["record"]["title"] = serde_json::json!("changed");
    assert!(matches!(
        idx.ingest(&serde_json::to_vec(&raw).unwrap()),
        Err(PublishError::Verify(_))
    ));
    // Wrong context.
    let wrong = anika
        .sign(
            &SigningContext::new(contexts::ATTESTATION).unwrap(),
            p.record.record.clone(),
        )
        .unwrap();
    assert!(matches!(
        idx.ingest(&bytes(&wrong)),
        Err(PublishError::Invalid(_))
    ));
    // Not JSON.
    assert!(matches!(
        idx.ingest(b"nope"),
        Err(PublishError::Malformed(_))
    ));
    assert!(idx.is_empty());

    // A validly signed response by a non-byline identity is refused once
    // the publication is known.
    idx.ingest(&bytes(&p.record)).unwrap();
    let ch = file_challenge(
        &store,
        &mallory,
        ChallengeInput {
            publication: p.content.clone(),
            claim_index: None,
            quote: "x".into(),
            basis: "y".into(),
            citations: vec![],
            filed_at: 2,
        },
    )
    .await
    .unwrap();
    idx.ingest(&bytes(&ch.record)).unwrap();
    let forged = mallory
        .sign(
            &SigningContext::new(contexts::RESPONSE).unwrap(),
            daylight_protocol::Response {
                v: daylight_protocol::RESPONSE_VERSION,
                author: mallory.id(),
                challenge: ch.content.clone(),
                publication: p.content.clone(),
                disposition: Disposition::Acknowledged,
                responded_at: 3,
            },
        )
        .unwrap();
    assert!(matches!(
        idx.ingest(&bytes(&forged)),
        Err(PublishError::Rejected(_))
    ));
    assert!(idx.responses_for(&ch.content.hash).is_empty());
}

#[tokio::test]
async fn index_persists_atomically_and_reverifies_on_open() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let court = institution("Court");
    let p = article(&store, &anika, "x", 1).await;
    let dir = tempfile::tempdir().unwrap();
    {
        let mut idx = RecordIndex::open(dir.path()).unwrap();
        idx.ingest(&bytes(&p.record)).unwrap();
        let d = idx.ingest(&bytes(court.document())).unwrap();
        assert_eq!(d.kind, RecordKind::IdentityDocument);
        assert_eq!(idx.len(), 2);
        // No temp files linger.
        let names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), 2, "{names:?}");
        assert!(names.iter().all(|n| n.ends_with(".json")), "{names:?}");
        // The index resolves identity documents it holds.
        let doc = idx.resolve(&court.id()).await.unwrap();
        assert_eq!(
            doc.record.kind,
            daylight_protocol::IdentityKind::Institution
        );
        assert!(idx.resolve(&anika.id()).await.is_none());
    }
    let idx = RecordIndex::open(dir.path()).unwrap();
    assert_eq!(idx.len(), 2);
    assert!(idx.publication(&p.content.hash).is_some());
    assert!(idx.identity_document(&court.id()).is_some());

    // Tamper with a file on disk: reopen refuses.
    let path = dir.path().join(format!("{}.json", p.content.hash.to_hex()));
    let mut raw: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    raw["record"]["title"] = serde_json::json!("changed");
    std::fs::write(&path, serde_json::to_vec(&raw).unwrap()).unwrap();
    assert!(RecordIndex::open(dir.path()).is_err());
}
