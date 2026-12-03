//! Shared fixtures for the integration tests.
#![allow(dead_code)]

use daylight_identity::Identity;
use daylight_protocol::{
    Citation, CitationKind, CitationTarget, ContentRef, EditReason, IdentityKind, MediaRole,
    PublicationKind,
};
use daylight_publish::{publish, MediaInput, PublishRequest, Published};
use daylight_storage::MemoryStore;

pub fn reporter(name: &str) -> Identity {
    Identity::create(name, IdentityKind::Reporter, 1).unwrap()
}

pub fn institution(name: &str) -> Identity {
    Identity::create(name, IdentityKind::Institution, 1).unwrap()
}

pub fn req(title: &str, body: &str) -> PublishRequest {
    PublishRequest {
        authorship: Some(daylight_protocol::AuthorshipDeclaration::v1()),
        title: title.into(),
        summary: None,
        body_markdown: body.into(),
        language: "en".into(),
        media: vec![],
        citations: vec![],
        co_bylines: vec![],
        edit: None,
        tip_split: None,
        kind: PublicationKind::Article,
    }
}

pub fn media(bytes: &[u8], role: MediaRole) -> MediaInput {
    MediaInput {
        apple_credential: None,
        attest: None,
        reference: None,
        bytes: bytes.to_vec(),
        mime: "application/pdf".into(),
        role,
        caption: None,
        c2pa_manifest: None,
    }
}

pub fn cite_publication(claim: &str, target: &ContentRef, kind: CitationKind) -> Citation {
    Citation {
        claim: claim.into(),
        target: CitationTarget::Publication {
            content: target.clone(),
        },
        kind,
    }
}

pub async fn article(store: &MemoryStore, who: &Identity, body: &str, at: u64) -> Published {
    publish(store, who, req("An article", body), at)
        .await
        .unwrap()
}

pub async fn edit(
    store: &MemoryStore,
    who: &Identity,
    previous: &ContentRef,
    reason: EditReason,
    body: &str,
    at: u64,
) -> Published {
    let mut r = req("An article", body);
    r.edit = Some((previous.clone(), reason, format!("{reason:?}")));
    publish(store, who, r, at).await.unwrap()
}

/// A primary source published by an institution, with the document as
/// its primary media item.
pub async fn primary_source(store: &MemoryStore, inst: &Identity, at: u64) -> Published {
    let mut r = req("Ruling 12/2026", "The court's own summary of the ruling.");
    r.kind = PublicationKind::PrimarySource {
        document_type: "ruling".into(),
        official_reference: Some("12/2026".into()),
    };
    r.media.push(media(b"%PDF-1.7 ruling", MediaRole::Primary));
    publish(store, inst, r, at).await.unwrap()
}
