//! The verify-anywhere bundle: round-trips offline, and a tampered blob
//! is caught.

mod common;

use base64::Engine;
use common::*;
use daylight_protocol::{
    Citation, CitationKind, CitationTarget, ContentHash, Disposition, EditReason, MediaRole,
};
use daylight_publish::bundle::{export_bundle, verify_bundle, Bundle, BUNDLE_VERSION};
use daylight_publish::discourse::*;
use daylight_publish::signed::RecordKind;
use daylight_publish::{fetch, verify, MediaInput, NoC2paVerifier, PublishError};
use daylight_score::IdentityEvidence;
use daylight_storage::{ContentStore, MemoryStore};

/// A three-version thread with media, a manifest, an archived URL, a
/// cited primary source, and a challenge + accepted response.
struct Fixture {
    v1: daylight_publish::Published,
    v2: daylight_publish::Published,
    extra: Vec<daylight_protocol::ContentRef>,
}

async fn fixture(store: &MemoryStore) -> Fixture {
    let court = institution("Court");
    let anika = reporter("Anika");
    let ben = reporter("Ben");
    let ruling = primary_source(store, &court, 1).await;
    let archived = store.put(b"<html>archived</html>").await.unwrap();

    let mut r = req("The river", &"word ".repeat(500));
    r.media.push(MediaInput {
        apple_credential: None,
        attest: None,
        reference: None,
        bytes: vec![7; 2048],
        mime: "image/jpeg".into(),
        role: MediaRole::Primary,
        caption: Some("the river".into()),
        c2pa_manifest: Some(b"manifest".to_vec()),
    });
    r.citations.push(cite_publication(
        "ruled",
        &ruling.content,
        CitationKind::DirectPrimary,
    ));
    r.citations.push(Citation {
        claim: "surveys stopped".into(),
        target: CitationTarget::Url {
            url: "https://example.gov/x".into(),
            archived: Some(archived),
        },
        kind: CitationKind::DirectPrimary,
    });
    let v1 = daylight_publish::publish(store, &anika, r, 10)
        .await
        .unwrap();
    let v2 = edit(store, &anika, &v1.content, EditReason::Update, "more", 20).await;
    let ch = file_challenge(
        store,
        &ben,
        ChallengeInput {
            publication: v2.content.clone(),
            claim_index: None,
            quote: "more".into(),
            basis: "less".into(),
            citations: vec![],
            filed_at: 21,
        },
    )
    .await
    .unwrap();
    let v3 = edit(
        store,
        &anika,
        &v2.content,
        EditReason::Correction,
        "less",
        30,
    )
    .await;
    let resp = respond(
        store,
        &anika,
        ResponseInput {
            challenge: ch.content.clone(),
            disposition: Disposition::Accepted {
                correction: v3.content.clone(),
            },
            responded_at: 31,
        },
    )
    .await
    .unwrap();
    Fixture {
        v1,
        v2,
        extra: vec![ch.content, resp.content],
    }
}

#[tokio::test]
async fn bundle_round_trips_and_verifies_offline() {
    let store = MemoryStore::new();
    let Fixture { v2, extra, .. } = fixture(&store).await;
    let bundle = export_bundle(&store, &v2.content, &extra).await.unwrap();
    assert_eq!(bundle.v, BUNDLE_VERSION);
    assert_eq!(bundle.root, v2.content.hash);
    // v1, v2, v3 (forward), the ruling, the challenge, the response.
    assert_eq!(bundle.records.len(), 6);
    // media, manifest, archived copy (the ruling's own media is one level
    // deeper and not included).
    assert_eq!(bundle.blobs.len(), 3);
    let json = bundle.to_json().unwrap();
    let text = String::from_utf8(json.clone()).unwrap();
    assert!(text.starts_with("{\"v\":1,\"root\":\""), "{}", &text[..40]);
    assert_eq!(Bundle::from_json(&json).unwrap(), bundle);

    // Offline, with nothing but the bytes.
    drop(store);
    let report = verify_bundle(&json).unwrap();
    assert!(report.ok, "{:?}", report.problems);
    assert!(report.root_found);
    assert_eq!(report.blobs_ok, 3);
    assert!(report.blobs_bad.is_empty());
    assert!(report.records.iter().all(|r| r.signature_valid));
    let kinds: Vec<_> = report.records.iter().filter_map(|r| r.kind).collect();
    assert_eq!(
        kinds
            .iter()
            .filter(|k| **k == RecordKind::Publication)
            .count(),
        4
    );
    assert!(kinds.contains(&RecordKind::Challenge) && kinds.contains(&RecordKind::Response));
    assert!(report
        .records
        .iter()
        .filter(|r| matches!(r.kind, Some(RecordKind::Challenge | RecordKind::Response)))
        .all(|r| r.binding_valid == Some(true)));

    // The offline score equals the online one.
    let rep = report.report.as_ref().unwrap();
    assert_eq!(rep.refs_total, rep.refs_resolved, "{rep:?}");
    assert_eq!(rep.edits.len(), 1);
    assert_eq!(report.score.storage, 20);
    assert_eq!(report.score.edits, 20);
    assert_eq!(
        report.score.identity, 0,
        "identity evidence is empty offline"
    );
}

#[tokio::test]
async fn offline_and_online_reports_agree() {
    let store = MemoryStore::new();
    let Fixture { v2, extra, .. } = fixture(&store).await;
    let bundle = export_bundle(&store, &v2.content, &extra).await.unwrap();
    let offline = verify_bundle(&bundle.to_json().unwrap()).unwrap();
    let f = fetch(&store, &v2.content).await.unwrap();
    let online = verify(&store, &f, &NoC2paVerifier, IdentityEvidence::default())
        .await
        .unwrap();
    assert_eq!(offline.report.unwrap(), online);
    assert_eq!(offline.score, daylight_score::compute(&online));
}

#[tokio::test]
async fn tampered_blob_and_tampered_record_fail() {
    let store = MemoryStore::new();
    // Rooted at v1, which carries the media; v2 and v3 come along as
    // later versions.
    let Fixture { v1, extra, .. } = fixture(&store).await;
    let bundle = export_bundle(&store, &v1.content, &extra).await.unwrap();
    assert_eq!(bundle.records.len(), 6);
    let good = verify_bundle(&bundle.to_json().unwrap()).unwrap();
    assert!(good.ok, "{:?}", good.problems);

    // Flip a byte in the media blob.
    let mut tampered = bundle.clone();
    let media_key = v1.record.record.media[0].content.hash.to_hex();
    let b64 = base64::engine::general_purpose::STANDARD;
    let mut bytes = b64.decode(tampered.blobs.get(&media_key).unwrap()).unwrap();
    bytes[0] ^= 1;
    tampered.blobs.insert(media_key.clone(), b64.encode(bytes));
    let bad = verify_bundle(&tampered.to_json().unwrap()).unwrap();
    assert!(!bad.ok);
    assert_eq!(bad.blobs_bad, vec![media_key]);
    assert_eq!(bad.blobs_ok, 2);
    assert!(
        bad.root_found,
        "the records are intact; only a blob is wrong"
    );
    let rep = bad.report.unwrap();
    assert!(!rep.media[0].content_resolved);
    assert!(bad.score.storage < good.score.storage);

    // Edit the root record's title: its signature fails, the root is gone.
    let mut tampered = bundle.clone();
    for r in tampered.records.iter_mut() {
        if r["record"]["title"] == "The river" && r["record"]["edit"].is_null() {
            r["record"]["title"] = serde_json::json!("The lake");
        }
    }
    let bad = verify_bundle(&tampered.to_json().unwrap()).unwrap();
    assert!(!bad.ok);
    assert!(bad.records.iter().filter(|r| !r.signature_valid).count() >= 1);
    assert_eq!(bad.score.aggregate(), 0);

    // Drop the response's correction target from the bundle: the
    // response's binding cannot be shown, and the report says so.
    let mut thinner = bundle.clone();
    thinner
        .records
        .retain(|r| !(r["record"]["edit"]["reason"] == "correction"));
    let rep = verify_bundle(&thinner.to_json().unwrap()).unwrap();
    assert!(!rep.ok);
    assert!(rep
        .records
        .iter()
        .any(|r| r.kind == Some(RecordKind::Response) && r.binding_valid == Some(false)));

    // A wrong root is reported, and the wrong version is refused.
    let mut wrong_root = bundle.clone();
    wrong_root.root = ContentHash::of(b"elsewhere");
    let rep = verify_bundle(&wrong_root.to_json().unwrap()).unwrap();
    assert!(!rep.root_found && !rep.ok);
    let mut v9 = bundle;
    v9.v = 9;
    assert!(matches!(
        verify_bundle(&v9.to_json().unwrap()),
        Err(PublishError::Invalid(_))
    ));
    assert!(matches!(
        verify_bundle(b"[]"),
        Err(PublishError::Malformed(_))
    ));
}

#[tokio::test]
async fn export_refuses_a_missing_extra_record_but_tolerates_a_missing_blob() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let p = article(&store, &anika, "x", 1).await;
    let missing = daylight_protocol::ContentRef {
        hash: ContentHash::of(b"absent"),
        address: Some(daylight_protocol::AutonomiAddress("absent".into())),
    };
    assert!(
        export_bundle(&store, &p.content, std::slice::from_ref(&missing))
            .await
            .is_err()
    );
    // A citation to an asset that was never stored: exported without it,
    // and the verifier reports the unresolved ref.
    let mut r = req("y", "y");
    r.citations.push(Citation {
        claim: "c".into(),
        target: CitationTarget::Asset {
            content: missing,
            mime: None,
        },
        kind: CitationKind::DataSource,
    });
    let q = daylight_publish::publish(&store, &anika, r, 2)
        .await
        .unwrap();
    let b = export_bundle(&store, &q.content, &[]).await.unwrap();
    assert!(b.blobs.is_empty());
    let rep = verify_bundle(&b.to_json().unwrap()).unwrap();
    assert!(
        rep.ok,
        "a missing blob is visible in the score, not an error"
    );
    assert_eq!(
        rep.report.unwrap().citations[0].target_resolved,
        Some(false)
    );
}
