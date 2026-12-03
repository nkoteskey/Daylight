//! The records Daylight participants sign, store, and exchange.
//!
//! Everything here is a plain `serde` type. Records are signed and hashed
//! over their RFC 8785 canonical JSON (see [`crate::canonical`]); the
//! signing context for each record type lives in
//! [`crate::signing::contexts`].
//!
//! ## Versioning
//!
//! Every top-level record carries `v: u16`. Additive changes (new
//! optional fields with `#[serde(default)]`) keep the version; a change
//! that alters the meaning of existing fields bumps it and gets a new
//! signing context. Unknown fields are ignored on read so an older client
//! can still verify a newer record's signature — the signature covers the
//! canonical bytes of the JSON as received, not of the re-serialized
//! struct, which is why verifiers must keep the raw JSON.

use serde::{Deserialize, Serialize};
use std::fmt;

use crate::hash::ContentHash;

// ---------------------------------------------------------------------------
// Identifiers
// ---------------------------------------------------------------------------

/// A Daylight identity id: 32 bytes, hex-encoded.
///
/// Derived in `daylight-identity` as
/// `blake3::derive_key("daylight.identity-id.v1", ml_dsa_65_public_key)`,
/// so the id commits to the signing key and nothing else. Every byline,
/// attestation subject, and citation author is one of these.
///
/// It is the same shape as an x0xd `agent_id` (also a 32-byte hash of an
/// ML-DSA-65 key) but a different namespace; the two never collide and
/// must never be confused. [`DeviceEnrollment`] is the record that binds
/// one to the other.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IdentityId([u8; 32]);

impl IdentityId {
    /// Wrap raw bytes.
    pub fn from_bytes(b: [u8; 32]) -> Self {
        Self(b)
    }
    /// Raw bytes.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
    /// Lowercase hex.
    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }
    /// Parse 64 hex characters.
    pub fn from_hex(s: &str) -> Result<Self, IdParseError> {
        let v = hex::decode(s).map_err(|_| IdParseError)?;
        let arr: [u8; 32] = v.try_into().map_err(|_| IdParseError)?;
        Ok(Self(arr))
    }
    /// The human-verification fingerprint: the first 16 hex characters in
    /// four groups, `4f9c · b21e · 8a30 · ee04`. Display only.
    pub fn fingerprint(&self) -> String {
        let h = self.to_hex();
        format!(
            "{} · {} · {} · {}",
            &h[0..4],
            &h[4..8],
            &h[8..12],
            &h[12..16]
        )
    }
}

/// Not 64 hex characters.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("identity id must be 64 hex characters")]
pub struct IdParseError;

impl fmt::Debug for IdentityId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "IdentityId({})", self.to_hex())
    }
}
impl fmt::Display for IdentityId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}
impl Serialize for IdentityId {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_hex())
    }
}
impl<'de> Deserialize<'de> for IdentityId {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Self::from_hex(&s).map_err(serde::de::Error::custom)
    }
}

/// An x0xd agent id (64 lowercase hex). Opaque here; validated by
/// `daylight-x0x`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AgentId(pub String);

/// A content-addressed pointer on Autonomi. Opaque bytes-as-hex; the
/// derivation is backend-specific (Autonomi's XorName for real storage,
/// BLAKE3 for the in-memory and dev-fs stores) so callers never assume
/// `address == hash(bytes)`. The [`ContentHash`] beside it in a
/// [`ContentRef`] is what you verify offline.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AutonomiAddress(pub String);

/// A reference to stored bytes: the hash you can verify without a
/// network, plus where to fetch them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ContentRef {
    /// BLAKE3 of the referenced bytes.
    pub hash: ContentHash,
    /// Network locator, absent while a record is only local (e.g. queued
    /// offline) and filled when it lands on Autonomi.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<AutonomiAddress>,
}

impl ContentRef {
    /// A local-only reference.
    pub fn local(hash: ContentHash) -> Self {
        Self {
            hash,
            address: None,
        }
    }
}

/// BCP-47 language tag (`en`, `hi-IN`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LanguageTag(pub String);

/// Milliseconds since the Unix epoch. Integer so it canonicalizes.
pub type UnixMillis = u64;

// ---------------------------------------------------------------------------
// Publications
// ---------------------------------------------------------------------------

/// Current publication record version.
pub const PUBLICATION_VERSION: u16 = 1;

/// An article as published, or an edit of one. Signed under
/// [`crate::signing::contexts::PUBLICATION`] by `author`.
///
/// A publication never overwrites: an edit is a new `Publication` whose
/// `edit` field points at the previous version's content ref. The chain
/// of `edit.previous` links is the public, scrubbable edit history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Publication {
    /// Record version, [`PUBLICATION_VERSION`].
    pub v: u16,
    /// The identity that signs this record. Must appear in `byline`.
    pub author: IdentityId,
    /// Every credited identity. Co-bylines are explicit; tips split across
    /// this set (see `tip_split`).
    pub byline: Vec<IdentityId>,
    /// Title, plain text.
    pub title: String,
    /// Optional standfirst / dek, plain text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// The body. Markdown is the only v1 body format.
    pub body: ArticleBody,
    /// Media attached to the article, each with its own content ref and
    /// optional C2PA manifest ref.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub media: Vec<MediaItem>,
    /// Claims linked to primary sources.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub citations: Vec<Citation>,
    /// Language of the body.
    pub language: LanguageTag,
    /// When this is a translation, the source-language publication.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translation_of: Option<ContentRef>,
    /// Present on every version after the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit: Option<EditBasis>,
    /// Author-asserted publication time. Readers treat it as a claim; the
    /// storage layer's own timestamps are the independent witness.
    pub published_at: UnixMillis,
    /// How reader tips divide across `byline`. Absent means equal split.
    /// The platform is never a recipient.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip_split: Option<TipSplit>,
    /// What kind of publication this is. Absent means [`PublicationKind::Article`];
    /// added in v1 as an optional field so earlier records still verify.
    #[serde(default, skip_serializing_if = "PublicationKind::is_article")]
    pub kind: PublicationKind,
    /// The author's signed statement that nothing in the publication was
    /// produced by a generative model, plus any disclosed assistive tools
    /// (ADR-0015). Optional on the wire so earlier records still verify;
    /// `daylight-publish` refuses to publish without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authorship: Option<AuthorshipDeclaration>,
}

/// Content policy the declaration is made under. Versioned so an old
/// declaration keeps the meaning it was signed with.
pub const AUTHORSHIP_POLICY_V1: &str = "daylight.no-generated-content.v1";

/// "No generated content" declaration (ADR-0015).
///
/// Under policy v1: text, images, audio and video created by a
/// generative model are not allowed. Transcription, translation and
/// grammar/spelling tools are allowed when listed here with the person
/// who checked the output. Ordinary in-camera processing needs no
/// disclosure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthorshipDeclaration {
    /// [`AUTHORSHIP_POLICY_V1`].
    pub policy: String,
    /// The author affirms nothing was produced by a generative model.
    pub no_generated_content: bool,
    /// Assistive tools used, if any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assistive_tools: Vec<AssistiveUse>,
}

impl AuthorshipDeclaration {
    /// The v1 declaration with no assistive tools.
    pub fn v1() -> Self {
        Self {
            policy: AUTHORSHIP_POLICY_V1.to_string(),
            no_generated_content: true,
            assistive_tools: Vec::new(),
        }
    }
}

/// One disclosed use of an assistive tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssistiveUse {
    /// What the tool did.
    pub kind: AssistiveKind,
    /// Tool name and version as the author knows it.
    pub tool: String,
    /// The identity that checked the tool's output.
    pub reviewed_by: IdentityId,
    /// What it was used on, in plain words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub scope: String,
}

/// Assistive tool categories allowed under policy v1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssistiveKind {
    /// Speech to text.
    Transcription,
    /// Machine translation.
    Translation,
    /// Grammar and spelling correction.
    GrammarSpelling,
}

/// What a publication is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PublicationKind {
    /// Reporting. The default.
    #[default]
    Article,
    /// A primary source published by its issuing institution (a ruling, a
    /// filing, a dataset, a statement), so that citations can point at a
    /// signed original instead of a URL. The body is the institution's
    /// own description; the document itself is in `media`.
    PrimarySource {
        /// Document type, free text by convention (`ruling`, `filing`,
        /// `dataset`, `press-release`, `transcript`).
        document_type: String,
        /// The institution's own reference for the document (a docket
        /// number, a DOI, a bill number), when one exists.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        official_reference: Option<String>,
    },
}

impl PublicationKind {
    /// True for the default kind, so it is omitted from the wire form.
    pub fn is_article(&self) -> bool {
        matches!(self, PublicationKind::Article)
    }
}

/// Article body formats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "format", rename_all = "snake_case")]
pub enum ArticleBody {
    /// CommonMark. The only v1 format; every reference integration emits it.
    Markdown {
        /// The Markdown source.
        content: String,
    },
}

impl ArticleBody {
    /// The raw text, whatever the format.
    pub fn text(&self) -> &str {
        match self {
            ArticleBody::Markdown { content } => content,
        }
    }
}

/// Why an edit was made. Public vocabulary; feeds the Edit Integrity
/// pillar (corrections strengthen, rollbacks are neutral).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditReason {
    /// A factual correction, disclosed.
    Correction,
    /// New information added; nothing previously asserted was wrong.
    Update,
    /// The article is withdrawn. The record stays; the reader is told.
    Retraction,
    /// A previous version is restored.
    Rollback,
    /// Copy, typography, formatting; no change of meaning.
    Style,
}

/// Links an edit to the version it replaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditBasis {
    /// Content ref of the previous signed publication record.
    pub previous: ContentRef,
    /// Why.
    pub reason: EditReason,
    /// One or two sentences for the reader, shown in the edit history.
    pub note: String,
}

/// A media file attached to a publication.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaItem {
    /// The bytes.
    pub content: ContentRef,
    /// MIME type.
    pub mime: String,
    /// Size in bytes; the Capture Provenance pillar weighs media by bytes.
    pub bytes: u64,
    /// C2PA manifest bytes, stored separately, when the capture was signed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c2pa_manifest: Option<ContentRef>,
    /// Editorial role.
    pub role: MediaRole,
    /// Alt text / caption, plain text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// The reference image this item was derived from (§A2, §A7).
    /// `content` is then the published derivative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<crate::capture::ReferencePair>,
    /// Apple Reference Image credential over the reference half (§A1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apple_credential: Option<crate::capture::CredentialSlot>,
    /// The reporter's optional per-asset attestation record (§A4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attestation: Option<ContentRef>,
}

/// What a media item is doing in the article.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaRole {
    /// Lead image or video.
    Primary,
    /// Inline evidence.
    Supporting,
    /// Historical context, not present-day evidence.
    Archival,
    /// Stock or illustration. Never counts as evidence.
    Illustrative,
}

/// A factual claim tied to its source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Citation {
    /// The claim, in the author's words.
    pub claim: String,
    /// What backs it.
    pub target: CitationTarget,
    /// The relationship.
    pub kind: CitationKind,
}

/// Where a citation points.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CitationTarget {
    /// Another Daylight publication.
    Publication {
        /// The cited publication record.
        content: ContentRef,
    },
    /// A document, dataset, or recording stored on Autonomi.
    Asset {
        /// The stored bytes.
        content: ContentRef,
        /// MIME type if known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mime: Option<String>,
    },
    /// Something on the open web. Existence is checked at publication;
    /// later disappearance is recorded, never fatal.
    Url {
        /// The URL.
        url: String,
        /// Hash of the bytes as fetched at publication time, when the
        /// publisher archived them.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        archived: Option<ContentRef>,
    },
}

/// Relationship between a claim and its citation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CitationKind {
    /// The original record.
    DirectPrimary,
    /// A preserved copy of a primary source.
    Archival,
    /// Another publication reporting the same fact.
    Secondary,
    /// Where a quoted statement was made.
    QuoteAttribution,
    /// A dataset the claim derives from.
    DataSource,
}

/// Division of a tip across the byline, in basis points summing to 10000.
/// The platform never appears here; there is nowhere to put it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TipSplit {
    /// One share per byline identity, same order as `byline`.
    pub shares_bps: Vec<u32>,
}

// ---------------------------------------------------------------------------
// Identity documents and devices
// ---------------------------------------------------------------------------

/// Current identity document version.
pub const IDENTITY_DOCUMENT_VERSION: u16 = 1;

/// The public face of a Daylight identity. Signed by the identity's own
/// signing key under [`crate::signing::contexts::IDENTITY_DOCUMENT`], so
/// the document is self-certifying: `id` must equal the id derived from
/// `signing_public_key`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentityDocument {
    /// Record version.
    pub v: u16,
    /// The identity id (derived from `signing_public_key`).
    pub id: IdentityId,
    /// Base64 ML-DSA-65 public key.
    pub signing_public_key: String,
    /// Base64 ML-KEM-768 public key, for sealed source submissions.
    pub kem_public_key: String,
    /// Display name. A claim, not an attestation.
    pub display_name: String,
    /// What kind of participant this is.
    pub kind: IdentityKind,
    /// When the document was issued.
    pub issued_at: UnixMillis,
    /// Previous document in the rotation chain, when the signing key was
    /// rotated. Old signatures stay valid; readers walk the chain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous: Option<ContentRef>,
}

/// Participant kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityKind {
    /// A reporter or editor.
    Reporter,
    /// A publication or newsroom.
    Outlet,
    /// A press organisation that countersigns credentials.
    CredentialIssuer,
    /// A primary-source publisher (court, legislature, NGO).
    Institution,
    /// An ephemeral source identity created for one intake channel.
    Source,
    /// A reader identity, used only to sign tips.
    Reader,
}

/// Current key-rotation record version.
pub const KEY_ROTATION_VERSION: u16 = 1;

/// Authenticates a key rotation: the OLD key signs that the NEW document
/// succeeds it. Signed under [`crate::signing::contexts::KEY_ROTATION`]
/// by the identity of `from`.
///
/// A new [`IdentityDocument`] carries `previous` pointing at the old one,
/// but that alone would let anyone claim to succeed a well-known
/// identity. The chain is authentic only where each link has a
/// `KeyRotation` signed by the key being retired. Two rotations from one
/// `from` to different `to`s is equivocation (ADR-0010).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyRotation {
    /// Record version.
    pub v: u16,
    /// The identity being retired (signs this record).
    pub from_identity: IdentityId,
    /// Content ref of the retired identity document.
    pub from: ContentRef,
    /// The successor identity.
    pub to_identity: IdentityId,
    /// Content ref of the successor's identity document, whose
    /// `previous` must equal `from`.
    pub to: ContentRef,
    /// Why, public (`scheduled`, `device lost`, `compromise`).
    pub reason: String,
    /// When.
    pub rotated_at: UnixMillis,
}

/// Binds an x0xd device agent to a Daylight identity. Signed by the
/// identity under [`crate::signing::contexts::DEVICE_ENROLLMENT`].
///
/// The identity key is the long-lived, recoverable, rotatable key that
/// signs publications. Device agent keys are per-install, held by x0xd,
/// never exported. A device countersignature on a publication (made via
/// x0xd's `/agent/sign`) is attributable to the identity only through a
/// valid enrollment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceEnrollment {
    /// Record version.
    pub v: u16,
    /// The enrolling identity.
    pub identity: IdentityId,
    /// The device's x0xd agent id.
    pub agent_id: AgentId,
    /// The device agent's ML-DSA-65 public key, base64, so verifiers can
    /// check device countersignatures without a mesh lookup.
    pub agent_public_key: String,
    /// Human label, e.g. "Anika's phone".
    pub label: String,
    /// Role in the device set.
    pub role: DeviceRole,
    /// When enrolled.
    pub enrolled_at: UnixMillis,
    /// Optional expiry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<UnixMillis>,
}

/// Role of a device within an identity's device set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceRole {
    /// The device that holds the identity key and publishes.
    Primary,
    /// A further device holding the identity key.
    Secondary,
    /// An air-gapped recovery device.
    Offline,
}

// ---------------------------------------------------------------------------
// Attestations and revocations
// ---------------------------------------------------------------------------

/// Current attestation record version.
pub const ATTESTATION_VERSION: u16 = 1;

/// A signed claim about an identity, made by an issuer. The five layers of
/// the verification stack are the five variants of [`AttestationClaim`].
/// Signed under [`crate::signing::contexts::ATTESTATION`] by `issuer`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attestation {
    /// Record version.
    pub v: u16,
    /// The identity the claim is about.
    pub subject: IdentityId,
    /// Who makes the claim. For the Domain layer this is the subject
    /// itself (the proof is the DNS-published document).
    pub issuer: IdentityId,
    /// The claim.
    pub claim: AttestationClaim,
    /// Issue time.
    pub issued_at: UnixMillis,
    /// Expiry, when the layer decays to zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<UnixMillis>,
}

/// The five attestation layers, in stack order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "layer", rename_all = "snake_case")]
pub enum AttestationClaim {
    /// The subject controls `domain`; proof published at
    /// `https://<domain>/.well-known/daylight`.
    DomainVerified {
        /// The DNS name.
        domain: String,
    },
    /// An external profile counter-signs the subject.
    CrossPlatformLink {
        /// Platform name (`mastodon`, `github`, `orcid`, …).
        platform: String,
        /// Profile URL.
        profile_url: String,
        /// Where the counter-attestation is published.
        proof_url: String,
    },
    /// A press organisation countersigns a credential.
    PressCredential {
        /// Credential kind, e.g. `ifj-press-card`.
        credential: String,
        /// Issuer-side reference, opaque.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reference: Option<String>,
    },
    /// An outlet endorses the subject as a contributor.
    OutletEndorsement {
        /// Role at the outlet.
        role: String,
    },
    /// Another verified reporter endorses the subject.
    PeerEndorsement {
        /// Shared beat, free text.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        beat: Option<String>,
    },
}

/// Withdraws an attestation, a device enrollment, or an identity
/// document. Public and permanent. Signed under
/// [`crate::signing::contexts::REVOCATION`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revocation {
    /// Record version.
    pub v: u16,
    /// Who revokes. Must be the issuer of the revoked record, or the
    /// identity itself for its own devices and documents.
    pub issuer: IdentityId,
    /// The revoked record.
    pub target: ContentRef,
    /// Kind of record revoked.
    pub target_kind: RevocationTarget,
    /// Reason, public.
    pub reason: String,
    /// When.
    pub revoked_at: UnixMillis,
}

/// What a revocation withdraws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RevocationTarget {
    /// An [`Attestation`].
    Attestation,
    /// A [`DeviceEnrollment`].
    DeviceEnrollment,
    /// An [`IdentityDocument`] (key compromise; a PANIC event revokes all).
    IdentityDocument,
}

// ---------------------------------------------------------------------------
// Score
// ---------------------------------------------------------------------------

/// The five pillars, in locked order. Renaming, splitting, merging, or
/// adding requires owner sign-off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pillar {
    /// C2PA chain from capture to publication.
    CaptureProvenance,
    /// Content-addressed durability of every referenced asset.
    StorageIntegrity,
    /// Strength of the byline's attestation stack.
    IdentityVerification,
    /// Public, intact edit history.
    EditIntegrity,
    /// Claims linked to verifiable primary sources.
    CitationDensity,
}

impl Pillar {
    /// All five, in order.
    pub const ALL: [Pillar; 5] = [
        Pillar::CaptureProvenance,
        Pillar::StorageIntegrity,
        Pillar::IdentityVerification,
        Pillar::EditIntegrity,
        Pillar::CitationDensity,
    ];

    /// Short label used in compact renderings.
    pub fn short_label(self) -> &'static str {
        match self {
            Pillar::CaptureProvenance => "Capture",
            Pillar::StorageIntegrity => "Storage",
            Pillar::IdentityVerification => "Identity",
            Pillar::EditIntegrity => "Edits",
            Pillar::CitationDensity => "Citations",
        }
    }
}

/// Maximum points per pillar.
pub const PILLAR_MAX: u8 = 20;

/// A computed Daylight Score: five pillar values 0..=20, aggregate 0..=100.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Score {
    /// Capture Provenance.
    pub capture: u8,
    /// Storage Integrity.
    pub storage: u8,
    /// Identity Verification.
    pub identity: u8,
    /// Edit Integrity.
    pub edits: u8,
    /// Citation Density.
    pub citations: u8,
}

impl Score {
    /// Sum of the pillars, 0..=100.
    pub fn aggregate(&self) -> u8 {
        self.capture + self.storage + self.identity + self.edits + self.citations
    }
    /// Pillar values in canonical order.
    pub fn as_array(&self) -> [u8; 5] {
        [
            self.capture,
            self.storage,
            self.identity,
            self.edits,
            self.citations,
        ]
    }
    /// Value for one pillar.
    pub fn get(&self, p: Pillar) -> u8 {
        match p {
            Pillar::CaptureProvenance => self.capture,
            Pillar::StorageIntegrity => self.storage,
            Pillar::IdentityVerification => self.identity,
            Pillar::EditIntegrity => self.edits,
            Pillar::CitationDensity => self.citations,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_id_hex_and_fingerprint() {
        let id = IdentityId::from_bytes([0x4f; 32]);
        assert_eq!(id.to_hex().len(), 64);
        assert_eq!(id.fingerprint(), "4f4f · 4f4f · 4f4f · 4f4f");
        assert_eq!(IdentityId::from_hex(&id.to_hex()).unwrap(), id);
        assert_eq!(IdentityId::from_hex("nope"), Err(IdParseError));
    }

    #[test]
    fn publication_json_is_stable_and_skips_empty_optionals() {
        let p = Publication {
            authorship: None,
            v: PUBLICATION_VERSION,
            author: IdentityId::from_bytes([1; 32]),
            byline: vec![IdentityId::from_bytes([1; 32])],
            title: "T".into(),
            summary: None,
            body: ArticleBody::Markdown {
                content: "b".into(),
            },
            media: vec![],
            citations: vec![],
            language: LanguageTag("en".into()),
            translation_of: None,
            edit: None,
            published_at: 1,
            tip_split: None,
            kind: PublicationKind::Article,
        };
        let json = serde_json::to_value(&p).unwrap();
        let obj = json.as_object().unwrap();
        for absent in [
            "summary",
            "media",
            "citations",
            "translation_of",
            "edit",
            "tip_split",
            "kind",
        ] {
            assert!(!obj.contains_key(absent), "{absent} should be skipped");
        }
        let back: Publication = serde_json::from_value(json).unwrap();
        assert_eq!(back, p);
    }

    #[test]
    fn score_aggregate() {
        let s = Score {
            capture: 20,
            storage: 20,
            identity: 8,
            edits: 20,
            citations: 13,
        };
        assert_eq!(s.aggregate(), 81);
        assert_eq!(s.as_array(), [20, 20, 8, 20, 13]);
        assert_eq!(s.get(Pillar::IdentityVerification), 8);
        assert_eq!(Pillar::ALL.len(), 5);
    }
}
