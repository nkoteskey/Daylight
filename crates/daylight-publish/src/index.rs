//! A local record index: what versions exist, who challenged what, who
//! covered which source, and a byline's track record — as counts and
//! links, never a score.
//!
//! [`RecordIndex`] ingests signed records as raw JSON bytes, detects the
//! type from the signature context, **verifies the signature and signer
//! binding before indexing** ([`crate::signed::parse_any`]) and rejects
//! anything that fails. It holds publications, challenges, responses,
//! forecasts, resolutions, content claims, witness receipts, asset
//! attestations and identity documents; everything else is
//! refused as unsupported (not silently dropped).
//!
//! ## Persistence
//!
//! [`RecordIndex::open`] keeps one file per record under a directory,
//! `<dir>/<content hash>.json`, written atomically (temp file + rename).
//! Reopening re-verifies every file, so a tampered file on disk is
//! reported, not loaded. The files are the raw JSON as ingested; the
//! index itself is derived state and is rebuilt on open. Article bytes
//! never live here — only records, which are public by construction
//! (ADR-0005 is about article data; this is a cache of signed public
//! records that all round-trip through `daylight-storage` first).
//!
//! ## What the answers mean
//!
//! Every query returns records or counts of records. [`TrackRecord`] is
//! deliberately a struct of integers and links with no aggregate and no
//! threshold: a high correction count can mean a careless reporter or a
//! courageous one, and the reader decides (`PRODUCT_PLAN.md` §1.2,
//! ADR-0007).
//!
//! Binding checks that need another record (a response's author on the
//! challenged byline, a resolution's signer matching the forecast) are
//! applied at ingest when the referenced record is already held, and
//! again at query time, so the answers do not depend on ingestion order.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use daylight_protocol::{
    AssetAttestation, Challenge, CitationTarget, ContentClaim, ContentHash, Disposition,
    EditReason, Forecast, ForecastResolution, IdentityDocument, IdentityId, Outcome, Publication,
    Response, SignedRecord, WitnessReceipt,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::discourse::expected_resolver;
use crate::signed::{parse_any, parse_any_value, AnyRecord, Parsed, RecordKind};
use crate::{IdentityResolver, PublishError, Result};

/// One indexed record.
#[derive(Debug, Clone)]
pub struct Indexed {
    /// Content hash.
    pub hash: ContentHash,
    /// The verified record.
    pub record: AnyRecord,
    /// The JSON as ingested.
    pub raw: Value,
}

/// A typed view of one indexed record.
#[derive(Debug, Clone, Copy)]
pub struct Entry<'a, T> {
    /// Content hash.
    pub hash: ContentHash,
    /// The signed record.
    pub record: &'a SignedRecord<T>,
    /// The JSON as ingested.
    pub raw: &'a Value,
}

/// What [`RecordIndex::ingest`] did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ingested {
    /// The record's content hash.
    pub hash: ContentHash,
    /// Its kind.
    pub kind: RecordKind,
    /// The signer.
    pub signer: IdentityId,
    /// False when the record was already held (idempotent re-ingest).
    pub fresh: bool,
}

/// A byline's public track record: counts and links only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackRecord {
    /// Whose.
    pub identity: IdentityId,
    /// First-version publications with this identity on the byline.
    pub publications: usize,
    /// Edits authored by this identity with reason `correction`.
    pub corrections: usize,
    /// Edits authored by this identity with reason `retraction`.
    pub retractions: usize,
    /// Challenges filed against publications with this identity on the
    /// byline (any version).
    pub challenges_received: usize,
    /// Of those, ones whose latest byline response is `accepted`.
    pub challenges_accepted: usize,
    /// Of those, ones whose latest byline response is `disputed`.
    pub challenges_disputed: usize,
    /// Of those, ones whose latest byline response is `acknowledged`
    /// (seen, neither accepted nor disputed yet).
    pub challenges_acknowledged: usize,
    /// Of those, ones with no byline response at all.
    pub challenges_unanswered: usize,
    /// Forecasts authored by this identity.
    pub forecasts_made: usize,
    /// Of those, resolved `true` by the expected resolver.
    pub forecasts_resolved_true: usize,
    /// Of those, resolved `false`.
    pub forecasts_resolved_false: usize,
    /// Of those, resolved `ambiguous` or `void`.
    pub forecasts_ambiguous_or_void: usize,
    /// Median hours a corrected version stood before its correction
    /// (`correction.published_at − previous.published_at`), over the
    /// corrections whose previous version is held. `None` when there are
    /// none.
    pub median_hours_to_correction: Option<f64>,
    /// Links: hashes of the corrections and retractions counted above.
    pub correction_records: Vec<ContentHash>,
    /// Links: hashes of the challenges counted above.
    pub challenge_records: Vec<ContentHash>,
    /// Links: hashes of the forecasts counted above.
    pub forecast_records: Vec<ContentHash>,
}

/// The index.
#[derive(Default)]
pub struct RecordIndex {
    dir: Option<PathBuf>,
    records: BTreeMap<ContentHash, Indexed>,
    /// previous version → later versions that edit it.
    successors: HashMap<ContentHash, Vec<ContentHash>>,
    challenges_by_publication: HashMap<ContentHash, Vec<ContentHash>>,
    responses_by_challenge: HashMap<ContentHash, Vec<ContentHash>>,
    forecasts_by_author: HashMap<IdentityId, Vec<ContentHash>>,
    resolutions_by_forecast: HashMap<ContentHash, Vec<ContentHash>>,
    content_claims: Vec<ContentHash>,
    witnesses_by_subject: HashMap<ContentHash, Vec<ContentHash>>,
    attestations_by_asset: HashMap<ContentHash, Vec<ContentHash>>,
    /// cited content hash → publications citing it.
    citing: HashMap<ContentHash, Vec<ContentHash>>,
    /// identity → its newest document by `issued_at`.
    identities: HashMap<IdentityId, ContentHash>,
}

impl RecordIndex {
    /// An empty, in-memory index.
    pub fn new() -> Self {
        Self::default()
    }

    /// An index persisted under `dir`, loading (and re-verifying) every
    /// record already there.
    pub fn open(dir: impl Into<PathBuf>) -> Result<Self> {
        let dir = dir.into();
        std::fs::create_dir_all(&dir).map_err(|e| io_err(&dir, e))?;
        let mut idx = Self {
            dir: Some(dir.clone()),
            ..Self::default()
        };
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map_err(|e| io_err(&dir, e))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().map(|x| x == "json").unwrap_or(false))
            .collect();
        paths.sort();
        for p in paths {
            let bytes = std::fs::read(&p).map_err(|e| io_err(&p, e))?;
            idx.ingest_inner(parse_any(&bytes)?, false)?;
        }
        Ok(idx)
    }

    /// Where records persist, if anywhere.
    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// Number of records held.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// True when nothing is held.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Verify and index a signed record given as raw JSON bytes.
    pub fn ingest(&mut self, bytes: &[u8]) -> Result<Ingested> {
        self.ingest_inner(parse_any(bytes)?, true)
    }

    /// [`Self::ingest`] over a parsed JSON value.
    pub fn ingest_value(&mut self, value: Value) -> Result<Ingested> {
        self.ingest_inner(parse_any_value(value)?, true)
    }

    fn ingest_inner(&mut self, parsed: Parsed, persist: bool) -> Result<Ingested> {
        let Parsed { hash, record, raw } = parsed;
        let kind = record.kind();
        let signer = record.signer();
        if self.records.contains_key(&hash) {
            return Ok(Ingested {
                hash,
                kind,
                signer,
                fresh: false,
            });
        }
        self.check_bindings(&record)?;
        if persist {
            if let Some(dir) = &self.dir {
                let bytes = daylight_protocol::canonical::canonicalize_value(&raw)?;
                write_atomic(&dir.join(format!("{}.json", hash.to_hex())), &bytes)?;
            }
        }
        match &record {
            AnyRecord::Publication(p) => {
                let p = &p.record;
                if let Some(e) = &p.edit {
                    self.successors
                        .entry(e.previous.hash)
                        .or_default()
                        .push(hash);
                }
                let mut seen = HashSet::new();
                for c in &p.citations {
                    let target = match &c.target {
                        CitationTarget::Publication { content } => Some(content.hash),
                        CitationTarget::Asset { content, .. } => Some(content.hash),
                        CitationTarget::Url { archived, .. } => archived.as_ref().map(|a| a.hash),
                    };
                    if let Some(t) = target {
                        if seen.insert(t) {
                            self.citing.entry(t).or_default().push(hash);
                        }
                    }
                }
            }
            AnyRecord::Challenge(c) => {
                self.challenges_by_publication
                    .entry(c.record.publication.hash)
                    .or_default()
                    .push(hash);
            }
            AnyRecord::Response(r) => {
                self.responses_by_challenge
                    .entry(r.record.challenge.hash)
                    .or_default()
                    .push(hash);
            }
            AnyRecord::Forecast(f) => {
                self.forecasts_by_author
                    .entry(f.record.author)
                    .or_default()
                    .push(hash);
            }
            AnyRecord::ForecastResolution(r) => {
                self.resolutions_by_forecast
                    .entry(r.record.forecast.hash)
                    .or_default()
                    .push(hash);
            }
            AnyRecord::ContentClaim(_) => self.content_claims.push(hash),
            AnyRecord::WitnessReceipt(w) => self
                .witnesses_by_subject
                .entry(w.record.subject.hash)
                .or_default()
                .push(hash),
            AnyRecord::AssetAttestation(a) => self
                .attestations_by_asset
                .entry(a.record.asset.hash)
                .or_default()
                .push(hash),
            AnyRecord::IdentityDocument(d) => {
                let newer = match self.identities.get(&d.record.id) {
                    Some(h) => self
                        .identity_document_at(h)
                        .map(|cur| d.record.issued_at >= cur.issued_at)
                        .unwrap_or(true),
                    None => true,
                };
                if newer {
                    self.identities.insert(d.record.id, hash);
                }
            }
        }
        self.records.insert(hash, Indexed { hash, record, raw });
        Ok(Ingested {
            hash,
            kind,
            signer,
            fresh: true,
        })
    }

    /// Binding checks possible against records already held.
    fn check_bindings(&self, record: &AnyRecord) -> Result<()> {
        match record {
            AnyRecord::Response(r) => {
                if let Some(p) = self.publication(&r.record.publication.hash) {
                    if !p.record.byline.contains(&r.record.author) {
                        return Err(PublishError::Rejected(
                            "response author is not on the challenged publication's byline".into(),
                        ));
                    }
                }
                if let Some(c) = self.challenge(&r.record.challenge.hash) {
                    if c.record.publication.hash != r.record.publication.hash {
                        return Err(PublishError::Rejected(
                            "response names a different publication than the challenge".into(),
                        ));
                    }
                }
            }
            AnyRecord::ForecastResolution(r) => {
                if let Some(f) = self.forecast(&r.record.forecast.hash) {
                    if expected_resolver(&f.record) != r.record.resolver {
                        return Err(PublishError::Rejected(
                            "resolution is not signed by the forecast's resolver".into(),
                        ));
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    // -- typed accessors ----------------------------------------------------

    /// Any record by hash.
    pub fn get(&self, hash: &ContentHash) -> Option<&Indexed> {
        self.records.get(hash)
    }

    /// Witness receipts for a publication version from witnesses outside
    /// its byline (§A7.4), earliest first. Receipts by byline members
    /// are held but never returned: nobody witnesses their own work.
    pub fn witness_receipts(&self, subject: &ContentHash) -> Vec<Entry<'_, WitnessReceipt>> {
        let byline = self
            .publication(subject)
            .map(|p| p.record.byline.clone())
            .unwrap_or_default();
        let mut v: Vec<_> = self
            .witnesses_by_subject
            .get(subject)
            .into_iter()
            .flatten()
            .filter_map(|h| {
                let i = self.records.get(h)?;
                match &i.record {
                    AnyRecord::WitnessReceipt(w) if !byline.contains(&w.record.witness) => {
                        Some(Entry {
                            hash: *h,
                            record: w,
                            raw: &i.raw,
                        })
                    }
                    _ => None,
                }
            })
            .collect();
        v.sort_by_key(|e| (e.record.record.first_seen_at, e.hash));
        v
    }

    /// Per-asset attestations held for an asset's bytes (§A4).
    pub fn asset_attestations(&self, asset: &ContentHash) -> Vec<Entry<'_, AssetAttestation>> {
        self.attestations_by_asset
            .get(asset)
            .into_iter()
            .flatten()
            .filter_map(|h| {
                let i = self.records.get(h)?;
                match &i.record {
                    AnyRecord::AssetAttestation(a) => Some(Entry {
                        hash: *h,
                        record: a,
                        raw: &i.raw,
                    }),
                    _ => None,
                }
            })
            .collect()
    }

    /// Every held publication, in hash order.
    pub fn publications(&self) -> Vec<(ContentHash, &SignedRecord<Publication>)> {
        self.records
            .iter()
            .filter_map(|(h, i)| match &i.record {
                AnyRecord::Publication(p) => Some((*h, p.as_ref())),
                _ => None,
            })
            .collect()
    }

    /// Held versions that name `hash` as `edit.previous`.
    pub fn children_of(&self, hash: &ContentHash) -> Vec<Entry<'_, Publication>> {
        let mut v: Vec<_> = self
            .successors
            .get(hash)
            .into_iter()
            .flatten()
            .filter_map(|h| self.entry_publication(h))
            .collect();
        v.sort_by_key(|e| (e.record.record.published_at, e.hash));
        v
    }

    /// Every content claim held locally (ADR-0016), for
    /// `daylight_verify::claims::ClaimIndex`.
    pub fn content_claims(&self) -> Vec<(ContentHash, &ContentClaim)> {
        self.content_claims
            .iter()
            .filter_map(|h| match self.records.get(h).map(|i| &i.record) {
                Some(AnyRecord::ContentClaim(c)) => Some((*h, &c.record)),
                _ => None,
            })
            .collect()
    }

    /// A publication by hash.
    pub fn publication(&self, hash: &ContentHash) -> Option<&SignedRecord<Publication>> {
        match self.records.get(hash).map(|i| &i.record) {
            Some(AnyRecord::Publication(p)) => Some(p.as_ref()),
            _ => None,
        }
    }

    /// A challenge by hash.
    pub fn challenge(&self, hash: &ContentHash) -> Option<&SignedRecord<Challenge>> {
        match self.records.get(hash).map(|i| &i.record) {
            Some(AnyRecord::Challenge(c)) => Some(c),
            _ => None,
        }
    }

    /// A response by hash.
    pub fn response(&self, hash: &ContentHash) -> Option<&SignedRecord<Response>> {
        match self.records.get(hash).map(|i| &i.record) {
            Some(AnyRecord::Response(r)) => Some(r),
            _ => None,
        }
    }

    /// A forecast by hash.
    pub fn forecast(&self, hash: &ContentHash) -> Option<&SignedRecord<Forecast>> {
        match self.records.get(hash).map(|i| &i.record) {
            Some(AnyRecord::Forecast(f)) => Some(f),
            _ => None,
        }
    }

    /// A resolution by hash.
    pub fn resolution(&self, hash: &ContentHash) -> Option<&SignedRecord<ForecastResolution>> {
        match self.records.get(hash).map(|i| &i.record) {
            Some(AnyRecord::ForecastResolution(r)) => Some(r),
            _ => None,
        }
    }

    fn identity_document_at(&self, hash: &ContentHash) -> Option<&IdentityDocument> {
        match self.records.get(hash).map(|i| &i.record) {
            Some(AnyRecord::IdentityDocument(d)) => Some(&d.record),
            _ => None,
        }
    }

    /// The newest held identity document for `id`.
    pub fn identity_document(&self, id: &IdentityId) -> Option<Entry<'_, IdentityDocument>> {
        let hash = self.identities.get(id)?;
        let i = self.records.get(hash)?;
        match &i.record {
            AnyRecord::IdentityDocument(d) => Some(Entry {
                hash: *hash,
                record: d,
                raw: &i.raw,
            }),
            _ => None,
        }
    }

    fn entry_publication(&self, hash: &ContentHash) -> Option<Entry<'_, Publication>> {
        let i = self.records.get(hash)?;
        match &i.record {
            AnyRecord::Publication(p) => Some(Entry {
                hash: *hash,
                record: p.as_ref(),
                raw: &i.raw,
            }),
            _ => None,
        }
    }

    // -- queries ------------------------------------------------------------

    /// Every held version on the thread containing `hash`, oldest first.
    /// Walks `edit.previous` back to the earliest held ancestor, then
    /// forward through every held edit of it (forks included, ordered by
    /// `published_at` then hash). Empty when `hash` is not a held
    /// publication.
    pub fn versions_of(&self, hash: &ContentHash) -> Vec<Entry<'_, Publication>> {
        let Some(mut cur) = self.publication(hash).map(|_| *hash) else {
            return Vec::new();
        };
        let mut seen = HashSet::new();
        seen.insert(cur);
        while let Some(prev) = self
            .publication(&cur)
            .and_then(|p| p.record.edit.as_ref())
            .map(|e| e.previous.hash)
        {
            if self.publication(&prev).is_none() || !seen.insert(prev) {
                break;
            }
            cur = prev;
        }
        let mut out = Vec::new();
        let mut visited = HashSet::new();
        let mut stack = vec![cur];
        while let Some(h) = stack.pop() {
            if !visited.insert(h) {
                continue;
            }
            if let Some(e) = self.entry_publication(&h) {
                out.push(e);
            }
            if let Some(next) = self.successors.get(&h) {
                let mut kids: Vec<ContentHash> = next
                    .iter()
                    .copied()
                    .filter(|k| self.publication(k).is_some())
                    .collect();
                kids.sort_by_key(|k| {
                    (
                        std::cmp::Reverse(
                            self.publication(k)
                                .map(|p| p.record.published_at)
                                .unwrap_or(0),
                        ),
                        std::cmp::Reverse(*k),
                    )
                });
                stack.extend(kids);
            }
        }
        out
    }

    /// Challenges filed against exactly this publication version.
    pub fn challenges_for(&self, publication: &ContentHash) -> Vec<Entry<'_, Challenge>> {
        self.challenges_by_publication
            .get(publication)
            .map(|hs| {
                let mut v: Vec<Entry<'_, Challenge>> = hs
                    .iter()
                    .filter_map(|h| {
                        let i = self.records.get(h)?;
                        match &i.record {
                            AnyRecord::Challenge(c) => Some(Entry {
                                hash: *h,
                                record: c,
                                raw: &i.raw,
                            }),
                            _ => None,
                        }
                    })
                    .collect();
                v.sort_by_key(|e| (e.record.record.filed_at, e.hash));
                v
            })
            .unwrap_or_default()
    }

    /// Responses to a challenge whose author is on the challenged
    /// publication's byline (when that publication is held; otherwise
    /// every response naming the challenge), oldest first.
    pub fn responses_for(&self, challenge: &ContentHash) -> Vec<Entry<'_, Response>> {
        let byline = self
            .challenge(challenge)
            .and_then(|c| self.publication(&c.record.publication.hash))
            .map(|p| p.record.byline.clone());
        self.responses_by_challenge
            .get(challenge)
            .map(|hs| {
                let mut v: Vec<Entry<'_, Response>> = hs
                    .iter()
                    .filter_map(|h| {
                        let i = self.records.get(h)?;
                        match &i.record {
                            AnyRecord::Response(r) => {
                                if let Some(b) = &byline {
                                    if !b.contains(&r.record.author) {
                                        return None;
                                    }
                                }
                                Some(Entry {
                                    hash: *h,
                                    record: r,
                                    raw: &i.raw,
                                })
                            }
                            _ => None,
                        }
                    })
                    .collect();
                v.sort_by_key(|e| (e.record.record.responded_at, e.hash));
                v
            })
            .unwrap_or_default()
    }

    /// Forecasts authored by `identity`, oldest first.
    pub fn forecasts_by(&self, identity: &IdentityId) -> Vec<Entry<'_, Forecast>> {
        self.forecasts_by_author
            .get(identity)
            .map(|hs| {
                let mut v: Vec<Entry<'_, Forecast>> = hs
                    .iter()
                    .filter_map(|h| {
                        let i = self.records.get(h)?;
                        match &i.record {
                            AnyRecord::Forecast(f) => Some(Entry {
                                hash: *h,
                                record: f,
                                raw: &i.raw,
                            }),
                            _ => None,
                        }
                    })
                    .collect();
                v.sort_by_key(|e| (e.record.record.made_at, e.hash));
                v
            })
            .unwrap_or_default()
    }

    /// The resolution of a forecast by its expected resolver: the
    /// earliest by `resolved_at` when several exist. `None` when the
    /// forecast is not held or nothing valid resolves it.
    pub fn resolution_for(&self, forecast: &ContentHash) -> Option<Entry<'_, ForecastResolution>> {
        let f = self.forecast(forecast)?;
        let expected = expected_resolver(&f.record);
        self.resolutions_by_forecast
            .get(forecast)?
            .iter()
            .filter_map(|h| {
                let i = self.records.get(h)?;
                match &i.record {
                    AnyRecord::ForecastResolution(r) if r.record.resolver == expected => {
                        Some(Entry {
                            hash: *h,
                            record: r,
                            raw: &i.raw,
                        })
                    }
                    _ => None,
                }
            })
            .min_by_key(|e| (e.record.record.resolved_at, e.hash))
    }

    /// Every held publication citing `target` (a publication record, an
    /// asset, or an archived copy of a URL), oldest first: the citation
    /// graph, "how others covered this". A map, not a recommendation.
    pub fn coverage(&self, target: &ContentHash) -> Vec<Entry<'_, Publication>> {
        self.citing
            .get(target)
            .map(|hs| {
                let mut v: Vec<Entry<'_, Publication>> = hs
                    .iter()
                    .filter_map(|h| self.entry_publication(h))
                    .collect();
                v.sort_by_key(|e| (e.record.record.published_at, e.hash));
                v
            })
            .unwrap_or_default()
    }

    /// A byline's track record. See [`TrackRecord`] for what each count
    /// means.
    pub fn track_record(&self, identity: &IdentityId) -> TrackRecord {
        let mut tr = TrackRecord {
            identity: *identity,
            publications: 0,
            corrections: 0,
            retractions: 0,
            challenges_received: 0,
            challenges_accepted: 0,
            challenges_disputed: 0,
            challenges_acknowledged: 0,
            challenges_unanswered: 0,
            forecasts_made: 0,
            forecasts_resolved_true: 0,
            forecasts_resolved_false: 0,
            forecasts_ambiguous_or_void: 0,
            median_hours_to_correction: None,
            correction_records: Vec::new(),
            challenge_records: Vec::new(),
            forecast_records: Vec::new(),
        };
        let mut hours: Vec<f64> = Vec::new();
        for (hash, i) in &self.records {
            let AnyRecord::Publication(p) = &i.record else {
                continue;
            };
            let p = &p.record;
            match &p.edit {
                None => {
                    if p.byline.contains(identity) {
                        tr.publications += 1;
                    }
                }
                Some(e) if p.author == *identity => {
                    match e.reason {
                        EditReason::Correction => tr.corrections += 1,
                        EditReason::Retraction => tr.retractions += 1,
                        _ => continue,
                    }
                    tr.correction_records.push(*hash);
                    if let Some(prev) = self.publication(&e.previous.hash) {
                        let ms = p.published_at.saturating_sub(prev.record.published_at);
                        hours.push(ms as f64 / 3_600_000.0);
                    }
                }
                Some(_) => {}
            }
            if p.byline.contains(identity) {
                for c in self.challenges_for(hash) {
                    tr.challenges_received += 1;
                    tr.challenge_records.push(c.hash);
                    let latest = self.responses_for(&c.hash).into_iter().last();
                    match latest.map(|r| &r.record.record.disposition) {
                        Some(Disposition::Accepted { .. }) => tr.challenges_accepted += 1,
                        Some(Disposition::Disputed { .. }) => tr.challenges_disputed += 1,
                        Some(Disposition::Acknowledged) => tr.challenges_acknowledged += 1,
                        None => tr.challenges_unanswered += 1,
                    }
                }
            }
        }
        for f in self.forecasts_by(identity) {
            tr.forecasts_made += 1;
            tr.forecast_records.push(f.hash);
            match self
                .resolution_for(&f.hash)
                .map(|r| r.record.record.outcome)
            {
                Some(Outcome::True) => tr.forecasts_resolved_true += 1,
                Some(Outcome::False) => tr.forecasts_resolved_false += 1,
                Some(Outcome::Ambiguous) | Some(Outcome::Void) => {
                    tr.forecasts_ambiguous_or_void += 1
                }
                None => {}
            }
        }
        tr.median_hours_to_correction = median(&mut hours);
        tr
    }
}

fn median(xs: &mut [f64]) -> Option<f64> {
    if xs.is_empty() {
        return None;
    }
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = xs.len();
    Some(if n % 2 == 1 {
        xs[n / 2]
    } else {
        (xs[n / 2 - 1] + xs[n / 2]) / 2.0
    })
}

fn io_err(path: &Path, e: std::io::Error) -> PublishError {
    PublishError::Storage(daylight_storage::StorageError::Io {
        path: path.to_path_buf(),
        source: e,
    })
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).map_err(|e| io_err(&tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| io_err(path, e))
}

impl crate::capture::ChainEvidence for RecordIndex {
    fn successors(&self, hash: &ContentHash) -> Vec<(ContentHash, IdentityId)> {
        self.children_of(hash)
            .into_iter()
            .map(|e| (e.hash, e.record.record.author))
            .collect()
    }

    fn witnesses(&self, hash: &ContentHash) -> Vec<WitnessReceipt> {
        self.witnesses_by_subject
            .get(hash)
            .into_iter()
            .flatten()
            .filter_map(|h| match self.records.get(h).map(|i| &i.record) {
                Some(AnyRecord::WitnessReceipt(w)) => Some(w.record.clone()),
                _ => None,
            })
            .collect()
    }
}

#[async_trait]
impl IdentityResolver for RecordIndex {
    async fn resolve(&self, id: &IdentityId) -> Option<SignedRecord<IdentityDocument>> {
        let hash = self.identities.get(id)?;
        match self.records.get(hash).map(|i| &i.record) {
            Some(AnyRecord::IdentityDocument(d)) => Some(d.clone()),
            _ => None,
        }
    }
}
