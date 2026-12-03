//! The attestation ladder, requests (seam S-26) and endorsements.

use std::collections::BTreeMap;

use daylight_identity::{
    verify_identity_document, verify_signed_json, ExpectedSigner, IdentityRef,
};
use daylight_protocol::{
    AttestationClaim, ContentHash, IdentityKind, RevocationTarget, SignedRecord, SigningContext,
};
use daylight_x0x::{DirectSendOptions, NoticeKind};

use crate::error::{io_err, CoreError, Result};
use crate::state::{
    AttestationRequest, InboundRequest, PendingRequest, ATTESTATION_REQUEST_CONTEXT,
};
use crate::views::{layer_index, LAYER_NAMES};
use crate::wire::{AttestationLadder, EndorsementRequest, LadderRung, RequesterRef};
use crate::AppCore;

/// Request message version.
pub const ATTESTATION_REQUEST_VERSION: u16 = 0;

/// The envelope every app-level DM carries: a kind and a body.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AppMessage {
    /// An attestation request (`SignedRecord<AttestationRequest>`).
    AttestationRequest {
        /// The signed request.
        request: serde_json::Value,
    },
    /// A signed record the receiver should ingest (an attestation sent
    /// back to its requester; a revocation).
    Record {
        /// The signed record as JSON.
        record: serde_json::Value,
    },
}

fn request_context() -> SigningContext {
    SigningContext::new(ATTESTATION_REQUEST_CONTEXT).expect("valid context")
}

fn what_for(layer: &str) -> &'static str {
    match layer {
        "domain_verified" => "Prove control of a domain by publishing your signing key at /.well-known/daylight; readers see the domain.",
        "cross_platform_link" => "External profiles (Mastodon, ORCID, GitHub, …) publish a counter-attestation of your key; readers see the platforms.",
        "press_credential" => "A press organisation with a verified domain countersigns your credential; readers see the issuer.",
        "outlet_endorsement" => "An outlet with a verified domain endorses you as a contributor; readers see the outlet and your role.",
        _ => "Daylight reporters with at least one non-peer layer endorse you; readers see who, and how many.",
    }
}

impl AppCore {
    /// The five-rung ladder for the local identity.
    pub async fn list_attestations(&self) -> Result<AttestationLadder> {
        let me = self.identity_id().await.ok_or(CoreError::NoIdentity)?;
        let ctx = self.trust_ctx(&[me]).await;
        let stack = ctx.stack(me);
        let (skipped, pending): (Vec<String>, BTreeMap<String, PendingRequest>) = {
            let st = self.inner.state.read().await;
            (
                st.skipped_layers.iter().cloned().collect(),
                st.pending_requests
                    .iter()
                    .map(|p| (p.layer.clone(), p.clone()))
                    .collect(),
            )
        };
        // Attestations about me that did not count, by layer, with why.
        let rejected_by_layer: BTreeMap<u8, &daylight_trust::Rejected> =
            stack.rejected.iter().map(|r| (r.layer, r)).collect();
        let mut rungs = Vec::with_capacity(5);
        let mut current_set = false;
        for (i, name) in LAYER_NAMES.iter().enumerate() {
            let idx = i as u8;
            let strength = stack.layers[i].strength;
            let source = stack
                .sources
                .iter()
                .filter(|s| s.layer == idx)
                .max_by_key(|s| (s.strength.0, s.hash));
            let rejected = rejected_by_layer.get(&idx);
            let (status, detail, at, record_ref) = if strength > 0.0 {
                let s = source.expect("a lit layer has a source");
                let count = stack.sources.iter().filter(|x| x.layer == idx).count();
                let att = ctx.attestation_hashes.get(&s.hash);
                let detail = match att.map(|a| &a.record.claim) {
                    Some(AttestationClaim::DomainVerified { domain }) => domain.clone(),
                    Some(AttestationClaim::CrossPlatformLink { platform, .. }) => {
                        format!("{count} platform(s) · latest {platform}")
                    }
                    Some(AttestationClaim::PressCredential { credential, .. }) => {
                        format!(
                            "{credential} · countersigned by {}",
                            ctx.display_name(&s.issuer)
                        )
                    }
                    Some(AttestationClaim::OutletEndorsement { role }) => {
                        format!("{} · {role}", ctx.display_name(&s.issuer))
                    }
                    Some(AttestationClaim::PeerEndorsement { .. }) => {
                        format!("{count} peer(s) signed")
                    }
                    None => String::new(),
                };
                (
                    "complete",
                    Some(detail),
                    Some(s.issued_at),
                    Some(s.hash.to_hex()),
                )
            } else if let Some(r) = rejected {
                let detail = match &r.reason {
                    daylight_trust::RejectReason::Revoked { by, at } => {
                        format!("revoked by {} at {at}", ctx.display_name(by))
                    }
                    daylight_trust::RejectReason::ProofUnverified => {
                        "attestation signed; the off-network proof has not been checked by this device".into()
                    }
                    daylight_trust::RejectReason::ProofStale { checked_at } => {
                        format!("proof last checked at {checked_at}; re-check")
                    }
                    daylight_trust::RejectReason::Expired => "expired".into(),
                    other => format!("{other:?}"),
                };
                let status = if matches!(r.reason, daylight_trust::RejectReason::Revoked { .. }) {
                    "revoked"
                } else {
                    "pending"
                };
                (status, Some(detail), None, r.hash.map(|h| h.to_hex()))
            } else if skipped.contains(&name.to_string()) {
                ("skipped", None, None, None)
            } else if let Some(p) = pending.get(*name) {
                (
                    "pending",
                    Some(match &p.delivered_to {
                        Some(a) => format!("request sent to agent {}…", &a[..8.min(a.len())]),
                        None => format!("request ready to share: {}", p.path.display()),
                    }),
                    Some(p.created_at),
                    None,
                )
            } else if !current_set {
                current_set = true;
                ("current", None, None, None)
            } else {
                ("pending", None, None, None)
            };
            rungs.push(LadderRung {
                layer: name.to_string(),
                index: idx,
                status: status.to_string(),
                what: what_for(name).to_string(),
                detail,
                at,
                record_ref,
            });
        }
        Ok(AttestationLadder {
            rungs,
            level: stack.level,
        })
    }

    /// Skip a layer. Never penalised; readers see the resulting stack.
    pub async fn skip_layer(&self, layer: String) -> Result<AttestationLadder> {
        layer_index(&layer).ok_or_else(|| CoreError::Invalid(format!("layer {layer:?}")))?;
        {
            let mut st = self.inner.state.write().await;
            st.skipped_layers.insert(layer);
        }
        self.save_state().await?;
        self.list_attestations().await
    }

    /// Start or resend a request for one layer.
    ///
    /// Self-attested layers (domain, cross-platform) are signed here at
    /// once — the proof is off-network and the shell reports its check
    /// through [`AppCore::record_external_proof`]. Issued layers compose a
    /// signed request: sent as a sealed DM when `payload.agent_id` names
    /// the issuer's device and the mesh is on, else written as a
    /// shareable JSON file the reporter hands over.
    ///
    /// // SEAM: no protocol record for requests (row S-26).
    pub async fn request_attestation(
        &self,
        layer: String,
        payload: serde_json::Value,
    ) -> Result<AttestationLadder> {
        let idx =
            layer_index(&layer).ok_or_else(|| CoreError::Invalid(format!("layer {layer:?}")))?;
        let fields: BTreeMap<String, String> = payload
            .as_object()
            .map(|o| {
                o.iter()
                    .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        let me = self.identity_id().await.ok_or(CoreError::NoIdentity)?;
        let now = self.now();
        match idx {
            0 | 1 => {
                let claim =
                    if idx == 0 {
                        let domain = fields.get("domain").cloned().ok_or_else(|| {
                            CoreError::Invalid("payload.domain is required".into())
                        })?;
                        AttestationClaim::DomainVerified { domain }
                    } else {
                        let get = |k: &str| {
                            fields.get(k).cloned().ok_or_else(|| {
                                CoreError::Invalid(format!("payload.{k} is required"))
                            })
                        };
                        AttestationClaim::CrossPlatformLink {
                            platform: get("platform")?,
                            profile_url: get("profile_url")?,
                            proof_url: get("proof_url")?,
                        }
                    };
                let att = self
                    .with_identity(|i| Ok(i.attest(me, claim, now, None)?))
                    .await?;
                let content = self.store_record(&att).await?;
                self.announce_notice(NoticeKind::Attestation, content).await;
            }
            _ => {
                let doc = self
                    .identity_document()
                    .await
                    .ok_or(CoreError::NoIdentity)?;
                let requester_agent = self.inner.state.read().await.this_device_agent.clone();
                let request = AttestationRequest {
                    v: ATTESTATION_REQUEST_VERSION,
                    requester: me,
                    layer: layer.clone(),
                    role: fields.get("role").cloned(),
                    beat: fields.get("beat").cloned(),
                    payload: fields
                        .iter()
                        .filter(|(k, _)| !matches!(k.as_str(), "role" | "beat" | "agent_id"))
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect(),
                    requester_document: doc,
                    requester_agent,
                    requested_at: now,
                };
                let signed = self
                    .with_identity(|i| Ok(i.sign(&request_context(), request)?))
                    .await?;
                let bytes = signed.canonical_bytes()?;
                let id = ContentHash::of(&bytes).to_hex();
                let dir = self.data_dir().join("requests");
                std::fs::create_dir_all(&dir).map_err(|e| io_err(&dir, e))?;
                let path = dir.join(format!("{id}.json"));
                let message = AppMessage::AttestationRequest {
                    request: serde_json::from_slice(&bytes)?,
                };
                let message_bytes = serde_json::to_vec(&message)?;
                std::fs::write(&path, &message_bytes).map_err(|e| io_err(&path, e))?;
                let mut delivered_to = None;
                if let (Some(agent), Some(client)) =
                    (fields.get("agent_id"), self.inner.mesh.client().await)
                {
                    let opts = DirectSendOptions {
                        logical_id: Some(format!("attreq-{}", &id[..32])),
                        require_durable_app_ack: None,
                    };
                    match client.direct_send(agent, &message_bytes, &opts).await {
                        Ok(_) => delivered_to = Some(agent.clone()),
                        Err(e) => log::error!("[daylight-app-core] request dm: {e}"),
                    }
                }
                let mut st = self.inner.state.write().await;
                st.pending_requests.retain(|p| p.layer != layer);
                st.pending_requests.push(PendingRequest {
                    id,
                    layer: layer.clone(),
                    created_at: now,
                    path,
                    delivered_to,
                });
                st.skipped_layers.remove(&layer);
            }
        }
        self.save_state().await?;
        self.list_attestations().await
    }

    /// Accept an app message (a DM body, or a JSON file someone shared):
    /// verify what is inside and file it.
    pub async fn receive_app_message(
        &self,
        bytes: &[u8],
        sender_agent: Option<&str>,
    ) -> Result<()> {
        let message: AppMessage = serde_json::from_slice(bytes)?;
        match message {
            AppMessage::AttestationRequest { request } => {
                let signed: SignedRecord<AttestationRequest> =
                    serde_json::from_value(request.clone())?;
                verify_signed_json(
                    &request,
                    &request_context(),
                    ExpectedSigner::Identity(&signed.record.requester),
                )?;
                verify_identity_document(&signed.record.requester_document)?;
                if signed.record.requester_document.record.id != signed.record.requester {
                    return Err(CoreError::Invalid(
                        "request carries another identity's document".into(),
                    ));
                }
                let id =
                    ContentHash::of(&daylight_protocol::canonical::canonicalize_value(&request)?)
                        .to_hex();
                // The requester's document is public and useful to the
                // index regardless.
                let _ = self
                    .inner
                    .records
                    .write()
                    .await
                    .ingest_value(serde_json::to_value(&signed.record.requester_document)?);
                let mut st = self.inner.state.write().await;
                if !st.inbound_requests.iter().any(|r| r.id == id) {
                    st.inbound_requests.push(InboundRequest {
                        id,
                        request: signed,
                        received_at: self.now(),
                        sender_agent: sender_agent.map(String::from),
                    });
                }
            }
            AppMessage::Record { record } => {
                let bytes = serde_json::to_vec(&record)?;
                self.ingest(&bytes, None).await?;
            }
        }
        self.save_state().await
    }

    /// Endorsement requests addressed to the local identity.
    pub async fn list_endorsement_requests(&self) -> Result<Vec<EndorsementRequest>> {
        let inbound = self.inner.state.read().await.inbound_requests.clone();
        let ids: Vec<_> = inbound.iter().map(|r| r.request.record.requester).collect();
        let ctx = self.trust_ctx(&ids).await;
        let mut out = Vec::with_capacity(inbound.len());
        for r in inbound {
            let req = &r.request.record;
            if !matches!(
                req.layer.as_str(),
                "outlet_endorsement" | "peer_endorsement"
            ) {
                continue;
            }
            let stack = ctx.stack(req.requester);
            let rref = IdentityRef::for_id(req.requester);
            out.push(EndorsementRequest {
                id: r.id.clone(),
                from: RequesterRef {
                    identity_id: req.requester.to_hex(),
                    display_name: req.requester_document.record.display_name.clone(),
                    four_words: rref.four_word_address,
                    level: stack.level,
                    layers: stack
                        .layers
                        .iter()
                        .filter(|l| l.strength > 0.0)
                        .map(|l| LAYER_NAMES[l.layer as usize].to_string())
                        .collect(),
                },
                layer: req.layer.clone(),
                role: req.role.clone(),
                beat: req.beat.clone(),
                received_at: r.received_at,
            });
        }
        out.sort_by_key(|r| (r.received_at, r.id.clone()));
        Ok(out)
    }

    /// Sign or decline an endorsement request. Signing issues the
    /// attestation, stores it, ingests it, announces it, and sends it
    /// back to the requester's agent when one is known.
    pub async fn endorse(&self, request_id: String, decision: String) -> Result<()> {
        let inbound = {
            let st = self.inner.state.read().await;
            st.inbound_requests
                .iter()
                .find(|r| r.id == request_id)
                .cloned()
                .ok_or_else(|| CoreError::NotFound(format!("request {request_id}")))?
        };
        match decision.as_str() {
            "decline" => {}
            "sign" => {
                let req = &inbound.request.record;
                let me_doc = self
                    .identity_document()
                    .await
                    .ok_or(CoreError::NoIdentity)?;
                let claim = match req.layer.as_str() {
                    "outlet_endorsement" => {
                        if me_doc.record.kind != IdentityKind::Outlet {
                            return Err(CoreError::Invalid(
                                "only an outlet identity issues outlet endorsements".into(),
                            ));
                        }
                        AttestationClaim::OutletEndorsement {
                            role: req.role.clone().unwrap_or_else(|| "contributor".into()),
                        }
                    }
                    "peer_endorsement" => AttestationClaim::PeerEndorsement {
                        beat: req.beat.clone(),
                    },
                    other => {
                        return Err(CoreError::Invalid(format!(
                            "layer {other:?} is not something another identity signs on request"
                        )))
                    }
                };
                let subject = req.requester;
                let now = self.now();
                let att = self
                    .with_identity(|i| Ok(i.attest(subject, claim, now, None)?))
                    .await?;
                let content = self.store_record(&att).await?;
                self.announce_notice(NoticeKind::Attestation, content).await;
                if let (Some(agent), Some(client)) = (
                    req.requester_agent
                        .as_deref()
                        .or(inbound.sender_agent.as_deref()),
                    self.inner.mesh.client().await,
                ) {
                    let message = AppMessage::Record {
                        record: serde_json::to_value(&att)?,
                    };
                    let opts = DirectSendOptions {
                        logical_id: Some(format!(
                            "att-{}",
                            &request_id[..32.min(request_id.len())]
                        )),
                        require_durable_app_ack: None,
                    };
                    if let Err(e) = client
                        .direct_send(agent, &serde_json::to_vec(&message)?, &opts)
                        .await
                    {
                        log::error!("[daylight-app-core] attestation dm: {e}");
                    }
                }
            }
            other => {
                return Err(CoreError::Invalid(format!(
                    "decision {other:?} is not sign | decline"
                )))
            }
        }
        {
            let mut st = self.inner.state.write().await;
            st.inbound_requests.retain(|r| r.id != request_id);
        }
        self.save_state().await
    }

    /// Revoke an attestation this identity issued, publicly.
    pub(crate) async fn revoke_attestation(&self, hash: ContentHash, reason: &str) -> Result<()> {
        let me = self.identity_id().await.ok_or(CoreError::NoIdentity)?;
        {
            let vault = self.inner.vault.read().await;
            let held = vault
                .get(&hash)
                .ok_or_else(|| CoreError::NotFound(format!("attestation {hash}")))?;
            match &held.record {
                crate::vault::VaultRecord::Attestation(a) if a.record.issuer == me => {}
                crate::vault::VaultRecord::Attestation(_) => {
                    return Err(CoreError::Invalid(
                        "only the issuer can revoke an attestation".into(),
                    ))
                }
                _ => return Err(CoreError::Invalid(format!("{hash} is not an attestation"))),
            }
        }
        let target = self.resolve_ref(&hash).await;
        let now = self.now();
        let rev = self
            .with_identity(|i| Ok(i.revoke(target, RevocationTarget::Attestation, reason, now)?))
            .await?;
        let content = self.store_record(&rev).await?;
        self.announce_notice(NoticeKind::Revocation, content).await;
        Ok(())
    }
}
