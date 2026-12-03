//! The trust-and-accountability record vault.
//!
//! `daylight_publish::index::RecordIndex` holds publications, discourse
//! records and identity documents and refuses everything else. The
//! byline stack, the device list, the bond chip and PANIC all need the
//! records it refuses — attestations, device enrollments, revocations,
//! key rotations, bonds and slash proofs — so this module keeps them the
//! same way: one canonical-JSON file per record under a directory,
//! **signature and signer binding verified before anything is indexed**
//! and re-verified on every open, so a tampered file is reported, not
//! loaded.
//!
//! Like the index, this is a per-device cache of public signed records;
//! article bytes never live here (ADR-0005).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use daylight_accountability::{verify_bond_json, verify_proof_signature_json};
use daylight_identity::{verify_signed_json, ExpectedSigner};
use daylight_protocol::{
    canonical::canonicalize_value, contexts, Attestation, Bond, ContentHash, DeviceEnrollment,
    IdentityId, KeyRotation, Revocation, RevocationTarget, SignedRecord, SigningContext,
    SlashProof,
};
use serde_json::Value;

use crate::error::{io_err, CoreError, Result};

/// A verified vault record.
#[derive(Debug, Clone)]
pub enum VaultRecord {
    /// An attestation.
    Attestation(SignedRecord<Attestation>),
    /// A device enrollment.
    Enrollment(SignedRecord<DeviceEnrollment>),
    /// A revocation.
    Revocation(SignedRecord<Revocation>),
    /// A key rotation.
    Rotation(SignedRecord<KeyRotation>),
    /// A bond.
    Bond(SignedRecord<Bond>),
    /// A slash proof (its signature only; the offense is not evaluated here).
    SlashProof(SignedRecord<SlashProof>),
}

impl VaultRecord {
    /// The signing context this record was verified under.
    pub fn context(&self) -> &'static str {
        match self {
            VaultRecord::Attestation(_) => contexts::ATTESTATION,
            VaultRecord::Enrollment(_) => contexts::DEVICE_ENROLLMENT,
            VaultRecord::Revocation(_) => contexts::REVOCATION,
            VaultRecord::Rotation(_) => contexts::KEY_ROTATION,
            VaultRecord::Bond(_) => contexts::BOND,
            VaultRecord::SlashProof(_) => contexts::SLASH_PROOF,
        }
    }
}

/// True when `context` names a record type the vault holds.
pub fn is_vault_context(context: &str) -> bool {
    matches!(
        context,
        contexts::ATTESTATION
            | contexts::DEVICE_ENROLLMENT
            | contexts::REVOCATION
            | contexts::KEY_ROTATION
            | contexts::BOND
            | contexts::SLASH_PROOF
    )
}

/// One held record with the JSON it was verified from.
#[derive(Debug, Clone)]
pub struct Held {
    /// Content hash of the canonical JSON.
    pub hash: ContentHash,
    /// The record.
    pub record: VaultRecord,
    /// As ingested.
    pub raw: Value,
}

/// The vault.
#[derive(Default)]
pub struct Vault {
    dir: Option<PathBuf>,
    records: BTreeMap<ContentHash, Held>,
    /// Content hashes named by verified revocations, with the revoker and time.
    revoked: BTreeMap<ContentHash, (IdentityId, u64)>,
}

impl Vault {
    /// In-memory only.
    pub fn new() -> Self {
        Self::default()
    }

    /// Persisted under `dir`; every file is re-verified on open.
    pub fn open(dir: impl Into<PathBuf>) -> Result<Self> {
        let dir = dir.into();
        std::fs::create_dir_all(&dir).map_err(|e| io_err(&dir, e))?;
        let mut v = Self {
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
            let raw: Value = serde_json::from_slice(&bytes)?;
            v.ingest_inner(raw, false)?;
        }
        Ok(v)
    }

    /// Number of records held.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// True when nothing is held.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Verify and hold a record given as JSON. Idempotent.
    pub fn ingest_value(&mut self, raw: Value) -> Result<ContentHash> {
        self.ingest_inner(raw, true)
    }

    /// Verify and hold a record given as raw bytes.
    pub fn ingest(&mut self, bytes: &[u8]) -> Result<ContentHash> {
        let raw: Value = serde_json::from_slice(bytes)?;
        self.ingest_value(raw)
    }

    /// Hold a record this process just signed (serialises it first).
    pub fn ingest_record<T: serde::Serialize>(
        &mut self,
        record: &SignedRecord<T>,
    ) -> Result<ContentHash> {
        self.ingest_value(serde_json::to_value(record)?)
    }

    fn ingest_inner(&mut self, raw: Value, persist: bool) -> Result<ContentHash> {
        let context = raw
            .get("signature")
            .and_then(|s| s.get("context"))
            .and_then(Value::as_str)
            .ok_or_else(|| CoreError::Invalid("record has no signature.context".into()))?
            .to_string();
        let hash = ContentHash::of(&canonicalize_value(&raw)?);
        if self.records.contains_key(&hash) {
            return Ok(hash);
        }
        let record = parse_vault_record(&context, &raw)?;
        if persist {
            if let Some(dir) = &self.dir {
                let bytes = canonicalize_value(&raw)?;
                let path = dir.join(format!("{}.json", hash.to_hex()));
                let tmp = path.with_extension("tmp");
                std::fs::write(&tmp, &bytes).map_err(|e| io_err(&tmp, e))?;
                std::fs::rename(&tmp, &path).map_err(|e| io_err(&path, e))?;
            }
        }
        if let VaultRecord::Revocation(r) = &record {
            self.revoked
                .insert(r.record.target.hash, (r.record.issuer, r.record.revoked_at));
        }
        self.records.insert(hash, Held { hash, record, raw });
        Ok(hash)
    }

    /// Any record by hash.
    pub fn get(&self, hash: &ContentHash) -> Option<&Held> {
        self.records.get(hash)
    }

    /// Every held record.
    pub fn all(&self) -> impl Iterator<Item = &Held> {
        self.records.values()
    }

    /// Every attestation, in hash order.
    pub fn attestations(&self) -> Vec<SignedRecord<Attestation>> {
        self.records
            .values()
            .filter_map(|h| match &h.record {
                VaultRecord::Attestation(a) => Some(a.clone()),
                _ => None,
            })
            .collect()
    }

    /// Every attestation with its hash.
    pub fn attestations_with_hash(&self) -> Vec<(ContentHash, SignedRecord<Attestation>)> {
        self.records
            .values()
            .filter_map(|h| match &h.record {
                VaultRecord::Attestation(a) => Some((h.hash, a.clone())),
                _ => None,
            })
            .collect()
    }

    /// Every revocation.
    pub fn revocations(&self) -> Vec<SignedRecord<Revocation>> {
        self.records
            .values()
            .filter_map(|h| match &h.record {
                VaultRecord::Revocation(r) => Some(r.clone()),
                _ => None,
            })
            .collect()
    }

    /// Revocations of `kind`.
    pub fn revocations_of(&self, kind: RevocationTarget) -> Vec<SignedRecord<Revocation>> {
        self.revocations()
            .into_iter()
            .filter(|r| r.record.target_kind == kind)
            .collect()
    }

    /// Who revoked `hash` and when, if a held revocation names it.
    pub fn revoked_by(&self, hash: &ContentHash) -> Option<(IdentityId, u64)> {
        self.revoked.get(hash).copied()
    }

    /// True when a held revocation names `hash`.
    pub fn is_revoked(&self, hash: &ContentHash) -> bool {
        self.revoked.contains_key(hash)
    }

    /// Device enrollments for `identity`, with hashes, oldest first.
    pub fn enrollments_for(
        &self,
        identity: &IdentityId,
    ) -> Vec<(ContentHash, SignedRecord<DeviceEnrollment>)> {
        let mut v: Vec<_> = self
            .records
            .values()
            .filter_map(|h| match &h.record {
                VaultRecord::Enrollment(e) if e.record.identity == *identity => {
                    Some((h.hash, e.clone()))
                }
                _ => None,
            })
            .collect();
        v.sort_by_key(|(h, e)| (e.record.enrolled_at, *h));
        v
    }

    /// Bonds backing `identity`, newest first.
    pub fn bonds_for(&self, identity: &IdentityId) -> Vec<(ContentHash, SignedRecord<Bond>)> {
        let mut v: Vec<_> = self
            .records
            .values()
            .filter_map(|h| match &h.record {
                VaultRecord::Bond(b) if b.record.identity == *identity => Some((h.hash, b.clone())),
                _ => None,
            })
            .collect();
        v.sort_by_key(|(h, b)| (std::cmp::Reverse(b.record.posted_at), *h));
        v
    }

    /// Slash proofs naming `bond`.
    pub fn proofs_for_bond(
        &self,
        bond: &ContentHash,
    ) -> Vec<(ContentHash, SignedRecord<SlashProof>)> {
        self.records
            .values()
            .filter_map(|h| match &h.record {
                VaultRecord::SlashProof(p) if p.record.bond.hash == *bond => {
                    Some((h.hash, p.clone()))
                }
                _ => None,
            })
            .collect()
    }

    /// Key rotations retiring `from`.
    pub fn rotations_from(&self, from: &IdentityId) -> Vec<SignedRecord<KeyRotation>> {
        self.records
            .values()
            .filter_map(|h| match &h.record {
                VaultRecord::Rotation(r) if r.record.from_identity == *from => Some(r.clone()),
                _ => None,
            })
            .collect()
    }

    /// Every identity id that appears as an attestation issuer or subject,
    /// an enrolling identity, a revoker, a rotation endpoint, or a bond
    /// party — the set a directory lookup should cover.
    pub fn identities_mentioned(&self) -> BTreeSet<IdentityId> {
        let mut out = BTreeSet::new();
        for h in self.records.values() {
            match &h.record {
                VaultRecord::Attestation(a) => {
                    out.insert(a.record.issuer);
                    out.insert(a.record.subject);
                }
                VaultRecord::Enrollment(e) => {
                    out.insert(e.record.identity);
                }
                VaultRecord::Revocation(r) => {
                    out.insert(r.record.issuer);
                }
                VaultRecord::Rotation(r) => {
                    out.insert(r.record.from_identity);
                    out.insert(r.record.to_identity);
                }
                VaultRecord::Bond(b) => {
                    out.insert(b.record.identity);
                    out.insert(b.record.funder);
                }
                VaultRecord::SlashProof(p) => {
                    out.insert(p.record.challenger);
                    out.insert(p.record.accused);
                }
            }
        }
        out
    }

    /// Where records persist, if anywhere.
    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }
}

fn ctx(s: &str) -> SigningContext {
    SigningContext::new(s).expect("built-in contexts are valid")
}

fn typed<T: serde::de::DeserializeOwned>(raw: &Value) -> Result<SignedRecord<T>> {
    Ok(serde_json::from_value(raw.clone())?)
}

/// Parse and verify one record under `context`, binding the embedded key
/// to the record's own signer field.
pub fn parse_vault_record(context: &str, raw: &Value) -> Result<VaultRecord> {
    Ok(match context {
        contexts::ATTESTATION => {
            let r: SignedRecord<Attestation> = typed(raw)?;
            verify_signed_json(
                raw,
                &ctx(context),
                ExpectedSigner::Identity(&r.record.issuer),
            )?;
            VaultRecord::Attestation(r)
        }
        contexts::DEVICE_ENROLLMENT => {
            let r: SignedRecord<DeviceEnrollment> = typed(raw)?;
            verify_signed_json(
                raw,
                &ctx(context),
                ExpectedSigner::Identity(&r.record.identity),
            )?;
            VaultRecord::Enrollment(r)
        }
        contexts::REVOCATION => {
            let r: SignedRecord<Revocation> = typed(raw)?;
            verify_signed_json(
                raw,
                &ctx(context),
                ExpectedSigner::Identity(&r.record.issuer),
            )?;
            VaultRecord::Revocation(r)
        }
        contexts::KEY_ROTATION => {
            let r: SignedRecord<KeyRotation> = typed(raw)?;
            verify_signed_json(
                raw,
                &ctx(context),
                ExpectedSigner::Identity(&r.record.from_identity),
            )?;
            VaultRecord::Rotation(r)
        }
        contexts::BOND => VaultRecord::Bond(verify_bond_json(raw)?),
        contexts::SLASH_PROOF => VaultRecord::SlashProof(verify_proof_signature_json(raw)?),
        other => {
            return Err(CoreError::Invalid(format!(
                "the vault does not hold records under {other:?}"
            )))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use daylight_identity::Identity;
    use daylight_protocol::{AttestationClaim, ContentRef, IdentityKind};

    #[test]
    fn ingests_verifies_persists_and_rejects_tampering() {
        let tmp = tempfile::tempdir().unwrap();
        let outlet = Identity::create("O", IdentityKind::Outlet, 1).unwrap();
        let anika = Identity::create("A", IdentityKind::Reporter, 1).unwrap();
        let att = outlet
            .attest(
                anika.id(),
                AttestationClaim::OutletEndorsement {
                    role: "staff".into(),
                },
                2,
                None,
            )
            .unwrap();
        let mut v = Vault::open(tmp.path()).unwrap();
        let h = v.ingest_record(&att).unwrap();
        assert_eq!(v.ingest_record(&att).unwrap(), h, "idempotent");
        assert_eq!(v.attestations().len(), 1);

        let rev = outlet
            .revoke(
                ContentRef::local(h),
                RevocationTarget::Attestation,
                "left",
                3,
            )
            .unwrap();
        v.ingest_record(&rev).unwrap();
        assert!(v.is_revoked(&h));

        let again = Vault::open(tmp.path()).unwrap();
        assert_eq!(again.len(), 2);
        assert!(again.is_revoked(&h));

        let mut forged = serde_json::to_value(&att).unwrap();
        forged["record"]["claim"]["role"] = serde_json::json!("editor");
        assert!(Vault::new().ingest_value(forged).is_err());
        let mut wrong_issuer = serde_json::to_value(&att).unwrap();
        wrong_issuer["record"]["issuer"] = serde_json::json!(anika.id());
        assert!(Vault::new().ingest_value(wrong_issuer).is_err());
    }
}
