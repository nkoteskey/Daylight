//! Builders from records to wire views: the byline stack from a trust
//! evaluation, the track record as links, challenge and forecast views.
//! Every function here turns signed records into counts, links and
//! facts; none produces a verdict.

use std::collections::BTreeMap;

use daylight_identity::IdentityRef;
use daylight_protocol::{
    Attestation, AttestationClaim, ContentHash, Disposition, IdentityDocument, IdentityId,
    IdentityKind, Outcome, ResolutionSource, Revocation, Score, SignedRecord, UnixMillis,
};
use daylight_trust::{evaluate, ExternalProofs, Inputs, Stack};

use crate::wire;
use crate::AppCore;

/// Attestation layer names in stack order, snake_case as the wire uses.
pub const LAYER_NAMES: [&str; 5] = [
    "domain_verified",
    "cross_platform_link",
    "press_credential",
    "outlet_endorsement",
    "peer_endorsement",
];

/// Layer index for a wire layer name.
pub fn layer_index(name: &str) -> Option<u8> {
    LAYER_NAMES.iter().position(|l| *l == name).map(|i| i as u8)
}

/// Wire layer name for a claim.
pub fn layer_name_of(claim: &AttestationClaim) -> &'static str {
    LAYER_NAMES[daylight_trust::stack::layer_of(claim) as usize]
}

/// snake_case identity kind.
pub fn kind_name(kind: IdentityKind) -> &'static str {
    match kind {
        IdentityKind::Reporter => "reporter",
        IdentityKind::Outlet => "outlet",
        IdentityKind::CredentialIssuer => "credential_issuer",
        IdentityKind::Institution => "institution",
        IdentityKind::Source => "source",
        IdentityKind::Reader => "reader",
    }
}

/// Protocol score → wire score.
pub fn score_view(s: Score) -> wire::Score {
    wire::Score {
        capture: s.capture,
        storage: s.storage,
        identity: s.identity,
        edits: s.edits,
        citations: s.citations,
    }
}

/// Everything a trust evaluation reads, snapshotted from the vault and
/// the index so the borrow lives as long as the evaluation.
pub(crate) struct TrustCtx {
    pub(crate) attestations: Vec<SignedRecord<Attestation>>,
    pub(crate) attestation_hashes: BTreeMap<ContentHash, SignedRecord<Attestation>>,
    pub(crate) revocations: Vec<SignedRecord<Revocation>>,
    pub(crate) directory: BTreeMap<IdentityId, SignedRecord<IdentityDocument>>,
    pub(crate) proofs: ExternalProofs,
    pub(crate) now: UnixMillis,
}

impl TrustCtx {
    pub(crate) fn inputs(&self) -> Inputs<'_> {
        Inputs {
            attestations: &self.attestations,
            revocations: &self.revocations,
            directory: &self.directory,
            proofs: &self.proofs,
        }
    }

    pub(crate) fn stack(&self, id: IdentityId) -> Stack {
        evaluate(id, &self.inputs(), self.now)
    }

    pub(crate) fn document(&self, id: &IdentityId) -> Option<&SignedRecord<IdentityDocument>> {
        self.directory.get(id)
    }

    /// Display name: the document's claim, else the four-word address.
    pub(crate) fn display_name(&self, id: &IdentityId) -> String {
        self.directory
            .get(id)
            .map(|d| d.record.display_name.clone())
            .unwrap_or_else(|| IdentityRef::for_id(*id).four_word_address)
    }
}

impl AppCore {
    /// Snapshot the trust inputs, resolving documents for `extra` ids
    /// (byline ids, cited authors) beyond those the vault mentions.
    pub(crate) async fn trust_ctx(&self, extra: &[IdentityId]) -> TrustCtx {
        let (attestations, attestation_hashes, revocations, mentioned) = {
            let vault = self.inner.vault.read().await;
            let with_hash = vault.attestations_with_hash();
            (
                with_hash.iter().map(|(_, a)| a.clone()).collect::<Vec<_>>(),
                with_hash.into_iter().collect::<BTreeMap<_, _>>(),
                vault.revocations(),
                vault.identities_mentioned(),
            )
        };
        let mut ids: Vec<IdentityId> = mentioned.into_iter().collect();
        ids.extend(extra.iter().copied());
        if let Some(me) = self.identity_id().await {
            ids.push(me);
        }
        ids.sort_unstable();
        ids.dedup();
        let mut directory = BTreeMap::new();
        for id in ids {
            if let Some(doc) = self.resolve_identity(&id).await {
                directory.insert(id, doc);
            }
        }
        let mut proofs = ExternalProofs::new();
        {
            let st = self.inner.state.read().await;
            for (hash, at) in &st.external_proofs {
                if let Ok(h) = ContentHash::from_hex(hash) {
                    proofs.verified(h, *at);
                }
            }
        }
        TrustCtx {
            attestations,
            attestation_hashes,
            revocations,
            directory,
            proofs,
            now: self.now(),
        }
    }

    /// Record that the shell checked an off-network proof (the DNS
    /// document for a Domain attestation, the counter-attestation for a
    /// Cross-platform one) and it matched, at `checked_at`.
    ///
    /// // SEAM: the core never fetches these itself (row S-21); a shell
    /// with a network posture of its own reports the result here.
    pub async fn record_external_proof(
        &self,
        attestation: &str,
        checked_at: UnixMillis,
    ) -> crate::Result<()> {
        let hash = ContentHash::from_hex(attestation)
            .map_err(|_| crate::CoreError::Invalid("attestation ref".into()))?;
        self.inner
            .state
            .write()
            .await
            .external_proofs
            .insert(hash.to_hex(), checked_at);
        self.save_state().await
    }

    /// The byline stack for one identity from a trust snapshot.
    pub(crate) async fn byline_stack(&self, ctx: &TrustCtx, id: IdentityId) -> wire::BylineStack {
        let stack = ctx.stack(id);
        let r = IdentityRef::for_id(id);
        let doc = ctx.document(&id);
        let chips: Vec<wire::AttestationChip> = stack
            .sources
            .iter()
            .filter_map(|s| {
                let att = ctx.attestation_hashes.get(&s.hash)?;
                Some(chip_for(ctx, s.hash, att, Some(s.strength.to_f64())))
            })
            .collect();
        let outlet = stack
            .sources
            .iter()
            .filter(|s| s.layer == daylight_trust::layer::OUTLET)
            .max_by_key(|s| (s.strength.0, s.hash))
            .map(|s| ctx.display_name(&s.issuer));
        let bond = self.bond_chip(&id).await;
        wire::BylineStack {
            identity_id: id.to_hex(),
            display_name: ctx.display_name(&id),
            kind: doc
                .map(|d| kind_name(d.record.kind))
                .unwrap_or("reporter")
                .to_string(),
            four_words: r.four_word_address,
            fingerprint: r.fingerprint,
            level: stack.level,
            chips,
            // ADR-0007: machine attestations are labelled. No protocol
            // field marks an issuer as a machine yet, so none can be
            // told apart from a human issuer and this stays empty rather
            // than guessing.
            machine_attestations: Vec::new(),
            bond,
            outlet,
        }
    }

    /// The bond chip for an identity from vault records.
    pub(crate) async fn bond_chip(&self, id: &IdentityId) -> Option<wire::BondChip> {
        let vault = self.inner.vault.read().await;
        let (hash, bond) = vault.bonds_for(id).into_iter().next()?;
        let b = &bond.record;
        // SEAM: a bond's slashed/held state belongs to the escrow, and the
        // only escrow is `MemoryEscrow` (row S-9). A slash proof in the
        // vault is a *filed* proof, not a slashed bond, so the chip never
        // says `slashed` on the strength of a filing; until an escrow can
        // be asked, every held bond reads `never_slashed` with no proof.
        let (status, proof_ref) = ("never_slashed".to_string(), None);
        let funder = if b.funder == b.identity {
            None
        } else {
            Some(
                self.resolve_identity(&b.funder)
                    .await
                    .map(|d| d.record.display_name)
                    .unwrap_or_else(|| IdentityRef::for_id(b.funder).four_word_address),
            )
        };
        Some(wire::BondChip {
            amount_minor: b.amount_minor,
            asset: b.asset.clone(),
            locked_until: b.locked_until,
            status,
            proof_ref,
            funder,
            record_ref: hash.to_hex(),
        })
    }

    /// Display name for an id: the newest known document's claim, else
    /// its four words.
    pub async fn display_name(&self, id: &IdentityId) -> String {
        match self.resolve_identity(id).await {
            Some(d) => d.record.display_name,
            None => IdentityRef::for_id(*id).four_word_address,
        }
    }

    /// The track record for a set of byline identities, merged, as links.
    pub(crate) async fn track_record_view(&self, ids: &[IdentityId]) -> wire::TrackRecord {
        let records = self.inner.records.read().await;
        let mut out = wire::TrackRecord {
            corrections: Vec::new(),
            retractions: Vec::new(),
            challenges_open: Vec::new(),
            challenges_closed: Vec::new(),
            forecasts_resolved: Vec::new(),
            forecasts_open: Vec::new(),
            median_hours_to_response: None,
        };
        let mut seen = std::collections::BTreeSet::new();
        let mut response_hours: Vec<f64> = Vec::new();
        for id in ids {
            let tr = records.index.track_record(id);
            for h in tr.correction_records {
                if !seen.insert(h) {
                    continue;
                }
                let Some(p) = records.index.publication(&h) else {
                    continue;
                };
                let link = wire::RecordLink {
                    label: p.record.title.clone(),
                    reference: h.to_hex(),
                    href: Some(format!("/article/{}", h.to_hex())),
                    at: p.record.published_at,
                };
                match p.record.edit.as_ref().map(|e| e.reason) {
                    Some(daylight_protocol::EditReason::Retraction) => out.retractions.push(link),
                    _ => out.corrections.push(link),
                }
            }
            for h in tr.challenge_records {
                if !seen.insert(h) {
                    continue;
                }
                let Some(c) = records.index.challenge(&h) else {
                    continue;
                };
                let responses = records.index.responses_for(&h);
                let latest = responses.last();
                let link = wire::RecordLink {
                    label: c.record.quote.clone(),
                    reference: h.to_hex(),
                    href: Some(format!(
                        "/article/{}#challenge-{}",
                        c.record.publication.hash.to_hex(),
                        h.to_hex()
                    )),
                    at: c.record.filed_at,
                };
                match latest.map(|r| &r.record.record.disposition) {
                    Some(Disposition::Accepted { .. }) | Some(Disposition::Disputed { .. }) => {
                        out.challenges_closed.push(link)
                    }
                    _ => out.challenges_open.push(link),
                }
                if let Some(r) = responses.first() {
                    let ms = r
                        .record
                        .record
                        .responded_at
                        .saturating_sub(c.record.filed_at);
                    response_hours.push(ms as f64 / 3_600_000.0);
                }
            }
            for h in tr.forecast_records {
                if !seen.insert(h) {
                    continue;
                }
                let Some(f) = records.index.forecast(&h) else {
                    continue;
                };
                let link = wire::RecordLink {
                    label: f.record.statement.clone(),
                    reference: h.to_hex(),
                    href: Some(format!("/forecast/{}", h.to_hex())),
                    at: f.record.made_at,
                };
                if records.index.resolution_for(&h).is_some() {
                    out.forecasts_resolved.push(link);
                } else {
                    out.forecasts_open.push(link);
                }
            }
        }
        if !response_hours.is_empty() {
            response_hours.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let n = response_hours.len();
            let median = if n % 2 == 1 {
                response_hours[n / 2]
            } else {
                (response_hours[n / 2 - 1] + response_hours[n / 2]) / 2.0
            };
            out.median_hours_to_response = Some(median.round() as u32);
        }
        out
    }

    /// A challenge with its latest byline response. Takes the record lock
    /// only to copy the records out; identity lookups (which may ingest)
    /// run with no lock held.
    pub(crate) async fn challenge_view(&self, hash: ContentHash) -> Option<wire::ChallengeView> {
        let (c, latest) = {
            let records = self.inner.records.read().await;
            let c = records.index.challenge(&hash)?.record.clone();
            let latest = records
                .index
                .responses_for(&hash)
                .into_iter()
                .last()
                .map(|r| (r.hash, r.record.record.clone()));
            (c, latest)
        };
        let challenger_doc = self.resolve_identity(&c.challenger).await;
        let cref = IdentityRef::for_id(c.challenger);
        let mut response = None;
        if let Some((rhash, rr)) = latest {
            response = Some(wire::ResponseView {
                reference: rhash.to_hex(),
                author: self.display_name(&rr.author).await,
                disposition: match &rr.disposition {
                    Disposition::Accepted { correction } => wire::Disposition::Accepted {
                        correction_ref: correction.hash.to_hex(),
                        correction_href: Some(format!("/article/{}", correction.hash.to_hex())),
                    },
                    Disposition::Disputed { basis, citations } => wire::Disposition::Disputed {
                        basis: basis.clone(),
                        citation_count: citations.len() as u32,
                    },
                    Disposition::Acknowledged => wire::Disposition::Acknowledged,
                },
                responded_at: rr.responded_at,
            });
        }
        Some(wire::ChallengeView {
            reference: hash.to_hex(),
            challenger: wire::ChallengerRef {
                display_name: challenger_doc
                    .as_ref()
                    .map(|d| d.record.display_name.clone())
                    .unwrap_or_else(|| cref.four_word_address.clone()),
                four_words: cref.four_word_address,
                kind: challenger_doc
                    .map(|d| kind_name(d.record.kind))
                    .unwrap_or("reporter")
                    .to_string(),
            },
            claim_index: c.claim_index,
            quote: c.quote,
            basis: c.basis,
            citation_count: c.citations.len() as u32,
            filed_at: c.filed_at,
            response,
        })
    }

    /// A forecast with its resolution. Same locking rule as
    /// [`Self::challenge_view`].
    pub(crate) async fn forecast_view(&self, hash: ContentHash) -> Option<wire::ForecastView> {
        let (f, resolution) = {
            let records = self.inner.records.read().await;
            let f = records.index.forecast(&hash)?.record.clone();
            let resolution = records
                .index
                .resolution_for(&hash)
                .map(|r| (r.hash, r.record.record.clone()));
            (f, resolution)
        };
        let mut resolved = None;
        if let Some((rhash, r)) = resolution {
            resolved = Some(wire::ForecastResolutionView {
                outcome: match r.outcome {
                    Outcome::True => "true",
                    Outcome::False => "false",
                    Outcome::Ambiguous => "ambiguous",
                    Outcome::Void => "void",
                }
                .to_string(),
                resolved_at: r.resolved_at,
                resolver: self.display_name(&r.resolver).await,
                evidence_count: r.evidence.len() as u32,
                reference: rhash.to_hex(),
            });
        }
        Some(wire::ForecastView {
            reference: hash.to_hex(),
            author: self.display_name(&f.author).await,
            statement: f.statement.clone(),
            resolves_at: f.resolves_at,
            made_at: f.made_at,
            confidence_bps: f.confidence_bps,
            resolution_source: match &f.resolution_source {
                ResolutionSource::Url { url } => url.clone(),
                ResolutionSource::Institution { identity } => {
                    format!("institution {}", self.display_name(identity).await)
                }
                ResolutionSource::Described { description } => description.clone(),
            },
            resolution: resolved,
        })
    }
}

/// A chip for one attestation.
pub(crate) fn chip_for(
    ctx: &TrustCtx,
    hash: ContentHash,
    att: &SignedRecord<Attestation>,
    strength: Option<f64>,
) -> wire::AttestationChip {
    let a = &att.record;
    let (label, detail) = match &a.claim {
        AttestationClaim::DomainVerified { domain } => (
            domain.clone(),
            Some(format!("proof at https://{domain}/.well-known/daylight")),
        ),
        AttestationClaim::CrossPlatformLink {
            platform,
            profile_url,
            ..
        } => (platform.clone(), Some(profile_url.clone())),
        AttestationClaim::PressCredential {
            credential,
            reference,
        } => (
            ctx.display_name(&a.issuer),
            Some(match reference {
                Some(r) => format!("{credential} · {r}"),
                None => credential.clone(),
            }),
        ),
        AttestationClaim::OutletEndorsement { role } => {
            (ctx.display_name(&a.issuer), Some(role.clone()))
        }
        AttestationClaim::PeerEndorsement { beat } => (ctx.display_name(&a.issuer), beat.clone()),
    };
    wire::AttestationChip {
        layer: layer_name_of(&a.claim).to_string(),
        label,
        issuer: if a.issuer == a.subject {
            None
        } else {
            Some(ctx.display_name(&a.issuer))
        },
        record_ref: hash.to_hex(),
        issued_at: a.issued_at,
        expires_at: a.expires_at,
        strength,
        machine: false,
        detail,
    }
}
