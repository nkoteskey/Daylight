//! No generated content (ADR-0015): what `publish` refuses and accepts.

mod common;

use common::{media, reporter, req};
use daylight_protocol::{AssistiveKind, AssistiveUse, AuthorshipDeclaration, MediaRole};
use daylight_publish::{publish, PublishError};
use daylight_storage::MemoryStore;

fn xmp_declaring(code: &str) -> Vec<u8> {
    let mut bytes = vec![0xff, 0xd8, 0xff, 0xe1];
    bytes.extend(
        format!(
            "<x:xmpmeta><rdf:Description Iptc4xmpExt:DigitalSourceType=\
             \"http://cv.iptc.org/newscodes/digitalsourcetype/{code}\"/></x:xmpmeta>"
        )
        .bytes(),
    );
    bytes
}

fn problems(r: Result<daylight_publish::Published, PublishError>) -> Vec<String> {
    match r {
        Err(PublishError::ContentPolicy(p)) => p,
        Err(e) => panic!("expected ContentPolicy, got {e}"),
        Ok(_) => panic!("expected ContentPolicy, got Ok"),
    }
}

#[tokio::test]
async fn declaration_is_signed_into_the_record() {
    let store = MemoryStore::new();
    let p = publish(&store, &reporter("a"), req("T", "Body."), 1)
        .await
        .unwrap();
    assert_eq!(
        p.record.record.authorship,
        Some(AuthorshipDeclaration::v1())
    );
}

#[tokio::test]
async fn missing_or_false_declaration_is_refused() {
    let store = MemoryStore::new();
    let mut r = req("T", "Body.");
    r.authorship = None;
    let p = problems(publish(&store, &reporter("a"), r, 1).await);
    assert!(p[0].contains("declaration is missing"), "{p:?}");

    let mut r = req("T", "Body.");
    r.authorship.as_mut().unwrap().no_generated_content = false;
    let p = problems(publish(&store, &reporter("a"), r, 1).await);
    assert!(p[0].contains("does not affirm"), "{p:?}");
}

#[tokio::test]
async fn media_declaring_generated_content_is_refused() {
    let store = MemoryStore::new();
    for code in [
        "trainedAlgorithmicMedia",
        "compositeWithTrainedAlgorithmicMedia",
        "compositeSynthetic",
    ] {
        let mut r = req("T", "Body.");
        r.media
            .push(media(&xmp_declaring(code), MediaRole::Primary));
        let p = problems(publish(&store, &reporter("a"), r, 1).await);
        assert!(p[0].contains(code), "{p:?}");
    }
}

#[tokio::test]
async fn generated_declaration_in_a_sidecar_manifest_is_refused() {
    let store = MemoryStore::new();
    let mut r = req("T", "Body.");
    let mut m = media(b"\xff\xd8plain", MediaRole::Supporting);
    m.c2pa_manifest = Some(xmp_declaring("trainedAlgorithmicMedia"));
    r.media.push(m);
    problems(publish(&store, &reporter("a"), r, 1).await);
}

#[tokio::test]
async fn artwork_is_illustration_only() {
    let store = MemoryStore::new();
    let mut r = req("T", "Body.");
    r.media
        .push(media(&xmp_declaring("digitalArt"), MediaRole::Supporting));
    let p = problems(publish(&store, &reporter("a"), r, 1).await);
    assert!(p[0].contains("illustration"), "{p:?}");

    let mut r = req("T", "Body.");
    r.media
        .push(media(&xmp_declaring("digitalArt"), MediaRole::Illustrative));
    publish(&store, &reporter("a"), r, 1).await.unwrap();
}

#[tokio::test]
async fn captures_and_disclosed_assistive_tools_publish() {
    let store = MemoryStore::new();
    let editor = reporter("editor");
    let mut r = req("T", "Body.");
    r.media
        .push(media(&xmp_declaring("digitalCapture"), MediaRole::Primary));
    r.authorship
        .as_mut()
        .unwrap()
        .assistive_tools
        .push(AssistiveUse {
            kind: AssistiveKind::Transcription,
            tool: "transcriber 3".into(),
            reviewed_by: editor.id(),
            scope: "interview, paragraphs 4-7".into(),
        });
    let p = publish(&store, &reporter("a"), r, 1).await.unwrap();
    assert_eq!(p.record.record.authorship.unwrap().assistive_tools.len(), 1);
}
