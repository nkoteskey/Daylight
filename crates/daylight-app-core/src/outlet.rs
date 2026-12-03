//! The outlet / institution console: newsroom key, roster, endorsements
//! issued and revoked, bond, track record, publications.

use daylight_protocol::{AttestationClaim, ContentHash, IdentityKind, PublicationKind};
use daylight_publish::signed::RecordKind;
use daylight_x0x::NoticeKind;

use crate::error::{CoreError, Result};
use crate::views::{kind_name, score_view};
use crate::wire::{
    ConsolePublication, IssueEndorsementInput, IssuedEndorsement, OutletConsoleView, RecordRef,
    RosterMember,
};
use crate::{parse_identity, AppCore};

impl AppCore {
    /// The console, or `None` when this identity is not an outlet or
    /// institution.
    pub async fn outlet_console(&self) -> Result<Option<OutletConsoleView>> {
        let Some(doc) = self.identity_document().await else {
            return Ok(None);
        };
        let kind = match doc.record.kind {
            IdentityKind::Outlet => "outlet",
            IdentityKind::Institution => "institution",
            _ => return Ok(None),
        };
        let me = doc.record.id;
        let identity = self.identity_view(&doc).await;

        let issued: Vec<(
            ContentHash,
            daylight_protocol::SignedRecord<daylight_protocol::Attestation>,
        )> = {
            let vault = self.inner.vault.read().await;
            vault
                .attestations_with_hash()
                .into_iter()
                .filter(|(_, a)| a.record.issuer == me)
                .collect()
        };
        let subjects: Vec<_> = issued.iter().map(|(_, a)| a.record.subject).collect();
        let ctx = self.trust_ctx(&subjects).await;
        let my_stack = ctx.stack(me);
        let domain = my_stack
            .sources
            .iter()
            .filter(|s| s.layer == daylight_trust::layer::DOMAIN)
            .find_map(
                |s| match ctx.attestation_hashes.get(&s.hash).map(|a| &a.record.claim) {
                    Some(AttestationClaim::DomainVerified { domain }) => Some(domain.clone()),
                    _ => None,
                },
            )
            .or_else(|| {
                // A signed-but-unproven domain claim is still the outlet's
                // stated domain; the ladder says it is unproven.
                issued.iter().find_map(|(_, a)| match &a.record.claim {
                    AttestationClaim::DomainVerified { domain } if a.record.subject == me => {
                        Some(domain.clone())
                    }
                    _ => None,
                })
            });

        let mut roster = Vec::new();
        let mut endorsements_issued = Vec::new();
        {
            let vault = self.inner.vault.read().await;
            for (hash, a) in &issued {
                let AttestationClaim::OutletEndorsement { role } = &a.record.claim else {
                    continue;
                };
                let revoked = vault.revoked_by(hash).map(|(_, at)| at);
                let subject = a.record.subject;
                endorsements_issued.push(IssuedEndorsement {
                    reference: hash.to_hex(),
                    subject: ctx.display_name(&subject),
                    role: role.clone(),
                    issued_at: a.record.issued_at,
                    revoked,
                });
                if revoked.is_none() {
                    roster.push(RosterMember {
                        identity_id: subject.to_hex(),
                        display_name: ctx.display_name(&subject),
                        role: role.clone(),
                        level: ctx.stack(subject).level,
                        endorsed_at: a.record.issued_at,
                        endorsement_ref: hash.to_hex(),
                    });
                }
            }
        }
        roster.sort_by_key(|r| (r.endorsed_at, r.identity_id.clone()));
        endorsements_issued.sort_by_key(|e| (e.issued_at, e.reference.clone()));

        let bond = self.bond_chip(&me).await;
        let track_record = self.track_record_view(&[me]).await;

        let heads: Vec<ContentHash> = {
            let records = self.inner.records.read().await;
            records
                .of_kind(RecordKind::Publication)
                .into_iter()
                .filter_map(|i| records.index.publication(&i.hash).map(|p| (i.hash, p)))
                .filter(|(_, p)| p.record.author == me)
                .map(|(h, _)| h)
                .collect()
        };
        let mut publications = Vec::with_capacity(heads.len());
        for h in heads {
            let r = self.resolve_ref(&h).await;
            let Ok(fetched) = daylight_publish::fetch(&*self.inner.store, &r).await else {
                continue;
            };
            let (report, _) = self.verify_fetched(&fetched, &ctx, &[]).await?;
            let p = &fetched.record.record;
            publications.push(ConsolePublication {
                reference: h.to_hex(),
                title: p.title.clone(),
                published_at: p.published_at,
                score: score_view(daylight_score::compute(&report)),
                kind: match p.kind {
                    PublicationKind::Article => "article",
                    PublicationKind::PrimarySource { .. } => "primary_source",
                }
                .to_string(),
            });
        }
        publications.sort_by(|a, b| {
            b.published_at
                .cmp(&a.published_at)
                .then_with(|| a.reference.cmp(&b.reference))
        });

        Ok(Some(OutletConsoleView {
            newsroom_key: identity.fingerprint.clone(),
            identity,
            kind: kind.to_string(),
            domain,
            roster,
            endorsements_issued,
            bond,
            track_record,
            publications,
        }))
    }

    /// Issue an outlet endorsement under the newsroom key.
    pub async fn issue_endorsement(&self, input: IssueEndorsementInput) -> Result<RecordRef> {
        let doc = self
            .identity_document()
            .await
            .ok_or(CoreError::NoIdentity)?;
        if doc.record.kind != IdentityKind::Outlet {
            return Err(CoreError::Invalid(format!(
                "only an outlet issues outlet endorsements; this identity is {}",
                kind_name(doc.record.kind)
            )));
        }
        let subject = parse_identity(&input.subject_id)?;
        if input.role.trim().is_empty() {
            return Err(CoreError::Invalid("role is required".into()));
        }
        let now = self.now();
        let att = self
            .with_identity(|i| {
                Ok(i.attest(
                    subject,
                    AttestationClaim::OutletEndorsement {
                        role: input.role.clone(),
                    },
                    now,
                    None,
                )?)
            })
            .await?;
        let content = self.store_record(&att).await?;
        self.save_state().await?;
        self.announce_notice(NoticeKind::Attestation, content.clone())
            .await;
        Ok(RecordRef {
            reference: content.hash.to_hex(),
        })
    }

    /// Publicly revoke an endorsement (or any attestation) this identity
    /// issued.
    pub async fn revoke_endorsement(&self, reference: String, reason: String) -> Result<()> {
        let hash = ContentHash::from_hex(reference.trim())
            .map_err(|_| CoreError::Invalid(format!("ref {reference:?}")))?;
        let reason = if reason.trim().is_empty() {
            "endorsement withdrawn".to_string()
        } else {
            reason
        };
        self.revoke_attestation(hash, &reason).await?;
        self.save_state().await
    }
}
