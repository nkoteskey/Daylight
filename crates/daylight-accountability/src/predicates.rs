//! The five slash predicates (ADR-0010), one pure function each.
//!
//! Every predicate takes only records that have already been fetched
//! (see [`Loaded`]) and does no I/O. Every one re-verifies the
//! signatures it depends on over the JSON as received and recomputes
//! hashes from that JSON, so nothing about the verdict rests on the
//! caller having been careful. Every one is deterministic: the same
//! inputs give the same [`Verdict`] on any machine, which is what lets
//! two independent clients evaluate one proof identically.
//!
//! Every one fails closed. Anything that cannot be verified — a
//! signature that does not check, a chain that does not link, evidence
//! that does not parse, a timestamp that is missing — is
//! [`Verdict::NotProven`] with a reason, never `Proven`. A
//! [`PredicateError`] is reserved for inputs that are not Daylight
//! records at all (a caller bug), and it also never slashes.
//!
//! None of this is ever read by `daylight-score`. A verdict is a fact
//! shown beside the attestation stack; it is not a pillar.

use daylight_identity::{verify_signed_json, ExpectedSigner};
use daylight_protocol::{
    contexts, Attestation, AttestationClaim, Bond, CanonicalError, ContentHash, ContentRef,
    DeviceEnrollment, ForgedItem, IdentityDocument, IdentityId, KeyRotation, Publication,
    Revocation, RevocationTarget, SignedRecord, SigningContext, UnixMillis,
};
use serde_json::Value;
use thiserror::Error;

use crate::loaded::{hash_of_json, Loaded};

/// The outcome of running a predicate.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "verdict", rename_all = "snake_case")]
pub enum Verdict {
    /// The records prove the offense. This is the only value an escrow
    /// may slash on.
    Proven,
    /// The records do not prove the offense. The reason is for the
    /// challenger and the reader; it is never a judgement of the accused.
    NotProven {
        /// Why.
        reason: String,
    },
}

impl Verdict {
    /// `Proven`?
    pub fn is_proven(&self) -> bool {
        matches!(self, Verdict::Proven)
    }

    fn not(reason: impl Into<String>) -> Self {
        Verdict::NotProven {
            reason: reason.into(),
        }
    }
}

/// The input is not a Daylight record at all. Never a verdict; never
/// slashes.
#[derive(Debug, Error)]
pub enum PredicateError {
    /// Raw JSON with a non-integer number cannot be canonicalized.
    #[error("canonicalize: {0}")]
    Canonical(#[from] CanonicalError),
    /// The inputs do not fit the predicate (an empty chain, evidence of
    /// the wrong shape for the item).
    #[error("malformed predicate input: {0}")]
    Malformed(String),
}

/// Result alias.
pub type Result<T> = std::result::Result<T, PredicateError>;

/// Internal control flow: `Not` becomes `Verdict::NotProven`, `Err`
/// becomes a `PredicateError`.
enum Fail {
    Not(String),
    Err(PredicateError),
}

impl From<String> for Fail {
    fn from(s: String) -> Self {
        Fail::Not(s)
    }
}
impl From<&str> for Fail {
    fn from(s: &str) -> Self {
        Fail::Not(s.to_string())
    }
}
impl From<PredicateError> for Fail {
    fn from(e: PredicateError) -> Self {
        Fail::Err(e)
    }
}
impl From<CanonicalError> for Fail {
    fn from(e: CanonicalError) -> Self {
        Fail::Err(e.into())
    }
}

fn finish(r: std::result::Result<(), Fail>) -> Result<Verdict> {
    match r {
        Ok(()) => Ok(Verdict::Proven),
        Err(Fail::Not(reason)) => Ok(Verdict::not(reason)),
        Err(Fail::Err(e)) => Err(e),
    }
}

fn ctx(s: &str) -> SigningContext {
    SigningContext::new(s).expect("built-in contexts are valid")
}

/// Signature over `raw` under `context`, made by `signer`'s key.
fn sig_ok(
    raw: &Value,
    context: &str,
    signer: &IdentityId,
    what: &str,
) -> std::result::Result<(), Fail> {
    verify_signed_json(raw, &ctx(context), ExpectedSigner::Identity(signer))
        .map_err(|e| Fail::Not(format!("{what}: signature does not verify: {e}")))
}

/// Recompute a loaded record's hash from its raw JSON.
fn rehash<T>(l: &Loaded<T>) -> std::result::Result<ContentHash, Fail> {
    Ok(hash_of_json(&l.raw)?)
}

/// Self-certifying identity document check over raw JSON: signed under
/// the document context by the key it publishes, `id` derives from that
/// key, and `id == expected`.
fn identity_document_ok(
    doc: &Loaded<IdentityDocument>,
    expected: &IdentityId,
    what: &str,
) -> std::result::Result<(), Fail> {
    if doc.record.record.id != *expected {
        return Err(format!(
            "{what}: document is for {}, not the accused",
            doc.record.record.id
        )
        .into());
    }
    sig_ok(&doc.raw, contexts::IDENTITY_DOCUMENT, expected, what)?;
    if doc.record.signature.public_key != doc.record.record.signing_public_key {
        return Err(format!("{what}: signature key is not the published signing key").into());
    }
    Ok(())
}

/// Every `ContentRef`-shaped object anywhere inside a JSON value.
///
/// Used to ask "does this signed publication reference this hash?"
/// without depending on which field a future record version puts the
/// reference in.
fn content_refs_in(v: &Value, out: &mut Vec<ContentRef>) {
    match v {
        Value::Object(map) => {
            if let Some(Value::String(h)) = map.get("hash") {
                if let Ok(hash) = ContentHash::from_hex(h) {
                    let address = match map.get("address") {
                        Some(Value::String(a)) => {
                            Some(daylight_protocol::AutonomiAddress(a.clone()))
                        }
                        _ => None,
                    };
                    out.push(ContentRef { hash, address });
                }
            }
            for child in map.values() {
                content_refs_in(child, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                content_refs_in(child, out);
            }
        }
        _ => {}
    }
}

/// A publication head that the accused validly signed: signature over
/// raw under the publication context by the accused, `author` is the
/// accused and is in the byline. Returns the recomputed hash.
fn publication_by(
    p: &Loaded<Publication>,
    accused: &IdentityId,
    what: &str,
) -> std::result::Result<ContentHash, Fail> {
    let rec = &p.record.record;
    if rec.author != *accused {
        return Err(format!("{what}: author {} is not the accused", rec.author).into());
    }
    if !rec.byline.contains(&rec.author) {
        return Err(format!("{what}: author is not in the byline").into());
    }
    sig_ok(&p.raw, contexts::PUBLICATION, accused, what)?;
    rehash(p)
}

// ---------------------------------------------------------------------------
// 1. Equivocation
// ---------------------------------------------------------------------------

/// The two shapes equivocation takes.
#[derive(Debug, Clone)]
pub enum EquivocationInput<'a> {
    /// Two publication heads with their full edit chains, each newest
    /// first and ending at the thread root (the shape
    /// `daylight_publish::history` returns). `a[0]` and `b[0]` are the
    /// heads.
    Publications {
        /// One head and its chain.
        a: &'a [Loaded<Publication>],
        /// The other head and its chain.
        b: &'a [Loaded<Publication>],
    },
    /// Two key rotations by one retiring key that name different
    /// successors.
    KeyRotations {
        /// One rotation.
        a: &'a Loaded<KeyRotation>,
        /// The other.
        b: &'a Loaded<KeyRotation>,
    },
}

/// Walk a chain: every element's signature verifies for its own author,
/// each `edit.previous` hashes to the next element, the last element is
/// a root. Returns `(root hash, every hash in the chain)`.
fn chain_ok(
    chain: &[Loaded<Publication>],
    what: &str,
) -> std::result::Result<(ContentHash, Vec<ContentHash>), Fail> {
    if chain.is_empty() {
        return Err(PredicateError::Malformed(format!("{what}: empty chain")).into());
    }
    if chain.len() > 10_000 {
        return Err(format!("{what}: chain too long").into());
    }
    let mut hashes = Vec::with_capacity(chain.len());
    for (i, p) in chain.iter().enumerate() {
        let rec = &p.record.record;
        let label = format!("{what}[{i}]");
        if !rec.byline.contains(&rec.author) {
            return Err(format!("{label}: author is not in the byline").into());
        }
        sig_ok(&p.raw, contexts::PUBLICATION, &rec.author, &label)?;
        hashes.push(rehash(p)?);
    }
    for i in 0..chain.len() {
        let edit = &chain[i].record.record.edit;
        match (edit, chain.get(i + 1)) {
            (Some(e), Some(_)) => {
                if e.previous.hash != hashes[i + 1] {
                    return Err(format!(
                        "{what}[{i}]: edit.previous does not hash to {what}[{}]",
                        i + 1
                    )
                    .into());
                }
            }
            (Some(_), None) => {
                return Err(format!("{what}: chain does not end at a thread root").into());
            }
            (None, Some(_)) => {
                return Err(format!("{what}[{i}]: a root has records after it").into());
            }
            (None, None) => {}
        }
    }
    let root = *hashes.last().expect("non-empty");
    Ok((root, hashes))
}

/// **Equivocation.** Proven when either:
///
/// - `a[0]` and `b[0]` are distinct publications both validly signed by
///   the accused (author, in byline, signature over raw), both chains
///   link hash-by-hash to the **same thread root**, and **neither head
///   appears in the other's chain** (neither is an ancestor of the
///   other): two competing heads for one thread; or
/// - `a` and `b` are distinct `KeyRotation` records both validly signed
///   by the accused's key (`from_identity` is the accused), naming the
///   **same** `from` document and **different** `to` documents: one
///   retiring key authorized two successors.
///
/// Not proven: heads on different threads; an ancestor/descendant pair;
/// a head signed by anyone else; any broken link; rotations by any other
/// key, from different documents, to the same document, or the same
/// record twice. Two identity documents merely claiming the same
/// `previous` prove nothing: anyone can write `previous`; only the
/// retiring key's `KeyRotation` signature binds a successor.
pub fn equivocation(accused: &IdentityId, input: &EquivocationInput<'_>) -> Result<Verdict> {
    finish((|| -> std::result::Result<(), Fail> {
        match input {
            EquivocationInput::Publications { a, b } => {
                let (root_a, hashes_a) = chain_ok(a, "a")?;
                let (root_b, hashes_b) = chain_ok(b, "b")?;
                let head_a = publication_by(&a[0], accused, "a[0]")?;
                let head_b = publication_by(&b[0], accused, "b[0]")?;
                if head_a == head_b {
                    return Err("a and b are the same record".into());
                }
                if root_a != root_b {
                    return Err("a and b are on different threads".into());
                }
                if hashes_a.contains(&head_b) {
                    return Err("b is an ancestor of a".into());
                }
                if hashes_b.contains(&head_a) {
                    return Err("a is an ancestor of b".into());
                }
                Ok(())
            }
            EquivocationInput::KeyRotations { a, b } => {
                for (l, what) in [(a, "a"), (b, "b")] {
                    let r = &l.record.record;
                    if r.from_identity != *accused {
                        return Err(format!(
                            "{what}: rotation is from {}, not the accused",
                            r.from_identity
                        )
                        .into());
                    }
                    if r.from_identity == r.to_identity || r.from.hash == r.to.hash {
                        return Err(format!("{what}: rotation does not change key").into());
                    }
                    sig_ok(&l.raw, contexts::KEY_ROTATION, accused, what)?;
                }
                let (ha, hb) = (rehash(a)?, rehash(b)?);
                if ha == hb {
                    return Err("a and b are the same rotation".into());
                }
                let (ra, rb) = (&a.record.record, &b.record.record);
                if ra.from.hash != rb.from.hash {
                    return Err("a and b retire different documents".into());
                }
                if ra.to.hash == rb.to.hash {
                    return Err("a and b name the same successor".into());
                }
                Ok(())
            }
        }
    })())
}

// ---------------------------------------------------------------------------
// 2. Provenance forgery
// ---------------------------------------------------------------------------

/// A C2PA manifest check. `Some(false)` means the manifest does not
/// verify against the media; `None` means the checker cannot decide.
///
/// No checker ships yet (`docs/ARCHITECTURE.md` S-3); F-4 supplies the
/// `c2pa-rs` implementation. Any `Fn(&[u8], &[u8]) -> Option<bool>` is a
/// checker.
pub trait C2paCheck {
    /// Verify `manifest` against `media`.
    fn check(&self, media: &[u8], manifest: &[u8]) -> Option<bool>;
}

impl<F: Fn(&[u8], &[u8]) -> Option<bool>> C2paCheck for F {
    fn check(&self, media: &[u8], manifest: &[u8]) -> Option<bool> {
        self(media, manifest)
    }
}

/// The default checker: cannot decide. With it, a manifest is forged
/// only when its bytes do not hash to the ref the publication signed.
pub struct NoC2paCheck;

impl C2paCheck for NoC2paCheck {
    fn check(&self, _media: &[u8], _manifest: &[u8]) -> Option<bool> {
        None
    }
}

/// The bytes a forgery claim is checked against. Which variant is
/// required follows the [`ForgedItem`].
pub enum ForgeryEvidence<'a> {
    /// For [`ForgedItem::ContentRef`]: the bytes read from the ref's
    /// address **without** integrity checking (a `ContentStore::get`,
    /// not `fetch_verified`), so the mismatch is observable.
    ContentRef {
        /// Bytes at the address.
        fetched: &'a [u8],
    },
    /// For [`ForgedItem::Manifest`]: the media bytes, the manifest bytes
    /// at the manifest ref's address (both raw reads), and a checker.
    Manifest {
        /// Bytes at `media[index].content.address`.
        media: &'a [u8],
        /// Bytes at `media[index].c2pa_manifest.address`.
        manifest: &'a [u8],
        /// The C2PA checker.
        check: &'a dyn C2paCheck,
    },
    /// For [`ForgedItem::Attestation`]: the JSON at the attestation ref
    /// (hash checked here against the ref).
    Attestation {
        /// The referenced record's JSON.
        attestation: &'a Value,
    },
}

/// **Provenance forgery.** The publication must be validly signed by the
/// accused, and the named item must fail:
///
/// - `ContentRef { content }`: `content` appears (as a `ContentRef`,
///   anywhere) in the signed publication, and the bytes at its address
///   hash to something other than `content.hash`.
/// - `Manifest { index }`: `media[index]` exists and claims a manifest;
///   the media bytes hash to the media ref (otherwise this is a
///   `ContentRef` case, not proven here); then either the manifest bytes
///   do not hash to the manifest ref, or the [`C2paCheck`] returns
///   `Some(false)`. A checker that cannot decide (`None`, the default
///   until F-4) is NotProven.
/// - `Attestation { attestation }`: the attestation hash appears in the
///   signed publication, the supplied JSON hashes to it, parses as a
///   `SignedRecord<Attestation>`, and its signature does **not** verify
///   for its stated issuer. "Never issued" cannot be shown from records
///   and is not attempted.
///
/// Not proven: a publication by anyone else; a ref the publication does
/// not make; bytes that hash correctly; a manifest nobody can check; an
/// attestation that verifies. Unavailable bytes are not forgery; the
/// driver never reaches this predicate without them.
pub fn provenance_forgery(
    accused: &IdentityId,
    publication: &Loaded<Publication>,
    item: &ForgedItem,
    evidence: &ForgeryEvidence<'_>,
) -> Result<Verdict> {
    finish((|| -> std::result::Result<(), Fail> {
        publication_by(publication, accused, "publication")?;
        let record_json = publication
            .raw
            .get("record")
            .ok_or("publication: no record field")?;
        let mut refs = Vec::new();
        content_refs_in(record_json, &mut refs);

        match (item, evidence) {
            (ForgedItem::ContentRef { content }, ForgeryEvidence::ContentRef { fetched }) => {
                if !refs.contains(content) {
                    return Err("the publication does not reference that content ref".into());
                }
                if ContentHash::of(fetched) == content.hash {
                    return Err("bytes at the address hash to the claimed hash".into());
                }
                Ok(())
            }
            (
                ForgedItem::Manifest { index },
                ForgeryEvidence::Manifest {
                    media,
                    manifest,
                    check,
                },
            ) => {
                let m = publication
                    .record
                    .record
                    .media
                    .get(*index as usize)
                    .ok_or_else(|| format!("no media item at index {index}"))?;
                let mref = m
                    .c2pa_manifest
                    .as_ref()
                    .ok_or_else(|| format!("media[{index}] claims no manifest"))?;
                if ContentHash::of(media) != m.content.hash {
                    return Err(format!(
                        "media[{index}] bytes do not match the media ref; file a content_ref item"
                    )
                    .into());
                }
                if ContentHash::of(manifest) != mref.hash {
                    return Ok(()); // the signed manifest ref does not resolve to these bytes
                }
                match check.check(media, manifest) {
                    Some(false) => Ok(()),
                    Some(true) => Err("manifest verifies against the media".into()),
                    None => Err("no C2PA checker can decide (docs/ARCHITECTURE.md S-3)".into()),
                }
            }
            (
                ForgedItem::Attestation { attestation },
                ForgeryEvidence::Attestation { attestation: raw },
            ) => {
                if !refs.iter().any(|r| r.hash == attestation.hash) {
                    return Err("the publication does not reference that attestation".into());
                }
                if hash_of_json(raw)? != attestation.hash {
                    return Err("supplied JSON is not the referenced record".into());
                }
                let att: SignedRecord<Attestation> = serde_json::from_value((*raw).clone())
                    .map_err(|e| format!("referenced record is not an attestation: {e}"))?;
                match verify_signed_json(
                    raw,
                    &ctx(contexts::ATTESTATION),
                    ExpectedSigner::Identity(&att.record.issuer),
                ) {
                    Ok(()) => Err("the attestation verifies for its issuer".into()),
                    Err(_) => Ok(()),
                }
            }
            _ => Err(
                PredicateError::Malformed("evidence does not match the forged item".into()).into(),
            ),
        }
    })())
}

// ---------------------------------------------------------------------------
// 3. Sybil self-endorsement and 5. issuer fraud
// ---------------------------------------------------------------------------

/// A public record that can show two identities are one.
#[derive(Debug, Clone)]
pub enum EvidenceRecord {
    /// A device enrollment; two identities enrolling the same
    /// `agent_id` share a device.
    DeviceEnrollment(Loaded<DeviceEnrollment>),
    /// A bond; see [`sybil_self_endorsement`] for which funding pattern
    /// counts.
    Bond(Loaded<Bond>),
}

/// Find a public intersection between `issuer` and `subject` in the
/// evidence. Evidence that does not verify is ignored (it can only fail
/// to show an intersection, never create one).
fn intersection(
    issuer: &IdentityId,
    subject: &IdentityId,
    evidence: &[EvidenceRecord],
) -> Option<String> {
    let mut devices: Vec<(IdentityId, String)> = Vec::new();
    let mut bonds: Vec<(IdentityId, IdentityId)> = Vec::new(); // (identity, funder)
    for e in evidence {
        match e {
            EvidenceRecord::DeviceEnrollment(l) => {
                let r = &l.record.record;
                if sig_ok(
                    &l.raw,
                    contexts::DEVICE_ENROLLMENT,
                    &r.identity,
                    "enrollment",
                )
                .is_ok()
                {
                    devices.push((r.identity, r.agent_id.0.clone()));
                }
            }
            EvidenceRecord::Bond(l) => {
                if crate::records::verify_bond_json(&l.raw).is_ok() {
                    let r = &l.record.record;
                    bonds.push((r.identity, r.funder));
                }
            }
        }
    }
    for (i, agent) in devices.iter().filter(|(id, _)| id == issuer) {
        if devices.iter().any(|(id, a)| id == subject && a == agent) {
            return Some(format!(
                "{i} and {subject} enrolled the same device {agent}"
            ));
        }
    }
    // The endorsee funds the endorser's bond and its own. The other
    // direction — the endorser funding the endorsee's bond — is
    // third-party bonding, which ADR-0010 allows (an outlet underwriting
    // a freelancer it endorses), so it never counts.
    let subject_funds_issuer = bonds.iter().any(|(id, f)| id == issuer && f == subject);
    let subject_funds_self = bonds.iter().any(|(id, f)| id == subject && f == subject);
    if subject_funds_issuer && subject_funds_self {
        return Some(format!(
            "{subject} funds both its own bond and {issuer}'s bond"
        ));
    }
    None
}

fn endorsement_intersection(
    accused: &IdentityId,
    attestation: &Loaded<Attestation>,
    evidence: &[EvidenceRecord],
    layer_ok: fn(&AttestationClaim) -> bool,
    layer_name: &str,
) -> Result<Verdict> {
    finish((|| -> std::result::Result<(), Fail> {
        let a = &attestation.record.record;
        if !layer_ok(&a.claim) {
            return Err(format!("attestation is not {layer_name}").into());
        }
        if a.issuer == a.subject {
            return Err("issuer and subject are the same identity; nothing to intersect".into());
        }
        if *accused != a.issuer && *accused != a.subject {
            return Err("the accused is neither issuer nor subject".into());
        }
        sig_ok(
            &attestation.raw,
            contexts::ATTESTATION,
            &a.issuer,
            "attestation",
        )?;
        match intersection(&a.issuer, &a.subject, evidence) {
            Some(_) => Ok(()),
            None => Err("evidence shows no device or funding intersection".into()),
        }
    })())
}

/// **Sybil self-endorsement.** The attestation is a `PeerEndorsement` or
/// `OutletEndorsement` validly signed by its issuer, issuer ≠ subject,
/// the accused is the issuer or the subject, and the evidence shows an
/// intersection:
///
/// - a valid `DeviceEnrollment` by the issuer and one by the subject
///   naming the same `agent_id`; or
/// - valid `Bond`s where the **subject** funds both its own bond and the
///   issuer's bond (the endorsee pays for its endorser).
///
/// The endorser funding the endorsee's bond is third-party bonding
/// (ADR-0010) and never counts. Recovery-set intersection is not
/// modelled until recovery exists (F-3, `docs/ARCHITECTURE.md` S-11).
/// Not proven: any other layer; any attestation that does not verify;
/// evidence that does not verify or does not intersect.
pub fn sybil_self_endorsement(
    accused: &IdentityId,
    attestation: &Loaded<Attestation>,
    evidence: &[EvidenceRecord],
) -> Result<Verdict> {
    endorsement_intersection(
        accused,
        attestation,
        evidence,
        |c| {
            matches!(
                c,
                AttestationClaim::PeerEndorsement { .. }
                    | AttestationClaim::OutletEndorsement { .. }
            )
        },
        "a peer or outlet endorsement",
    )
}

/// **Issuer fraud.** Same mechanics as [`sybil_self_endorsement`] for a
/// `PressCredential`: the credential issuer countersigned a card for an
/// identity the records show to be its own.
pub fn issuer_fraud(
    accused: &IdentityId,
    attestation: &Loaded<Attestation>,
    evidence: &[EvidenceRecord],
) -> Result<Verdict> {
    endorsement_intersection(
        accused,
        attestation,
        evidence,
        |c| matches!(c, AttestationClaim::PressCredential { .. }),
        "a press credential",
    )
}

// ---------------------------------------------------------------------------
// 4. Revoked key use
// ---------------------------------------------------------------------------

/// Inputs for [`revoked_key_use`].
pub struct RevokedKeyUseInput<'a> {
    /// The offending signed record, as JSON: `{ record, signature }` of
    /// any type.
    pub record: &'a Value,
    /// When storage first observed the record. Comes from the storage
    /// layer, not from the record, so the signer cannot backdate. `None`
    /// is NotProven.
    pub observed_at: Option<UnixMillis>,
    /// The revocation of the accused's identity document.
    pub revocation: &'a Loaded<Revocation>,
    /// The document the revocation targets.
    pub revoked_document: &'a Loaded<IdentityDocument>,
}

/// The largest integer value among top-level fields ending in `_at`.
fn asserted_time(record: &Value) -> Option<UnixMillis> {
    record
        .as_object()?
        .iter()
        .filter(|(k, _)| k.ends_with("_at"))
        .filter_map(|(_, v)| v.as_u64())
        .max()
}

/// **Revoked key use.** Proven when:
///
/// 1. the revocation verifies for its issuer, the issuer is the accused,
///    and it targets an identity document;
/// 2. the revoked document hashes to the revocation's target, is
///    self-certifying, and its `id` is the accused;
/// 3. the record's signature verifies under the context it declares
///    (any Daylight record type) and the embedded key derives to the
///    accused;
/// 4. the record's asserted time (the maximum of its top-level `*_at`
///    integer fields) **and** the storage-observed time are both later
///    than `revoked_at`.
///
/// Not proven: a revocation by anyone else or of any other kind; a
/// record by any other key; a record with no `*_at` field; an asserted
/// or observed time at or before the revocation; no observed time.
pub fn revoked_key_use(accused: &IdentityId, input: &RevokedKeyUseInput<'_>) -> Result<Verdict> {
    finish((|| -> std::result::Result<(), Fail> {
        let rev = &input.revocation.record.record;
        if rev.issuer != *accused {
            return Err("revocation was not issued by the accused".into());
        }
        if rev.target_kind != RevocationTarget::IdentityDocument {
            return Err("revocation does not target an identity document".into());
        }
        sig_ok(
            &input.revocation.raw,
            contexts::REVOCATION,
            accused,
            "revocation",
        )?;

        if rehash(input.revoked_document)? != rev.target.hash {
            return Err("revoked document is not the revocation's target".into());
        }
        identity_document_ok(input.revoked_document, accused, "revoked document")?;

        let sig = input
            .record
            .get("signature")
            .ok_or("record: no signature field")?;
        let context = sig
            .get("context")
            .and_then(Value::as_str)
            .ok_or("record: signature has no context")?;
        let context = SigningContext::new(context).map_err(|e| e.to_string())?;
        verify_signed_json(input.record, &context, ExpectedSigner::Identity(accused))
            .map_err(|e| format!("record: signature does not verify for the accused: {e}"))?;

        let body = input
            .record
            .get("record")
            .ok_or("record: no record field")?;
        let asserted = asserted_time(body).ok_or("record: no `*_at` field to date it by")?;
        let observed = input
            .observed_at
            .ok_or("no storage-observed time for the record")?;
        if asserted <= rev.revoked_at {
            return Err("record's asserted time is not after the revocation".into());
        }
        if observed <= rev.revoked_at {
            return Err("record's observed time is not after the revocation".into());
        }
        Ok(())
    })())
}
