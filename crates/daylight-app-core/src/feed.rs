//! The feed: every admitted publication, evidence-ranked by default
//! (owner decision, 2026-09-13). Subscriptions are an
//! optional "Following" lens, not an admission gate — following an
//! identity, outlet, or topic never boosts its rank; the Daylight Score
//! is the only sort key. Filters are the reader's and run client-side;
//! this returns facts.

use std::collections::{BTreeMap, BTreeSet};

use daylight_protocol::{ContentHash, IdentityId, PublicationKind};
use daylight_publish::signed::RecordKind;

use crate::error::{CoreError, Result};
use crate::views::{score_view, LAYER_NAMES};
use crate::wire::{AddSubscriptionInput, FeedByline, FeedItem, FeedPage, Score, Subscription};
use crate::{parse_identity, AppCore};

impl AppCore {
    /// Every admitted publication, evidence-ranked (default) or newest
    /// first, per `sort` (`"evidence"` | `"newest"`; anything else,
    /// including `None`, is `"evidence"`). Admission has no gate: every
    /// held thread head is in, whether or not its byline, outlet, or a
    /// topic is followed — `via` is informational only (which
    /// subscription would surface it in a "Following" view), never a
    /// filter and never a rank boost. The sample set seeds itself here
    /// the first time the store is empty (`sample`).
    ///
    /// // SEAM: `rss` subscriptions are stored and listed but never
    /// fetched — the core has no web fetcher (row S-32); they surface
    /// nothing until F-5 wires one.
    pub async fn open_feed(&self, sort: Option<String>) -> Result<FeedPage> {
        self.seed_sample_publications().await?;
        let (subscriptions, block_list, sample_publications, sample_removed) = {
            let st = self.inner.state.read().await;
            (
                st.subscriptions.clone(),
                st.block_lists.clone(),
                st.sample_publications.clone(),
                st.sample_removed,
            )
        };
        let me = self.identity_id().await;

        // Which identities each subscription follows.
        let mut followed: BTreeMap<IdentityId, String> = BTreeMap::new();
        let mut topics: Vec<String> = Vec::new();
        for s in &subscriptions {
            match s.kind.as_str() {
                "identity" | "outlet" => {
                    if let Ok(id) = IdentityId::from_hex(&s.target) {
                        followed.entry(id).or_insert_with(|| s.kind.clone());
                    }
                }
                "topic" => topics.push(s.target.to_lowercase()),
                _ => {}
            }
        }
        // An outlet subscription also follows the reporters it endorses.
        let outlets: Vec<IdentityId> = followed
            .iter()
            .filter(|(_, k)| k.as_str() == "outlet")
            .map(|(id, _)| *id)
            .collect();
        if !outlets.is_empty() {
            let vault = self.inner.vault.read().await;
            for att in vault.attestations_with_hash() {
                let (h, a) = att;
                if outlets.contains(&a.record.issuer)
                    && matches!(
                        a.record.claim,
                        daylight_protocol::AttestationClaim::OutletEndorsement { .. }
                    )
                    && !vault.is_revoked(&h)
                {
                    followed
                        .entry(a.record.subject)
                        .or_insert_with(|| "outlet".to_string());
                }
            }
        }
        if let Some(me) = me {
            followed.entry(me).or_insert_with(|| "identity".to_string());
        }

        // Thread heads: every publication no held edit continues. No
        // admission gate — a followed byline/outlet/topic only decides
        // `via` (informational, for the "Following" lens); an unremoved
        // sample-tombstone hash is the one thing excluded.
        let heads: Vec<(ContentHash, String)> = {
            let records = self.inner.records.read().await;
            let pubs = records.of_kind(RecordKind::Publication);
            let superseded: BTreeSet<ContentHash> = pubs
                .iter()
                .filter_map(|i| match &i.record {
                    daylight_publish::signed::AnyRecord::Publication(p) => {
                        p.record.edit.as_ref().map(|e| e.previous.hash)
                    }
                    _ => None,
                })
                .collect();
            pubs.iter()
                .filter(|i| !superseded.contains(&i.hash))
                .filter(|i| !sample_removed || !sample_publications.contains(&i.hash.to_hex()))
                .filter_map(|i| {
                    let p = records.index.publication(&i.hash)?;
                    let via = p
                        .record
                        .byline
                        .iter()
                        .find_map(|b| followed.get(b).cloned())
                        .or_else(|| {
                            let hay = format!(
                                "{} {} {}",
                                p.record.title,
                                p.record.summary.clone().unwrap_or_default(),
                                p.record.body.text()
                            )
                            .to_lowercase();
                            topics
                                .iter()
                                .any(|t| !t.is_empty() && hay.contains(t))
                                .then(|| "topic".to_string())
                        })
                        // Admission never depends on `via`; an item that
                        // matches no subscription is still in, marked
                        // "network" so a reader can tell it apart from
                        // something they follow.
                        .unwrap_or_else(|| "network".to_string());
                    Some((i.hash, via))
                })
                .collect()
        };

        let mut items = Vec::with_capacity(heads.len());
        for (hash, via) in heads {
            let r = self.resolve_ref(&hash).await;
            let Ok(fetched) = daylight_publish::fetch(&*self.inner.store, &r).await else {
                continue;
            };
            let p = &fetched.record.record;
            let ctx = self.trust_ctx(&p.byline).await;
            let (report, _) = self.verify_fetched(&fetched, &ctx, &[]).await?;
            let score = daylight_score::compute(&report);
            let mut bylines = Vec::with_capacity(p.byline.len());
            for b in &p.byline {
                let stack = ctx.stack(*b);
                bylines.push(FeedByline {
                    identity_id: b.to_hex(),
                    display_name: ctx.display_name(b),
                    level: stack.level,
                    layers: stack
                        .layers
                        .iter()
                        .filter(|l| l.strength > 0.0)
                        .map(|l| LAYER_NAMES[l.layer as usize].to_string())
                        .collect(),
                    bonded: self.bond_chip(b).await.is_some(),
                });
            }
            let outlet = stack_outlet(&ctx, &p.byline);
            items.push(FeedItem {
                reference: hash.to_hex(),
                title: p.title.clone(),
                summary: p.summary.clone(),
                kind: match p.kind {
                    PublicationKind::Article => "article",
                    PublicationKind::PrimarySource { .. } => "primary_source",
                }
                .to_string(),
                bylines,
                outlet,
                published_at: p.published_at,
                score: score_view(score),
                language: p.language.0.clone(),
                via,
                words: p.body.text().split_whitespace().count() as u32,
                cached: true,
            });
        }
        let has_samples = !sample_removed
            && items
                .iter()
                .any(|i| sample_publications.contains(&i.reference));
        Ok(FeedPage {
            items: rank(items, sort.as_deref()),
            subscriptions,
            block_list,
            has_samples,
        })
    }

    /// Add a subscription (identity, outlet, RSS, topic).
    pub async fn add_subscription(&self, input: AddSubscriptionInput) -> Result<Subscription> {
        let kind = match input.kind.as_str() {
            k @ ("identity" | "outlet" | "rss" | "topic") => k.to_string(),
            other => {
                return Err(CoreError::Invalid(format!(
                    "subscription kind {other:?} is not identity | outlet | rss | topic"
                )))
            }
        };
        let target = input.target.trim().to_string();
        if target.is_empty() {
            return Err(CoreError::Invalid("target is required".into()));
        }
        let label = match input.label.filter(|l| !l.trim().is_empty()) {
            Some(l) => l,
            None => match kind.as_str() {
                "identity" | "outlet" => {
                    let id = parse_identity(&target)?;
                    self.display_name(&id).await
                }
                _ => target.clone(),
            },
        };
        let sub = {
            let mut st = self.inner.state.write().await;
            if let Some(existing) = st
                .subscriptions
                .iter()
                .find(|s| s.kind == kind && s.target == target)
            {
                return Ok(existing.clone());
            }
            st.next_subscription += 1;
            let sub = Subscription {
                id: format!("sub-{}", st.next_subscription),
                kind,
                target,
                label,
            };
            st.subscriptions.push(sub.clone());
            sub
        };
        self.save_state().await?;
        Ok(sub)
    }

    /// Remove a subscription by id.
    pub async fn remove_subscription(&self, id: String) -> Result<()> {
        {
            let mut st = self.inner.state.write().await;
            let before = st.subscriptions.len();
            st.subscriptions.retain(|s| s.id != id);
            if st.subscriptions.len() == before {
                return Err(CoreError::NotFound(format!("subscription {id}")));
            }
        }
        self.save_state().await
    }
}

/// Sum of the five pillars, 0..=100. The one and only sort key for the
/// evidence-ranked feed — no boosts, no recency weighting, no engagement
/// signal of any kind (owner decision, 2026-09-13).
fn score_aggregate(s: &Score) -> u16 {
    s.capture as u16 + s.storage as u16 + s.identity as u16 + s.edits as u16 + s.citations as u16
}

/// Order admitted items by `sort`: `"evidence"` (default — Daylight Score
/// descending, tiebreak published date descending, tiebreak content ref
/// for a total order) or `"newest"` (published date descending, tiebreak
/// ref — the feed's order before this decision). Pure: no side effects,
/// no boosts. Anything other than `"newest"`, including `None`, is
/// `"evidence"`.
pub fn rank(mut items: Vec<FeedItem>, sort: Option<&str>) -> Vec<FeedItem> {
    match sort {
        Some("newest") => items.sort_by(|a, b| {
            b.published_at
                .cmp(&a.published_at)
                .then_with(|| a.reference.cmp(&b.reference))
        }),
        _ => items.sort_by(|a, b| {
            score_aggregate(&b.score)
                .cmp(&score_aggregate(&a.score))
                .then_with(|| b.published_at.cmp(&a.published_at))
                .then_with(|| a.reference.cmp(&b.reference))
        }),
    }
    items
}

/// The outlet display name of the first byline with an outlet layer.
pub(crate) fn stack_outlet(ctx: &crate::views::TrustCtx, byline: &[IdentityId]) -> Option<String> {
    byline.iter().find_map(|b| {
        let stack = ctx.stack(*b);
        stack
            .sources
            .iter()
            .filter(|s| s.layer == daylight_trust::layer::OUTLET)
            .max_by_key(|s| (s.strength.0, s.hash))
            .map(|s| ctx.display_name(&s.issuer))
    })
}
