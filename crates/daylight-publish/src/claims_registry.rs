//! Distribution of signed content claims (ADR-0016, seam S-37 closed).
//!
//! A [`ClaimBatch`] is a plain container of signed [`ContentClaim`]
//! records, stored content-addressed through `daylight-storage` and
//! announced over gossip as a pointer (`daylight-x0x`
//! `NoticeKind::ClaimBatch`). Readers download whole batches and look
//! claims up locally, so nobody learns which image a person is checking.
//!
//! The batch itself is unsigned: its integrity is its content hash, and
//! every claim inside carries its own signature, checked on load. Anyone
//! may assemble and relay a batch; a relay can omit claims but cannot
//! alter or forge one. Claims that fail verification are counted and
//! dropped, never trusted.

use daylight_protocol::{ClaimAssertion, ContentClaim, ContentHash, ContentRef};
use daylight_storage::{fetch_verified, ContentStore};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::signed::{parse_any_value, AnyRecord};
use crate::{PublishError, Result};

/// Current [`ClaimBatch`] version.
pub const CLAIM_BATCH_VERSION: u16 = 1;

/// Upper bound on claims per batch, so a batch stays a quick download
/// on a slow connection.
pub const MAX_CLAIMS_PER_BATCH: usize = 5_000;

/// A container of signed claim records, as stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClaimBatch {
    /// [`CLAIM_BATCH_VERSION`].
    pub v: u16,
    /// Signed `ContentClaim` records, each as its own JSON.
    pub claims: Vec<Value>,
}

/// What loading a batch produced.
#[derive(Debug, Clone, Default)]
pub struct LoadedBatch {
    /// Verified claims with their record hashes.
    pub claims: Vec<(ContentHash, ContentClaim)>,
    /// The raw records behind `claims`, for indexing.
    pub raw: Vec<Value>,
    /// Entries dropped: not a content claim, bad signature, malformed,
    /// or a dispute whose target is neither in the batch nor the store.
    pub rejected: usize,
}

/// Store a batch of signed claim records. Duplicates are removed; the
/// order is canonical (by record hash) so the same set of claims always
/// gets the same address.
pub async fn publish_claim_batch<S: ContentStore + ?Sized>(
    store: &S,
    claims: &[Value],
) -> Result<ContentRef> {
    if claims.is_empty() || claims.len() > MAX_CLAIMS_PER_BATCH {
        return Err(PublishError::Invalid(format!(
            "a claim batch holds 1..={MAX_CLAIMS_PER_BATCH} claims"
        )));
    }
    let mut keyed = Vec::with_capacity(claims.len());
    for c in claims {
        let parsed = parse_any_value(c.clone())?;
        if !matches!(parsed.record, AnyRecord::ContentClaim(_)) {
            return Err(PublishError::Invalid(
                "a claim batch holds content claims only".into(),
            ));
        }
        keyed.push((parsed.hash, parsed.raw));
    }
    keyed.sort_by_key(|(h, _)| *h);
    keyed.dedup_by_key(|(h, _)| *h);
    let batch = ClaimBatch {
        v: CLAIM_BATCH_VERSION,
        claims: keyed.into_iter().map(|(_, v)| v).collect(),
    };
    let bytes = daylight_protocol::to_canonical_bytes(&batch)?;
    Ok(store.put(&bytes).await?)
}

/// Download a batch whole and verify every claim in it.
pub async fn load_claim_batch<S: ContentStore + ?Sized>(
    store: &S,
    r: &ContentRef,
) -> Result<LoadedBatch> {
    let bytes = fetch_verified(store, r).await?;
    let batch: ClaimBatch =
        serde_json::from_slice(&bytes).map_err(|e| PublishError::Malformed(e.to_string()))?;
    if batch.v != CLAIM_BATCH_VERSION {
        return Err(PublishError::Malformed(format!(
            "unknown claim batch version {}",
            batch.v
        )));
    }
    let mut out = LoadedBatch::default();
    for v in batch.claims.into_iter().take(MAX_CLAIMS_PER_BATCH) {
        match parse_any_value(v) {
            Ok(p) => match p.record {
                AnyRecord::ContentClaim(c) => {
                    out.claims.push((p.hash, c.record));
                    out.raw.push(p.raw);
                }
                _ => out.rejected += 1,
            },
            Err(_) => out.rejected += 1,
        }
    }
    // A dispute must name a claim about the same subject; targets outside
    // the batch are looked up in the store.
    let mut keep = Vec::with_capacity(out.claims.len());
    for (i, (_, c)) in out.claims.iter().enumerate() {
        let ok = match &c.assertion {
            ClaimAssertion::Dispute { claim } => {
                match out.claims.iter().find(|(h, _)| *h == claim.hash) {
                    Some((_, target)) => target.subject.blake3 == c.subject.blake3,
                    None => crate::discourse::verify_content_claim(store, claim)
                        .await
                        .is_ok_and(|t| t.record.record.subject.blake3 == c.subject.blake3),
                }
            }
            _ => true,
        };
        keep.push((i, ok));
    }
    let mut claims = Vec::new();
    let mut raw = Vec::new();
    for ((c, r), (_, ok)) in out.claims.into_iter().zip(out.raw).zip(keep) {
        if ok {
            claims.push(c);
            raw.push(r);
        } else {
            out.rejected += 1;
        }
    }
    out.claims = claims;
    out.raw = raw;
    Ok(out)
}
