//! Provenance surfaces beyond the chain: reference pairs and the Apple
//! tier as displayed, the revocation list this device holds, witness
//! receipts, claim batches, and the per-identity ledger
//! (`docs/DAYLIGHT_NORTH_STAR.md` §A1–§A8, §A11; ADR-0016, ADR-0018, ADR-0019).
//!
//! Everything here is a fact with a link. Nothing ranks, grades, or
//! decides; the reader judges.

use std::collections::BTreeMap;
use std::sync::Arc;

use daylight_identity::IdentityRef;
use daylight_protocol::{
    EditReason, IdentityId, Publication, ReferenceHalf, ReferencePair, UnixMillis,
};
use daylight_publish::capture::{
    claimed_time_conflict, AppleReferenceVerifier, RevocationFreshness,
};
use daylight_publish::index::RecordIndex;
use daylight_score::{AppleCaptureCheck, AppleState, CaptureTier, EditSignals};
use daylight_verify::claims::ClaimIndex;
use daylight_verify::fingerprint::Fingerprint;
use daylight_x0x::NoticeKind;

use crate::article::reason_name;
use crate::error::{CoreError, Result};
use crate::views::TrustCtx;
use crate::wire::{
    AppleView, ClaimsSummary, LedgerEvent, LedgerView, ReferenceView, RevocationStatus,
};
use crate::AppCore;

/// Combined claim weight at which undisputed "generated" claims about a
/// published item become a flag on its ledger, and a declared-AI finding
/// in Check. Provisional (open owner question, Conflict 16 item 5): about
/// one fully attested claimant.
pub const CLAIM_FLAG_THRESHOLD: f32 = 1.0;

/// `CaptureTier` in snake_case.
pub fn tier_name(t: CaptureTier) -> &'static str {
    match t {
        CaptureTier::AppleReference => "apple_reference",
        CaptureTier::CaptureC2pa => "capture_c2pa",
        CaptureTier::SoftwareC2pa => "software_c2pa",
    }
}

/// The tier in plain language (§A1).
pub fn tier_label(t: CaptureTier) -> &'static str {
    match t {
        CaptureTier::AppleReference => "Captured with Apple Reference Image",
        CaptureTier::CaptureC2pa => "Signed by the camera itself",
        CaptureTier::SoftwareC2pa => "Signed by the camera app",
    }
}

/// A reference pair for the compare view.
pub fn reference_view(pair: &ReferencePair) -> ReferenceView {
    let (state, reference, mime, bytes, reason) = match &pair.reference {
        ReferenceHalf::Published {
            content,
            mime,
            bytes,
        } => (
            "published",
            Some(content.hash.to_hex()),
            Some(mime.clone()),
            Some(*bytes),
            None,
        ),
        ReferenceHalf::Revealed {
            content,
            mime,
            bytes,
            ..
        } => (
            "revealed",
            Some(content.hash.to_hex()),
            Some(mime.clone()),
            Some(*bytes),
            None,
        ),
        ReferenceHalf::Withheld { reason, .. } => (
            "withheld",
            None,
            None,
            None,
            Some(match reason {
                daylight_protocol::WithholdReason::SourceSafety => "source_safety".to_string(),
            }),
        ),
    };
    ReferenceView {
        state: state.into(),
        reference,
        mime,
        bytes,
        reason,
        transforms: pair.transforms.clone(),
        src: None,
    }
}

/// The Apple credential state in plain language (§A3, §A5). Never red,
/// never an accusation: a revocation dims the chain rule and says so.
pub fn apple_view(a: &AppleCaptureCheck) -> AppleView {
    let (state, label) = match &a.state {
        AppleState::Verified => (
            "verified",
            format!(
                "Captured with Apple Reference Image (checked on {})",
                a.platform
            ),
        ),
        AppleState::Revoked { at } => (
            "revoked",
            format!(
                "Apple withdrew this capture record on {}",
                crate::provenance::date(*at)
            ),
        ),
        AppleState::Unavailable => (
            "unavailable",
            "Apple's capture record can be checked only on an Apple device".to_string(),
        ),
        AppleState::Failed => (
            "failed",
            "Apple's capture record failed its check".to_string(),
        ),
        AppleState::Withheld { reason } => (
            "withheld",
            if reason == "device_not_linked" {
                "Apple's capture record is held back: whoever supplied the photo chose not to link their device".to_string()
            } else {
                "Apple's capture record is held back to protect a source".to_string()
            },
        ),
        AppleState::NoReference => (
            "no_reference",
            "Apple's capture record is here, but its original photo is not public".to_string(),
        ),
    };
    let mut label = label;
    match (a.revocation_checked_at, a.revocation_stale) {
        (Some(t), false) if state == "verified" => {
            label.push_str(&format!(" · list of withdrawn records checked {}", date(t)));
        }
        (Some(t), true) if state == "verified" => {
            label.push_str(&format!(" · list of withdrawn records from {}", date(t)));
        }
        (None, _) if state == "verified" => {
            label.push_str(" · no list of withdrawn records on this device yet")
        }
        _ => {}
    }
    AppleView {
        state: state.into(),
        label,
        platform: a.platform.clone(),
        revocation_checked_at: a.revocation_checked_at,
        revocation_stale: a.revocation_stale,
    }
}

/// `YYYY-MM-DD` in UTC, for labels. Civil-from-days (Howard Hinnant).
pub(crate) fn date(ms: UnixMillis) -> String {
    let days = (ms / 86_400_000) as i64 + 719_468;
    let era = days.div_euclid(146_097);
    let doe = days.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// `1 edit`, `3 edits`: a count with the right noun (`docs/PLAIN_WORDS.md`
/// rule 1; no "edit(s)").
pub(crate) fn count(n: impl Into<u64>, one: &str, many: &str) -> String {
    let n = n.into();
    format!("{n} {}", if n == 1 { one } else { many })
}

/// `once`, `twice`, `3 times`.
fn times(n: u32) -> String {
    match n {
        1 => "once".into(),
        2 => "twice".into(),
        n => format!("{n} times"),
    }
}

/// Plain lines for the Edit Integrity details (§A7.6).
pub fn edit_signal_details(s: &EditSignals) -> Option<Vec<String>> {
    if s.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    if s.forks > 0 {
        out.push(format!(
            "The history splits {}: the byline made two versions from the same earlier one. Both are shown.",
            times(s.forks)
        ));
    }
    if s.time_conflicts > 0 {
        out.push(format!(
            "{} dated earlier than anyone outside the byline first saw {}.",
            count(s.time_conflicts, "version is", "versions are"),
            if s.time_conflicts == 1 { "it" } else { "them" }
        ));
    }
    if s.reference_violations > 0 {
        out.push(format!(
            "{} broke the rules for original photos (a public one was hidden, or one made public does not match the fingerprint published earlier).",
            count(s.reference_violations, "edit", "edits")
        ));
    }
    Some(out)
}

/// Reference-pair events a version introduces relative to its parent.
pub fn reference_events(p: &Publication, prev: Option<&Publication>) -> Vec<String> {
    let mut out = Vec::new();
    for m in &p.media {
        let before = prev.and_then(|pp| {
            pp.media
                .iter()
                .find(|x| x.content.hash == m.content.hash)
                .and_then(|x| x.reference.as_ref())
        });
        match (
            m.reference.as_ref().map(|r| &r.reference),
            before.map(|b| &b.reference),
        ) {
            (Some(ReferenceHalf::Withheld { .. }), None) => {
                out.push("reference_withheld".to_string())
            }
            (Some(ReferenceHalf::Revealed { .. }), Some(ReferenceHalf::Withheld { .. })) => {
                out.push("reference_revealed".to_string())
            }
            _ => {}
        }
    }
    out
}

/// A claimant's weight from their attestation stack: the reporter-stack
/// layer weights over layer strengths, capped at 1.
fn claimant_weight(ctx: &TrustCtx, id: &IdentityId) -> f32 {
    let stack = ctx.stack(*id);
    let w: f64 = stack
        .layers
        .iter()
        .map(|l| {
            daylight_score::constants::IDENTITY_LAYER_WEIGHTS
                .get(l.layer as usize)
                .copied()
                .unwrap_or(0.0)
                * l.strength.clamp(0.0, 1.0)
        })
        .sum();
    w.min(1.0) as f32
}

impl AppCore {
    // -- Apple verifier and revocation list --------------------------------

    /// The platform's Apple verifier (§A5).
    pub(crate) async fn apple_verifier(&self) -> Arc<dyn AppleReferenceVerifier> {
        self.inner.apple.read().await.clone()
    }

    /// Install the platform's Apple verifier: the iOS/macOS 27 adapter,
    /// or an off-Apple one once Apple publishes its roots. Nothing else
    /// changes when it switches on.
    pub async fn set_apple_verifier(&self, verifier: Arc<dyn AppleReferenceVerifier>) {
        *self.inner.apple.write().await = verifier;
    }

    /// Load a relayed revocation list (the whole list; §A3). Only lists
    /// the platform verifier opens are accepted, and never an older one.
    pub async fn load_revocation_list(&self, bytes: &[u8]) -> Result<RevocationStatus> {
        let apple = self.apple_verifier().await;
        let accepted = self
            .inner
            .revocations
            .write()
            .await
            .load(&*apple, bytes, self.now())
            .await;
        if !accepted {
            return Err(CoreError::Invalid(
                "revocation list not accepted: it does not verify on this platform, or is older than the one held".into(),
            ));
        }
        Ok(self.revocation_status().await)
    }

    /// The revocation list this device holds.
    pub async fn revocation_status(&self) -> RevocationStatus {
        let apple = self.apple_verifier().await;
        let freshness = self.inner.revocations.read().await.freshness(self.now());
        let (fetched_at, stale) = match freshness {
            RevocationFreshness::None => (None, false),
            RevocationFreshness::Fresh { fetched_at } => (Some(fetched_at), false),
            RevocationFreshness::Stale { fetched_at } => (Some(fetched_at), true),
        };
        let probe = apple.verify(&[], &[]).await;
        RevocationStatus {
            fetched_at,
            stale,
            platform: apple.platform().to_string(),
            apple_verification_available: !matches!(
                probe,
                daylight_publish::capture::AppleCredentialCheck::Unavailable
            ),
        }
    }

    // -- witnessing ----------------------------------------------------------

    /// Whether this install signs witness receipts for publications that
    /// reach it over the mesh. Off by default.
    pub async fn witness_mode(&self) -> bool {
        self.inner.state.read().await.witness_mode
    }

    /// Turn witnessing on or off. A receipt records when this node's
    /// mesh delivered a version, never that anyone read it; readers and
    /// sources never witness.
    pub async fn set_witness_mode(&self, on: bool) -> Result<()> {
        self.inner.state.write().await.witness_mode = on;
        self.save_state().await
    }

    /// Sign, store and announce a witness receipt for a version.
    pub async fn witness_publication(&self, reference: String) -> Result<String> {
        let r = self.parse_ref(&reference).await?;
        let now = self.now();
        let stored = {
            let guard = self.inner.identity.read().await;
            let me = guard.as_ref().ok_or(CoreError::NoIdentity)?;
            daylight_publish::discourse::witness(&*self.inner.store, me, &r, now).await?
        };
        self.ingest(
            &serde_json::to_vec(&stored.raw)?,
            stored.content.address.as_ref().map(|a| a.0.as_str()),
        )
        .await?;
        self.announce_notice(NoticeKind::WitnessReceipt, stored.content.clone())
            .await;
        Ok(stored.content.hash.to_hex())
    }

    /// // SEAM: nothing calls this yet (rows S-12, S-40).
    ///
    /// Hook for the mesh notice consumer (S-12): a publication or edit
    /// notice arrived. Witnesses it when witness mode is on and this
    /// identity may witness it. Never called on reading.
    pub async fn on_publication_notice(&self, reference: String) -> Result<Option<String>> {
        if !self.witness_mode().await {
            return Ok(None);
        }
        match self.witness_publication(reference).await {
            Ok(h) => Ok(Some(h)),
            Err(CoreError::Publish(daylight_publish::PublishError::Invalid(_))) => Ok(None),
            Err(e) => Err(e),
        }
    }

    // -- claims registry -------------------------------------------------------

    /// Download a claim batch whole, verify every claim, and index the
    /// ones that pass. Returns (accepted, rejected).
    pub async fn import_claim_batch(&self, reference: String) -> Result<(usize, usize)> {
        let r = self.parse_ref(&reference).await?;
        let loaded =
            daylight_publish::claims_registry::load_claim_batch(&*self.inner.store, &r).await?;
        let mut records = self.inner.records.write().await;
        let mut n = 0;
        for raw in loaded.raw {
            if records.ingest_value(raw).is_ok() {
                n += 1;
            }
        }
        Ok((n, loaded.rejected))
    }

    /// Sign, store, index and announce a claim about a file's
    /// fingerprint. Attributed and permanent; a dispute is filed the same
    /// way by whoever disagrees.
    pub async fn file_content_claim(
        &self,
        input: crate::wire::ContentClaimInput,
    ) -> Result<String> {
        use daylight_protocol::{
            ClaimAssertion, ClaimEvidence, ContentFingerprint, GeneratedClass,
        };
        let assertion = match input.assertion.as_str() {
            "generated" => ClaimAssertion::Generated {
                class: GeneratedClass::Generated,
            },
            "ai_composite" => ClaimAssertion::Generated {
                class: GeneratedClass::AiComposite,
            },
            "synthetic" => ClaimAssertion::Generated {
                class: GeneratedClass::Synthetic,
            },
            "authentic_capture" => ClaimAssertion::AuthenticCapture,
            other => return Err(CoreError::Invalid(format!("unknown assertion {other:?}"))),
        };
        let now = self.now();
        let stored = {
            let guard = self.inner.identity.read().await;
            let me = guard.as_ref().ok_or(CoreError::NoIdentity)?;
            daylight_publish::discourse::file_content_claim(
                &*self.inner.store,
                me,
                daylight_publish::discourse::ContentClaimInput {
                    subject: ContentFingerprint {
                        blake3: input.blake3.to_lowercase(),
                        pdq: input.pdq.map(|p| p.to_lowercase()),
                    },
                    assertion,
                    evidence: vec![ClaimEvidence {
                        description: input.evidence,
                        content: None,
                    }],
                    issued_at: now,
                },
            )
            .await?
        };
        self.ingest(
            &serde_json::to_vec(&stored.raw)?,
            stored.content.address.as_ref().map(|a| a.0.as_str()),
        )
        .await?;
        Ok(stored.content.hash.to_hex())
    }

    /// Pack every claim held into one batch, store it, and announce it.
    /// Relaying is open to anyone; the claims keep their own signatures.
    pub async fn share_claim_batch(&self) -> Result<Option<String>> {
        let raws: Vec<serde_json::Value> = {
            let records = self.inner.records.read().await;
            records
                .index
                .content_claims()
                .into_iter()
                .filter_map(|(h, _)| records.index.get(&h).map(|i| i.raw.clone()))
                .collect()
        };
        if raws.is_empty() {
            return Ok(None);
        }
        let content =
            daylight_publish::claims_registry::publish_claim_batch(&*self.inner.store, &raws)
                .await?;
        self.announce_notice(NoticeKind::ClaimBatch, content.clone())
            .await;
        Ok(Some(content.hash.to_hex()))
    }

    /// Claims held locally about a fingerprint, weighed by claimant.
    pub(crate) async fn claims_about(
        &self,
        fp: &Fingerprint,
    ) -> (ClaimsSummary, Vec<daylight_verify::Finding>) {
        let claims: Vec<_> = {
            let records = self.inner.records.read().await;
            records
                .index
                .content_claims()
                .into_iter()
                .map(|(h, c)| (h, c.clone()))
                .collect()
        };
        if claims.is_empty() {
            return (ClaimsSummary::default(), Vec::new());
        }
        let claimants: Vec<IdentityId> = claims.iter().map(|(_, c)| c.claimant).collect();
        let ctx = self.trust_ctx(&claimants).await;
        let index = ClaimIndex::new(claims);
        let weight = |id: &IdentityId| claimant_weight(&ctx, id);
        let s = index.summarize(fp, &weight);
        let findings = index.findings(fp, &weight, CLAIM_FLAG_THRESHOLD);
        (
            ClaimsSummary {
                total: s.claims.len() as u32,
                generated_weight: s.generated_weight,
                authentic_weight: s.authentic_weight,
                disputed: s.disputed.len() as u32,
            },
            findings,
        )
    }

    // -- ledger ----------------------------------------------------------------

    /// An identity's public ledger (§A8): every publication, edit,
    /// correction, retraction, withheld or revealed reference, fork,
    /// timestamp conflict and claim flag held locally, in time order.
    /// Counts and links only.
    pub async fn identity_ledger(&self, identity: String) -> Result<LedgerView> {
        let id = crate::parse_identity(&identity)?;
        let ctx = self.trust_ctx(&[id]).await;
        let records = self.inner.records.read().await;
        let index = &records.index;
        let claims: Vec<_> = index
            .content_claims()
            .into_iter()
            .map(|(h, c)| (h, c.clone()))
            .collect();
        let claimants: Vec<IdentityId> = claims.iter().map(|(_, c)| c.claimant).collect();
        drop(records);
        let claim_ctx = self.trust_ctx(&claimants).await;
        let claim_index = ClaimIndex::new(claims);
        let records = self.inner.records.read().await;
        let events = ledger_events(&records.index, &id, &claim_index, &|who| {
            claimant_weight(&claim_ctx, who)
        });
        let mut counts = BTreeMap::new();
        for e in &events {
            *counts.entry(e.kind.clone()).or_insert(0u32) += 1;
        }
        Ok(LedgerView {
            identity_id: id.to_hex(),
            display_name: ctx.display_name(&id),
            four_words: IdentityRef::for_id(id).four_word_address,
            counts,
            events,
        })
    }
}

/// Every ledger event for `id`, newest first.
///
/// // SEAM: from records this device holds; claim flags match exact bytes
/// only (row S-41).
fn ledger_events(
    index: &RecordIndex,
    id: &IdentityId,
    claims: &ClaimIndex,
    weight: &dyn Fn(&IdentityId) -> f32,
) -> Vec<LedgerEvent> {
    let mut out = Vec::new();
    for (hash, p) in index.publications() {
        let p = &p.record;
        if !p.byline.contains(id) {
            continue;
        }
        let r = hash.to_hex();
        let prev = p
            .edit
            .as_ref()
            .and_then(|e| index.publication(&e.previous.hash))
            .map(|x| &x.record);
        let (kind, detail) = match &p.edit {
            None => ("published".to_string(), "First version signed.".to_string()),
            Some(e) => (
                match e.reason {
                    EditReason::Correction => "correction",
                    EditReason::Retraction => "retraction",
                    EditReason::Update => "update",
                    EditReason::Rollback => "rollback",
                    EditReason::Style => "style",
                }
                .to_string(),
                format!("{}: “{}”", reason_name(e.reason), e.note),
            ),
        };
        if p.author == *id || p.edit.is_none() {
            out.push(LedgerEvent {
                at: p.published_at,
                kind,
                reference: r.clone(),
                title: p.title.clone(),
                detail,
            });
        }
        for ev in reference_events(p, prev) {
            out.push(LedgerEvent {
                at: p.published_at,
                kind: ev.clone(),
                reference: r.clone(),
                title: p.title.clone(),
                detail: if ev == "reference_withheld" {
                    "The original photo is held back to protect a source. Its fingerprint was published, so it can be matched if it is made public.".into()
                } else {
                    "The original photo was made public, and it matches the fingerprint published earlier.".into()
                },
            });
        }
        let byline_children: Vec<_> = index
            .children_of(&hash)
            .into_iter()
            .filter(|c| p.byline.contains(&c.record.record.author))
            .collect();
        if byline_children.len() >= 2 {
            out.push(LedgerEvent {
                at: byline_children
                    .iter()
                    .map(|c| c.record.record.published_at)
                    .max()
                    .unwrap_or(p.published_at),
                kind: "fork".into(),
                reference: r.clone(),
                title: p.title.clone(),
                detail: format!(
                    "The byline made {} different edits of this version. All are shown.",
                    byline_children.len()
                ),
            });
        }
        let receipts: Vec<_> = index
            .witness_receipts(&hash)
            .into_iter()
            .map(|w| w.record.record.clone())
            .collect();
        if claimed_time_conflict(p, &receipts) {
            out.push(LedgerEvent {
                at: p.published_at,
                kind: "time_conflict".into(),
                reference: r.clone(),
                title: p.title.clone(),
                detail: "Its date is earlier than the first time anyone outside the byline saw it."
                    .into(),
            });
        }
        for m in &p.media {
            let fp = Fingerprint {
                blake3: m.content.hash.to_hex(),
                pdq: None,
            };
            let s = claims.summarize(&fp, weight);
            if s.generated_weight >= CLAIM_FLAG_THRESHOLD {
                out.push(LedgerEvent {
                    at: p.published_at,
                    kind: "claim_flag".into(),
                    reference: r.clone(),
                    title: p.title.clone(),
                    detail: format!(
                        "Others say a photo or video here was made by AI ({}, combined weight {:.2}{}). Shown, not decided.",
                        count(s.claims.len() as u64, "signed claim", "signed claims"),
                        s.generated_weight,
                        if s.disputed.is_empty() {
                            String::new()
                        } else {
                            format!("; {} disputed", s.disputed.len())
                        }
                    ),
                });
            }
        }
    }
    out.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.reference.cmp(&b.reference)));
    out
}
