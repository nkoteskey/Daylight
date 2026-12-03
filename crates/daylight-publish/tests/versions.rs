//! Correction binding: later versions are discoverable from any earlier
//! version's hash, and primary sources carry their document.

mod common;

use common::*;
use daylight_protocol::{EditReason, MediaRole, PublicationKind};
use daylight_publish::{
    latest_version, publish, superseded_by, PublishError, SUPERSEDES_NAMESPACE,
};
use daylight_storage::{MemoryStore, PointerIndex};

#[tokio::test]
async fn correction_is_discoverable_from_the_original_hash() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let v1 = article(&store, &anika, "the bridge opened in 1932", 10).await;
    assert!(superseded_by(&store, &v1.content).await.unwrap().is_none());
    let tip = latest_version(&store, &v1.content).await.unwrap();
    assert_eq!(tip.content, v1.content, "nothing supersedes a lone version");

    let v2 = edit(
        &store,
        &anika,
        &v1.content,
        EditReason::Correction,
        "the bridge opened in 1934",
        20,
    )
    .await;
    let v3 = edit(
        &store,
        &anika,
        &v2.content,
        EditReason::Style,
        "The bridge opened in 1934.",
        30,
    )
    .await;

    // The pointer is set for every replaced version, not only the root.
    assert_eq!(
        superseded_by(&store, &v1.content).await.unwrap(),
        Some(v2.content.clone())
    );
    assert_eq!(
        superseded_by(&store, &v2.content).await.unwrap(),
        Some(v3.content.clone())
    );
    assert_eq!(
        PointerIndex::get(&store, SUPERSEDES_NAMESPACE, &v2.content.hash.to_hex())
            .await
            .unwrap(),
        Some(v3.content.clone())
    );
    // Holding only the original hash, a reader reaches the tip and sees
    // the correction on the way.
    let tip = latest_version(&store, &v1.content).await.unwrap();
    assert_eq!(tip.content, v3.content);
    let from_middle = latest_version(&store, &v2.content).await.unwrap();
    assert_eq!(from_middle.content, v3.content);

    // A retraction on top is likewise reachable from the original.
    let v4 = edit(
        &store,
        &anika,
        &v3.content,
        EditReason::Retraction,
        "Withdrawn.",
        40,
    )
    .await;
    let tip = latest_version(&store, &v1.content).await.unwrap();
    assert_eq!(tip.content, v4.content);
    assert_eq!(
        tip.record.record.edit.as_ref().unwrap().reason,
        EditReason::Retraction
    );
}

#[tokio::test]
async fn a_supersedes_pointer_to_a_non_continuation_is_refused() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let a = article(&store, &anika, "a", 10).await;
    let b = article(&store, &anika, "b", 11).await;
    // Someone with pointer access points a's supersedes at an unrelated
    // record; the walk verifies the link and refuses.
    PointerIndex::set(
        &store,
        SUPERSEDES_NAMESPACE,
        &a.content.hash.to_hex(),
        &b.content,
    )
    .await
    .unwrap();
    assert!(matches!(
        latest_version(&store, &a.content).await,
        Err(PublishError::Malformed(_))
    ));
}

#[tokio::test]
async fn primary_source_requires_a_primary_media_item() {
    let store = MemoryStore::new();
    let court = institution("District Court");
    let mut r = req("Ruling", "summary");
    r.kind = PublicationKind::PrimarySource {
        document_type: "ruling".into(),
        official_reference: None,
    };
    // No media at all.
    assert!(matches!(
        publish(&store, &court, r, 1).await,
        Err(PublishError::Invalid(_))
    ));
    // Media, but none with role Primary.
    let mut r = req("Ruling", "summary");
    r.kind = PublicationKind::PrimarySource {
        document_type: "ruling".into(),
        official_reference: None,
    };
    r.media.push(media(b"doc", MediaRole::Supporting));
    assert!(matches!(
        publish(&store, &court, r, 1).await,
        Err(PublishError::Invalid(_))
    ));
    // With the document itself it publishes, and primary_source_for
    // finds it.
    let ps = primary_source(&store, &court, 1).await;
    let found = daylight_publish::primary_source_for(&store, &ps.content)
        .await
        .unwrap();
    assert!(found.is_some());
    let art = article(&store, &court, "not a primary source", 2).await;
    assert!(daylight_publish::primary_source_for(&store, &art.content)
        .await
        .unwrap()
        .is_none());
}
