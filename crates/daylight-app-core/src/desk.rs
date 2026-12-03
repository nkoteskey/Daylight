//! The desk: media staging, pre-flight (the live chain rule over a
//! draft), and publish. Pre-flight is the only place the app tells a
//! reporter what to do, and it only ever says how to prove more, never
//! what to say.

use std::path::PathBuf;

use daylight_protocol::{
    Citation, CitationKind, CitationTarget, EditReason, IdentityId, MediaRole, PublicationKind,
    TipSplit,
};
use daylight_protocol::{CredentialWithholdReason, WithholdReason};
use daylight_publish::capture::{
    AttestInput, CredentialInput, ReferenceDisposition, ReferenceInput,
};
use daylight_publish::{fetch, publish, MediaInput, PublishRequest};
use daylight_score::VerificationReport;
use daylight_x0x::NoticeKind;

use crate::article::pillar_facts;
use crate::error::{io_err, CoreError, Result};
use crate::store::Overlay;
use crate::views::{score_view, LAYER_NAMES};
use crate::wire::{
    Draft, DraftCitation, DraftCitationTarget, PillarFact, Preflight, PreflightNote, PublishReceipt,
};
use crate::{parse_identity, AppCore};

/// Bytes staged for one draft media item.
#[derive(Debug, Clone)]
pub struct StagedMedia {
    /// Local id the draft refers to.
    pub local_id: String,
    /// File name.
    pub name: String,
    /// MIME type.
    pub mime: String,
    /// The bytes.
    pub bytes: Vec<u8>,
    /// C2PA manifest bytes, when the capture was signed.
    pub c2pa_manifest: Option<Vec<u8>>,
}

impl AppCore {
    fn staging_dir(&self) -> PathBuf {
        self.data_dir().join("staging")
    }

    /// Stage the bytes behind a `DraftMedia.local_id` so pre-flight and
    /// publish can read them. The `Draft` on the wire carries metadata
    /// only; the shell stages the file it picked here first.
    ///
    /// Staged bytes are article data on their way to storage: they live
    /// under the data directory until publish stores them through
    /// `daylight-storage` and clears the stage (ADR-0005).
    pub async fn stage_media(&self, media: StagedMedia) -> Result<()> {
        if media.local_id.trim().is_empty() || !media.local_id.bytes().all(is_safe_id_byte) {
            return Err(CoreError::Invalid(
                "media local_id must be [A-Za-z0-9._-]".into(),
            ));
        }
        let dir = self.staging_dir().join(&media.local_id);
        std::fs::create_dir_all(&dir).map_err(|e| io_err(&dir, e))?;
        let meta = serde_json::json!({ "name": media.name, "mime": media.mime });
        let meta_path = dir.join("meta.json");
        std::fs::write(&meta_path, serde_json::to_vec(&meta)?)
            .map_err(|e| io_err(&meta_path, e))?;
        let bytes_path = dir.join("bytes");
        std::fs::write(&bytes_path, &media.bytes).map_err(|e| io_err(&bytes_path, e))?;
        let manifest_path = dir.join("manifest");
        match &media.c2pa_manifest {
            Some(m) => std::fs::write(&manifest_path, m).map_err(|e| io_err(&manifest_path, e))?,
            None => {
                let _ = std::fs::remove_file(&manifest_path);
            }
        }
        Ok(())
    }

    /// Read staged bytes for a local id.
    pub fn staged_media(&self, local_id: &str) -> Result<Option<StagedMedia>> {
        let dir = self.staging_dir().join(local_id);
        let bytes_path = dir.join("bytes");
        let bytes = match std::fs::read(&bytes_path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(io_err(&bytes_path, e)),
        };
        let meta_path = dir.join("meta.json");
        let meta: serde_json::Value = std::fs::read(&meta_path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let manifest = std::fs::read(dir.join("manifest")).ok();
        Ok(Some(StagedMedia {
            local_id: local_id.to_string(),
            name: meta["name"].as_str().unwrap_or(local_id).to_string(),
            mime: meta["mime"]
                .as_str()
                .unwrap_or("application/octet-stream")
                .to_string(),
            bytes,
            c2pa_manifest: manifest,
        }))
    }

    /// Drop everything staged.
    pub fn clear_staging(&self) -> Result<()> {
        let dir = self.staging_dir();
        match std::fs::remove_dir_all(&dir) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(io_err(&dir, e)),
        }
    }

    /// Turn a draft into a publish request, reading staged media. When
    /// `strict` is false a media item without staged bytes becomes an
    /// unresolvable reference (pre-flight shows it); when true it is an
    /// error (publish refuses).
    async fn request_from_draft(
        &self,
        draft: &Draft,
        strict: bool,
    ) -> Result<(PublishRequest, Vec<String>)> {
        if draft.title.trim().is_empty() {
            return Err(CoreError::Invalid("title is required".into()));
        }
        let mut media = Vec::with_capacity(draft.media.len());
        let mut unstaged = Vec::new();
        for m in &draft.media {
            let role = parse_role(&m.role)?;
            match self.staged_media(&m.local_id)? {
                Some(s) => media.push(MediaInput {
                    reference: self.reference_input(m, &s.bytes, strict).await?,
                    apple_credential: self.credential_input(m)?,
                    attest: self.attest_input(m).await?,
                    bytes: s.bytes,
                    mime: if m.mime.is_empty() {
                        s.mime
                    } else {
                        m.mime.clone()
                    },
                    role,
                    caption: m.caption.clone(),
                    c2pa_manifest: if m.manifest_attached {
                        s.c2pa_manifest
                    } else {
                        None
                    },
                }),
                None if strict => {
                    return Err(CoreError::Invalid(format!(
                        "media {:?} ({}) has no staged bytes; stage it before publishing",
                        m.name, m.local_id
                    )))
                }
                None => unstaged.push(m.name.clone()),
            }
        }
        let mut citations = Vec::with_capacity(draft.citations.len());
        for c in &draft.citations {
            citations.push(self.citation_from_draft(c, &draft.claims).await?);
        }
        let edit = match &draft.edit {
            Some(e) => {
                let previous = self.parse_ref(&e.previous_ref).await?;
                Some((previous, parse_reason(&e.reason)?, e.note.clone()))
            }
            None => None,
        };
        let kind = match draft.kind.as_deref() {
            Some("primary_source") => PublicationKind::PrimarySource {
                document_type: draft
                    .document_type
                    .clone()
                    .unwrap_or_else(|| "document".into()),
                official_reference: draft.official_reference.clone(),
            },
            _ => PublicationKind::Article,
        };
        Ok((
            PublishRequest {
                authorship: draft
                    .no_generated_content
                    .then(daylight_protocol::AuthorshipDeclaration::v1),
                title: draft.title.clone(),
                summary: draft.summary.clone().filter(|s| !s.trim().is_empty()),
                body_markdown: draft.body.clone(),
                language: if draft.language.trim().is_empty() {
                    "en".into()
                } else {
                    draft.language.clone()
                },
                media,
                citations,
                co_bylines: Vec::new(),
                edit,
                tip_split: None::<TipSplit>,
                kind,
            },
            unstaged,
        ))
    }

    /// The reference half of a draft item (§A2, §A7). Withholding makes
    /// a fresh salt and, when `strict` (a real publish), keeps it in local
    /// state so the reporter can reveal later; revealing reads it back.
    async fn reference_input(
        &self,
        m: &crate::wire::DraftMedia,
        derivative: &[u8],
        strict: bool,
    ) -> Result<Option<ReferenceInput>> {
        let Some(r) = &m.reference else {
            return Ok(None);
        };
        let staged = self.staged_media(&r.local_id)?.ok_or_else(|| {
            CoreError::Invalid(format!(
                "the reference image for {:?} is not staged",
                m.name
            ))
        })?;
        let key = daylight_protocol::ContentHash::of(derivative).to_hex();
        let disposition = match r.disposition.as_str() {
            "publish" => ReferenceDisposition::Publish {
                confirmed_safe: r.confirmed_safe,
            },
            "withhold" => {
                let mut salt = [0u8; 32];
                getrandom::getrandom(&mut salt)
                    .map_err(|e| CoreError::Invalid(format!("no randomness: {e}")))?;
                if strict {
                    self.inner
                        .state
                        .write()
                        .await
                        .reference_salts
                        .insert(key, hex::encode(salt));
                    self.save_state().await?;
                }
                ReferenceDisposition::Withhold {
                    reason: WithholdReason::SourceSafety,
                    salt,
                }
            }
            "reveal" => {
                let salt = self
                    .inner
                    .state
                    .read()
                    .await
                    .reference_salts
                    .get(&key)
                    .and_then(|h| hex::decode(h).ok())
                    .and_then(|b| <[u8; 32]>::try_from(b).ok())
                    .ok_or_else(|| {
                        CoreError::Invalid(
                            "this device does not hold the salt for that withheld reference".into(),
                        )
                    })?;
                ReferenceDisposition::Reveal { salt }
            }
            other => {
                return Err(CoreError::Invalid(format!(
                    "unknown reference disposition {other:?}"
                )))
            }
        };
        Ok(Some(ReferenceInput {
            bytes: staged.bytes,
            mime: staged.mime,
            transforms: r.transforms.clone(),
            disposition,
        }))
    }

    /// // SEAM: the source app does not ask the source yet (row S-43).
    ///
    /// The Apple credential of a draft item. For an image that came
    /// through source intake, the source's choice decides (§A4): unless
    /// the source chose to link their device, the credential is withheld
    /// and the record says why.
    fn credential_input(&self, m: &crate::wire::DraftMedia) -> Result<Option<CredentialInput>> {
        let Some(id) = &m.apple_credential_local_id else {
            return Ok(None);
        };
        if m.from_intake && !m.source_links_device {
            return Ok(Some(CredentialInput::Withheld(
                CredentialWithholdReason::DeviceNotLinked,
            )));
        }
        let staged = self.staged_media(id)?.ok_or_else(|| {
            CoreError::Invalid(format!(
                "the Apple credential for {:?} is not staged",
                m.name
            ))
        })?;
        Ok(Some(CredentialInput::Present(staged.bytes)))
    }

    /// The optional per-asset attestation (§A4); off unless ticked.
    async fn attest_input(&self, m: &crate::wire::DraftMedia) -> Result<Option<AttestInput>> {
        if !m.attest {
            return Ok(None);
        }
        let device = if m.link_device {
            let agent = self.inner.state.read().await.this_device_agent.clone();
            Some(daylight_protocol::AgentId(agent.ok_or_else(|| {
                CoreError::Invalid("this device is not enrolled, so it cannot be linked".into())
            })?))
        } else {
            None
        };
        Ok(Some(AttestInput { device }))
    }

    pub(crate) async fn citation_from_draft(
        &self,
        c: &DraftCitation,
        claims: &[String],
    ) -> Result<Citation> {
        let target = match &c.target {
            DraftCitationTarget::Url { url, archive: _ } => CitationTarget::Url {
                url: url.clone(),
                // SEAM: `archive` is accepted and nothing is archived —
                // the core has no fetcher (row S-15). The citation lands
                // as URL-only and pre-flight says so.
                archived: None,
            },
            DraftCitationTarget::Publication { reference } => CitationTarget::Publication {
                content: self.parse_ref(reference).await?,
            },
            DraftCitationTarget::Asset { reference } => CitationTarget::Asset {
                content: self.parse_ref(reference).await?,
                mime: None,
            },
        };
        Ok(Citation {
            claim: claims
                .get(c.claim_index as usize)
                .cloned()
                .unwrap_or_else(|| format!("claim {}", c.claim_index + 1)),
            target,
            kind: parse_citation_kind(&c.kind)?,
        })
    }

    /// Live score for a draft with one note per unlit link. The draft is
    /// signed and stored into an in-memory overlay over the real store,
    /// then fetched and verified by the same code that scores a published
    /// article; nothing reaches the backend.
    pub async fn preflight(&self, draft: Draft) -> Result<Preflight> {
        let (mut req, unstaged) = self.request_from_draft(&draft, false).await?;
        // Preview as if the declaration were ticked: the score doesn't
        // depend on it, and publish() still refuses until it is.
        req.authorship
            .get_or_insert_with(daylight_protocol::AuthorshipDeclaration::v1);
        let words = draft.body.split_whitespace().count() as u32;
        let claims_marked = draft.claims.len() as u32;
        let claims = if claims_marked > 0 {
            claims_marked
        } else {
            ((words as usize / daylight_score::constants::WORDS_PER_CLAIM_PROXY).max(1)) as u32
        };
        // Sign with the real identity when there is one so the byline and
        // its stack are the real ones; a reader-only install previews
        // with a throwaway key and an empty stack.
        let throwaway;
        let overlay = Overlay::over(self.store());
        let published = {
            let guard = self.inner.identity.read().await;
            let signer = match guard.as_ref() {
                Some(i) => i,
                None => {
                    throwaway = daylight_identity::Identity::create(
                        "preview",
                        daylight_protocol::IdentityKind::Reporter,
                        self.now(),
                    )?;
                    &throwaway
                }
            };
            if req.body_markdown.trim().is_empty() {
                return Err(CoreError::Invalid("body is required".into()));
            }
            publish(&overlay, signer, req, self.now()).await?
        };
        // Unstaged media: a reference the verifier cannot resolve.
        let fetched = fetch(&overlay, &published.content).await?;
        let author = fetched.record.record.author;
        let named: Vec<IdentityId> = draft
            .sources
            .iter()
            .filter(|s| s.named)
            .filter_map(|s| s.identity_id.as_deref())
            .filter_map(|id| parse_identity(id).ok())
            .collect();
        let mut ids = vec![author];
        ids.extend(named.iter().copied());
        let ctx = self.trust_ctx(&ids).await;
        let reporter = ctx.stack(author);
        let sources: Vec<_> = named.iter().map(|s| ctx.stack(*s)).collect();
        let evidence = daylight_trust::identity_evidence(&reporter, &sources);
        let mut report: VerificationReport = {
            let records = self.inner.records.read().await;
            daylight_publish::verify_with(
                &overlay,
                &fetched,
                crate::c2pa_verifier(),
                evidence,
                Some(&records.index),
            )
            .await?
        };
        // Unstaged items were never put; count them as unresolved refs so
        // the storage link reflects them.
        for _ in &unstaged {
            report.refs_total += 1;
            report.media.push(daylight_score::MediaCheck {
                apple: None,
                bytes: 0,
                role: MediaRole::Supporting,
                manifest_present: false,
                manifest_verified: None,
                content_resolved: false,
                capture_tier: None,
                declares_generated: false,
            });
        }
        // Claims annotated by the reporter replace the word-count proxy
        // (S-4): feed the claim count back through the proxy so density
        // is per marked claim.
        if claims_marked > 0 {
            report.body_words =
                claims_marked as usize * daylight_score::constants::WORDS_PER_CLAIM_PROXY;
        }
        let score = daylight_score::compute(&report);
        let notes = preflight_notes(&draft, &report, &score, &reporter, &named, &unstaged);
        let mut facts: Vec<PillarFact> = pillar_facts(&fetched, &report, &ctx);
        if let Some(f) = facts.iter_mut().find(|f| f.pillar == "storage") {
            f.fact = format!(
                "Storage: {} of {} references resolve now; the rest are stored at publish (projected).",
                report.refs_resolved, report.refs_total
            );
        }
        Ok(Preflight {
            score: score_view(score),
            facts,
            notes,
            words,
            claims,
        })
    }

    /// Sign, store through `daylight-storage`, move the thread pointer,
    /// ingest into the index, announce on gossip.
    pub async fn publish(&self, draft: Draft) -> Result<PublishReceipt> {
        let (req, _) = self.request_from_draft(&draft, true).await?;
        let is_edit = req.edit.is_some();
        let published = {
            let guard = self.inner.identity.read().await;
            let identity = guard.as_ref().ok_or(CoreError::NoIdentity)?;
            publish(&*self.inner.store, identity, req, self.now()).await?
        };
        let bytes = published.record.canonical_bytes()?;
        self.ingest(
            &bytes,
            published.content.address.as_ref().map(|a| a.0.as_str()),
        )
        .await?;
        // Media refs are known to have landed too.
        for m in &published.record.record.media {
            if let Some(a) = &m.content.address {
                self.remember_locator(&m.content.hash, &a.0).await;
            }
        }
        self.save_state().await?;
        let mut notice = daylight_x0x::Notice::new(
            if is_edit {
                NoticeKind::Edit
            } else {
                NoticeKind::Publication
            },
            published.content.clone(),
            published.record.record.author,
            self.now(),
        );
        notice.thread_root = Some(published.thread_root);
        notice.supersedes = published
            .record
            .record
            .edit
            .as_ref()
            .map(|e| e.previous.hash);
        if let Some(client) = self.inner.mesh.client().await {
            if let Err(e) = daylight_x0x::announce(&client, &notice).await {
                log::error!("[daylight-app-core] announce publication: {e}");
            }
        }
        for m in &draft.media {
            let ids = std::iter::once(&m.local_id)
                .chain(m.reference.as_ref().map(|r| &r.local_id))
                .chain(m.apple_credential_local_id.as_ref());
            for id in ids {
                let _ = std::fs::remove_dir_all(self.staging_dir().join(id));
            }
        }
        Ok(PublishReceipt {
            reference: published.content.hash.to_hex(),
            address: published.content.address.as_ref().map(|a| a.0.clone()),
            published_at: published.record.record.published_at,
            queued: false,
        })
    }

    /// Store raw bytes as an asset (a document to cite, an archived copy)
    /// and return its ref as hex `hash`.
    pub async fn store_asset(&self, bytes: &[u8]) -> Result<String> {
        let r = self.inner.store.put(bytes).await?;
        if let Some(a) = &r.address {
            self.remember_locator(&r.hash, &a.0).await;
        }
        Ok(r.hash.to_hex())
    }
}

fn preflight_notes(
    draft: &Draft,
    report: &VerificationReport,
    score: &daylight_protocol::Score,
    reporter: &daylight_trust::Stack,
    named: &[IdentityId],
    unstaged: &[String],
) -> Vec<PreflightNote> {
    let mut notes = Vec::new();
    let evidentiary: Vec<_> = draft
        .media
        .iter()
        .filter(|m| m.role != "illustrative")
        .collect();
    let unsigned: Vec<_> = evidentiary
        .iter()
        .filter(|m| !m.manifest_attached)
        .collect();
    if score.capture < 20 {
        if evidentiary.is_empty() {
            notes.push(PreflightNote {
                pillar: "capture".into(),
                note: "No evidentiary media attached. A photo or document signed at capture would light this link; text alone leaves it dark, which is not a penalty.".into(),
                would_light: None,
            });
        } else if !unsigned.is_empty() {
            notes.push(PreflightNote {
                pillar: "capture".into(),
                note: format!(
                    "Attach the C2PA manifest for {} — {} of {} evidentiary media items {} unsigned. If an item is not evidence, mark it illustrative and it stops counting.",
                    unsigned.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(", "),
                    unsigned.len(),
                    evidentiary.len(),
                    if unsigned.len() == 1 { "is" } else { "are" }
                ),
                would_light: Some(20 - score.capture),
            });
        } else {
            notes.push(PreflightNote {
                pillar: "capture".into(),
                note: "Manifests are attached but no C2PA verifier is wired in this build, so they count as present, not verified. Keep them: a verifier lights this link without a re-publish.".into(),
                would_light: Some(20 - score.capture),
            });
        }
    }
    if score.identity < 20 {
        let layers = reporter.layers.iter().filter(|l| l.strength > 0.0).count();
        let mut parts = Vec::new();
        if layers < 5 {
            let next = LAYER_NAMES
                .iter()
                .enumerate()
                .find(|(i, _)| reporter.layers[*i].strength == 0.0)
                .map(|(_, n)| n.replace('_', " "))
                .unwrap_or_default();
            parts.push(format!(
                "Your stack is at L{layers}; the next layer is {next}."
            ));
        }
        let unidentified = draft
            .sources
            .iter()
            .filter(|s| s.named && s.identity_id.is_none())
            .count();
        if unidentified > 0 {
            parts.push(format!(
                "{unidentified} named {} no Daylight identity; a source with a verified identity would add up to 5.",
                if unidentified == 1 { "source has" } else { "sources have" }
            ));
        }
        if named.is_empty() && !draft.sources.is_empty() {
            parts.push("Anonymous sources are valid evidence and do not reduce this link.".into());
        }
        notes.push(PreflightNote {
            pillar: "identity".into(),
            note: if parts.is_empty() {
                "Identity evidence is complete.".into()
            } else {
                parts.join(" ")
            },
            would_light: Some(20 - score.identity),
        });
    }
    if score.citations < 20 {
        let cited: std::collections::BTreeSet<u32> =
            draft.citations.iter().map(|c| c.claim_index).collect();
        let uncited: Vec<(usize, &String)> = draft
            .claims
            .iter()
            .enumerate()
            .filter(|(i, _)| !cited.contains(&(*i as u32)))
            .collect();
        let url_only = report
            .citations
            .iter()
            .filter(|c| c.target_resolved.is_none())
            .count();
        let note = if draft.claims.is_empty() {
            if draft.citations.is_empty() {
                format!(
                    "No citations yet. Mark the factual claims in the body and attach a primary source to each; until claims are marked, one claim is assumed per {} words.",
                    daylight_score::constants::WORDS_PER_CLAIM_PROXY
                )
            } else {
                format!(
                    "Mark the factual claims in the body so citations are counted per claim; until then one claim is assumed per {} words ({} for this draft).",
                    daylight_score::constants::WORDS_PER_CLAIM_PROXY,
                    (report.body_words / daylight_score::constants::WORDS_PER_CLAIM_PROXY).max(1)
                )
            }
        } else if let Some((i, c)) = uncited.first() {
            let short: String = c.chars().take(80).collect();
            format!(
                "{} of {} claims {} no citation — attach a primary source for claim {}: “{}{}”.",
                uncited.len(),
                draft.claims.len(),
                if uncited.len() == 1 { "has" } else { "have" },
                i + 1,
                short,
                if c.chars().count() > 80 { "…" } else { "" }
            )
        } else if url_only > 0 {
            format!(
                "Every marked claim has a citation; {url_only} point at web pages that are not archived, so they cannot be checked offline. A signed primary source or a stored copy of the page would resolve them."
            )
        } else {
            "Every marked claim has a citation; density is below saturation. A second primary source per claim lights the rest.".into()
        };
        notes.push(PreflightNote {
            pillar: "citations".into(),
            note,
            would_light: Some(20 - score.citations),
        });
    }
    if score.storage < 20 {
        let note = if unstaged.is_empty() {
            "Some references do not resolve. A cited publication or asset must be on storage before this one is; check the refs you pasted.".to_string()
        } else {
            format!(
                "{} media {} no bytes staged ({}); pick the file again so it can be stored through daylight-storage at publish.",
                unstaged.len(),
                if unstaged.len() == 1 { "item has" } else { "items have" },
                unstaged.join(", ")
            )
        };
        notes.push(PreflightNote {
            pillar: "storage".into(),
            note,
            would_light: Some(20 - score.storage),
        });
    }
    if score.edits < 20 {
        notes.push(PreflightNote {
            pillar: "edits".into(),
            note: "The link to the previous version did not verify. Publish this as an edit of the signed version you fetched, from the identity on its byline.".into(),
            would_light: Some(20 - score.edits),
        });
    }
    notes
}

fn is_safe_id_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-'
}

/// Parse a wire media role.
pub fn parse_role(s: &str) -> Result<MediaRole> {
    Ok(match s {
        "primary" => MediaRole::Primary,
        "supporting" => MediaRole::Supporting,
        "archival" => MediaRole::Archival,
        "illustrative" => MediaRole::Illustrative,
        other => return Err(CoreError::Invalid(format!("media role {other:?}"))),
    })
}

/// Parse a wire edit reason.
pub fn parse_reason(s: &str) -> Result<EditReason> {
    Ok(match s {
        "correction" => EditReason::Correction,
        "update" => EditReason::Update,
        "retraction" => EditReason::Retraction,
        "rollback" => EditReason::Rollback,
        "style" => EditReason::Style,
        other => return Err(CoreError::Invalid(format!("edit reason {other:?}"))),
    })
}

/// Parse a wire citation kind.
pub fn parse_citation_kind(s: &str) -> Result<CitationKind> {
    Ok(match s {
        "direct_primary" => CitationKind::DirectPrimary,
        "archival" => CitationKind::Archival,
        "secondary" => CitationKind::Secondary,
        "quote_attribution" => CitationKind::QuoteAttribution,
        "data_source" => CitationKind::DataSource,
        other => return Err(CoreError::Invalid(format!("citation kind {other:?}"))),
    })
}
