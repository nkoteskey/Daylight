//! Shared builders for the accountability tests: identities, bonds,
//! publications with edit chains, attestations, enrollments, revocations,
//! all stored in a `MemoryStore` so the driver can fetch them.

#![allow(dead_code)]

use daylight_accountability::{post_bond, BondInput, Loaded, MemoryEscrow};
use daylight_identity::Identity;
use daylight_protocol::{
    contexts, AgentId, Attestation, AttestationClaim, Bond, ContentRef, DeviceEnrollment,
    DeviceRole, EscrowRef, IdentityId, IdentityKind, KeyRotation, MediaRole, Publication,
    PublicationKind, Revocation, RevocationTarget, SignedRecord, SigningContext, UnixMillis,
    KEY_ROTATION_VERSION,
};
use daylight_publish::{fetch, history, publish, MediaInput, PublishRequest, Published};
use daylight_storage::{ContentStore, MemoryStore};
use serde::de::DeserializeOwned;
use serde::Serialize;

pub fn ctx(s: &str) -> SigningContext {
    SigningContext::new(s).unwrap()
}

pub fn reporter(name: &str) -> Identity {
    Identity::create(name, IdentityKind::Reporter, 1).unwrap()
}

pub fn outlet(name: &str) -> Identity {
    Identity::create(name, IdentityKind::Outlet, 1).unwrap()
}

pub fn issuer(name: &str) -> Identity {
    Identity::create(name, IdentityKind::CredentialIssuer, 1).unwrap()
}

/// Store any signed record and return its ref.
pub async fn store_record<T: Serialize>(store: &MemoryStore, r: &SignedRecord<T>) -> ContentRef {
    store.put(&r.canonical_bytes().unwrap()).await.unwrap()
}

pub fn loaded<T: Serialize + DeserializeOwned>(r: &SignedRecord<T>) -> Loaded<T> {
    Loaded::from_record(r).unwrap()
}

pub fn memory_escrow_ref() -> EscrowRef {
    EscrowRef {
        substrate: MemoryEscrow::SUBSTRATE.into(),
        reference: "posted".into(),
    }
}

/// A self-bond of 500 USDC locked until t=1_000_000.
pub fn self_bond(who: &Identity) -> SignedRecord<Bond> {
    bond_for(who, who.id())
}

/// A bond by `funder` backing `identity`.
pub fn bond_for(funder: &Identity, identity: IdentityId) -> SignedRecord<Bond> {
    post_bond(
        funder,
        BondInput {
            identity,
            amount_minor: 500_000_000,
            escrow: memory_escrow_ref(),
            locked_until: 1_000_000,
            posted_at: 100,
        },
    )
    .unwrap()
}

pub fn request(title: &str, body: &str) -> PublishRequest {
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

pub fn media(bytes: Vec<u8>, manifest: Option<Vec<u8>>) -> MediaInput {
    MediaInput {
        apple_credential: None,
        attest: None,
        reference: None,
        bytes,
        mime: "image/jpeg".into(),
        role: MediaRole::Primary,
        caption: None,
        c2pa_manifest: manifest,
    }
}

pub async fn publish_first(store: &MemoryStore, author: &Identity, now: UnixMillis) -> Published {
    publish(store, author, request("First", "the first body"), now)
        .await
        .unwrap()
}

pub async fn publish_edit(
    store: &MemoryStore,
    author: &Identity,
    previous: &ContentRef,
    body: &str,
    now: UnixMillis,
) -> Published {
    let mut r = request("Edited", body);
    r.edit = Some((
        previous.clone(),
        daylight_protocol::EditReason::Update,
        "edit".into(),
    ));
    publish(store, author, r, now).await.unwrap()
}

/// The chain for a head, newest first, as the predicate wants it.
pub async fn chain(store: &MemoryStore, head: &ContentRef) -> Vec<Loaded<Publication>> {
    let f = fetch(store, head).await.unwrap();
    history(store, &f)
        .await
        .unwrap()
        .into_iter()
        .map(|f| Loaded::try_from(f).unwrap())
        .collect()
}

pub fn enroll(who: &Identity, agent: &str, now: UnixMillis) -> SignedRecord<DeviceEnrollment> {
    who.enroll_device(
        AgentId(agent.to_string()),
        &[7u8; 1952],
        "device",
        DeviceRole::Primary,
        now,
        None,
    )
    .unwrap()
}

pub fn peer_endorsement(
    by: &Identity,
    subject: IdentityId,
    now: UnixMillis,
) -> SignedRecord<Attestation> {
    by.attest(
        subject,
        AttestationClaim::PeerEndorsement { beat: None },
        now,
        None,
    )
    .unwrap()
}

pub fn outlet_endorsement(
    by: &Identity,
    subject: IdentityId,
    now: UnixMillis,
) -> SignedRecord<Attestation> {
    by.attest(
        subject,
        AttestationClaim::OutletEndorsement {
            role: "staff".into(),
        },
        now,
        None,
    )
    .unwrap()
}

pub fn press_credential(
    by: &Identity,
    subject: IdentityId,
    now: UnixMillis,
) -> SignedRecord<Attestation> {
    by.attest(
        subject,
        AttestationClaim::PressCredential {
            credential: "press-card".into(),
            reference: None,
        },
        now,
        None,
    )
    .unwrap()
}

/// A revocation of `who`'s own identity document at `now`.
pub fn revoke_document(who: &Identity, now: UnixMillis) -> SignedRecord<Revocation> {
    who.revoke(
        ContentRef::local(who.document().content_hash().unwrap()),
        RevocationTarget::IdentityDocument,
        "key compromised",
        now,
    )
    .unwrap()
}

/// A key rotation signed by `who`'s current key (the retiring key). Each
/// call mints a fresh successor, so two calls give two rotations from
/// the same document to different successors.
pub fn rotate(who: &Identity, now: UnixMillis) -> (Identity, SignedRecord<KeyRotation>) {
    who.rotate("scheduled", now).unwrap()
}

/// A key rotation record with arbitrary fields, signed by `signer`.
pub fn rotation_record(
    signer: &Identity,
    from_identity: IdentityId,
    from: ContentRef,
    to_identity: IdentityId,
    to: ContentRef,
    now: UnixMillis,
) -> SignedRecord<KeyRotation> {
    signer
        .sign(
            &ctx(contexts::KEY_ROTATION),
            KeyRotation {
                v: KEY_ROTATION_VERSION,
                from_identity,
                from,
                to_identity,
                to,
                reason: "test".into(),
                rotated_at: now,
            },
        )
        .unwrap()
}
