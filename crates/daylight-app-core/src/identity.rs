//! Identity and session commands: `whoami`, `create_identity`, devices,
//! rotation, recovery, PANIC.

use daylight_identity::{Identity, IdentityRef, RecoveryKit};
use daylight_protocol::{
    ContentRef, DeviceRole, IdentityDocument, IdentityKind, RevocationTarget, SignedRecord,
};
use daylight_x0x::NoticeKind;

use crate::error::{io_err, CoreError, Result};
use crate::views::kind_name;
use crate::wire::{
    CreateIdentityInput, DeviceView, IdentityView, Manages, MeshStatus, PanicReceipt,
    RecoveryStatus, Whoami,
};
use crate::{AppCore, RecoveryBlob, RecoveryShare, RECOVERY_THRESHOLD, RECOVERY_TOTAL};

/// PANIC is reversible by the recovery quorum for this long
/// (`DESIGN_CONTRACT_VERIFICATION.md` §Panic button).
pub const PANIC_REVERSIBLE_MS: u64 = 72 * 60 * 60 * 1000;

/// What `configure_recovery` produced: the status the command returns and
/// the shares the shell hands to guardians, once, then drops.
#[derive(Debug)]
pub struct RecoveryConfigured {
    /// For the command.
    pub status: RecoveryStatus,
    /// One per guardian. Never persisted by the core.
    pub shares: Vec<RecoveryShare>,
    /// Where the inert blob was written.
    pub blob_path: std::path::PathBuf,
}

impl AppCore {
    /// Session summary: identity (if any), devices, what it administers,
    /// mesh status. `source` is always `tauri` from a real core.
    pub async fn whoami(&self) -> Result<Whoami> {
        let identity = match self.identity_document().await {
            Some(doc) => Some(self.identity_view(&doc).await),
            None => None,
        };
        let devices = if identity.is_some() {
            self.list_devices().await?
        } else {
            Vec::new()
        };
        let manages = identity.as_ref().and_then(|iv| {
            // An outlet or institution identity administers itself: its
            // console is the newsroom key it holds. Delegated
            // administration has no record type yet.
            if iv.kind == "outlet" || iv.kind == "institution" {
                Some(Manages {
                    identity_id: iv.identity_id.clone(),
                    display_name: iv.display_name.clone(),
                    kind: iv.kind.clone(),
                })
            } else {
                None
            }
        });
        let mesh = match self.inner.mesh.health().await {
            Some(h) => MeshStatus {
                connected: h.ok,
                peers: h.peers as u32,
                last_sync_at: Some(self.now()),
            },
            None => MeshStatus {
                connected: false,
                peers: 0,
                last_sync_at: None,
            },
        };
        Ok(Whoami {
            identity,
            devices,
            manages,
            mesh,
            source: "tauri".into(),
        })
    }

    pub(crate) async fn identity_view(&self, doc: &SignedRecord<IdentityDocument>) -> IdentityView {
        let r = IdentityRef::for_id(doc.record.id);
        let recovery_configured = self.inner.state.read().await.recovery_configured;
        IdentityView {
            identity_id: doc.record.id.to_hex(),
            display_name: doc.record.display_name.clone(),
            kind: kind_name(doc.record.kind).to_string(),
            four_words: r.four_word_address,
            fingerprint: r.fingerprint,
            issued_at: doc.record.issued_at,
            recovery_configured,
        }
    }

    /// Create an identity key sealed in the keystore, publish its document
    /// to storage, enrol this device (when the mesh is on) and publish
    /// the pair to the directory.
    pub async fn create_identity(&self, input: CreateIdentityInput) -> Result<IdentityView> {
        if self.inner.identity.read().await.is_some() {
            return Err(CoreError::Invalid(
                "this install already has an identity; rotate or recover instead".into(),
            ));
        }
        let name = input.display_name.trim();
        if name.is_empty() {
            return Err(CoreError::Invalid("display name is required".into()));
        }
        let kind = match input.kind.as_str() {
            "reporter" => IdentityKind::Reporter,
            "outlet" => IdentityKind::Outlet,
            "institution" => IdentityKind::Institution,
            "credential_issuer" => IdentityKind::CredentialIssuer,
            other => {
                return Err(CoreError::Invalid(format!(
                    "kind {other:?} is not reporter | outlet | institution"
                )))
            }
        };
        let identity = Identity::create(name, kind, self.now())?;
        self.inner.keystore.save(&identity)?;
        let doc = identity.document().clone();
        *self.inner.identity.write().await = Some(identity);
        {
            let mut st = self.inner.state.write().await;
            st.recovery_configured = false;
        }
        self.publish_identity_document(&doc).await?;
        self.enroll_this_device().await?;
        self.save_state().await?;
        Ok(self.identity_view(&doc).await)
    }

    /// Enrol this device's agent under the identity and publish the pair
    /// to the directory. A no-op when the mesh is off.
    pub(crate) async fn enroll_this_device(&self) -> Result<()> {
        let Some(client) = self.inner.mesh.client().await else {
            return Ok(());
        };
        let enrollment = {
            let guard = self.inner.identity.read().await;
            let identity = guard.as_ref().ok_or(CoreError::NoIdentity)?;
            daylight_x0x::enroll_this_device(
                &client,
                identity,
                &self.inner.config.device_label,
                DeviceRole::Primary,
                self.now(),
            )
            .await?
        };
        self.store_record(&enrollment).await?;
        {
            let mut st = self.inner.state.write().await;
            st.this_device_agent = Some(enrollment.record.agent_id.0.clone());
        }
        let doc = self
            .identity_document()
            .await
            .ok_or(CoreError::NoIdentity)?;
        let directory = daylight_x0x::Directory::new(client);
        directory.join().await?;
        directory.publish_self(&doc, &enrollment).await?;
        Ok(())
    }

    /// Enrolled devices: enrollments in the vault for this identity minus
    /// the revoked ones.
    pub async fn list_devices(&self) -> Result<Vec<DeviceView>> {
        let me = self.identity_id().await.ok_or(CoreError::NoIdentity)?;
        let this_agent = self.inner.state.read().await.this_device_agent.clone();
        let vault = self.inner.vault.read().await;
        let now = self.now();
        Ok(vault
            .enrollments_for(&me)
            .into_iter()
            .filter(|(h, e)| !vault.is_revoked(h) && e.record.expires_at.is_none_or(|x| now < x))
            .map(|(_, e)| {
                let r = &e.record;
                let fp = r
                    .agent_id
                    .0
                    .get(0..16)
                    .map(|s| {
                        format!(
                            "{} · {} · {} · {}",
                            &s[0..4],
                            &s[4..8],
                            &s[8..12],
                            &s[12..16]
                        )
                    })
                    .unwrap_or_default();
                DeviceView {
                    agent_id: r.agent_id.0.clone(),
                    label: r.label.clone(),
                    role: match r.role {
                        DeviceRole::Primary => "primary",
                        DeviceRole::Secondary => "secondary",
                        DeviceRole::Offline => "offline",
                    }
                    .to_string(),
                    fingerprint: fp,
                    enrolled_at: r.enrolled_at,
                    last_seen: None,
                    this_device: this_agent.as_deref() == Some(r.agent_id.0.as_str()),
                }
            })
            .collect())
    }

    /// Revoke one device enrolment with a public Revocation.
    pub async fn revoke_device(&self, agent_id: String) -> Result<()> {
        let me = self.identity_id().await.ok_or(CoreError::NoIdentity)?;
        let targets: Vec<ContentRef> = {
            let vault = self.inner.vault.read().await;
            vault
                .enrollments_for(&me)
                .into_iter()
                .filter(|(h, e)| e.record.agent_id.0 == agent_id && !vault.is_revoked(h))
                .map(|(h, _)| ContentRef::local(h))
                .collect()
        };
        if targets.is_empty() {
            return Err(CoreError::NotFound(format!(
                "no enrolment for agent {agent_id}"
            )));
        }
        for target in targets {
            let target = self.resolve_ref(&target.hash).await;
            let rev = self
                .with_identity(|i| {
                    Ok(i.revoke(
                        target,
                        RevocationTarget::DeviceEnrollment,
                        "device revoked by its identity",
                        self.now(),
                    )?)
                })
                .await?;
            let content = self.store_record(&rev).await?;
            self.announce_notice(NoticeKind::Revocation, content).await;
        }
        Ok(())
    }

    /// Rotate the identity key: the old key signs the succession, both
    /// documents and the rotation land on storage, this device re-enrols
    /// under the successor, and the directory is updated.
    pub async fn rotate_key(&self) -> Result<IdentityView> {
        let (successor, rotation, old_doc) = {
            let guard = self.inner.identity.read().await;
            let identity = guard.as_ref().ok_or(CoreError::NoIdentity)?;
            let (s, r) = identity.rotate("scheduled", self.now())?;
            (s, r, identity.document().clone())
        };
        self.store_record(&old_doc).await?;
        let new_doc = successor.document().clone();
        self.inner.keystore.save(&successor)?;
        *self.inner.identity.write().await = Some(successor);
        {
            let mut st = self.inner.state.write().await;
            // A recovered identity is the same key; a rotated one is not.
            st.recovery_configured = false;
        }
        self.store_record(&rotation).await?;
        self.publish_identity_document(&new_doc).await?;
        // The old id's pointer now also names the successor's document so
        // a reader holding the old id can walk forward.
        daylight_storage::PointerIndex::set(
            &*self.inner.store,
            crate::IDENTITY_NAMESPACE,
            &old_doc.record.id.to_hex(),
            &self.resolve_ref(&new_doc.content_hash()?).await,
        )
        .await?;
        self.enroll_this_device().await?;
        self.save_state().await?;
        Ok(self.identity_view(&new_doc).await)
    }

    /// Set up 3-of-5 recovery: the inert blob is written under
    /// `<data_dir>/recovery/kit.json`; the shares are returned once for
    /// the shell to hand to guardians.
    ///
    /// // SEAM: shares are handed over out of band (row S-7); sealed
    /// distribution to guardian KEM keys is F-3.
    pub async fn configure_recovery(&self) -> Result<RecoveryConfigured> {
        let kit = self
            .with_identity(|i| {
                Ok(RecoveryKit::create(
                    i,
                    RECOVERY_THRESHOLD,
                    RECOVERY_TOTAL,
                    self.now(),
                )?)
            })
            .await?;
        let dir = self.data_dir().join("recovery");
        std::fs::create_dir_all(&dir).map_err(|e| io_err(&dir, e))?;
        let path = dir.join("kit.json");
        let bytes = serde_json::to_vec_pretty(&kit.blob)?;
        std::fs::write(&path, bytes).map_err(|e| io_err(&path, e))?;
        {
            let mut st = self.inner.state.write().await;
            st.recovery_configured = true;
        }
        self.save_state().await?;
        Ok(RecoveryConfigured {
            status: RecoveryStatus { configured: true },
            shares: kit.shares,
            blob_path: path,
        })
    }

    /// The recovery blob written by [`Self::configure_recovery`], if any.
    pub fn recovery_blob(&self) -> Result<Option<RecoveryBlob>> {
        let path = self.data_dir().join("recovery").join("kit.json");
        match std::fs::read(&path) {
            Ok(b) => Ok(Some(serde_json::from_slice(&b)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(io_err(&path, e)),
        }
    }

    /// Recover an identity on a fresh install from the blob and at least
    /// `threshold` shares; it is sealed into this install's keystore.
    pub async fn recover_identity(
        &self,
        blob: &RecoveryBlob,
        shares: &[RecoveryShare],
    ) -> Result<IdentityView> {
        if self.inner.identity.read().await.is_some() {
            return Err(CoreError::Invalid(
                "this install already has an identity".into(),
            ));
        }
        let identity = RecoveryKit::recover(blob, shares)?;
        self.inner.keystore.save(&identity)?;
        let doc = identity.document().clone();
        *self.inner.identity.write().await = Some(identity);
        self.inner
            .records
            .write()
            .await
            .ingest_value(serde_json::to_value(&doc)?)?;
        {
            let mut st = self.inner.state.write().await;
            // The same kit still opens the same key.
            st.recovery_configured = true;
        }
        self.enroll_this_device().await?;
        self.save_state().await?;
        Ok(self.identity_view(&doc).await)
    }

    /// PANIC: revoke every device enrolment and the identity document
    /// with signed Revocations, burn every channel, wipe local key
    /// material, announce. Recovery restores the identity, not the
    /// channels.
    ///
    /// // SEAM: the 72 h reversal window is reported, not enforced — no
    /// record type carries a quorum-signed restoration yet, and readers
    /// treat a document Revocation as final (row S-31).
    pub async fn panic(&self) -> Result<PanicReceipt> {
        let me = self.identity_id().await.ok_or(CoreError::NoIdentity)?;
        let now = self.now();
        let enrollments: Vec<ContentRef> = {
            let vault = self.inner.vault.read().await;
            vault
                .enrollments_for(&me)
                .into_iter()
                .filter(|(h, _)| !vault.is_revoked(h))
                .map(|(h, _)| ContentRef::local(h))
                .collect()
        };
        let mut revoked_devices = 0u32;
        for target in enrollments {
            let target = self.resolve_ref(&target.hash).await;
            let rev = self
                .with_identity(|i| {
                    Ok(i.revoke(target, RevocationTarget::DeviceEnrollment, "panic", now)?)
                })
                .await?;
            let content = self.store_record(&rev).await?;
            self.announce_notice(NoticeKind::Revocation, content).await;
            revoked_devices += 1;
        }
        let doc = self
            .identity_document()
            .await
            .ok_or(CoreError::NoIdentity)?;
        let doc_ref = self.store_record(&doc).await?;
        let rev = self
            .with_identity(|i| {
                Ok(i.revoke(
                    doc_ref,
                    RevocationTarget::IdentityDocument,
                    "panic: dormant; reversible by the recovery quorum for 72 h",
                    now,
                )?)
            })
            .await?;
        let revocation = self.store_record(&rev).await?;
        self.announce_notice(NoticeKind::Revocation, revocation.clone())
            .await;

        let burned_channels = self.burn_all_channels().await? as u32;

        self.inner.keystore.wipe()?;
        *self.inner.identity.write().await = None;
        {
            let mut st = self.inner.state.write().await;
            st.this_device_agent = None;
            st.recovery_configured = false;
            st.pending_requests.clear();
            st.inbound_requests.clear();
        }
        self.save_state().await?;
        Ok(PanicReceipt {
            revoked_devices,
            burned_channels,
            revocation_ref: revocation.hash.to_hex(),
            reversible_until: now + PANIC_REVERSIBLE_MS,
        })
    }
}
