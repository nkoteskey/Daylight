//! # daylight-accountability
//!
//! The third layer (ADR-0010, `docs/PRODUCT_PLAN.md` §1.3): an
//! **optional bond** an identity (or a third party on its behalf) posts
//! into escrow, and the **five machine-provable offenses** that are the
//! only things that can take it. Nothing here can express "the story was
//! false"; there is no proof system for truth, only for consistency and
//! forgery, and Daylight is not a judge.
//!
//! ## What is here
//!
//! - [`records`] — post a [`Bond`], file a [`SlashProof`], verify both
//!   (signature over the JSON as received, signer binding, proof→bond
//!   binding).
//! - [`predicates`] — one pure, deterministic, fail-closed function per
//!   [`Offense`]. No I/O: they take [`Loaded`] records and return a
//!   [`Verdict`]. Any reader can re-run them.
//! - [`escrow`] — the [`Escrow`] trait and [`MemoryEscrow`]. Slash only
//!   on `Proven`; release only to the funder after the lock; a slashed
//!   bond is never released; a bond is never slashed twice.
//! - [`evaluate_proof`] — the driver: fetch every referenced record
//!   through `daylight-storage`, verify, run the predicate, and slash
//!   only on `Proven`.
//!
//! ## What is not here, and why
//!
//! **`AutonomiTdlEscrow` is the production target.** Owner decision
//! 2026-09-05: wait for Autonomi's Trusted Data Layer; no interim USDC
//! escrow on Base. It is written when TDL exposes stake/slash-on-proof
//! from the pinned stack (`docs/ARCHITECTURE.md` S-9). There is no stub
//! type for it here on purpose. Until then live bonds are not accepted
//! and the bond chip does not render.
//!
//! ## The Score never reads this
//!
//! `daylight-score` does not depend on this crate and
//! `VerificationReport` has no field for a bond or a verdict. A bonded
//! and an unbonded identity with identical records get byte-identical
//! Scores; a slashed one too. That is asserted by test. Bonds are shown
//! as a chip beside the attestation stack; unbonded is never a mark
//! against anyone.

#![forbid(unsafe_code)]

pub mod escrow;
pub mod loaded;
pub mod predicates;
pub mod records;

pub use daylight_protocol::{Bond, EscrowRef, ForgedItem, Offense, SlashProof};
pub use escrow::{BondState, Escrow, EscrowError, MemoryEscrow, SlashDestination, SlashReceipt};
pub use loaded::{hash_of_json, LoadError, Loaded};
pub use predicates::{
    equivocation, issuer_fraud, provenance_forgery, revoked_key_use, sybil_self_endorsement,
    C2paCheck, EquivocationInput, EvidenceRecord, ForgeryEvidence, NoC2paCheck, PredicateError,
    RevokedKeyUseInput, Verdict,
};
pub use records::{
    file_proof, post_bond, verify_bond, verify_bond_json, verify_proof_against_bond,
    verify_proof_signature, verify_proof_signature_json, BondInput, ProofInput, RecordError,
};

use daylight_protocol::{
    contexts, Attestation, ContentHash, ContentRef, DeviceEnrollment, IdentityDocument, IdentityId,
    KeyRotation, Publication, Revocation, SignedRecord, UnixMillis,
};
use daylight_publish::PublishError;
use daylight_storage::{fetch_verified, ContentStore, StorageError};
use serde::de::DeserializeOwned;
use serde_json::Value;
use thiserror::Error;

/// Failures that stop an evaluation before a verdict is reached. A
/// verdict of `NotProven` is **not** an error; it is a result.
#[derive(Debug, Error)]
pub enum EvaluateError {
    /// The proof or the bond does not verify or bind. Nothing is
    /// evaluated for an invalid proof.
    #[error(transparent)]
    Record(#[from] RecordError),
    /// The storage layer failed in a way that is not "absent" or
    /// "corrupt" (those are `NotProven`): network, disk, backend.
    #[error(transparent)]
    Storage(StorageError),
    /// The escrow refused the slash. `AlreadySlashed` is reported in the
    /// [`Evaluation`] instead, since a second client re-running a proof
    /// is expected.
    #[error(transparent)]
    Escrow(#[from] EscrowError),
    /// A predicate input was not a Daylight record.
    #[error(transparent)]
    Predicate(#[from] PredicateError),
}

/// Result alias.
pub type Result<T> = std::result::Result<T, EvaluateError>;

/// What the escrow did after the verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlashOutcome {
    /// The verdict was `Proven` and the bond was slashed.
    Slashed(SlashReceipt),
    /// The verdict was `NotProven`; the escrow was not called.
    NotAttempted,
    /// The verdict was `Proven` but this bond was already slashed (a
    /// second client evaluating the same proof, or a second proof
    /// against a bond already taken).
    AlreadySlashed,
}

/// The result of evaluating one proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evaluation {
    /// Hash of the proof record.
    pub proof: ContentHash,
    /// Hash of the bond record.
    pub bond: ContentHash,
    /// The accused identity (the bond's `identity`).
    pub accused: IdentityId,
    /// The verdict. Identical on every client given the same records.
    pub verdict: Verdict,
    /// What happened to the bond.
    pub outcome: SlashOutcome,
}

/// Inputs an evaluation needs that are not records: the storage-observed
/// time of the offending record for revoked-key use, and a C2PA checker.
pub struct EvaluationOptions<'a> {
    /// When storage first observed the record named by a
    /// `RevokedKeyUse` offense. `ContentStore` does not expose
    /// observation times yet (the Autonomi backend will, F-1;
    /// `docs/ARCHITECTURE.md` S-10); without one that offense is `NotProven`.
    pub observed_at: Option<UnixMillis>,
    /// The C2PA checker for `ProvenanceForgery { item: Manifest }`.
    pub c2pa: &'a dyn C2paCheck,
}

impl Default for EvaluationOptions<'static> {
    fn default() -> Self {
        Self {
            observed_at: None,
            c2pa: &NoC2paCheck,
        }
    }
}

/// Evaluate a proof with default options: no observed time, no C2PA
/// checker. See [`evaluate_proof_with`].
pub async fn evaluate_proof<S: ContentStore + ?Sized, E: Escrow + ?Sized>(
    store: &S,
    escrow: &E,
    proof: &SignedRecord<SlashProof>,
) -> Result<Evaluation> {
    evaluate_proof_with(store, escrow, proof, &EvaluationOptions::default()).await
}

/// Evaluate a proof.
///
/// 1. Verify the proof's signature (signer is `challenger`).
/// 2. Fetch the bond through [`fetch_verified`], verify it (signer is
///    `funder`), and bind the proof to it (`accused == bond.identity`,
///    `proof.bond.hash == hash(bond)`). Failure here is an error, not a
///    verdict: an invalid proof is not evaluated.
/// 3. Fetch every record the offense names, through the storage seam
///    (ADR-0005). A record that is absent, corrupt, or not of the type
///    the offense requires makes the verdict `NotProven`.
/// 4. Run the predicate.
/// 5. Only on `Proven`, call `escrow.slash`.
///
/// The Score never reads the result.
pub async fn evaluate_proof_with<S: ContentStore + ?Sized, E: Escrow + ?Sized>(
    store: &S,
    escrow: &E,
    proof: &SignedRecord<SlashProof>,
    options: &EvaluationOptions<'_>,
) -> Result<Evaluation> {
    verify_proof_signature(proof)?;
    let proof_hash = proof.content_hash().map_err(RecordError::from)?;

    let bond_bytes = fetch_verified(store, &proof.record.bond)
        .await
        .map_err(EvaluateError::Storage)?;
    let bond_raw: Value = serde_json::from_slice(&bond_bytes)
        .map_err(|e| RecordError::Malformed(format!("bond: {e}")))?;
    let bond = verify_bond_json(&bond_raw)?;
    verify_proof_against_bond(proof, &bond)?;
    let bond_hash = proof.record.bond.hash;
    let accused = bond.record.identity;

    let verdict = match run(store, &accused, &proof.record.offense, options).await {
        Ok(v) => v,
        Err(Miss::Not(reason)) => Verdict::NotProven { reason },
        Err(Miss::Fatal(e)) => return Err(e),
    };

    let outcome = if verdict.is_proven() {
        match escrow.slash(&bond, proof, Verdict::Proven).await {
            Ok(receipt) => SlashOutcome::Slashed(receipt),
            Err(EscrowError::AlreadySlashed(_)) => SlashOutcome::AlreadySlashed,
            Err(e) => return Err(e.into()),
        }
    } else {
        SlashOutcome::NotAttempted
    };

    Ok(Evaluation {
        proof: proof_hash,
        bond: bond_hash,
        accused,
        verdict,
        outcome,
    })
}

/// Internal: a record could not be brought to the predicate (`Not`,
/// becomes `NotProven`) or the evaluation cannot continue (`Fatal`).
enum Miss {
    Not(String),
    Fatal(EvaluateError),
}

impl From<StorageError> for Miss {
    fn from(e: StorageError) -> Self {
        match e {
            StorageError::NotFound(_) | StorageError::Integrity { .. } => Miss::Not(e.to_string()),
            other => Miss::Fatal(EvaluateError::Storage(other)),
        }
    }
}
impl From<PublishError> for Miss {
    fn from(e: PublishError) -> Self {
        match e {
            PublishError::Storage(s) => s.into(),
            other => Miss::Not(other.to_string()),
        }
    }
}
impl From<LoadError> for Miss {
    fn from(e: LoadError) -> Self {
        Miss::Not(e.to_string())
    }
}
impl From<PredicateError> for Miss {
    fn from(e: PredicateError) -> Self {
        Miss::Fatal(e.into())
    }
}

/// Fetch a ref with integrity checking and parse it as JSON.
async fn load_json<S: ContentStore + ?Sized>(
    store: &S,
    r: &ContentRef,
) -> std::result::Result<Value, Miss> {
    let bytes = fetch_verified(store, r).await?;
    serde_json::from_slice(&bytes).map_err(|e| Miss::Not(format!("{}: not JSON: {e}", r.hash)))
}

/// Fetch a ref and parse it as a signed record of type `T`.
async fn load<S: ContentStore + ?Sized, T: DeserializeOwned>(
    store: &S,
    r: &ContentRef,
) -> std::result::Result<Loaded<T>, Miss> {
    Ok(Loaded::from_json(load_json(store, r).await?)?)
}

/// Read the bytes at a ref's address with **no** integrity check, for
/// the forgery predicate, which wants to see the mismatch.
async fn raw_bytes<S: ContentStore + ?Sized>(
    store: &S,
    r: &ContentRef,
) -> std::result::Result<Vec<u8>, Miss> {
    let address = r
        .address
        .as_ref()
        .ok_or_else(|| Miss::Not(format!("{}: no address to fetch", r.hash)))?;
    Ok(store.get(address).await?)
}

/// The signing context a stored signed record declares.
fn declared_context(raw: &Value) -> Option<&str> {
    raw.get("signature")?.get("context")?.as_str()
}

/// A publication head and its full chain, via `daylight-publish`.
async fn load_chain<S: ContentStore + ?Sized>(
    store: &S,
    head: &ContentRef,
) -> std::result::Result<Vec<Loaded<Publication>>, Miss> {
    let f = daylight_publish::fetch(store, head).await?;
    let hist = daylight_publish::history(store, &f).await?;
    hist.into_iter()
        .map(|f| Loaded::try_from(f).map_err(Miss::from))
        .collect()
}

async fn run<S: ContentStore + ?Sized>(
    store: &S,
    accused: &IdentityId,
    offense: &Offense,
    options: &EvaluationOptions<'_>,
) -> std::result::Result<Verdict, Miss> {
    match offense {
        Offense::Equivocation { a, b } => {
            let raw_a = load_json(store, a).await?;
            let raw_b = load_json(store, b).await?;
            match (declared_context(&raw_a), declared_context(&raw_b)) {
                (Some(contexts::PUBLICATION), Some(contexts::PUBLICATION)) => {
                    let chain_a = load_chain(store, a).await?;
                    let chain_b = load_chain(store, b).await?;
                    Ok(equivocation(
                        accused,
                        &EquivocationInput::Publications {
                            a: &chain_a,
                            b: &chain_b,
                        },
                    )?)
                }
                (Some(contexts::KEY_ROTATION), Some(contexts::KEY_ROTATION)) => {
                    let ra: Loaded<KeyRotation> = Loaded::from_json(raw_a)?;
                    let rb: Loaded<KeyRotation> = Loaded::from_json(raw_b)?;
                    Ok(equivocation(
                        accused,
                        &EquivocationInput::KeyRotations { a: &ra, b: &rb },
                    )?)
                }
                _ => Err(Miss::Not(
                    "a and b are not both publications or both key rotations".into(),
                )),
            }
        }
        Offense::ProvenanceForgery { publication, item } => {
            let p: Loaded<Publication> =
                Loaded::try_from(daylight_publish::fetch(store, publication).await?)?;
            match item {
                ForgedItem::ContentRef { content } => {
                    let fetched = raw_bytes(store, content).await?;
                    Ok(provenance_forgery(
                        accused,
                        &p,
                        item,
                        &ForgeryEvidence::ContentRef { fetched: &fetched },
                    )?)
                }
                ForgedItem::Manifest { index } => {
                    let m = p
                        .record
                        .record
                        .media
                        .get(*index as usize)
                        .ok_or_else(|| Miss::Not(format!("no media item at index {index}")))?;
                    let mref = m
                        .c2pa_manifest
                        .as_ref()
                        .ok_or_else(|| Miss::Not(format!("media[{index}] claims no manifest")))?;
                    let media = raw_bytes(store, &m.content).await?;
                    let manifest = raw_bytes(store, mref).await?;
                    Ok(provenance_forgery(
                        accused,
                        &p,
                        item,
                        &ForgeryEvidence::Manifest {
                            media: &media,
                            manifest: &manifest,
                            check: options.c2pa,
                        },
                    )?)
                }
                ForgedItem::Attestation { attestation } => {
                    let raw = load_json(store, attestation).await?;
                    Ok(provenance_forgery(
                        accused,
                        &p,
                        item,
                        &ForgeryEvidence::Attestation { attestation: &raw },
                    )?)
                }
            }
        }
        Offense::SybilSelfEndorsement {
            attestation,
            evidence,
        } => {
            let att: Loaded<Attestation> = load(store, attestation).await?;
            let ev = load_evidence(store, evidence).await?;
            Ok(sybil_self_endorsement(accused, &att, &ev)?)
        }
        Offense::IssuerFraud {
            attestation,
            evidence,
        } => {
            let att: Loaded<Attestation> = load(store, attestation).await?;
            let ev = load_evidence(store, evidence).await?;
            Ok(issuer_fraud(accused, &att, &ev)?)
        }
        Offense::RevokedKeyUse { record, revocation } => {
            let record = load_json(store, record).await?;
            let rev: Loaded<Revocation> = load(store, revocation).await?;
            let doc: Loaded<IdentityDocument> = load(store, &rev.record.record.target).await?;
            Ok(revoked_key_use(
                accused,
                &RevokedKeyUseInput {
                    record: &record,
                    observed_at: options.observed_at,
                    revocation: &rev,
                    revoked_document: &doc,
                },
            )?)
        }
    }
}

/// Load evidence refs, keeping those that are device enrollments or
/// bonds. Anything else is dropped: it cannot show an intersection.
async fn load_evidence<S: ContentStore + ?Sized>(
    store: &S,
    refs: &[ContentRef],
) -> std::result::Result<Vec<EvidenceRecord>, Miss> {
    let mut out = Vec::with_capacity(refs.len());
    for r in refs {
        let raw = load_json(store, r).await?;
        match declared_context(&raw) {
            Some(contexts::DEVICE_ENROLLMENT) => {
                let l: Loaded<DeviceEnrollment> = Loaded::from_json(raw)?;
                out.push(EvidenceRecord::DeviceEnrollment(l));
            }
            Some(contexts::BOND) => {
                let l: Loaded<Bond> = Loaded::from_json(raw)?;
                out.push(EvidenceRecord::Bond(l));
            }
            _ => {}
        }
    }
    Ok(out)
}
