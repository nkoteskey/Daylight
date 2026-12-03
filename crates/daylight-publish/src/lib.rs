//! # daylight-publish
//!
//! `publish` takes a finished article from a reporter's identity, signs
//! it, stores it, and returns its content ref. `fetch` and `verify`
//! bring one back and establish the facts the Score is computed from.
//!
//! ## What "publish" writes
//!
//! ```text
//! media bytes ─────────────► blob   (ContentRef in MediaItem.content)
//! C2PA manifests ──────────► blob   (ContentRef in MediaItem.c2pa_manifest)
//! SignedRecord<Publication> ► blob   (the article; its hash is its identity)
//! pointer  thread/<root> ──► latest publication in the edit chain
//! pointer  supersedes/<previous> ► the version that replaced <previous>
//! ```
//!
//! A first publication is its own thread root. An edit points at the
//! previous version through `edit.previous`; the pointer for the root
//! moves to the newest version, and a `supersedes/<previous>` pointer is
//! set so that anyone holding **any** earlier version's hash — a reader
//! who bookmarked it, a site that embedded it, a challenger who cited it
//! — can discover the correction or retraction that replaced it
//! ([`superseded_by`], [`latest_version`]). Nothing is ever overwritten.
//!
//! ## What "verify" checks
//!
//! 1. Signature over the JSON **as received** by the author's identity key.
//! 2. Author appears in the byline.
//! 3. Every content ref resolves and hashes correctly.
//! 4. Each edit link: previous record fetched, verified, and authored by
//!    this author or a co-byline.
//! 5. C2PA manifests through a [`C2paVerifier`] (none is shipped yet: the
//!    report says "present, unverified", which scores as unsigned).
//! 6. Citation targets that are content refs resolve; URLs are recorded
//!    as unchecked here (the reader may check them online). A citation
//!    whose target is a signed primary source published by an
//!    institution is reported at direct-primary strength when an
//!    [`IdentityResolver`] can show the publisher's identity document
//!    (see [`verify_with`]).
//!
//! Identity evidence (attestations) is gathered by the caller from the
//! directory and passed in; this crate does not talk to the mesh.
//!
//! ## Beside the chain
//!
//! - [`discourse`] — challenges, responses, forecasts and resolutions:
//!   signed, stored, verified, never judged.
//! - [`index`] — a local record index answering "what versions, what
//!   challenges, who covered this, what is this byline's track record",
//!   as counts and links only.
//! - [`bundle`] — the single-file "verify anywhere" export and its
//!   offline verifier.

#![forbid(unsafe_code)]

pub mod bundle;
pub mod capture;
pub mod claims_registry;
pub mod discourse;
pub mod index;
pub mod signed;

use std::collections::HashSet;

use async_trait::async_trait;
use daylight_identity::{
    verify_identity_document, verify_signed_json, ExpectedSigner, Identity, SignError, VerifyError,
};
use daylight_protocol::{
    contexts, reference_commitment, ArticleBody, AuthorshipDeclaration, CanonicalError, Citation,
    CitationKind, CitationTarget, ContentHash, ContentRef, CredentialSlot,
    CredentialWithholdReason, EditBasis, EditReason, IdentityDocument, IdentityId, IdentityKind,
    LanguageTag, MediaItem, MediaRole, Publication, PublicationKind, ReferenceHalf, ReferencePair,
    SignedRecord, SigningContext, TipSplit, UnixMillis, AUTHORSHIP_POLICY_V1, PUBLICATION_VERSION,
};
use daylight_score::{
    AppleState, CitationCheck, EditCheck, IdentityEvidence, MediaCheck, VerificationReport,
};
use daylight_storage::{fetch_verified, ContentStore, PointerIndex, StorageError};
use thiserror::Error;

/// Pointer namespace for edit-chain heads: `thread/<root hash>` → newest
/// version.
pub const THREAD_NAMESPACE: &str = "thread";

/// Pointer namespace for correction binding: `supersedes/<version hash>`
/// → the version that replaced it. Set on every edit publish, so a
/// correction or retraction is discoverable from any earlier version's
/// hash, not only from the thread root.
pub const SUPERSEDES_NAMESPACE: &str = "supersedes";

/// Upper bound on edit-chain and supersedes walks, so a cyclic or
/// runaway chain terminates with an error instead of spinning.
pub const MAX_CHAIN_HOPS: usize = 10_000;

/// Errors from the pipeline.
#[derive(Debug, Error)]
pub enum PublishError {
    /// Storage.
    #[error(transparent)]
    Storage(#[from] StorageError),
    /// Signing.
    #[error(transparent)]
    Sign(#[from] SignError),
    /// Canonicalization.
    #[error(transparent)]
    Canonical(#[from] CanonicalError),
    /// Signature verification.
    #[error(transparent)]
    Verify(#[from] VerifyError),
    /// Stored JSON malformed.
    #[error("malformed publication record: {0}")]
    Malformed(String),
    /// Input rejected.
    #[error("invalid input: {0}")]
    Invalid(String),
    /// The publication breaks the no-generated-content policy (ADR-0015).
    /// Every problem is listed so the author sees them all at once.
    #[error("content policy: {}", .0.join("; "))]
    ContentPolicy(Vec<String>),
    /// A signer-binding or reference check failed on a discourse record
    /// (the signature itself may be fine; the record still does not
    /// stand). See [`discourse`].
    #[error("rejected: {0}")]
    Rejected(String),
}

/// Result alias.
pub type Result<T> = std::result::Result<T, PublishError>;

/// A media file to attach.
pub struct MediaInput {
    /// Raw bytes.
    pub bytes: Vec<u8>,
    /// MIME type.
    pub mime: String,
    /// Role.
    pub role: MediaRole,
    /// Caption.
    pub caption: Option<String>,
    /// C2PA manifest bytes, if the capture was signed.
    pub c2pa_manifest: Option<Vec<u8>>,
    /// The reference image this item was derived from, and whether it is
    /// published, withheld or revealed (§A2, §A7).
    pub reference: Option<capture::ReferenceInput>,
    /// Apple Reference Image credential over the reference (§A1).
    pub apple_credential: Option<capture::CredentialInput>,
    /// Sign an optional per-asset attestation (§A4). Off when `None`.
    pub attest: Option<capture::AttestInput>,
}

/// What to publish.
pub struct PublishRequest {
    /// Title.
    pub title: String,
    /// Standfirst.
    pub summary: Option<String>,
    /// Markdown body.
    pub body_markdown: String,
    /// BCP-47.
    pub language: String,
    /// Media.
    pub media: Vec<MediaInput>,
    /// Citations.
    pub citations: Vec<Citation>,
    /// Co-bylines beyond the author.
    pub co_bylines: Vec<IdentityId>,
    /// When editing: the previous version and why.
    pub edit: Option<(ContentRef, EditReason, String)>,
    /// Tip split across the byline.
    pub tip_split: Option<TipSplit>,
    /// Article (default) or a primary source published by its institution.
    /// A primary source must carry the document itself as a media item
    /// with role [`MediaRole::Primary`].
    pub kind: PublicationKind,
    /// The author's no-generated-content declaration (ADR-0015).
    /// Required: [`publish`] refuses a request without one.
    pub authorship: Option<AuthorshipDeclaration>,
}

/// The result of a publish.
#[derive(Debug, Clone)]
pub struct Published {
    /// The signed record as stored.
    pub record: SignedRecord<Publication>,
    /// Where it is.
    pub content: ContentRef,
    /// The thread root (this record's ref for a first publication).
    pub thread_root: ContentHash,
}

fn ctx() -> SigningContext {
    SigningContext::new(contexts::PUBLICATION).expect("valid")
}

/// Apply the no-generated-content policy (ADR-0015) to a request. Returns
/// the declaration to sign into the record.
///
/// Refuses: a missing declaration, one under an unknown policy version,
/// one that does not affirm "no generated content", and any media whose
/// own metadata or C2PA manifest declares generated, AI-composite or
/// synthetic content. Non-generative artwork (CGI, data visualization,
/// digital art) is allowed only as `illustrative`, never as evidence.
///
/// Detection can't prove a negative, so this is one of four layers: it
/// refuses what declares itself AI; verified capture is rewarded in the
/// score; the signed declaration makes a false claim permanently
/// attributable; and violations shown later are flagged on the record.
pub fn check_content_policy(req: &PublishRequest) -> Result<AuthorshipDeclaration> {
    use daylight_verify::source_type::scan;
    use daylight_verify::SourceClass;

    let mut problems = Vec::new();
    let declaration = match &req.authorship {
        None => {
            problems.push("the author's no-generated-content declaration is missing".to_string());
            None
        }
        Some(d) => {
            if d.policy != AUTHORSHIP_POLICY_V1 {
                problems.push(format!("unknown content policy `{}`", d.policy));
            }
            if !d.no_generated_content {
                problems.push("the declaration does not affirm \"no generated content\"".into());
            }
            for t in &d.assistive_tools {
                if t.tool.trim().is_empty() {
                    problems.push("an assistive tool is listed without a name".into());
                }
            }
            Some(d.clone())
        }
    };
    for (n, m) in req.media.iter().enumerate() {
        let mut declared = scan(&m.bytes);
        if let Some(manifest) = &m.c2pa_manifest {
            declared.extend(scan(manifest));
        }
        for t in declared {
            match t.class() {
                SourceClass::Generated | SourceClass::AiComposite | SourceClass::Synthetic => {
                    problems.push(format!(
                        "media {} declares generated content ({})",
                        n + 1,
                        t.code()
                    ))
                }
                SourceClass::NonGenerativeArtwork if m.role != MediaRole::Illustrative => problems
                    .push(format!(
                        "media {} is artwork ({}); it can only be used as illustration",
                        n + 1,
                        t.code()
                    )),
                _ => {}
            }
        }
    }
    match (problems.is_empty(), declaration) {
        (true, Some(d)) => Ok(d),
        _ => Err(PublishError::ContentPolicy(problems)),
    }
}

/// Publish. Stores media first, then the signed record, then moves the
/// thread pointer and, for an edit, sets the `supersedes` pointer for
/// the replaced version.
pub async fn publish<S: ContentStore + PointerIndex + ?Sized>(
    store: &S,
    author: &Identity,
    req: PublishRequest,
    now: UnixMillis,
) -> Result<Published> {
    if req.title.trim().is_empty() {
        return Err(PublishError::Invalid("title is required".into()));
    }
    if req.body_markdown.trim().is_empty() {
        return Err(PublishError::Invalid("body is required".into()));
    }
    if let Some(split) = &req.tip_split {
        let n = 1 + req.co_bylines.len();
        if split.shares_bps.len() != n || split.shares_bps.iter().sum::<u32>() != 10_000 {
            return Err(PublishError::Invalid(
                "tip_split must have one share per byline summing to 10000 bps".into(),
            ));
        }
    }
    let authorship = check_content_policy(&req)?;
    if matches!(req.kind, PublicationKind::PrimarySource { .. })
        && !req.media.iter().any(|m| m.role == MediaRole::Primary)
    {
        return Err(PublishError::Invalid(
            "a primary source must carry the document itself as a media item with role \
             `primary`"
                .into(),
        ));
    }

    // Determine the thread root: for an edit, walk to the root of the
    // previous version.
    let (edit, thread_root, prev) = match req.edit {
        Some((previous, reason, note)) => {
            let prev = fetch(store, &previous).await?;
            let root = thread_root_of(store, &prev).await?;
            (
                Some(EditBasis {
                    previous,
                    reason,
                    note,
                }),
                Some(root),
                Some(prev),
            )
        }
        None => (None, None, None),
    };
    let prev_media = |hash: &ContentHash| {
        prev.as_ref().and_then(|p| {
            p.record
                .record
                .media
                .iter()
                .find(|m| m.content.hash == *hash)
                .cloned()
        })
    };

    let mut media = Vec::with_capacity(req.media.len());
    for (n, m) in req.media.into_iter().enumerate() {
        let content = store.put(&m.bytes).await?;
        let c2pa_manifest = match m.c2pa_manifest {
            Some(bytes) => Some(store.put(&bytes).await?),
            None => None,
        };
        let earlier = prev_media(&content.hash);
        let reference = match m.reference {
            Some(r) => Some(reference_pair(store, n, r, earlier.as_ref()).await?),
            // An edit that omits the pair keeps the earlier one: a pair
            // is never dropped (§A7.2).
            None => earlier.as_ref().and_then(|e| e.reference.clone()),
        };
        let public_reference = reference
            .as_ref()
            .and_then(|r| r.reference.content().cloned());
        let apple_credential = match m.apple_credential {
            Some(capture::CredentialInput::Present(bytes)) => {
                if public_reference.is_some() {
                    Some(CredentialSlot::Present {
                        credential: store.put(&bytes).await?,
                    })
                } else {
                    // The credential covers the reference; while the
                    // reference is withheld, so is the credential.
                    Some(CredentialSlot::Withheld {
                        reason: CredentialWithholdReason::SourceSafety,
                    })
                }
            }
            Some(capture::CredentialInput::Withheld(reason)) => {
                Some(CredentialSlot::Withheld { reason })
            }
            None => earlier.as_ref().and_then(|e| e.apple_credential.clone()),
        };
        let attestation = match m.attest {
            Some(a) => Some(
                discourse::attest_asset(
                    store,
                    author,
                    discourse::AssetAttestationInput {
                        asset: content.clone(),
                        reference: public_reference,
                        device: a.device,
                        attested_at: now,
                    },
                )
                .await?
                .content,
            ),
            None => None,
        };
        media.push(MediaItem {
            content,
            mime: m.mime,
            bytes: m.bytes.len() as u64,
            c2pa_manifest,
            role: m.role,
            caption: m.caption,
            reference,
            apple_credential,
            attestation,
        });
    }

    let mut byline = vec![author.id()];
    byline.extend(req.co_bylines);

    let publication = Publication {
        authorship: Some(authorship),
        v: PUBLICATION_VERSION,
        author: author.id(),
        byline,
        title: req.title,
        summary: req.summary,
        body: ArticleBody::Markdown {
            content: req.body_markdown,
        },
        media,
        citations: req.citations,
        language: LanguageTag(req.language),
        translation_of: None,
        edit,
        published_at: now,
        tip_split: req.tip_split,
        kind: req.kind,
    };
    if let Some(prev) = &prev {
        let problems = capture::reference_violations(&prev.record.record, &publication);
        if !problems.is_empty() {
            return Err(PublishError::Invalid(problems.join("; ")));
        }
    }
    let record = author.sign(&ctx(), publication)?;
    let bytes = record.canonical_bytes()?;
    let content = store.put(&bytes).await?;
    debug_assert_eq!(content.hash, ContentHash::of(&bytes));

    let thread_root = thread_root.unwrap_or(content.hash);
    PointerIndex::set(store, THREAD_NAMESPACE, &thread_root.to_hex(), &content).await?;
    if let Some(e) = &record.record.edit {
        // Correction binding: whoever holds the previous version's hash
        // can find this one. Last writer wins if two edits fork from the
        // same version; the fork itself is public in both records'
        // `edit.previous` and is what ADR-0010's equivocation predicate
        // detects.
        PointerIndex::set(
            store,
            SUPERSEDES_NAMESPACE,
            &e.previous.hash.to_hex(),
            &content,
        )
        .await?;
    }
    Ok(Published {
        record,
        content,
        thread_root,
    })
}

/// Revealed references in `next` open the commitments `prev` made.
async fn reveals_open<S: ContentStore + ?Sized>(
    store: &S,
    prev: &Publication,
    next: &Publication,
) -> bool {
    for n in &next.media {
        let Some(ReferenceHalf::Revealed { content, salt, .. }) =
            n.reference.as_ref().map(|r| &r.reference)
        else {
            continue;
        };
        let committed = prev
            .media
            .iter()
            .find(|m| m.content.hash == n.content.hash)
            .and_then(|m| match m.reference.as_ref().map(|r| &r.reference) {
                Some(ReferenceHalf::Withheld { commitment, .. }) => Some(commitment.clone()),
                _ => None,
            });
        let Some(commitment) = committed else {
            continue; // already revealed earlier; the shape rule covers it
        };
        match fetch_verified(store, content).await {
            Ok(bytes) if capture::reveal_opens(&commitment, salt, &bytes) => {}
            _ => return false,
        }
    }
    true
}

/// The Apple credential's state on this platform, with revocation.
async fn apple_state(
    apple: &dyn capture::AppleReferenceVerifier,
    vctx: &VerifyContext<'_>,
    reference: Option<&[u8]>,
    credential: Option<&[u8]>,
) -> daylight_score::AppleCaptureCheck {
    let freshness = vctx
        .revocations
        .map(|c| c.freshness(vctx.now))
        .unwrap_or(capture::RevocationFreshness::None);
    let (checked_at, stale) = match freshness {
        capture::RevocationFreshness::None => (None, false),
        capture::RevocationFreshness::Fresh { fetched_at } => (Some(fetched_at), false),
        capture::RevocationFreshness::Stale { fetched_at } => (Some(fetched_at), true),
    };
    let state = match (reference, credential) {
        (None, _) => AppleState::NoReference,
        (Some(_), None) => AppleState::Failed,
        (Some(r), Some(c)) => match apple.verify(r, c).await {
            capture::AppleCredentialCheck::Unavailable => AppleState::Unavailable,
            capture::AppleCredentialCheck::Failed => AppleState::Failed,
            capture::AppleCredentialCheck::Verified { id } => {
                match vctx.revocations.and_then(|c| c.revoked_at(&id)) {
                    Some(at) => AppleState::Revoked { at },
                    None => AppleState::Verified,
                }
            }
        },
    };
    daylight_score::AppleCaptureCheck {
        state,
        platform: apple.platform().to_string(),
        revocation_checked_at: checked_at,
        revocation_stale: stale,
    }
}

/// Build a media item's reference pair from its input, storing public
/// halves. `earlier` is the same item in the previous version, if any.
async fn reference_pair<S: ContentStore + ?Sized>(
    store: &S,
    n: usize,
    r: capture::ReferenceInput,
    earlier: Option<&MediaItem>,
) -> Result<ReferencePair> {
    let earlier_half = earlier
        .and_then(|e| e.reference.as_ref())
        .map(|p| &p.reference);
    let reference = match r.disposition {
        capture::ReferenceDisposition::Publish { confirmed_safe } => {
            if !confirmed_safe {
                return Err(PublishError::Invalid(format!(
                    "media {}: confirm the reference is safe to publish permanently, or \
                     withhold it",
                    n + 1
                )));
            }
            ReferenceHalf::Published {
                content: store.put(&r.bytes).await?,
                mime: r.mime,
                bytes: r.bytes.len() as u64,
            }
        }
        capture::ReferenceDisposition::Withhold { reason, salt } => {
            if earlier.is_some() {
                return Err(PublishError::Invalid(format!(
                    "media {}: a reference can only be withheld at first publish",
                    n + 1
                )));
            }
            ReferenceHalf::Withheld {
                reason,
                commitment: reference_commitment(&salt, &r.bytes),
            }
        }
        capture::ReferenceDisposition::Reveal { salt } => {
            let Some(ReferenceHalf::Withheld { commitment, .. }) = earlier_half else {
                return Err(PublishError::Invalid(format!(
                    "media {}: nothing withheld to reveal in the previous version",
                    n + 1
                )));
            };
            if reference_commitment(&salt, &r.bytes) != *commitment {
                return Err(PublishError::Invalid(format!(
                    "media {}: the revealed reference does not match the commitment",
                    n + 1
                )));
            }
            ReferenceHalf::Revealed {
                content: store.put(&r.bytes).await?,
                mime: r.mime,
                bytes: r.bytes.len() as u64,
                salt: hex::encode(salt),
            }
        }
    };
    Ok(ReferencePair {
        reference,
        transforms: r.transforms,
    })
}

/// A fetched publication together with the raw JSON it was verified from.
#[derive(Debug, Clone)]
pub struct Fetched {
    /// Parsed record.
    pub record: SignedRecord<Publication>,
    /// The JSON as stored. Verify against this, never a re-serialization.
    pub raw: serde_json::Value,
    /// Where it came from.
    pub content: ContentRef,
}

/// Fetch a publication by ref, checking the bytes hash and the author's
/// signature. Does **not** walk the edit chain or media; see [`verify`].
pub async fn fetch<S: ContentStore + ?Sized>(store: &S, r: &ContentRef) -> Result<Fetched> {
    let bytes = fetch_verified(store, r).await?;
    let raw: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|e| PublishError::Malformed(e.to_string()))?;
    let record: SignedRecord<Publication> =
        serde_json::from_value(raw.clone()).map_err(|e| PublishError::Malformed(e.to_string()))?;
    verify_signed_json(
        &raw,
        &ctx(),
        ExpectedSigner::Identity(&record.record.author),
    )?;
    if !record.record.byline.contains(&record.record.author) {
        return Err(PublishError::Malformed(
            "author is not in the byline".into(),
        ));
    }
    Ok(Fetched {
        record,
        raw,
        content: r.clone(),
    })
}

/// Walk `edit.previous` links to the first version's hash.
pub async fn thread_root_of<S: ContentStore + ?Sized>(
    store: &S,
    f: &Fetched,
) -> Result<ContentHash> {
    let mut cur = f.clone();
    let mut hops = 0;
    while let Some(e) = &cur.record.record.edit {
        hops += 1;
        if hops > MAX_CHAIN_HOPS {
            return Err(PublishError::Malformed(
                "edit chain too long or cyclic".into(),
            ));
        }
        cur = fetch(store, &e.previous).await?;
    }
    Ok(cur.content.hash)
}

/// Latest version of a thread.
pub async fn head<S: ContentStore + PointerIndex + ?Sized>(
    store: &S,
    thread_root: &ContentHash,
) -> Result<Option<Fetched>> {
    match PointerIndex::get(store, THREAD_NAMESPACE, &thread_root.to_hex()).await? {
        Some(r) => Ok(Some(fetch(store, &r).await?)),
        None => Ok(None),
    }
}

/// Every version of a thread, newest first, starting from `from`.
pub async fn history<S: ContentStore + ?Sized>(store: &S, from: &Fetched) -> Result<Vec<Fetched>> {
    let mut out = vec![from.clone()];
    let mut cur = from.clone();
    while let Some(e) = cur.record.record.edit.clone() {
        cur = fetch(store, &e.previous).await?;
        out.push(cur.clone());
        if out.len() > MAX_CHAIN_HOPS {
            return Err(PublishError::Malformed(
                "edit chain too long or cyclic".into(),
            ));
        }
    }
    Ok(out)
}

/// The version that replaced `version`, if any edit has been published
/// on top of it. Reads the `supersedes/<hash>` pointer; does not fetch.
pub async fn superseded_by<S: PointerIndex + ?Sized>(
    store: &S,
    version: &ContentRef,
) -> Result<Option<ContentRef>> {
    Ok(PointerIndex::get(store, SUPERSEDES_NAMESPACE, &version.hash.to_hex()).await?)
}

/// Walk `supersedes` pointers from `version` to the tip and fetch it.
/// Starting from **any** version of a thread — not only the root —
/// yields the newest, so a correction or retraction published after a
/// reader saved a hash is always reachable from that hash. Returns
/// `version` itself when nothing supersedes it. Every hop is fetched and
/// verified; a pointer to a record that is not a valid continuation of
/// the version it claims to replace stops the walk with an error.
pub async fn latest_version<S: ContentStore + PointerIndex + ?Sized>(
    store: &S,
    version: &ContentRef,
) -> Result<Fetched> {
    let mut cur = fetch(store, version).await?;
    let mut seen: HashSet<ContentHash> = HashSet::new();
    seen.insert(cur.content.hash);
    while let Some(next) = superseded_by(store, &cur.content).await? {
        if !seen.insert(next.hash) || seen.len() > MAX_CHAIN_HOPS {
            return Err(PublishError::Malformed(
                "supersedes chain too long or cyclic".into(),
            ));
        }
        let f = fetch(store, &next).await?;
        let continues = f
            .record
            .record
            .edit
            .as_ref()
            .map(|e| e.previous.hash == cur.content.hash)
            .unwrap_or(false);
        if !continues {
            return Err(PublishError::Malformed(format!(
                "supersedes pointer for {} names {}, which does not edit it",
                cur.content.hash, next.hash
            )));
        }
        cur = f;
    }
    Ok(cur)
}

/// Fetch `r` and return it only when it is a publication of kind
/// [`PublicationKind::PrimarySource`]; `Ok(None)` for an article. Errors
/// propagate when the ref does not resolve or verify, so a caller can
/// tell "not a primary source" from "not there".
pub async fn primary_source_for<S: ContentStore + ?Sized>(
    store: &S,
    r: &ContentRef,
) -> Result<Option<Fetched>> {
    let f = fetch(store, r).await?;
    Ok(match f.record.record.kind {
        PublicationKind::PrimarySource { .. } => Some(f),
        PublicationKind::Article => None,
    })
}

/// What a C2PA verifier learned about one media item.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct C2paOutcome {
    /// A manifest was found (sidecar or embedded in the media).
    pub present: bool,
    /// The manifest verified (`None` = the verifier cannot decide).
    pub verified: Option<bool>,
    /// Capture tier, when the verifier classifies it (ADR-0014).
    pub tier: Option<daylight_score::CaptureTier>,
    /// The manifest declares generated or AI-edited content (ADR-0015).
    pub declares_generated: bool,
}

/// Hook for C2PA manifest verification. `daylight-c2pa` (feature
/// `publish`) supplies the c2pa-rs implementation. Returns `None` when
/// it cannot decide.
#[async_trait]
pub trait C2paVerifier: Send + Sync {
    /// Verify `manifest` against `media`.
    async fn verify(&self, media: &[u8], manifest: &[u8]) -> Option<bool>;

    /// Richer check of a sidecar manifest: verification plus capture tier
    /// and generated-content declarations. The default keeps older
    /// verifiers working (no tier, no declarations).
    async fn check(&self, media: &[u8], manifest: &[u8]) -> C2paOutcome {
        C2paOutcome {
            present: true,
            verified: self.verify(media, manifest).await,
            tier: None,
            declares_generated: false,
        }
    }

    /// Check a manifest embedded in the media itself (a photo straight
    /// from a C2PA camera). The default finds nothing.
    async fn check_embedded(&self, _media: &[u8]) -> C2paOutcome {
        C2paOutcome::default()
    }
}

/// No verifier: every manifest is "present, unverified".
pub struct NoC2paVerifier;

#[async_trait]
impl C2paVerifier for NoC2paVerifier {
    async fn verify(&self, _media: &[u8], _manifest: &[u8]) -> Option<bool> {
        None
    }
}

/// Looks up an identity's signed document so a verifier can learn its
/// kind (institution, outlet, reporter, …). Implementations are the
/// directory (`daylight-x0x`), the local [`index::RecordIndex`], or a
/// fixed set ([`StaticIdentityResolver`]). Returning `None` is always
/// safe: nothing is upgraded, nothing is penalised.
#[async_trait]
pub trait IdentityResolver: Send + Sync {
    /// The identity's current signed document, if known.
    async fn resolve(&self, id: &IdentityId) -> Option<SignedRecord<IdentityDocument>>;
}

/// An [`IdentityResolver`] over a fixed set of documents. Documents that
/// do not verify as self-certifying are dropped at construction.
#[derive(Default)]
pub struct StaticIdentityResolver {
    docs: Vec<SignedRecord<IdentityDocument>>,
}

impl StaticIdentityResolver {
    /// Build from documents, keeping only those that verify.
    pub fn new(docs: impl IntoIterator<Item = SignedRecord<IdentityDocument>>) -> Self {
        Self {
            docs: docs
                .into_iter()
                .filter(|d| verify_identity_document(d).is_ok())
                .collect(),
        }
    }
}

#[async_trait]
impl IdentityResolver for StaticIdentityResolver {
    async fn resolve(&self, id: &IdentityId) -> Option<SignedRecord<IdentityDocument>> {
        self.docs.iter().find(|d| &d.record.id == id).cloned()
    }
}

/// True when `resolver` can show a verified identity document for `id`
/// whose kind is `kind`.
pub async fn identity_kind_is<R: IdentityResolver + ?Sized>(
    resolver: &R,
    id: &IdentityId,
    kind: IdentityKind,
) -> bool {
    match resolver.resolve(id).await {
        Some(doc) => {
            verify_identity_document(&doc).is_ok()
                && doc.record.id == *id
                && doc.record.kind == kind
        }
        None => false,
    }
}

/// Establish the facts about a fetched publication. Equivalent to
/// [`verify_with`] with no identity resolver: citation kinds are reported
/// exactly as declared.
pub async fn verify<S: ContentStore + ?Sized, C: C2paVerifier + ?Sized>(
    store: &S,
    f: &Fetched,
    c2pa: &C,
    identity: IdentityEvidence,
) -> Result<VerificationReport> {
    verify_with(store, f, c2pa, identity, None::<&StaticIdentityResolver>).await
}

/// Establish the facts about a fetched publication, optionally with an
/// [`IdentityResolver`].
///
/// With a resolver, a citation whose target is a Daylight publication of
/// kind [`PublicationKind::PrimarySource`] **signed by an identity whose
/// verified document says `Institution`** is reported as
/// [`CitationKind::DirectPrimary`] regardless of the kind the author
/// declared: the reader is looking at the signed original. Without a
/// resolver (or when the document is unknown) the declared kind stands;
/// nothing is ever downgraded.
pub async fn verify_with<S, C, R>(
    store: &S,
    f: &Fetched,
    c2pa: &C,
    identity: IdentityEvidence,
    resolver: Option<&R>,
) -> Result<VerificationReport>
where
    S: ContentStore + ?Sized,
    C: C2paVerifier + ?Sized,
    R: IdentityResolver + ?Sized,
{
    verify_full(
        store,
        f,
        c2pa,
        identity,
        resolver,
        &VerifyContext::default(),
    )
    .await
}

/// Read-time inputs beyond the store: the platform's Apple verifier, the
/// revocation list held, and the local record index for forks and
/// witness receipts. Everything is optional; what is absent is reported
/// as unknown, never as a failure.
#[derive(Clone, Copy, Default)]
pub struct VerifyContext<'a> {
    /// Apple Reference Image verifier (§A5). `None` behaves like
    /// [`capture::UnavailableAppleVerifier`] for the current OS.
    pub apple: Option<&'a dyn capture::AppleReferenceVerifier>,
    /// The revocation list held (§A3).
    pub revocations: Option<&'a capture::RevocationCache>,
    /// Sibling versions and witness receipts (§A7).
    pub chain: Option<&'a dyn capture::ChainEvidence>,
    /// Now, for revocation freshness.
    pub now: UnixMillis,
}

/// [`verify_with`] plus the read-time checks in [`VerifyContext`]:
/// reference pairs, the Apple tier with revocation, forks and witnessed
/// times. The Score it feeds is dynamic: the same immutable publication
/// can score lower after a revocation.
pub async fn verify_full<S, C, R>(
    store: &S,
    f: &Fetched,
    c2pa: &C,
    identity: IdentityEvidence,
    resolver: Option<&R>,
    vctx: &VerifyContext<'_>,
) -> Result<VerificationReport>
where
    S: ContentStore + ?Sized,
    C: C2paVerifier + ?Sized,
    R: IdentityResolver + ?Sized,
{
    let default_apple = capture::UnavailableAppleVerifier::default();
    let apple: &dyn capture::AppleReferenceVerifier = match vctx.apple {
        Some(a) => a,
        None => &default_apple,
    };
    let p = &f.record.record;
    // fetch() already verified the signature and byline; a Fetched cannot
    // exist otherwise.
    let signature_valid = true;

    let mut refs_total = 1; // the record itself, verified by fetch()
    let mut refs_resolved = 1;

    let mut media = Vec::with_capacity(p.media.len());
    for m in &p.media {
        refs_total += 1;
        let bytes = fetch_verified(store, &m.content).await.ok();
        let content_resolved = bytes.is_some();
        if content_resolved {
            refs_resolved += 1;
        }
        let mut outcome = C2paOutcome::default();
        if let Some(mr) = &m.c2pa_manifest {
            refs_total += 1;
            outcome.present = true;
            match fetch_verified(store, mr).await {
                Ok(manifest) => {
                    refs_resolved += 1;
                    if let Some(b) = &bytes {
                        outcome = c2pa.check(b, &manifest).await;
                        outcome.present = true;
                    }
                }
                Err(_) => outcome.verified = Some(false),
            }
        } else if let Some(b) = &bytes {
            outcome = c2pa.check_embedded(b).await;
        }
        // The reference half, the Apple credential and the attestation
        // are refs of this publication too (Storage Integrity).
        let mut reference_bytes = None;
        if let Some(r) = m.reference.as_ref().and_then(|p| p.reference.content()) {
            refs_total += 1;
            if let Ok(b) = fetch_verified(store, r).await {
                refs_resolved += 1;
                reference_bytes = Some(b);
            }
        }
        let apple_check = match &m.apple_credential {
            None => None,
            Some(CredentialSlot::Withheld { reason }) => Some(daylight_score::AppleCaptureCheck {
                state: AppleState::Withheld {
                    reason: match reason {
                        CredentialWithholdReason::SourceSafety => "source_safety",
                        CredentialWithholdReason::DeviceNotLinked => "device_not_linked",
                    }
                    .into(),
                },
                platform: apple.platform().to_string(),
                revocation_checked_at: None,
                revocation_stale: false,
            }),
            Some(CredentialSlot::Present { credential }) => {
                refs_total += 1;
                let cred = fetch_verified(store, credential).await.ok();
                if cred.is_some() {
                    refs_resolved += 1;
                }
                Some(apple_state(apple, vctx, reference_bytes.as_deref(), cred.as_deref()).await)
            }
        };
        if let Some(a) = &m.attestation {
            refs_total += 1;
            if fetch_verified(store, a).await.is_ok() {
                refs_resolved += 1;
            }
        }
        // Tier falls through: Apple when it verifies now, else C2PA.
        let capture_tier = match &apple_check {
            Some(a) if a.state == AppleState::Verified => {
                Some(daylight_score::CaptureTier::AppleReference)
            }
            _ => outcome.tier,
        };
        media.push(MediaCheck {
            bytes: m.bytes,
            role: m.role,
            manifest_present: outcome.present,
            manifest_verified: outcome.verified,
            content_resolved,
            capture_tier,
            declares_generated: outcome.declares_generated,
            apple: apple_check,
        });
    }

    let mut edits = Vec::new();
    let mut signals = daylight_score::EditSignals::default();
    let mut chain = vec![f.clone()];
    let mut cur = f.clone();
    while let Some(e) = cur.record.record.edit.clone() {
        refs_total += 1;
        match fetch(store, &e.previous).await {
            Ok(prev) => {
                refs_resolved += 1;
                if !capture::reference_violations(&prev.record.record, &cur.record.record)
                    .is_empty()
                    || !reveals_open(store, &prev.record.record, &cur.record.record).await
                {
                    signals.reference_violations += 1;
                }
                chain.push(prev.clone());
                let author_ok = prev
                    .record
                    .record
                    .byline
                    .contains(&cur.record.record.author)
                    || cur
                        .record
                        .record
                        .byline
                        .contains(&prev.record.record.author);
                edits.push(EditCheck {
                    reason: e.reason,
                    link_intact: author_ok,
                });
                cur = prev;
            }
            Err(_) => {
                edits.push(EditCheck {
                    reason: e.reason,
                    link_intact: false,
                });
                break;
            }
        }
        if edits.len() > MAX_CHAIN_HOPS {
            break;
        }
    }

    let mut citations = Vec::with_capacity(p.citations.len());
    for c in &p.citations {
        let mut kind = c.kind;
        let (target_resolved, self_citation) = match &c.target {
            CitationTarget::Publication { content } => {
                refs_total += 1;
                match fetch(store, content).await {
                    Ok(t) => {
                        refs_resolved += 1;
                        let tp = &t.record.record;
                        if let (Some(r), PublicationKind::PrimarySource { .. }) =
                            (resolver, &tp.kind)
                        {
                            if identity_kind_is(r, &tp.author, IdentityKind::Institution).await {
                                kind = CitationKind::DirectPrimary;
                            }
                        }
                        (Some(true), tp.byline.contains(&p.author))
                    }
                    Err(_) => (Some(false), false),
                }
            }
            CitationTarget::Asset { content, .. } => {
                refs_total += 1;
                let ok = fetch_verified(store, content).await.is_ok();
                if ok {
                    refs_resolved += 1;
                }
                (Some(ok), false)
            }
            CitationTarget::Url { archived, .. } => match archived {
                Some(a) => {
                    refs_total += 1;
                    let ok = fetch_verified(store, a).await.is_ok();
                    if ok {
                        refs_resolved += 1;
                    }
                    (Some(ok), false)
                }
                None => (None, false),
            },
        };
        citations.push(CitationCheck {
            kind,
            target_resolved,
            self_citation,
        });
    }

    if let Some(ev) = vctx.chain {
        for v in &chain {
            let vp = &v.record.record;
            let byline_children = ev
                .successors(&v.content.hash)
                .into_iter()
                .filter(|(_, author)| vp.byline.contains(author))
                .count();
            if byline_children >= 2 {
                signals.forks += 1;
            }
            if capture::claimed_time_conflict(vp, &ev.witnesses(&v.content.hash)) {
                signals.time_conflicts += 1;
            }
        }
    }

    Ok(VerificationReport {
        edit_signals: signals,
        signature_valid,
        body_words: p.body.text().split_whitespace().count(),
        media,
        refs_total,
        refs_resolved,
        edits,
        citations,
        identity,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use daylight_protocol::{CitationKind, IdentityKind};
    use daylight_storage::MemoryStore;

    fn req(body: &str) -> PublishRequest {
        PublishRequest {
            authorship: Some(daylight_protocol::AuthorshipDeclaration::v1()),
            title: "The river that disappeared from the maps".into(),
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

    #[tokio::test]
    async fn publish_fetch_verify_score_and_edit_chain() {
        let store = MemoryStore::new();
        let anika = Identity::create("Anika", IdentityKind::Reporter, 1).unwrap();

        let mut r = req(&"word ".repeat(500));
        r.media.push(MediaInput {
            apple_credential: None,
            attest: None,
            reference: None,
            bytes: vec![1; 1000],
            mime: "image/jpeg".into(),
            role: MediaRole::Primary,
            caption: None,
            c2pa_manifest: Some(b"manifest".to_vec()),
        });
        r.citations.push(Citation {
            claim: "Surveys stopped in 2021".into(),
            target: CitationTarget::Url {
                url: "https://example.gov/bro".into(),
                archived: None,
            },
            kind: CitationKind::DirectPrimary,
        });
        let first = publish(&store, &anika, r, 10).await.unwrap();
        assert_eq!(first.thread_root, first.content.hash);

        let f = fetch(&store, &first.content).await.unwrap();
        let report = verify(&store, &f, &NoC2paVerifier, IdentityEvidence::default())
            .await
            .unwrap();
        assert!(report.signature_valid);
        assert_eq!(report.refs_total, 3); // record + media + manifest
        assert_eq!(report.refs_resolved, 3);
        assert_eq!(report.media[0].manifest_verified, None);
        let score = daylight_score::compute(&report);
        assert_eq!(score.capture, 0, "unverified manifest scores as unsigned");
        assert_eq!(score.storage, 20);
        assert_eq!(score.edits, 20);
        assert_eq!(score.citations, 7); // 1 citation / 2 claims / 1.5

        // An edit by the author moves the head and keeps history.
        let mut r2 = req("corrected body");
        r2.edit = Some((
            first.content.clone(),
            EditReason::Correction,
            "fixed a date".into(),
        ));
        let second = publish(&store, &anika, r2, 20).await.unwrap();
        assert_eq!(second.thread_root, first.thread_root);
        let h = head(&store, &first.thread_root).await.unwrap().unwrap();
        assert_eq!(h.content, second.content);
        let hist = history(&store, &h).await.unwrap();
        assert_eq!(hist.len(), 2);
        assert_eq!(hist[1].content, first.content);
        let report2 = verify(&store, &h, &NoC2paVerifier, IdentityEvidence::default())
            .await
            .unwrap();
        assert_eq!(report2.edits.len(), 1);
        assert!(report2.edits[0].link_intact);
        assert_eq!(daylight_score::compute(&report2).edits, 20);
    }

    #[tokio::test]
    async fn tampered_bytes_and_forged_authorship_are_rejected() {
        let store = MemoryStore::new();
        let anika = Identity::create("Anika", IdentityKind::Reporter, 1).unwrap();
        let mallory = Identity::create("Mallory", IdentityKind::Reporter, 1).unwrap();
        let p = publish(&store, &anika, req("original"), 10).await.unwrap();

        // Mallory re-signs Anika's record with her own key but keeps
        // Anika as author: fetch refuses (signer mismatch).
        let forged = mallory.sign(&ctx(), p.record.record.clone()).unwrap();
        let fref = store.put(&forged.canonical_bytes().unwrap()).await.unwrap();
        assert!(matches!(
            fetch(&store, &fref).await,
            Err(PublishError::Verify(_))
        ));

        // A ref whose hash does not match the bytes is refused.
        let lie = ContentRef {
            hash: ContentHash::of(b"nope"),
            address: p.content.address.clone(),
        };
        assert!(matches!(
            fetch(&store, &lie).await,
            Err(PublishError::Storage(StorageError::Integrity { .. }))
        ));

        // An edit claiming to continue Anika's thread but signed by Mallory
        // verifies as Mallory's record, and the chain check flags the link.
        let mut r = req("hijack");
        r.edit = Some((p.content.clone(), EditReason::Update, "mine now".into()));
        let hijack = publish(&store, &mallory, r, 30).await.unwrap();
        let f = fetch(&store, &hijack.content).await.unwrap();
        let report = verify(&store, &f, &NoC2paVerifier, IdentityEvidence::default())
            .await
            .unwrap();
        assert!(!report.edits[0].link_intact);
        assert_eq!(daylight_score::compute(&report).edits, 10);
    }
}
