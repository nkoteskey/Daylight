//! Challenges, responses and forecasts: signed records, never judged.

use daylight_protocol::{ContentHash, Disposition, IdentityId};
use daylight_publish::discourse::{
    file_challenge, respond, ChallengeInput as PubChallengeInput, ResponseInput as PubResponseInput,
};
use daylight_publish::signed::RecordKind;
use daylight_x0x::NoticeKind;

use crate::error::{CoreError, Result};
use crate::wire::{
    ChallengeInput, ChallengeToMe, ForecastView, PublicationRef, RecordRef, ResponseInput,
};
use crate::{parse_identity, AppCore};

impl AppCore {
    /// Challenges against the local identity's publications with no
    /// byline response yet.
    pub async fn list_challenges_to_me(&self) -> Result<Vec<ChallengeToMe>> {
        let me = self.identity_id().await.ok_or(CoreError::NoIdentity)?;
        let pending: Vec<(ContentHash, ContentHash, String)> = {
            let records = self.inner.records.read().await;
            let mut out = Vec::new();
            for i in records.of_kind(RecordKind::Publication) {
                let Some(p) = records.index.publication(&i.hash) else {
                    continue;
                };
                if !p.record.byline.contains(&me) {
                    continue;
                }
                for c in records.index.challenges_for(&i.hash) {
                    let answered =
                        records.index.responses_for(&c.hash).iter().any(|r| {
                            !matches!(r.record.record.disposition, Disposition::Acknowledged)
                        });
                    if !answered {
                        out.push((c.hash, i.hash, p.record.title.clone()));
                    }
                }
            }
            out
        };
        let mut out = Vec::with_capacity(pending.len());
        for (challenge, publication, title) in pending {
            if let Some(view) = self.challenge_view(challenge).await {
                out.push(ChallengeToMe {
                    challenge: view,
                    publication: PublicationRef {
                        reference: publication.to_hex(),
                        title,
                    },
                });
            }
        }
        out.sort_by_key(|c| (c.challenge.filed_at, c.challenge.reference.clone()));
        Ok(out)
    }

    /// File a signed Challenge against one claim in one publication.
    pub async fn file_challenge(&self, input: ChallengeInput) -> Result<RecordRef> {
        let publication = self.parse_ref(&input.publication_ref).await?;
        let mut citations = Vec::with_capacity(input.citations.len());
        for c in &input.citations {
            citations.push(self.citation_from_draft(c, &[]).await?);
        }
        let stored = {
            let guard = self.inner.identity.read().await;
            let identity = guard.as_ref().ok_or(CoreError::NoIdentity)?;
            file_challenge(
                &*self.inner.store,
                identity,
                PubChallengeInput {
                    publication,
                    claim_index: input.claim_index,
                    quote: input.quote,
                    basis: input.basis,
                    citations,
                    filed_at: self.now(),
                },
            )
            .await?
        };
        self.ingest(
            &serde_json::to_vec(&stored.raw)?,
            stored.content.address.as_ref().map(|a| a.0.as_str()),
        )
        .await?;
        self.save_state().await?;
        self.announce_notice(NoticeKind::Challenge, stored.content.clone())
            .await;
        Ok(RecordRef {
            reference: stored.content.hash.to_hex(),
        })
    }

    /// Publish a signed Response to a challenge.
    pub async fn respond(&self, challenge_ref: String, input: ResponseInput) -> Result<RecordRef> {
        let challenge = self.parse_ref(&challenge_ref).await?;
        let disposition = match input {
            ResponseInput::Accepted { correction_ref } => Disposition::Accepted {
                correction: self.parse_ref(&correction_ref).await?,
            },
            ResponseInput::Disputed { basis, citations } => {
                let mut cs = Vec::with_capacity(citations.len());
                for c in &citations {
                    cs.push(self.citation_from_draft(c, &[]).await?);
                }
                Disposition::Disputed {
                    basis,
                    citations: cs,
                }
            }
            ResponseInput::Acknowledged => Disposition::Acknowledged,
        };
        let stored = {
            let guard = self.inner.identity.read().await;
            let identity = guard.as_ref().ok_or(CoreError::NoIdentity)?;
            respond(
                &*self.inner.store,
                identity,
                PubResponseInput {
                    challenge,
                    disposition,
                    responded_at: self.now(),
                },
            )
            .await?
        };
        self.ingest(
            &serde_json::to_vec(&stored.raw)?,
            stored.content.address.as_ref().map(|a| a.0.as_str()),
        )
        .await?;
        self.save_state().await?;
        self.announce_notice(NoticeKind::Response, stored.content.clone())
            .await;
        Ok(RecordRef {
            reference: stored.content.hash.to_hex(),
        })
    }

    /// Forecasts by one identity, or every held forecast, with their
    /// resolutions; oldest first.
    pub async fn forecasts(&self, identity_id: Option<String>) -> Result<Vec<ForecastView>> {
        let hashes: Vec<ContentHash> = {
            let records = self.inner.records.read().await;
            match identity_id {
                Some(id) => {
                    let id: IdentityId = parse_identity(&id)?;
                    records
                        .index
                        .forecasts_by(&id)
                        .into_iter()
                        .map(|f| f.hash)
                        .collect()
                }
                None => records
                    .of_kind(RecordKind::Forecast)
                    .iter()
                    .map(|i| i.hash)
                    .collect(),
            }
        };
        let mut out = Vec::with_capacity(hashes.len());
        for h in hashes {
            if let Some(v) = self.forecast_view(h).await {
                out.push(v);
            }
        }
        out.sort_by_key(|f| (f.made_at, f.reference.clone()));
        Ok(out)
    }
}
