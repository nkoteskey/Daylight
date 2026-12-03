//! The escrow seam: where a bond's funds sit and the only two ways they
//! move (slash on a proven verdict, release to the funder after lock).
//!
//! `MemoryEscrow` is the only implementation. **Owner decision
//! 2026-09-05: wait for Autonomi's Trusted Data Layer.** The production
//! implementation, `AutonomiTdlEscrow`, is written when TDL exposes
//! stake/slash-on-proof from the pinned stack (`docs/ARCHITECTURE.md`
//! S-9). No interim USDC contract on Base is built, and no stub type
//! for TDL exists here on purpose: a placeholder that compiles invites a
//! bond chip that renders.
//!
//! Slashed funds never flow to Daylight operations (ADR-0010): a
//! platform that earns from slashing has an incentive to slash. The
//! [`SlashDestination`] is fixed at construction; which one the owner
//! picks, and whether the challenger is reimbursed, are open owner
//! decisions (`docs/PRODUCT_PLAN.md` §8).

use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use daylight_protocol::{
    Bond, ContentHash, EscrowRef, IdentityId, SignedRecord, SlashProof, UnixMillis,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::predicates::Verdict;
use crate::records::{verify_bond, verify_proof_against_bond, verify_proof_signature, RecordError};

/// Escrow failures. `Err` always means "no funds moved".
#[derive(Debug, Error)]
pub enum EscrowError {
    /// The bond or proof did not verify or does not bind.
    #[error(transparent)]
    Record(#[from] RecordError),
    /// The bond names a different substrate than this escrow.
    #[error("bond is for substrate {found:?}, this escrow is {expected:?}")]
    WrongSubstrate {
        /// The bond's `escrow.substrate`.
        found: String,
        /// This escrow's substrate.
        expected: String,
    },
    /// No such bond in this escrow.
    #[error("unknown bond {0}")]
    UnknownBond(ContentHash),
    /// The bond is already held here.
    #[error("bond {0} already posted")]
    AlreadyBonded(ContentHash),
    /// The bond was already slashed; it can be neither slashed again nor
    /// released.
    #[error("bond {0} already slashed")]
    AlreadySlashed(ContentHash),
    /// The bond was already released to its funder.
    #[error("bond {0} already released")]
    AlreadyReleased(ContentHash),
    /// Release attempted before `locked_until`.
    #[error("bond is locked until {until} (now {now})")]
    Locked {
        /// `locked_until`.
        until: UnixMillis,
        /// The time given.
        now: UnixMillis,
    },
    /// Slash attempted on anything but `Verdict::Proven`.
    #[error("verdict is not proven: {0}")]
    NotProven(String),
    /// Substrate failure.
    #[error("backend: {0}")]
    Backend(String),
}

/// Result alias.
pub type Result<T> = std::result::Result<T, EscrowError>;

/// Where slashed funds go. **Owner decision pending** (ADR-0010,
/// `docs/PRODUCT_PLAN.md` §8): burn, or the fiscal sponsor's
/// public-interest fund. There is deliberately no variant for Daylight;
/// funds never route to operations.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SlashDestination {
    /// Destroyed.
    Burn,
    /// Sent to a named public-interest fund (fiscal sponsor).
    PublicInterestFund {
        /// The fund's name or address, as the owner records it.
        name: String,
    },
}

/// What a slash did. Reproducible: the bond and proof hashes are enough
/// for any reader to re-run the predicate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlashReceipt {
    /// The bond slashed.
    pub bond: ContentHash,
    /// The proof it was slashed on.
    pub proof: ContentHash,
    /// The identity whose bond it was.
    pub accused: IdentityId,
    /// Amount moved, in the bond asset's minor unit.
    pub amount_minor: u64,
    /// Where it went.
    pub destination: SlashDestination,
}

/// Where a held bond stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum BondState {
    /// Funds held; nothing has happened.
    Held,
    /// Slashed on a proof.
    Slashed {
        /// The proof.
        proof: ContentHash,
    },
    /// Returned to the funder after the lock.
    Released {
        /// The funder it went back to.
        to: IdentityId,
    },
}

/// The escrow seam (ADR-0010). Implementations must guarantee: funds
/// move only on [`Verdict::Proven`] or to the funder after
/// `locked_until`; a slashed bond is never released; a bond is never
/// slashed twice.
#[async_trait]
pub trait Escrow: Send + Sync {
    /// Take custody of a bond's funds. The bond must verify
    /// ([`verify_bond`]) and name this escrow's substrate.
    async fn bond(&self, bond: &SignedRecord<Bond>) -> Result<EscrowRef>;

    /// Funds currently held for a bond; zero once slashed or released.
    async fn balance(&self, r: &EscrowRef) -> Result<u64>;

    /// Move the bond's funds to the slash destination. Refuses anything
    /// but `Verdict::Proven`; re-verifies the bond, the proof's
    /// signature and the proof→bond binding.
    async fn slash(
        &self,
        bond: &SignedRecord<Bond>,
        proof: &SignedRecord<SlashProof>,
        verdict: Verdict,
    ) -> Result<SlashReceipt>;

    /// Return the funds to `bond.funder` once `now >= locked_until`.
    /// Returns the amount released.
    async fn release(&self, bond: &SignedRecord<Bond>, now: UnixMillis) -> Result<u64>;
}

#[derive(Debug, Clone)]
struct Entry {
    identity: IdentityId,
    funder: IdentityId,
    amount_minor: u64,
    locked_until: UnixMillis,
    state: BondState,
}

/// Process-local escrow. Tests and previews only; funds are numbers in
/// a map. Substrate name: [`MemoryEscrow::SUBSTRATE`].
///
/// **Pre-production seam** — `docs/ARCHITECTURE.md` S-9. Production is
/// `AutonomiTdlEscrow`, gated on TDL.
pub struct MemoryEscrow {
    destination: SlashDestination,
    entries: Mutex<HashMap<ContentHash, Entry>>,
    slashed_total: Mutex<u64>,
}

impl MemoryEscrow {
    /// The `EscrowRef::substrate` this escrow accepts.
    pub const SUBSTRATE: &'static str = "memory";

    /// An empty escrow that sends slashed funds to `destination`.
    pub fn new(destination: SlashDestination) -> Self {
        Self {
            destination,
            entries: Mutex::new(HashMap::new()),
            slashed_total: Mutex::new(0),
        }
    }

    /// The destination fixed at construction.
    pub fn destination(&self) -> &SlashDestination {
        &self.destination
    }

    /// Total slashed so far, in minor units.
    pub fn slashed_total(&self) -> u64 {
        *self.slashed_total.lock().expect("poisoned")
    }

    /// The state of a bond by its record hash, if held here.
    pub fn state(&self, bond: &ContentHash) -> Option<BondState> {
        self.entries
            .lock()
            .expect("poisoned")
            .get(bond)
            .map(|e| e.state.clone())
    }

    fn escrow_ref(bond: &ContentHash) -> EscrowRef {
        EscrowRef {
            substrate: Self::SUBSTRATE.to_string(),
            reference: bond.to_hex(),
        }
    }

    fn verified_hash(bond: &SignedRecord<Bond>) -> Result<ContentHash> {
        verify_bond(bond)?;
        Ok(bond.content_hash().map_err(RecordError::from)?)
    }
}

#[async_trait]
impl Escrow for MemoryEscrow {
    async fn bond(&self, bond: &SignedRecord<Bond>) -> Result<EscrowRef> {
        let hash = Self::verified_hash(bond)?;
        if bond.record.escrow.substrate != Self::SUBSTRATE {
            return Err(EscrowError::WrongSubstrate {
                found: bond.record.escrow.substrate.clone(),
                expected: Self::SUBSTRATE.to_string(),
            });
        }
        let mut entries = self.entries.lock().expect("poisoned");
        if entries.contains_key(&hash) {
            return Err(EscrowError::AlreadyBonded(hash));
        }
        entries.insert(
            hash,
            Entry {
                identity: bond.record.identity,
                funder: bond.record.funder,
                amount_minor: bond.record.amount_minor,
                locked_until: bond.record.locked_until,
                state: BondState::Held,
            },
        );
        Ok(Self::escrow_ref(&hash))
    }

    async fn balance(&self, r: &EscrowRef) -> Result<u64> {
        if r.substrate != Self::SUBSTRATE {
            return Err(EscrowError::WrongSubstrate {
                found: r.substrate.clone(),
                expected: Self::SUBSTRATE.to_string(),
            });
        }
        let hash = ContentHash::from_hex(&r.reference)
            .map_err(|e| EscrowError::Backend(format!("bad reference: {e}")))?;
        let entries = self.entries.lock().expect("poisoned");
        let e = entries.get(&hash).ok_or(EscrowError::UnknownBond(hash))?;
        Ok(match e.state {
            BondState::Held => e.amount_minor,
            _ => 0,
        })
    }

    async fn slash(
        &self,
        bond: &SignedRecord<Bond>,
        proof: &SignedRecord<SlashProof>,
        verdict: Verdict,
    ) -> Result<SlashReceipt> {
        // Order matters: nothing about the state is touched until every
        // check passes, and the verdict check is first so an unproven
        // proof cannot even probe bond state.
        match verdict {
            Verdict::Proven => {}
            Verdict::NotProven { reason } => return Err(EscrowError::NotProven(reason)),
        }
        let hash = Self::verified_hash(bond)?;
        verify_proof_signature(proof)?;
        verify_proof_against_bond(proof, bond)?;
        let proof_hash = proof.content_hash().map_err(RecordError::from)?;

        let mut entries = self.entries.lock().expect("poisoned");
        let e = entries
            .get_mut(&hash)
            .ok_or(EscrowError::UnknownBond(hash))?;
        match &e.state {
            BondState::Held => {}
            BondState::Slashed { .. } => return Err(EscrowError::AlreadySlashed(hash)),
            BondState::Released { .. } => return Err(EscrowError::AlreadyReleased(hash)),
        }
        e.state = BondState::Slashed { proof: proof_hash };
        *self.slashed_total.lock().expect("poisoned") += e.amount_minor;
        Ok(SlashReceipt {
            bond: hash,
            proof: proof_hash,
            accused: e.identity,
            amount_minor: e.amount_minor,
            destination: self.destination.clone(),
        })
    }

    async fn release(&self, bond: &SignedRecord<Bond>, now: UnixMillis) -> Result<u64> {
        let hash = Self::verified_hash(bond)?;
        let mut entries = self.entries.lock().expect("poisoned");
        let e = entries
            .get_mut(&hash)
            .ok_or(EscrowError::UnknownBond(hash))?;
        match &e.state {
            BondState::Held => {}
            BondState::Slashed { .. } => return Err(EscrowError::AlreadySlashed(hash)),
            BondState::Released { .. } => return Err(EscrowError::AlreadyReleased(hash)),
        }
        if now < e.locked_until {
            return Err(EscrowError::Locked {
                until: e.locked_until,
                now,
            });
        }
        // Only ever to the funder: the payee is the signed record's
        // `funder`, not a caller-supplied address.
        e.state = BondState::Released { to: e.funder };
        Ok(e.amount_minor)
    }
}
