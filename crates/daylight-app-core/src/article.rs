//! The article surface: fetch + verify + everything the evidence panel
//! shows, the bundle export, and the tip intent.

use std::collections::BTreeSet;

use daylight_identity::IdentityRef;
use daylight_protocol::{
    CitationKind, CitationTarget, ContentHash, ContentRef, EditReason, IdentityId, IdentityKind,
    MediaRole, PublicationKind,
};
use daylight_publish::bundle::export_bundle;
use daylight_publish::{fetch, history, latest_version, Fetched};
use daylight_score::{IdentityEvidence, VerificationReport};
use daylight_trust::identity_evidence;

use crate::diff::diff_lines;
use crate::error::{io_err, CoreError, Result};
use crate::provenance::count;
use crate::views::{score_view, TrustCtx};
use crate::wire::{
    ArticleView, CitationResolution, CitationView, CoverageCiter, CoverageEntry, CoverageSource,
    ExportedBundle, MediaView, PillarFact, PublicationView, ResponseSummary, TipIntent, TipReceipt,
    TipRecipient, TipTarget, VersionEntry,
};
use crate::{AppCore, Platform, Storage};

/// The x402 payment intent a payer executes for a tip. Nothing here moves
/// money; the platform fee is hardcoded 0 and there is no field for one.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct X402Intent {
    /// Article ref.
    pub article_ref: String,
    /// Amount, USD.
    pub amount_usd: f64,
    /// Settlement asset.
    pub asset: String,
    /// Recipients with their shares.
    pub recipients: Vec<TipRecipient>,
    /// Always 0.
    pub platform_fee_bps: u32,
}

impl AppCore {
    /// Run the verifier over a fetched publication with this core's trust
    /// snapshot as identity evidence and the index as identity resolver.
    /// Cited publications' authors are resolved first so a signed primary
    /// source by an institution is reported at direct-primary strength.
    pub(crate) async fn verify_fetched(
        &self,
        fetched: &Fetched,
        ctx: &TrustCtx,
        named_sources: &[IdentityId],
    ) -> Result<(VerificationReport, IdentityEvidence)> {
        let p = &fetched.record.record;
        for c in &p.citations {
            if let CitationTarget::Publication { content } = &c.target {
                if let Ok(t) = fetch(&*self.inner.store, content).await {
                    let _ = self.resolve_identity(&t.record.record.author).await;
                }
            }
        }
        let reporter = ctx.stack(p.author);
        let sources: Vec<_> = named_sources.iter().map(|s| ctx.stack(*s)).collect();
        let evidence = identity_evidence(&reporter, &sources);
        let records = self.inner.records.read().await;
        let apple = self.apple_verifier().await;
        let revocations = self.inner.revocations.read().await;
        let vctx = daylight_publish::VerifyContext {
            apple: Some(&*apple),
            revocations: Some(&revocations),
            chain: Some(&records.index),
            now: self.now(),
        };
        let report = daylight_publish::verify_full(
            &*self.inner.store,
            fetched,
            crate::c2pa_verifier(),
            evidence.clone(),
            Some(&records.index),
            &vctx,
        )
        .await?;
        Ok((report, evidence))
    }

    /// Fetch + verify a publication and everything the evidence panel
    /// shows. `r#ref` may be any version's hash: the publication shown is
    /// that version; `versions` walks from the newest head so a
    /// correction published later is always visible.
    pub async fn get_article(&self, reference: String) -> Result<ArticleView> {
        let r = self.parse_ref(&reference).await?;
        let fetched = fetch(&*self.inner.store, &r).await?;
        let head = latest_version(&*self.inner.store, &r).await?;
        let chain = history(&*self.inner.store, &head).await?;
        // Every version this device fetched is cached in the index.
        for v in &chain {
            let _ = self
                .ingest(
                    &serde_json::to_vec(&v.raw)?,
                    v.content.address.as_ref().map(|a| a.0.as_str()),
                )
                .await;
        }
        let p = &fetched.record.record;
        let ctx = self.trust_ctx(&p.byline).await;
        let (report, _) = self.verify_fetched(&fetched, &ctx, &[]).await?;
        let score = daylight_score::compute(&report);

        let version_hashes: BTreeSet<ContentHash> = chain.iter().map(|v| v.content.hash).collect();

        let mut byline_stack = Vec::with_capacity(p.byline.len());
        for b in &p.byline {
            byline_stack.push(self.byline_stack(&ctx, *b).await);
        }
        let track_record = self.track_record_view(&p.byline).await;

        let (challenge_hashes, forecast_hashes) = {
            let records = self.inner.records.read().await;
            let mut ch = Vec::new();
            for h in &version_hashes {
                ch.extend(records.index.challenges_for(h).into_iter().map(|c| c.hash));
            }
            let mut fc = Vec::new();
            let mut seen = BTreeSet::new();
            for b in &p.byline {
                for f in records.index.forecasts_by(b) {
                    let on_thread = f
                        .record
                        .record
                        .publication
                        .as_ref()
                        .map(|c| version_hashes.contains(&c.hash))
                        .unwrap_or(false);
                    if on_thread && seen.insert(f.hash) {
                        fc.push(f.hash);
                    }
                }
            }
            (ch, fc)
        };
        let mut challenges = Vec::with_capacity(challenge_hashes.len());
        for h in challenge_hashes {
            if let Some(v) = self.challenge_view(h).await {
                challenges.push(v);
            }
        }
        challenges.sort_by_key(|c| (c.filed_at, c.reference.clone()));
        let responses: Vec<ResponseSummary> = challenges
            .iter()
            .filter_map(|c| {
                c.response.as_ref().map(|r| ResponseSummary {
                    reference: r.reference.clone(),
                    challenge_ref: c.reference.clone(),
                    author: r.author.clone(),
                    responded_at: r.responded_at,
                })
            })
            .collect();
        let mut forecasts = Vec::with_capacity(forecast_hashes.len());
        for h in forecast_hashes {
            if let Some(v) = self.forecast_view(h).await {
                forecasts.push(v);
            }
        }

        let citations = self.citation_views(&fetched, &report).await;
        let coverage = self.coverage_for(&fetched, &version_hashes).await;
        let versions = self.version_entries(&chain, &ctx, &head).await;
        let pillar_facts = pillar_facts(&fetched, &report, &ctx);

        let tip = self.tip_target(&head).await;
        let verified_offline = matches!(
            self.inner.config.storage,
            Storage::DevFs | Storage::DevFsAt(_)
        );

        Ok(ArticleView {
            publication: publication_view(
                &fetched,
                version_number(&chain, &fetched.content.hash),
                &report,
            ),
            versions,
            score: score_view(score),
            pillar_facts,
            byline_stack,
            track_record,
            challenges,
            responses,
            coverage,
            citations,
            forecasts,
            tip,
            verified_offline,
        })
    }

    async fn version_entries(
        &self,
        chain: &[Fetched],
        ctx: &TrustCtx,
        head: &Fetched,
    ) -> Vec<VersionEntry> {
        let n = chain.len();
        let mut out = Vec::with_capacity(n);
        let records = self.inner.records.read().await;
        for (i, v) in chain.iter().enumerate() {
            let p = &v.record.record;
            let prev = chain.get(i + 1);
            let (diff, link_intact) = match (prev, &p.edit) {
                (Some(prev_f), Some(e)) => {
                    let pp = &prev_f.record.record;
                    let intact = e.previous.hash == prev_f.content.hash
                        && (pp.byline.contains(&p.author) || p.byline.contains(&pp.author));
                    (diff_lines(pp.body.text(), p.body.text()), intact)
                }
                (None, Some(_)) => (Vec::new(), false),
                (_, None) => (Vec::new(), true),
            };
            out.push(VersionEntry {
                reference: v.content.hash.to_hex(),
                version: (n - i) as u32,
                author: ctx.display_name(&p.author),
                published_at: p.published_at,
                reason: p.edit.as_ref().map(|e| reason_name(e.reason).to_string()),
                note: p.edit.as_ref().map(|e| e.note.clone()),
                diff,
                link_intact,
                parent_ref: p.edit.as_ref().map(|e| e.previous.hash.to_hex()),
                branch: false,
                forked: false,
                witnessed_at: None,
                witness_count: 0,
                time_conflict: false,
                reference_events: crate::provenance::reference_events(
                    p,
                    prev.map(|f| &f.record.record),
                ),
            });
        }
        // Branches: versions of this thread held locally that are not on
        // the line to the newest version (§A7.5). Shown, never hidden.
        let on_line: BTreeSet<String> = out.iter().map(|v| v.reference.clone()).collect();
        let _ = head;
        let root = chain.last().map(|f| f.content.hash);
        if let Some(root) = root {
            for e in records.index.versions_of(&root) {
                let hex = e.hash.to_hex();
                if on_line.contains(&hex) {
                    continue;
                }
                let p = &e.record.record;
                let prev = p
                    .edit
                    .as_ref()
                    .and_then(|ed| records.index.publication(&ed.previous.hash));
                out.push(VersionEntry {
                    reference: hex,
                    version: 0,
                    author: ctx.display_name(&p.author),
                    published_at: p.published_at,
                    reason: p.edit.as_ref().map(|e| reason_name(e.reason).to_string()),
                    note: p.edit.as_ref().map(|e| e.note.clone()),
                    diff: prev
                        .map(|pp| diff_lines(pp.record.body.text(), p.body.text()))
                        .unwrap_or_default(),
                    link_intact: prev.is_some_and(|pp| {
                        pp.record.byline.contains(&p.author) || p.byline.contains(&pp.record.author)
                    }),
                    parent_ref: p.edit.as_ref().map(|e| e.previous.hash.to_hex()),
                    branch: true,
                    forked: false,
                    witnessed_at: None,
                    witness_count: 0,
                    time_conflict: false,
                    reference_events: crate::provenance::reference_events(
                        p,
                        prev.map(|pp| &pp.record),
                    ),
                });
            }
        }
        // Witnesses and forks, from the index.
        for v in out.iter_mut() {
            let Ok(hash) = ContentHash::from_hex(&v.reference) else {
                continue;
            };
            let receipts = records.index.witness_receipts(&hash);
            v.witness_count = receipts.len() as u32;
            v.witnessed_at = receipts.first().map(|r| r.record.record.first_seen_at);
            if let Some(p) = records.index.publication(&hash) {
                let all: Vec<_> = receipts.iter().map(|r| r.record.record.clone()).collect();
                v.time_conflict = daylight_publish::capture::claimed_time_conflict(&p.record, &all);
                if let Some(parent) = p.record.edit.as_ref().map(|e| e.previous.hash) {
                    if let Some(pp) = records.index.publication(&parent) {
                        let byline_children = records
                            .index
                            .children_of(&parent)
                            .iter()
                            .filter(|c| pp.record.byline.contains(&c.record.record.author))
                            .count();
                        v.forked = byline_children >= 2;
                    }
                }
            }
        }
        out
    }

    async fn citation_views(
        &self,
        fetched: &Fetched,
        report: &VerificationReport,
    ) -> Vec<CitationView> {
        let p = &fetched.record.record;
        let mut out = Vec::with_capacity(p.citations.len());
        for (i, c) in p.citations.iter().enumerate() {
            let check = report.citations.get(i);
            let resolution = match &c.target {
                CitationTarget::Publication { content } => {
                    match fetch(&*self.inner.store, content).await {
                        Ok(t) => {
                            let tp = &t.record.record;
                            let publisher = self.resolve_identity(&tp.author).await;
                            let institution = publisher
                                .as_ref()
                                .map(|d| d.record.kind == IdentityKind::Institution)
                                .unwrap_or(false);
                            if institution
                                && matches!(tp.kind, PublicationKind::PrimarySource { .. })
                            {
                                CitationResolution::SignedPrimary {
                                    reference: content.hash.to_hex(),
                                    publisher: publisher
                                        .map(|d| d.record.display_name)
                                        .unwrap_or_default(),
                                    publisher_four_words: IdentityRef::for_id(tp.author)
                                        .four_word_address,
                                    title: tp.title.clone(),
                                }
                            } else {
                                let mut names = Vec::new();
                                for b in &tp.byline {
                                    names.push(self.display_name(b).await);
                                }
                                CitationResolution::SignedPublication {
                                    reference: content.hash.to_hex(),
                                    title: tp.title.clone(),
                                    byline: names.join(", "),
                                }
                            }
                        }
                        Err(_) => CitationResolution::SignedPublication {
                            reference: content.hash.to_hex(),
                            title: String::new(),
                            byline: String::new(),
                        },
                    }
                }
                CitationTarget::Asset { content, mime } => CitationResolution::AssetHash {
                    reference: content.hash.to_hex(),
                    mime: mime.clone(),
                },
                CitationTarget::Url { url, archived } => match archived {
                    Some(a) => CitationResolution::ArchivedHash {
                        url: url.clone(),
                        reference: a.hash.to_hex(),
                    },
                    None => CitationResolution::UrlOnly { url: url.clone() },
                },
            };
            out.push(CitationView {
                index: i as u32,
                claim: c.claim.clone(),
                kind: citation_kind_name(check.map(|k| k.kind).unwrap_or(c.kind)).to_string(),
                resolution,
                resolved: check.and_then(|k| k.target_resolved),
                self_citation: check.map(|k| k.self_citation).unwrap_or(false),
            });
        }
        out
    }

    /// Coverage: for each Daylight publication this one cites, every
    /// other held publication citing the same record. A map, not a
    /// recommendation.
    async fn coverage_for(
        &self,
        fetched: &Fetched,
        own_versions: &BTreeSet<ContentHash>,
    ) -> Vec<CoverageEntry> {
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        for c in &fetched.record.record.citations {
            let CitationTarget::Publication { content } = &c.target else {
                continue;
            };
            if !seen.insert(content.hash) {
                continue;
            }
            let Ok(target) = fetch(&*self.inner.store, content).await else {
                continue;
            };
            let _ = self
                .ingest(
                    &serde_json::to_vec(&target.raw).unwrap_or_default(),
                    content.address.as_ref().map(|a| a.0.as_str()),
                )
                .await;
            let tp = &target.record.record;
            let publisher = self.display_name(&tp.author).await;
            let citers: Vec<(ContentHash, Vec<IdentityId>, String)> = {
                let records = self.inner.records.read().await;
                records
                    .index
                    .coverage(&content.hash)
                    .into_iter()
                    .filter(|e| !own_versions.contains(&e.hash))
                    .map(|e| {
                        (
                            e.hash,
                            e.record.record.byline.clone(),
                            e.record.record.title.clone(),
                        )
                    })
                    .collect()
            };
            let mut cited_by = Vec::with_capacity(citers.len());
            for (hash, byline, title) in citers {
                let ctx = self.trust_ctx(&byline).await;
                let mut names = Vec::new();
                for b in &byline {
                    names.push(ctx.display_name(b));
                }
                cited_by.push(CoverageCiter {
                    reference: hash.to_hex(),
                    title,
                    byline: names.join(", "),
                    outlet: crate::feed::stack_outlet(&ctx, &byline),
                    href: Some(format!("/article/{}", hash.to_hex())),
                });
            }
            out.push(CoverageEntry {
                primary_source: CoverageSource {
                    reference: content.hash.to_hex(),
                    title: tp.title.clone(),
                    publisher,
                    href: Some(format!("/article/{}", content.hash.to_hex())),
                },
                cited_by,
            });
        }
        out
    }

    async fn tip_target(&self, head: &Fetched) -> TipTarget {
        let p = &head.record.record;
        let n = p.byline.len().max(1) as u32;
        let mut recipients = Vec::with_capacity(p.byline.len());
        for (i, b) in p.byline.iter().enumerate() {
            let share = p
                .tip_split
                .as_ref()
                .and_then(|s| s.shares_bps.get(i).copied())
                .unwrap_or(10_000 / n);
            recipients.push(TipRecipient {
                identity_id: b.to_hex(),
                display_name: self.display_name(b).await,
                // SEAM: identity documents carry no wallet address yet
                // (row S-25); the shell shows "no wallet published" and
                // the intent cannot execute until one exists.
                wallet: String::new(),
                share_bps: share,
            });
        }
        TipTarget {
            article_ref: head.content.hash.to_hex(),
            recipients,
        }
    }

    /// Export a publication bundle (records + referenced hashes) as one
    /// file under `<data_dir>/exports/`, including every held challenge,
    /// response and identity document that concerns it.
    pub async fn export_bundle(&self, reference: String) -> Result<ExportedBundle> {
        let root = self.parse_ref(&reference).await?;
        let head = latest_version(&*self.inner.store, &root).await?;
        let chain = history(&*self.inner.store, &head).await?;
        let mut extra: Vec<ContentRef> = Vec::new();
        {
            let records = self.inner.records.read().await;
            let mut ids: BTreeSet<IdentityId> = BTreeSet::new();
            for v in &chain {
                ids.extend(v.record.record.byline.iter().copied());
                for c in records.index.challenges_for(&v.content.hash) {
                    extra.push(ContentRef::local(c.hash));
                    ids.insert(c.record.record.challenger);
                    for r in records.index.responses_for(&c.hash) {
                        extra.push(ContentRef::local(r.hash));
                    }
                }
            }
            for id in ids {
                if let Some(d) = records.index.identity_document(&id) {
                    extra.push(ContentRef::local(d.hash));
                }
            }
        }
        let mut resolved = Vec::with_capacity(extra.len());
        for e in extra {
            resolved.push(self.resolve_ref(&e.hash).await);
        }
        // Only records that are actually on the store can travel; a
        // record held in the index but never stored (none today) would
        // otherwise abort the export.
        let mut kept = Vec::new();
        for r in resolved {
            if daylight_storage::fetch_verified(&*self.inner.store, &r)
                .await
                .is_ok()
            {
                kept.push(r);
            }
        }
        let bundle = export_bundle(&*self.inner.store, &root, &kept).await?;
        let bytes = bundle.to_json()?;
        let dir = self.data_dir().join("exports");
        std::fs::create_dir_all(&dir).map_err(|e| io_err(&dir, e))?;
        let file_name = format!("{}.daylight.json", root.hash.to_hex());
        let path = dir.join(&file_name);
        std::fs::write(&path, &bytes).map_err(|e| io_err(&path, e))?;
        Ok(ExportedBundle {
            file_name: path.display().to_string(),
            bytes: bytes.len() as u64,
            hash: ContentHash::of(&bytes).to_hex(),
        })
    }

    /// Save the plain-text record of a story ([`crate::plain_record::render`])
    /// as `<data_dir>/exports/<hex>.daylight.txt`, beside the offline copy,
    /// so a person or an agent can read what was checked without the app.
    pub async fn save_plain_record(&self, reference: String) -> Result<ExportedBundle> {
        let root = self.parse_ref(&reference).await?;
        let view = self.get_article(reference).await?;
        let bytes = crate::plain_record::render(&view, self.now()).into_bytes();
        let dir = self.data_dir().join("exports");
        std::fs::create_dir_all(&dir).map_err(|e| io_err(&dir, e))?;
        let file_name =
            crate::plain_record::file_name(&view.publication.title, &root.hash.to_hex());
        let path = dir.join(&file_name);
        std::fs::write(&path, &bytes).map_err(|e| io_err(&path, e))?;
        Ok(ExportedBundle {
            file_name: path.display().to_string(),
            bytes: bytes.len() as u64,
            hash: ContentHash::of(&bytes).to_hex(),
        })
    }

    /// The x402 intent for a tip: recipients, shares, asset, 0% fee.
    pub async fn tip_intent(&self, intent: &TipIntent) -> Result<X402Intent> {
        if !(intent.amount_usd.is_finite() && intent.amount_usd > 0.0) {
            return Err(CoreError::Invalid("tip amount must be positive".into()));
        }
        let r = self.parse_ref(&intent.article_ref).await?;
        let head = latest_version(&*self.inner.store, &r).await?;
        let target = self.tip_target(&head).await;
        Ok(X402Intent {
            article_ref: target.article_ref,
            amount_usd: intent.amount_usd,
            asset: daylight_protocol::BOND_ASSET_USDC.to_string(),
            recipients: target.recipients,
            // Hardcoded. On the Do-Not-Touch list.
            platform_fee_bps: 0,
        })
    }

    /// Tip the byline via x402/USDC at 0%; on iOS return the external URL.
    ///
    /// // SEAM: returns the intent's receipt shape and executes nothing
    /// (row S-25); `settlement` stays empty until an x402 client + USDC on
    /// Base is wired in F-5.
    pub async fn tip(&self, intent: TipIntent) -> Result<TipReceipt> {
        let x402 = self.tip_intent(&intent).await?;
        let external_url = match self.inner.config.platform {
            Platform::Ios => Some(match &self.inner.config.tip_external_base {
                Some(base) => format!(
                    "{}/{}?amount_usd={}",
                    base.trim_end_matches('/'),
                    x402.article_ref,
                    x402.amount_usd
                ),
                None => {
                    return Err(CoreError::Unsupported(
                        "tipping on iOS opens an external link and none is configured".into(),
                    ))
                }
            }),
            Platform::Desktop | Platform::Android => None,
        };
        Ok(TipReceipt {
            settlement: None,
            external_url,
            amount_usd: x402.amount_usd,
            platform_fee_bps: 0,
        })
    }
}

fn version_number(chain: &[Fetched], hash: &ContentHash) -> u32 {
    let n = chain.len();
    chain
        .iter()
        .position(|v| v.content.hash == *hash)
        .map(|i| (n - i) as u32)
        .unwrap_or(1)
}

/// `EditReason` in snake_case.
pub fn reason_name(r: EditReason) -> &'static str {
    match r {
        EditReason::Correction => "correction",
        EditReason::Update => "update",
        EditReason::Retraction => "retraction",
        EditReason::Rollback => "rollback",
        EditReason::Style => "style",
    }
}

/// `CitationKind` in snake_case.
pub fn citation_kind_name(k: CitationKind) -> &'static str {
    match k {
        CitationKind::DirectPrimary => "direct_primary",
        CitationKind::Archival => "archival",
        CitationKind::Secondary => "secondary",
        CitationKind::QuoteAttribution => "quote_attribution",
        CitationKind::DataSource => "data_source",
    }
}

/// `MediaRole` in snake_case.
pub fn role_name(r: MediaRole) -> &'static str {
    match r {
        MediaRole::Primary => "primary",
        MediaRole::Supporting => "supporting",
        MediaRole::Archival => "archival",
        MediaRole::Illustrative => "illustrative",
    }
}

pub(crate) fn publication_view(
    fetched: &Fetched,
    version: u32,
    report: &VerificationReport,
) -> PublicationView {
    let p = &fetched.record.record;
    let (kind, document_type, official_reference) = match &p.kind {
        PublicationKind::Article => ("article", None, None),
        PublicationKind::PrimarySource {
            document_type,
            official_reference,
        } => (
            "primary_source",
            Some(document_type.clone()),
            official_reference.clone(),
        ),
    };
    PublicationView {
        reference: fetched.content.hash.to_hex(),
        version,
        kind: kind.to_string(),
        document_type,
        official_reference,
        title: p.title.clone(),
        summary: p.summary.clone(),
        body: p.body.text().to_string(),
        language: p.language.0.clone(),
        published_at: p.published_at,
        author: p.author.to_hex(),
        byline_ids: p.byline.iter().map(|b| b.to_hex()).collect(),
        media: p
            .media
            .iter()
            .enumerate()
            .map(|(i, m)| MediaView {
                reference: m.content.hash.to_hex(),
                mime: m.mime.clone(),
                bytes: m.bytes,
                role: role_name(m.role).to_string(),
                caption: m.caption.clone(),
                manifest: match report.media.get(i) {
                    Some(c) if !c.manifest_present => "none",
                    Some(c) => match c.manifest_verified {
                        Some(true) => "verified",
                        Some(false) => "failed",
                        None => "present",
                    },
                    None if m.c2pa_manifest.is_some() => "present",
                    None => "none",
                }
                .to_string(),
                tier: report
                    .media
                    .get(i)
                    .filter(|c| c.capture_verified())
                    .and_then(|c| c.capture_tier)
                    .map(|t| crate::provenance::tier_name(t).to_string()),
                reference_pair: m.reference.as_ref().map(crate::provenance::reference_view),
                apple: report
                    .media
                    .get(i)
                    .and_then(|c| c.apple.as_ref())
                    .map(crate::provenance::apple_view),
                attested_by: m.attestation.as_ref().map(|_| p.author.to_hex()),
                signed_by: None,
                src: None,
            })
            .collect(),
        kicker: None,
    }
}

/// The identity-check names readers see, in stack order. Same words as
/// `ATTESTATION_LAYERS` in `packages/ui/src/types.ts` (a test keeps them
/// equal).
pub(crate) const LAYER_LABELS: [&str; 5] = [
    "Domain verified",
    "Cross-platform link",
    "Press credential",
    "Outlet endorsement",
    "Peer endorsements",
];

/// One sentence per pillar stating what is known, in plain words
/// (`docs/PLAIN_WORDS.md`). `FixtureBackend.ts` `factsFor` says the same.
pub(crate) fn pillar_facts(
    fetched: &Fetched,
    r: &VerificationReport,
    ctx: &TrustCtx,
) -> Vec<PillarFact> {
    let p = &fetched.record.record;
    let evidentiary: Vec<_> = r
        .media
        .iter()
        .filter(|m| m.role != MediaRole::Illustrative)
        .collect();
    let signed = evidentiary.iter().filter(|m| m.capture_verified()).count();
    let present = evidentiary.iter().filter(|m| m.manifest_present).count();
    let stack = ctx.stack(p.author);
    let layers: Vec<&str> = stack
        .layers
        .iter()
        .filter(|l| l.strength > 0.0)
        .map(|l| LAYER_LABELS[l.layer as usize])
        .collect();
    let corrections = r
        .edits
        .iter()
        .filter(|e| e.reason == EditReason::Correction)
        .count();
    let broken = r.edits.iter().filter(|e| !e.link_intact).count();
    let claims = (r.body_words / daylight_score::constants::WORDS_PER_CLAIM_PROXY).max(1);
    let resolved = r
        .citations
        .iter()
        .filter(|c| c.target_resolved == Some(true))
        .count();
    let unchecked = r
        .citations
        .iter()
        .filter(|c| c.target_resolved.is_none())
        .count();
    let self_cites = r.citations.iter().filter(|c| c.self_citation).count();
    let primary = r
        .citations
        .iter()
        .filter(|c| c.kind == CitationKind::DirectPrimary)
        .count();
    vec![
        PillarFact {
            pillar: "capture".into(),
            fact: if evidentiary.is_empty() {
                "Capture: no photos or video are offered as evidence. This link stays unlit, which does not count against the story."
                    .to_string()
            } else {
                format!(
                    "Capture: {signed} of {} offered as evidence {} signed when taken, with a signature that checks out. {present} of them {} a record of how {} made.",
                    count(evidentiary.len() as u64, "photo or video", "photos and videos"),
                    if signed == 1 { "was" } else { "were" },
                    if present == 1 { "carries" } else { "carry" },
                    if present == 1 { "it was" } else { "they were" },
                )
            },
            details: Some(
                p.media
                    .iter()
                    .zip(r.media.iter())
                    .map(|(m, c)| {
                        let mut line = format!(
                            "{} · {} · {}",
                            m.mime,
                            role_name(m.role),
                            match (c.manifest_present, c.manifest_verified) {
                                (false, _) => "no record of how it was made",
                                (true, Some(true)) => "its record checks out",
                                (true, Some(false)) => "its record does not match the file",
                                (true, None) => "has a record, not checked here",
                            }
                        );
                        if let (true, Some(t)) = (c.capture_verified(), c.capture_tier) {
                            line.push_str(" · ");
                            line.push_str(crate::provenance::tier_label(t));
                        }
                        if let Some(a) = &c.apple {
                            line.push_str(" · ");
                            line.push_str(&crate::provenance::apple_view(a).label);
                        }
                        line
                    })
                    .collect(),
            ),
        },
        PillarFact {
            pillar: "storage".into(),
            fact: format!(
                "Storage: found {} of {} at a permanent address that matches the exact contents.",
                r.refs_resolved,
                count(r.refs_total as u64, "file", "files"),
            ),
            details: None,
        },
        PillarFact {
            pillar: "identity".into(),
            fact: if layers.is_empty() {
                "Identity: no identity checks on the byline yet. Named sources are not part of the story's record."
                    .to_string()
            } else {
                format!(
                    "Identity: {} on the byline ({}). Anonymous sources do not lower this link.",
                    count(layers.len() as u64, "identity check", "identity checks"),
                    layers.join(", ")
                )
            },
            details: None,
        },
        PillarFact {
            pillar: "edits".into(),
            fact: format!(
                "Edits: {}, {}. {}",
                count(
                    r.edits.len() as u64 + 1,
                    "public version",
                    "public versions"
                ),
                count(corrections as u64, "correction", "corrections"),
                if broken == 0 {
                    "Every change is signed and points to the version before it.".to_string()
                } else {
                    format!(
                        "{} not signed or {} not point to the version before {}.",
                        count(broken as u64, "change is", "changes are"),
                        if broken == 1 { "does" } else { "do" },
                        if broken == 1 { "it" } else { "them" },
                    )
                }
            ),
            details: crate::provenance::edit_signal_details(&r.edit_signals),
        },
        PillarFact {
            pillar: "citations".into(),
            fact: if r.citations.is_empty() {
                "Citations: none in this story.".to_string()
            } else {
                format!(
                    "Citations: {} for about {} ({resolved} found, {unchecked} not checked, {}{}). Until claims are marked in the text, one claim is counted per {} words.",
                    count(r.citations.len() as u64, "citation", "citations"),
                    count(claims as u64, "claim", "claims"),
                    count(primary as u64, "signed original source", "signed original sources"),
                    if self_cites > 0 { format!(", {self_cites} to the byline's own work") } else { String::new() },
                    daylight_score::constants::WORDS_PER_CLAIM_PROXY
                )
            },
            details: None,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::LAYER_LABELS;

    /// The device and the browser name the identity checks the same way.
    #[test]
    fn layer_labels_match_the_ui_package() {
        let ts = include_str!("../../../packages/ui/src/types.ts");
        for (i, label) in LAYER_LABELS.iter().enumerate() {
            let needle = format!("label: \"{label}\", index: {i} }}");
            assert!(
                ts.contains(&needle),
                "packages/ui ATTESTATION_LAYERS lacks {needle}"
            );
        }
    }
}
