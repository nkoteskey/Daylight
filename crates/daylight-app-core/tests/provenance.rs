//! Reference pairs, witnesses, forks, the ledger and claim batches
//! through the app core, over two cores sharing one DevFs backend.

use daylight_app_core::desk::StagedMedia;
use daylight_app_core::wire::{CreateIdentityInput, Draft, DraftEdit, DraftMedia, DraftReference};
use daylight_app_core::{AppConfig, AppCore, Storage};

async fn open(base: &std::path::Path, name: &str, store: &std::path::Path) -> AppCore {
    let mut cfg = AppConfig::dev(base.join(name));
    cfg.storage = Storage::DevFsAt(store.to_path_buf());
    AppCore::open(cfg).await.expect("open core")
}

async fn identity(core: &AppCore, name: &str, kind: &str) -> String {
    core.create_identity(CreateIdentityInput {
        display_name: name.into(),
        kind: kind.into(),
    })
    .await
    .unwrap()
    .identity_id
}

fn draft(title: &str, body: &str) -> Draft {
    Draft {
        no_generated_content: true,
        title: title.into(),
        summary: None,
        body: body.into(),
        language: "en".into(),
        claims: vec![],
        media: vec![],
        citations: vec![],
        sources: vec![],
        edit: None,
        kind: None,
        document_type: None,
        official_reference: None,
    }
}

async fn stage(core: &AppCore, id: &str, bytes: &[u8]) {
    core.stage_media(StagedMedia {
        local_id: id.into(),
        name: format!("{id}.jpg"),
        mime: "image/jpeg".into(),
        bytes: bytes.to_vec(),
        c2pa_manifest: None,
    })
    .await
    .unwrap();
}

fn photo(reference: &str, disposition: &str) -> DraftMedia {
    DraftMedia {
        local_id: "photo".into(),
        name: "photo.jpg".into(),
        mime: "image/jpeg".into(),
        bytes: 0,
        role: "primary".into(),
        caption: Some("The square at dusk".into()),
        manifest_attached: false,
        reference: Some(DraftReference {
            local_id: reference.into(),
            disposition: disposition.into(),
            confirmed_safe: false,
            transforms: vec![],
        }),
        apple_credential_local_id: None,
        attest: false,
        link_device: false,
        from_intake: false,
        source_links_device: false,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn withhold_reveal_witness_fork_and_ledger() {
    let tmp = tempfile::tempdir().unwrap();
    let store = tmp.path().join("store");
    let desk = open(tmp.path(), "desk", &store).await;
    let me = identity(&desk, "Anika Rao", "reporter").await;

    // First publish: the reference is withheld for source safety.
    stage(&desk, "photo", b"derivative bytes").await;
    stage(&desk, "ref", b"reference bytes").await;
    let mut d = draft("Square", "People gathered in the square.");
    d.media.push(photo("ref", "withhold"));
    let v1 = desk.publish(d).await.unwrap();
    let a = desk.get_article(v1.reference.clone()).await.unwrap();
    let pair = a.publication.media[0].reference_pair.clone().unwrap();
    assert_eq!(pair.state, "withheld");
    assert_eq!(pair.reason.as_deref(), Some("source_safety"));
    assert_eq!(a.versions[0].reference_events, ["reference_withheld"]);

    // Later: revealed from this device, which kept the salt.
    stage(&desk, "photo", b"derivative bytes").await;
    stage(&desk, "ref", b"reference bytes").await;
    let mut d = draft("Square", "People gathered in the square.");
    d.media.push(photo("ref", "reveal"));
    d.edit = Some(DraftEdit {
        previous_ref: v1.reference.clone(),
        reason: "update".into(),
        note: "Source is safe; reference revealed.".into(),
    });
    let v2 = desk.publish(d).await.unwrap();
    let a = desk.get_article(v2.reference.clone()).await.unwrap();
    assert_eq!(
        a.publication.media[0]
            .reference_pair
            .as_ref()
            .unwrap()
            .state,
        "revealed"
    );
    assert_eq!(a.versions[0].reference_events, ["reference_revealed"]);

    // An independent node witnesses v2; the desk cannot witness itself.
    let witness = open(tmp.path(), "witness", &store).await;
    identity(&witness, "Harbour Outlet", "outlet").await;
    let receipt = witness
        .witness_publication(v2.reference.clone())
        .await
        .unwrap();
    assert!(desk
        .witness_publication(v2.reference.clone())
        .await
        .is_err());
    assert!(!witness.witness_mode().await, "off by default");
    assert_eq!(
        witness
            .on_publication_notice(v2.reference.clone())
            .await
            .unwrap(),
        None
    );

    // A second edit of v1 by the byline: a fork, shown as a branch.
    let mut d = draft("Square", "People gathered in the old square.");
    d.edit = Some(DraftEdit {
        previous_ref: v1.reference.clone(),
        reason: "correction".into(),
        note: "It was the old square.".into(),
    });
    let fork = desk.publish(d).await.unwrap();

    // The desk learns the witness receipt the way it learns any record.
    desk.import_record(receipt).await.unwrap();
    let a = desk.get_article(v2.reference.clone()).await.unwrap();
    let head = a
        .versions
        .iter()
        .find(|v| v.reference == v2.reference)
        .unwrap();
    assert_eq!(head.witness_count, 1);
    assert!(head.witnessed_at.is_some());
    assert!(head.forked);
    let branch = a.versions.iter().find(|v| v.reference == fork.reference);
    assert!(branch.is_some(), "the other branch is shown");

    // The ledger lists it all, as counts and links.
    let ledger = desk.identity_ledger(me).await.unwrap();
    for kind in [
        "published",
        "update",
        "correction",
        "reference_withheld",
        "reference_revealed",
        "fork",
    ] {
        assert!(
            ledger.counts.get(kind).copied().unwrap_or(0) >= 1,
            "{kind}: {:?}",
            ledger.counts
        );
    }
    assert!(
        ledger.events.windows(2).all(|w| w[0].at >= w[1].at),
        "newest first"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn publishing_a_reference_needs_confirmation_and_intake_credentials_are_withheld() {
    let tmp = tempfile::tempdir().unwrap();
    let store = tmp.path().join("store");
    let desk = open(tmp.path(), "desk", &store).await;
    identity(&desk, "Anika Rao", "reporter").await;
    stage(&desk, "photo", b"derivative").await;
    stage(&desk, "ref", b"reference").await;
    stage(&desk, "cred", b"apple credential").await;

    let mut d = draft("Harbour", "Boats came in.");
    d.media.push(photo("ref", "publish"));
    assert!(
        desk.publish(d.clone()).await.is_err(),
        "needs the separate confirmation"
    );

    d.media[0].reference.as_mut().unwrap().confirmed_safe = true;
    d.media[0].apple_credential_local_id = Some("cred".into());
    d.media[0].from_intake = true; // the source did not choose to link their device
    let p = desk.publish(d).await.unwrap();
    let a = desk.get_article(p.reference).await.unwrap();
    let m = &a.publication.media[0];
    assert_eq!(m.reference_pair.as_ref().unwrap().state, "published");
    let apple = m.apple.as_ref().unwrap();
    assert_eq!(apple.state, "withheld");
    assert!(
        apple.label.contains("not to link their device"),
        "{}",
        apple.label
    );
    assert!(m.tier.is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn apple_status_is_honest_off_apple() {
    let tmp = tempfile::tempdir().unwrap();
    let core = open(tmp.path(), "reader", &tmp.path().join("store")).await;
    let s = core.revocation_status().await;
    assert!(!s.apple_verification_available);
    assert_eq!(s.fetched_at, None);
    assert!(core.load_revocation_list(b"anything").await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn check_includes_signed_claims_and_batches_travel() {
    let tmp = tempfile::tempdir().unwrap();
    let store = tmp.path().join("store");
    let desk = open(tmp.path(), "desk", &store).await;
    identity(&desk, "Harbour Outlet", "outlet").await;
    let file = b"an image someone reposted".to_vec();
    let before = desk.check_media(file.clone(), None).await.unwrap();
    assert_eq!(before.claims.total, 0);

    let claim = daylight_app_core::wire::ContentClaimInput {
        blake3: before.blake3.clone(),
        pdq: None,
        assertion: "generated".into(),
        evidence: String::new(),
    };
    assert!(
        desk.file_content_claim(claim.clone()).await.is_err(),
        "evidence required"
    );
    desk.file_content_claim(daylight_app_core::wire::ContentClaimInput {
        evidence: "The generator's watermark verifies.".into(),
        ..claim
    })
    .await
    .unwrap();
    let after = desk.check_media(file.clone(), None).await.unwrap();
    assert_eq!(after.claims.total, 1);
    // An unattested claimant carries no weight: shown, not decisive.
    assert_eq!(after.claims.generated_weight, 0.0);
    assert_eq!(after.verdict, "unknown");

    // A batch carries the claim to another device.
    let batch = desk.share_claim_batch().await.unwrap().unwrap();
    let reader = open(tmp.path(), "reader", &store).await;
    assert_eq!(reader.import_claim_batch(batch).await.unwrap(), (1, 0));
    assert_eq!(
        reader.check_media(file, None).await.unwrap().claims.total,
        1
    );
}
