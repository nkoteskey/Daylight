//! The publication bundle: one JSON document that verifies anywhere.
//!
//! [`export_bundle`] collects everything a verifier needs to recompute
//! the Score of one publication with **no store and no network**;
//! [`verify_bundle`] does exactly that. `packages/embed` reimplements
//! [`verify_bundle`] in TypeScript against this format, so the format is
//! the contract and is specified here to the byte.
//!
//! ## Format, version 1
//!
//! ```json
//! {
//!   "v": 1,
//!   "root": "<64 lowercase hex>",
//!   "records": [ { "record": { … }, "signature": { … } }, … ],
//!   "blobs": { "<64 lowercase hex>": "<base64>", … }
//! }
//! ```
//!
//! - `v` — format version, integer `1`.
//! - `root` — the content hash of the publication the bundle is about.
//!   It must be the hash of one of the entries in `records`.
//! - `records` — signed Daylight records, each exactly as stored (a
//!   `SignedRecord<T>` JSON object; the type is `signature.context`).
//!   The content hash of a record is **BLAKE3 of its RFC 8785 canonical
//!   JSON** (ADR-0004); no hash is stored beside it, the verifier
//!   recomputes it. Order is not significant. The exporter includes: the
//!   root; every earlier version on its edit chain; every later version
//!   that supersedes it; every Daylight publication it cites, one level
//!   deep; and any further records the caller asked for (challenges,
//!   responses, identity documents).
//! - `blobs` — bytes referenced by content hash: media, C2PA manifests,
//!   cited assets, archived copies of cited URLs. Key is the BLAKE3 hash
//!   of the bytes as 64 lowercase hex; value is the bytes in standard
//!   base64 with padding (RFC 4648 §4). A blob whose bytes do not hash
//!   to its key is a tampered blob; the verifier reports it and treats
//!   the reference as unresolved. Blobs the exporter could not fetch are
//!   simply absent.
//!
//! Numbers are integers only (ADR-0004); a bundle is valid UTF-8 JSON;
//! a conforming verifier ignores unknown top-level members so the format
//! can grow additively without a version bump.
//!
//! ## What [`verify_bundle`] checks
//!
//! 1. `v == 1` and `root` parses.
//! 2. Every blob hashes to its key (mismatches are listed, never used).
//! 3. Every record parses, its signature verifies over the JSON as
//!    received, and its embedded key derives to its stated signer
//!    ([`crate::signed::parse_any`]); failures are listed and the record
//!    is not used.
//! 4. The root is present and is a publication.
//! 5. Discourse records (challenges, responses, resolutions) satisfy
//!    their signer bindings against the records in the bundle
//!    ([`crate::discourse`]); failures are listed.
//! 6. The root's [`crate::verify`] report is produced from the bundle
//!    alone — media, manifests, edit chain, citation targets all resolve
//!    against the bundle's contents or not at all — and the Score is
//!    computed from it with empty identity evidence.
//!
//! Address strings inside records (`ContentRef.address`) are Autonomi
//! locators and mean nothing offline; the verifier resolves every
//! reference by **hash** and ignores addresses. A bundle therefore
//! verifies identically whether it was exported from the dev store or
//! from Autonomi.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::future::Future;
use std::task::{Context, Poll, Waker};

use async_trait::async_trait;
use base64::Engine;
use daylight_protocol::{
    AutonomiAddress, CitationTarget, ContentHash, ContentRef, IdentityId, Score,
};
use daylight_score::{IdentityEvidence, VerificationReport};
use daylight_storage::{fetch_verified, ContentStore, PointerIndex, StorageError};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::discourse::{verify_challenge, verify_resolution, verify_response};
use crate::signed::{parse_any, parse_any_value, AnyRecord, RecordKind};
use crate::{
    fetch, history, superseded_by, verify, Fetched, NoC2paVerifier, PublishError, Result,
    MAX_CHAIN_HOPS,
};

/// Bundle format version.
pub const BUNDLE_VERSION: u16 = 1;

/// A publication bundle. See the module docs for the format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bundle {
    /// Format version, [`BUNDLE_VERSION`].
    pub v: u16,
    /// The publication the bundle is about.
    pub root: ContentHash,
    /// Signed records, as stored.
    pub records: Vec<Value>,
    /// Referenced bytes by hex hash, base64.
    pub blobs: BTreeMap<String, String>,
}

impl Bundle {
    /// Serialize as JSON bytes.
    pub fn to_json(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(|e| PublishError::Malformed(e.to_string()))
    }

    /// Parse JSON bytes. Structural only; see [`verify_bundle`].
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        let b: Bundle =
            serde_json::from_slice(bytes).map_err(|e| PublishError::Malformed(e.to_string()))?;
        if b.v != BUNDLE_VERSION {
            return Err(PublishError::Invalid(format!(
                "bundle version {} not supported (this build reads {BUNDLE_VERSION})",
                b.v
            )));
        }
        Ok(b)
    }
}

/// Export a bundle for `root`, plus the records at `extra` (challenges,
/// responses, resolutions, identity documents — any record
/// [`parse_any`] accepts). Blobs that cannot be fetched are left out;
/// records that cannot be fetched or do not verify are an error, since
/// a bundle that silently drops a chain link would verify with a hole
/// its exporter could see.
pub async fn export_bundle<S: ContentStore + PointerIndex + ?Sized>(
    store: &S,
    root: &ContentRef,
    extra: &[ContentRef],
) -> Result<Bundle> {
    let mut records: Vec<Value> = Vec::new();
    let mut have: HashSet<ContentHash> = HashSet::new();
    let mut blobs: BTreeMap<String, String> = BTreeMap::new();

    let mut add_record = |f: &Fetched, records: &mut Vec<Value>| {
        if have.insert(f.content.hash) {
            records.push(f.raw.clone());
        }
    };

    let root_f = fetch(store, root).await?;
    let mut versions: Vec<Fetched> = history(store, &root_f).await?;
    // Forward: later versions that supersede the root.
    let mut cur = root_f.content.clone();
    let mut hops = 0;
    while let Some(next) = superseded_by(store, &cur).await? {
        hops += 1;
        if hops > MAX_CHAIN_HOPS || versions.iter().any(|v| v.content.hash == next.hash) {
            break;
        }
        match fetch(store, &next).await {
            Ok(f) => {
                cur = f.content.clone();
                versions.push(f);
            }
            Err(_) => break,
        }
    }

    let mut cited: Vec<ContentRef> = Vec::new();
    let mut blob_refs: Vec<ContentRef> = Vec::new();
    for v in &versions {
        add_record(v, &mut records);
        let p = &v.record.record;
        for m in &p.media {
            blob_refs.push(m.content.clone());
            if let Some(mr) = &m.c2pa_manifest {
                blob_refs.push(mr.clone());
            }
        }
        for c in &p.citations {
            match &c.target {
                CitationTarget::Publication { content } => cited.push(content.clone()),
                CitationTarget::Asset { content, .. } => blob_refs.push(content.clone()),
                CitationTarget::Url { archived, .. } => {
                    if let Some(a) = archived {
                        blob_refs.push(a.clone());
                    }
                }
            }
        }
    }
    for c in cited {
        if let Ok(f) = fetch(store, &c).await {
            add_record(&f, &mut records);
        }
    }
    for r in blob_refs {
        if blobs.contains_key(&r.hash.to_hex()) {
            continue;
        }
        if let Ok(bytes) = fetch_verified(store, &r).await {
            blobs.insert(r.hash.to_hex(), B64.encode(bytes));
        }
    }
    for r in extra {
        let bytes = fetch_verified(store, r).await?;
        let parsed = parse_any(&bytes)?;
        if have.insert(parsed.hash) {
            records.push(parsed.raw);
        }
    }

    Ok(Bundle {
        v: BUNDLE_VERSION,
        root: root.hash,
        records,
        blobs,
    })
}

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// One record as checked by [`verify_bundle`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordCheck {
    /// Position in `records`.
    pub index: usize,
    /// Content hash, when the record parsed far enough to have one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<ContentHash>,
    /// Kind, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<RecordKind>,
    /// Signer, when the signature verified.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signer: Option<IdentityId>,
    /// Signature and signer binding verified.
    pub signature_valid: bool,
    /// Type-specific binding (byline, resolver, correction chain)
    /// verified against the bundle; `None` for kinds without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding_valid: Option<bool>,
    /// What went wrong, if anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// The outcome of verifying a bundle offline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BundleReport {
    /// The root hash the bundle named.
    pub root: ContentHash,
    /// The root was found among the records and is a publication.
    pub root_found: bool,
    /// Per-record results.
    pub records: Vec<RecordCheck>,
    /// Blobs whose bytes hashed to their key.
    pub blobs_ok: usize,
    /// Blob keys whose bytes did not hash to the key (tampered or
    /// corrupt); these are never used to resolve a reference.
    pub blobs_bad: Vec<String>,
    /// Everything that failed, in one list.
    pub problems: Vec<String>,
    /// The root's verification report, when the root was found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<VerificationReport>,
    /// The Score computed from `report` with empty identity evidence;
    /// all zeros when the root was not found.
    pub score: Score,
    /// True when the root was found, every record verified, and every
    /// blob hashed to its key. A missing blob does not make this false
    /// (it lowers the Score, visibly); a wrong one does.
    pub ok: bool,
}

/// A [`ContentStore`] over a bundle's contents, keyed by hash and by any
/// address the bundle's records associate with that hash.
struct BundleStore {
    by_key: HashMap<String, Vec<u8>>,
}

impl BundleStore {
    fn alias(&mut self, address: &str, hash: &ContentHash) {
        if let Some(bytes) = self.by_key.get(&hash.to_hex()).cloned() {
            self.by_key.entry(address.to_string()).or_insert(bytes);
        }
    }
}

#[async_trait]
impl ContentStore for BundleStore {
    async fn put(&self, _bytes: &[u8]) -> std::result::Result<ContentRef, StorageError> {
        Err(StorageError::Backend("bundle store is read-only".into()))
    }
    async fn get(&self, address: &AutonomiAddress) -> std::result::Result<Vec<u8>, StorageError> {
        self.by_key
            .get(&address.0)
            .cloned()
            .ok_or_else(|| StorageError::NotFound(address.clone()))
    }
}

/// Collect every `{ "hash": …, "address": … }` object under `v`.
fn collect_refs(v: &Value, out: &mut Vec<(ContentHash, String)>) {
    match v {
        Value::Object(m) => {
            if let (Some(Value::String(h)), Some(Value::String(a))) =
                (m.get("hash"), m.get("address"))
            {
                if let Ok(h) = ContentHash::from_hex(h) {
                    out.push((h, a.clone()));
                }
            }
            for x in m.values() {
                collect_refs(x, out);
            }
        }
        Value::Array(xs) => {
            for x in xs {
                collect_refs(x, out);
            }
        }
        _ => {}
    }
}

fn by_hash(hash: ContentHash) -> ContentRef {
    ContentRef {
        hash,
        address: Some(AutonomiAddress(hash.to_hex())),
    }
}

/// Verify a bundle offline. See the module docs for what is checked.
/// Returns `Err` only when the bytes are not a bundle at all; every
/// other failure is reported in the [`BundleReport`].
pub fn verify_bundle(bytes: &[u8]) -> Result<BundleReport> {
    let bundle = Bundle::from_json(bytes)?;
    Ok(block_on(verify_bundle_inner(bundle)))
}

async fn verify_bundle_inner(bundle: Bundle) -> BundleReport {
    let mut problems = Vec::new();
    let mut store = BundleStore {
        by_key: HashMap::new(),
    };

    // 2. Blobs.
    let mut blobs_ok = 0;
    let mut blobs_bad = Vec::new();
    for (key, b64) in &bundle.blobs {
        let claimed = ContentHash::from_hex(key);
        let decoded = B64.decode(b64);
        match (claimed, decoded) {
            (Ok(h), Ok(bytes)) if ContentHash::of(&bytes) == h => {
                store.by_key.insert(h.to_hex(), bytes);
                blobs_ok += 1;
            }
            (Ok(_), Ok(_)) => {
                problems.push(format!("blob {key} does not hash to its key"));
                blobs_bad.push(key.clone());
            }
            _ => {
                problems.push(format!("blob {key}: bad key or base64"));
                blobs_bad.push(key.clone());
            }
        }
    }

    // 3. Records: signatures and signer bindings.
    let mut checks = Vec::with_capacity(bundle.records.len());
    let mut parsed: Vec<(usize, ContentHash, AnyRecord)> = Vec::new();
    let mut aliases: Vec<(ContentHash, String)> = Vec::new();
    for (index, raw) in bundle.records.iter().enumerate() {
        let kind = raw
            .get("signature")
            .and_then(|s| s.get("context"))
            .and_then(Value::as_str)
            .and_then(RecordKind::from_context);
        match parse_any_value(raw.clone()) {
            Ok(p) => {
                let canonical =
                    daylight_protocol::canonical::canonicalize_value(&p.raw).unwrap_or_default();
                store.by_key.insert(p.hash.to_hex(), canonical);
                collect_refs(&p.raw, &mut aliases);
                checks.push(RecordCheck {
                    index,
                    hash: Some(p.hash),
                    kind: Some(p.record.kind()),
                    signer: Some(p.record.signer()),
                    signature_valid: true,
                    binding_valid: None,
                    error: None,
                });
                parsed.push((index, p.hash, p.record));
            }
            Err(e) => {
                problems.push(format!("record {index}: {e}"));
                checks.push(RecordCheck {
                    index,
                    hash: None,
                    kind,
                    signer: None,
                    signature_valid: false,
                    binding_valid: None,
                    error: Some(e.to_string()),
                });
            }
        }
    }
    for (h, a) in aliases {
        store.alias(&a, &h);
    }

    // 5. Discourse bindings against the bundle.
    for (index, hash, record) in &parsed {
        let r = by_hash(*hash);
        let result = match record {
            AnyRecord::Challenge(_) => Some(verify_challenge(&store, &r).await.map(|_| ())),
            AnyRecord::Response(_) => Some(verify_response(&store, &r).await.map(|_| ())),
            AnyRecord::ForecastResolution(_) => {
                Some(verify_resolution(&store, &r).await.map(|_| ()))
            }
            _ => None,
        };
        if let Some(res) = result {
            let check = checks
                .iter_mut()
                .find(|c| c.index == *index)
                .expect("check exists for parsed record");
            match res {
                Ok(()) => check.binding_valid = Some(true),
                Err(e) => {
                    check.binding_valid = Some(false);
                    check.error = Some(e.to_string());
                    problems.push(format!("record {index} ({hash}): {e}"));
                }
            }
        }
    }

    // 4 + 6. Root and its report.
    let root_found = parsed
        .iter()
        .any(|(_, h, r)| *h == bundle.root && matches!(r, AnyRecord::Publication(_)));
    let mut report = None;
    let mut score = Score {
        capture: 0,
        storage: 0,
        identity: 0,
        edits: 0,
        citations: 0,
    };
    if root_found {
        match fetch(&store, &by_hash(bundle.root)).await {
            Ok(f) => match verify(&store, &f, &NoC2paVerifier, IdentityEvidence::default()).await {
                Ok(rep) => {
                    score = daylight_score::compute(&rep);
                    report = Some(rep);
                }
                Err(e) => problems.push(format!("verify root: {e}")),
            },
            Err(e) => problems.push(format!("fetch root: {e}")),
        }
    } else {
        problems.push(format!(
            "root {} is not a publication record in this bundle",
            bundle.root
        ));
    }

    let ok = root_found
        && blobs_bad.is_empty()
        && checks
            .iter()
            .all(|c| c.signature_valid && c.binding_valid != Some(false))
        && report.is_some();
    BundleReport {
        root: bundle.root,
        root_found,
        records: checks,
        blobs_ok,
        blobs_bad,
        problems,
        report,
        score,
        ok,
    }
}

/// Drive a future to completion without a runtime. Sound here because
/// every future in the offline path is over [`BundleStore`], which never
/// returns `Pending`; the loop is a guard, not a scheduler.
fn block_on<F: Future>(fut: F) -> F::Output {
    let mut fut = std::pin::pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
    }
}
