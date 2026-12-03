//! # daylight-trust
//!
//! The trust layer of Daylight (`docs/PRODUCT_PLAN.md` §1.2), in two
//! parts:
//!
//! - [`stack`] evaluates one identity's five-layer attestation stack from
//!   public signed records — Domain, Cross-platform, Press credential,
//!   Outlet endorsement, Peer endorsements — applying signature and
//!   signer-binding checks, revocations, expiry and decay, the contract's
//!   issuer rules, and the caller's results for the two off-network
//!   proofs. It also bridges a stack to `daylight_score::IdentityEvidence`
//!   ([`stack::identity_evidence`]).
//! - [`mod@propagate`] runs the public, bounded, deterministic EigenTrust pass
//!   over the endorsement graph, with explicit seeds and an
//!   [`propagate::PropagatedTrust::explain`] that lists every edge behind
//!   a number.
//!
//! ## Evidence, never verdicts
//!
//! Nothing here says an identity is trustworthy. A [`stack::Stack`] says
//! which claims about an identity verify right now, how strongly each
//! holds, and — just as visibly — which records were set aside and why.
//! An empty stack is absence, not a label.
//!
//! ## Propagated trust is not the Score
//!
//! The Daylight Score's Identity pillar reads the reporter's stack and
//! the named sources' stacks ([`stack::identity_evidence`]) and nothing
//! else. The propagated number ([`propagate::PropagatedTrust`]) is
//! **never** an input to the Score: it is one optional, client-side
//! filter a reader may switch on, with the formula, the seeds and the
//! contributing edges in view. Ranking articles by it, or folding it into
//! any pillar, is out of scope by the North Star.
//!
//! ## The seeds are public and replaceable
//!
//! [`propagate::default_seeds`] derives the default set from the records
//! themselves (credential issuers and outlets holding a verified Domain
//! layer, equal weights) so there is no hidden weighting and no trust
//! server. A client may pass any [`propagate::Seeds`] of its own; the
//! seeds and parameters travel with the output so any other client can
//! recompute and compare.
//!
//! ## Determinism
//!
//! Every strength and score is a fixed-point integer ([`fixed`], twelve
//! decimal digits). The propagation uses only integer arithmetic over
//! identities in id-byte order, so the same records give the same bytes
//! on every machine. `f64` appears only where `daylight-score` requires
//! it.
//!
//! ## What this crate never does
//!
//! It never fetches. DNS documents and cross-platform counter-attestations
//! are checked by the client and reported as [`stack::ExternalProof`]s.
//! It never reads a directory it was not handed. It never encodes an
//! allow-list of issuers: any issuer whose own stack meets the contract's
//! rule counts (the allow-list question is the owner's,
//! `docs/DESIGN_CONTRACT_VERIFICATION.md` "Open items").
//!
//! ## Provisional constants
//!
//! [`stack::constants`] and [`propagate::constants`] are provisional
//! pending owner sign-off, like `daylight_score::constants` (S-5); they
//! are each in one place so ratifying them is a one-file change.

#![forbid(unsafe_code)]

pub mod fixed;
pub mod propagate;
pub mod stack;

pub use fixed::{Fixed, Scaled, SCALE};
pub use propagate::{
    default_seeds, propagate, Edge, EdgeContribution, Explanation, Graph, Params, PropagateError,
    PropagatedTrust, Seeds,
};
pub use stack::{
    evaluate, evaluate_all, identity_evidence, layer, AttestationRef, Directory, ExternalProof,
    ExternalProofs, Inputs, IssuerRule, MemoryDirectory, RejectReason, Rejected, Stack,
};

#[cfg(test)]
mod tests {
    //! End to end: signed records → stacks → graph → propagation.
    use super::*;
    use daylight_identity::Identity;
    use daylight_protocol::{AttestationClaim, IdentityKind};

    #[test]
    fn records_to_stacks_to_propagation() {
        let now = 1_000_000;
        let mut dir = MemoryDirectory::new();
        let mut atts = vec![];
        let mut proofs = ExternalProofs::new();

        let mut mint = |name: &str, kind| {
            let i = Identity::create(name, kind, 1).unwrap();
            dir.insert(i.document().clone());
            i
        };
        let outlet = mint("East Review", IdentityKind::Outlet);
        let anika = mint("Anika", IdentityKind::Reporter);
        let dev = mint("Dev", IdentityKind::Reporter);
        let loner = mint("Loner", IdentityKind::Reporter);

        let domain = |who: &Identity, d: &str| {
            who.attest(
                who.id(),
                AttestationClaim::DomainVerified { domain: d.into() },
                1,
                None,
            )
            .unwrap()
        };
        for (who, d) in [(&outlet, "eastreview.example"), (&anika, "anika.press")] {
            let a = domain(who, d);
            proofs.verified(a.content_hash().unwrap(), now);
            atts.push(a);
        }
        atts.push(
            outlet
                .attest(
                    anika.id(),
                    AttestationClaim::OutletEndorsement {
                        role: "staff".into(),
                    },
                    1,
                    None,
                )
                .unwrap(),
        );
        atts.push(
            anika
                .attest(
                    dev.id(),
                    AttestationClaim::PeerEndorsement {
                        beat: Some("courts".into()),
                    },
                    1,
                    None,
                )
                .unwrap(),
        );
        // Loner endorses Dev too, but has no standing: rejected at the
        // stack level and therefore not even an edge.
        atts.push(
            loner
                .attest(
                    dev.id(),
                    AttestationClaim::PeerEndorsement { beat: None },
                    1,
                    None,
                )
                .unwrap(),
        );

        let inputs = Inputs {
            attestations: &atts,
            revocations: &[],
            directory: &dir,
            proofs: &proofs,
        };
        let stacks = evaluate_all(&inputs, now);
        let by_id = |id| stacks.iter().find(|s| s.identity == id).unwrap();
        assert_eq!(by_id(anika.id()).level, 2);
        assert_eq!(by_id(dev.id()).level, 1);
        assert_eq!(by_id(dev.id()).rejected.len(), 1);

        let graph = Graph::from_stacks(&stacks);
        assert_eq!(graph.len(), 2);
        let seeds = default_seeds(&stacks, &dir);
        assert_eq!(seeds.len(), 1);
        assert!(seeds.contains(&outlet.id()));

        let t = propagate(&graph, &seeds, Params::default()).unwrap();
        assert!(t.converged);
        assert!(t.score(&outlet.id()) > 0);
        assert!(t.score(&anika.id()) > 0);
        assert!(t.score(&dev.id()) > 0);
        assert_eq!(t.score(&loner.id()), 0);
        let x = t.explain(&dev.id());
        assert_eq!(x.edges.len(), 1);
        assert_eq!(x.edges[0].edge.from, anika.id());
        // Anika's stack weight is 2/5, so the peer edge weighs 0.4.
        assert_eq!(x.edges[0].edge.weight.0, SCALE * 2 / 5);
    }
}
