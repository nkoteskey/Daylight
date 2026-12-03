//! Records for the accountability layer (ADR-0010): optional bonds and
//! the proofs that can take them.
//!
//! A [`Bond`] is a public statement that an identity (or a third party on
//! its behalf) has locked funds in an escrow that releases them only on a
//! valid [`SlashProof`]. A slash proof names one [`Offense`], each of which
//! is a deterministic predicate over other signed records: any client can
//! re-run it. Nothing here can express "the story was false"; that is
//! handled by [`crate::discourse::Challenge`] in the open.
//!
//! The escrow substrate is not modelled here. `EscrowRef` is an opaque
//! locator; `daylight-accountability` decides what it means.

use serde::{Deserialize, Serialize};

use crate::records::{ContentRef, IdentityId, UnixMillis};

/// Current bond record version.
pub const BOND_VERSION: u16 = 1;
/// Current slash-proof record version.
pub const SLASH_PROOF_VERSION: u16 = 1;

/// The only bond asset in v1. No Daylight token exists.
pub const BOND_ASSET_USDC: &str = "USDC";

/// A public bond. Signed under [`crate::signing::contexts::BOND`] by
/// `funder`. When `funder != identity` this is third-party bonding: the
/// funder underwrites the identity at the same slash conditions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bond {
    /// Record version, [`BOND_VERSION`].
    pub v: u16,
    /// The identity whose conduct the bond backs.
    pub identity: IdentityId,
    /// Who put up the funds and signs this record.
    pub funder: IdentityId,
    /// Amount in the asset's minor unit (USDC: 6 decimals).
    pub amount_minor: u64,
    /// Asset symbol; [`BOND_ASSET_USDC`] in v1.
    pub asset: String,
    /// Where the funds are held.
    pub escrow: EscrowRef,
    /// The bond cannot be withdrawn before this time.
    pub locked_until: UnixMillis,
    /// When posted, funder-asserted.
    pub posted_at: UnixMillis,
}

/// Locator for escrowed funds. Opaque to the protocol.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EscrowRef {
    /// Which escrow implementation holds the funds
    /// (`memory`, `autonomi-tdl`, …).
    pub substrate: String,
    /// Substrate-specific reference (an address, a scratchpad, a receipt).
    pub reference: String,
}

/// A proof that a bonded identity committed one [`Offense`]. Signed under
/// [`crate::signing::contexts::SLASH_PROOF`] by `challenger`.
///
/// The proof carries only content refs; verifiers fetch the referenced
/// records, verify each signature, and re-run the predicate. A proof that
/// does not reproduce is simply invalid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlashProof {
    /// Record version, [`SLASH_PROOF_VERSION`].
    pub v: u16,
    /// Who files it.
    pub challenger: IdentityId,
    /// The bond record the proof is filed against.
    pub bond: ContentRef,
    /// The identity accused; must equal the bond's `identity`.
    pub accused: IdentityId,
    /// The offense and the records that prove it.
    pub offense: Offense,
    /// When filed, challenger-asserted.
    pub filed_at: UnixMillis,
}

/// The five slashable offenses (ADR-0010). Each names the signed records
/// a verifier needs; each is a pure function of those records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Offense {
    /// Two validly signed publication versions on one thread, neither of
    /// which descends from the other; or two identity documents that both
    /// claim to succeed the same previous document.
    Equivocation {
        /// One head.
        a: ContentRef,
        /// The other.
        b: ContentRef,
    },
    /// A signed publication asserts a C2PA manifest, storage reference or
    /// attestation that does not verify.
    ProvenanceForgery {
        /// The publication.
        publication: ContentRef,
        /// Which assertion fails.
        item: ForgedItem,
    },
    /// An endorsement whose issuer and subject share recovery, device or
    /// bond-funding records.
    SybilSelfEndorsement {
        /// The endorsement.
        attestation: ContentRef,
        /// The records showing the intersection.
        evidence: Vec<ContentRef>,
    },
    /// A record signed by a key after that key's revocation was public.
    RevokedKeyUse {
        /// The offending signed record.
        record: ContentRef,
        /// The earlier revocation.
        revocation: ContentRef,
    },
    /// A credential countersigned for an identity later shown to be the
    /// issuer's own sybil.
    IssuerFraud {
        /// The press-credential attestation.
        attestation: ContentRef,
        /// The records showing issuer and subject are one.
        evidence: Vec<ContentRef>,
    },
}

/// Which provenance assertion in a publication is forged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ForgedItem {
    /// `media[index].c2pa_manifest` does not verify against the media.
    Manifest {
        /// Index into `media`.
        index: u32,
    },
    /// A content ref whose bytes do not hash to its claimed hash.
    ContentRef {
        /// The ref.
        content: ContentRef,
    },
    /// An attestation the publication or byline relies on that does not
    /// verify or was never issued.
    Attestation {
        /// The claimed attestation.
        attestation: ContentRef,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash::ContentHash;

    fn cref(b: u8) -> ContentRef {
        ContentRef::local(ContentHash::from_bytes([b; 32]))
    }

    #[test]
    fn bond_and_proof_round_trip() {
        let bond = Bond {
            v: BOND_VERSION,
            identity: IdentityId::from_bytes([1; 32]),
            funder: IdentityId::from_bytes([1; 32]),
            amount_minor: 500_000_000,
            asset: BOND_ASSET_USDC.into(),
            escrow: EscrowRef {
                substrate: "memory".into(),
                reference: "b-1".into(),
            },
            locked_until: 1000,
            posted_at: 1,
        };
        let back: Bond = serde_json::from_str(&serde_json::to_string(&bond).unwrap()).unwrap();
        assert_eq!(back, bond);

        let proof = SlashProof {
            v: SLASH_PROOF_VERSION,
            challenger: IdentityId::from_bytes([2; 32]),
            bond: cref(1),
            accused: bond.identity,
            offense: Offense::Equivocation {
                a: cref(2),
                b: cref(3),
            },
            filed_at: 5,
        };
        let v = serde_json::to_value(&proof).unwrap();
        assert_eq!(v["offense"]["kind"], "equivocation");
        let back: SlashProof = serde_json::from_value(v).unwrap();
        assert_eq!(back, proof);
    }
}
