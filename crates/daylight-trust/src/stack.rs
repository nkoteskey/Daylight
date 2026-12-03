//! Evaluating one identity's five-layer attestation stack.
//!
//! The input is public records: signed [`Attestation`]s, signed
//! [`Revocation`]s, a [`Directory`] of signed [`IdentityDocument`]s, and
//! — for the two layers whose proof lives off-network — the caller's
//! [`ExternalProof`] results. The output is a [`Stack`]: five strengths
//! in `0..=1`, the level (how many layers are present), the attestations
//! that count, and every attestation that was *rejected* with the reason,
//! so a client can show "why is this layer empty" as readily as "why is
//! it full".
//!
//! ## What is checked, per attestation
//!
//! 1. The record version is one this build understands.
//! 2. The signature verifies **and** the embedded key derives to the
//!    stated `issuer` ([`daylight_identity::verify_attestation`]).
//! 3. No verified [`Revocation`] targets its content hash from the issuer
//!    or from the subject.
//! 4. It is in force at `now`: not before `issued_at`, not at or after
//!    `expires_at`.
//! 5. The issuer rule for its layer holds (see [`IssuerRule`]).
//! 6. For Domain and Cross-platform, the caller-supplied external proof is
//!    `Verified` and not older than [`constants::EXTERNAL_PROOF_TTL_MS`].
//!
//! Then the layer's decay curve gives the strength; the strongest
//! surviving attestation per layer is the layer's strength.
//!
//! ## Issuer rules and their recursion
//!
//! Press-credential and peer issuers must themselves have standing, which
//! means evaluating the issuer's stack. That evaluation is a
//! *prerequisite* evaluation: it counts only the four non-peer layers.
//! Peer endorsements therefore never lend standing to another peer
//! endorsement, a ring of otherwise-unbonded identities endorsing each
//! other has no standing by construction, and recursion is bounded
//! (a prerequisite stack's own prerequisites are Domain proofs, which need
//! no further identity). A cycle through any other route (an outlet
//! endorsing itself) is cut by a visited set and counts as no standing.
//!
//! ## Nothing here is a verdict
//!
//! A stack says which claims about an identity are cryptographically
//! verified right now and how strongly each one currently holds. It does
//! not say the identity is trustworthy; "unverified" is not a label, and
//! an empty stack is simply absence.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use daylight_identity::{verify_attestation, verify_identity_document, verify_revocation};
use daylight_protocol::{
    Attestation, AttestationClaim, ContentHash, IdentityDocument, IdentityId, IdentityKind,
    Revocation, RevocationTarget, SignedRecord, UnixMillis, ATTESTATION_VERSION,
};
use daylight_score::{IdentityEvidence, LayerStrength};
use serde::{Deserialize, Serialize};

use crate::fixed::{self, Fixed, Scaled, SCALE};

/// Layer indices, in the locked stack order. These are the `layer`
/// values `daylight_score::LayerStrength` carries.
pub mod layer {
    /// Domain verified.
    pub const DOMAIN: u8 = 0;
    /// Cross-platform link.
    pub const CROSS_PLATFORM: u8 = 1;
    /// Press credential.
    pub const PRESS_CREDENTIAL: u8 = 2;
    /// Outlet endorsement.
    pub const OUTLET: u8 = 3;
    /// Peer endorsement.
    pub const PEER: u8 = 4;
    /// Number of layers.
    pub const COUNT: usize = 5;
    /// Prototype-canonical labels, by index.
    pub const LABELS: [&str; COUNT] = [
        "DOMAIN VERIFIED",
        "CROSS-PLATFORM LINK",
        "PRESS CREDENTIAL",
        "OUTLET ENDORSEMENT",
        "PEER ENDORSEMENTS",
    ];
}

/// Provisional constants for stack evaluation. **Owner sign-off pending**
/// for every value (`docs/DESIGN_CONTRACT_VERIFICATION.md` "Open items";
/// `docs/ARCHITECTURE.md` §7).
pub mod constants {
    /// How long a caller-supplied external proof (DNS document,
    /// cross-platform counter-attestation) is accepted after it was
    /// checked. The contract says Domain is re-checked on every render
    /// and Cross-platform at a TTL "TBD"; until then one value serves
    /// both. Seven days.
    pub const EXTERNAL_PROOF_TTL_MS: u64 = 7 * 24 * 60 * 60 * 1000;
}

/// The layer an attestation claim belongs to.
pub fn layer_of(claim: &AttestationClaim) -> u8 {
    match claim {
        AttestationClaim::DomainVerified { .. } => layer::DOMAIN,
        AttestationClaim::CrossPlatformLink { .. } => layer::CROSS_PLATFORM,
        AttestationClaim::PressCredential { .. } => layer::PRESS_CREDENTIAL,
        AttestationClaim::OutletEndorsement { .. } => layer::OUTLET,
        AttestationClaim::PeerEndorsement { .. } => layer::PEER,
    }
}

// ---------------------------------------------------------------------------
// Inputs
// ---------------------------------------------------------------------------

/// Where identity documents come from. The evaluator verifies each
/// document it uses (self-certifying, ADR-0002); the directory only
/// stores.
pub trait Directory {
    /// The signed document for an id, if known.
    fn document(&self, id: &IdentityId) -> Option<&SignedRecord<IdentityDocument>>;
}

impl Directory for HashMap<IdentityId, SignedRecord<IdentityDocument>> {
    fn document(&self, id: &IdentityId) -> Option<&SignedRecord<IdentityDocument>> {
        self.get(id)
    }
}

impl Directory for BTreeMap<IdentityId, SignedRecord<IdentityDocument>> {
    fn document(&self, id: &IdentityId) -> Option<&SignedRecord<IdentityDocument>> {
        self.get(id)
    }
}

/// An in-memory directory keyed by the document's own `id`.
#[derive(Debug, Clone, Default)]
pub struct MemoryDirectory {
    docs: BTreeMap<IdentityId, SignedRecord<IdentityDocument>>,
}

impl MemoryDirectory {
    /// Empty.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a document under its own id. Verification happens at use.
    pub fn insert(&mut self, doc: SignedRecord<IdentityDocument>) {
        self.docs.insert(doc.record.id, doc);
    }

    /// Number of documents held.
    pub fn len(&self) -> usize {
        self.docs.len()
    }

    /// True when empty.
    pub fn is_empty(&self) -> bool {
        self.docs.is_empty()
    }
}

impl Directory for MemoryDirectory {
    fn document(&self, id: &IdentityId) -> Option<&SignedRecord<IdentityDocument>> {
        self.docs.get(id)
    }
}

/// The result of a check this crate refuses to perform itself: fetching
/// `https://<domain>/.well-known/daylight` or a cross-platform profile's
/// counter-attestation. The client does that (with whatever privacy
/// posture it has) and reports the outcome here, keyed by the
/// attestation's content hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ExternalProof {
    /// The off-network proof was fetched and matched the attestation.
    Verified {
        /// When the check was made. A proof older than
        /// [`constants::EXTERNAL_PROOF_TTL_MS`] at evaluation time is
        /// treated as unverified.
        at: UnixMillis,
    },
    /// Not checked, or checked and failed. The layer does not count.
    Unverified,
}

/// External-proof results by attestation content hash. Absent means
/// [`ExternalProof::Unverified`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalProofs {
    by_attestation: BTreeMap<ContentHash, ExternalProof>,
}

impl ExternalProofs {
    /// Empty: every off-network layer is unverified.
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a result for an attestation.
    pub fn set(&mut self, attestation: ContentHash, proof: ExternalProof) {
        self.by_attestation.insert(attestation, proof);
    }

    /// Shorthand for a successful check at `at`.
    pub fn verified(&mut self, attestation: ContentHash, at: UnixMillis) {
        self.set(attestation, ExternalProof::Verified { at });
    }

    /// The result for an attestation.
    pub fn get(&self, attestation: &ContentHash) -> ExternalProof {
        self.by_attestation
            .get(attestation)
            .copied()
            .unwrap_or(ExternalProof::Unverified)
    }
}

/// Everything the evaluator reads. Borrowed; the evaluator owns nothing.
pub struct Inputs<'a> {
    /// Every attestation the caller has (any subject; filtered here).
    pub attestations: &'a [SignedRecord<Attestation>],
    /// Every revocation the caller has.
    pub revocations: &'a [SignedRecord<Revocation>],
    /// Identity documents.
    pub directory: &'a dyn Directory,
    /// Off-network proof results.
    pub proofs: &'a ExternalProofs,
}

// ---------------------------------------------------------------------------
// Output
// ---------------------------------------------------------------------------

/// An attestation that counts toward a stack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttestationRef {
    /// Content hash of the signed attestation record.
    pub hash: ContentHash,
    /// Layer index.
    pub layer: u8,
    /// Who issued it.
    pub issuer: IdentityId,
    /// Who it is about.
    pub subject: IdentityId,
    /// Issue time.
    pub issued_at: UnixMillis,
    /// Expiry, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<UnixMillis>,
    /// Strength after decay, fixed-point.
    pub strength: Scaled,
}

/// Why an attestation was left out. Every variant is a fact about the
/// records, never about the person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum RejectReason {
    /// `v` is not a version this build evaluates.
    UnknownVersion {
        /// The version found.
        v: u16,
    },
    /// The record could not be canonicalized for hashing.
    Unhashable,
    /// Signature or issuer binding failed.
    BadSignature {
        /// The verifier's message.
        detail: String,
    },
    /// A verified revocation targets it.
    Revoked {
        /// Who revoked.
        by: IdentityId,
        /// When.
        at: UnixMillis,
    },
    /// `now < issued_at`.
    NotYetValid,
    /// `now >= expires_at`.
    Expired,
    /// `expires_at <= issued_at`.
    Malformed,
    /// The layer needs an off-network proof and none was supplied or it
    /// failed.
    ProofUnverified,
    /// The off-network proof is older than the TTL.
    ProofStale {
        /// When it was checked.
        checked_at: UnixMillis,
    },
    /// The issuer's document is not in the directory.
    IssuerUnknown,
    /// The issuer's document does not verify.
    IssuerDocumentInvalid {
        /// The verifier's message.
        detail: String,
    },
    /// The issuer is the wrong kind of identity for this layer.
    IssuerKind {
        /// What the layer requires.
        expected: IdentityKind,
        /// What the directory says.
        found: IdentityKind,
    },
    /// The layer is self-attested but issuer differs from subject.
    IssuerNotSubject,
    /// The issuer lacks a layer this layer requires of it.
    IssuerLacksStanding {
        /// The rule that failed.
        rule: IssuerRule,
    },
}

/// The standing an issuer must have for a layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssuerRule {
    /// Domain and Cross-platform: issuer is the subject.
    SelfAttested,
    /// Press credential: a `CredentialIssuer` with a Domain layer.
    CredentialIssuerWithDomain,
    /// Outlet endorsement: an `Outlet` with a Domain layer ("Outlet must
    /// itself be a verified domain at minimum").
    OutletWithDomain,
    /// Peer endorsement: a `Reporter` with at least one non-peer layer.
    ReporterWithStanding,
}

/// An attestation that did not count, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rejected {
    /// Content hash, when the record could be hashed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<ContentHash>,
    /// Layer index.
    pub layer: u8,
    /// Stated issuer.
    pub issuer: IdentityId,
    /// Why.
    pub reason: RejectReason,
}

/// One identity's evaluated stack at one instant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stack {
    /// Whose stack.
    pub identity: IdentityId,
    /// Evaluation time.
    pub evaluated_at: UnixMillis,
    /// Strength per layer, in stack order, `0.0..=1.0`.
    pub layers: [LayerStrength; layer::COUNT],
    /// The same strengths in fixed point; what the propagation pass reads.
    pub layers_fixed: [Scaled; layer::COUNT],
    /// Number of layers with strength above zero (`L0..L5`).
    pub level: u8,
    /// The attestations that count, sorted by (layer, hash).
    pub sources: Vec<AttestationRef>,
    /// The attestations that did not, sorted by (layer, issuer, hash).
    pub rejected: Vec<Rejected>,
}

impl Stack {
    /// A stack with nothing in it.
    pub fn empty(identity: IdentityId, evaluated_at: UnixMillis) -> Self {
        Self {
            identity,
            evaluated_at,
            layers: std::array::from_fn(|i| LayerStrength {
                layer: i as u8,
                strength: 0.0,
            }),
            layers_fixed: [Scaled(0); layer::COUNT],
            level: 0,
            sources: Vec::new(),
            rejected: Vec::new(),
        }
    }

    /// Fixed-point strength of one layer.
    pub fn layer(&self, index: u8) -> Fixed {
        self.layers_fixed
            .get(usize::from(index))
            .map(|s| s.0)
            .unwrap_or(0)
    }

    /// The scalar the propagation pass weights this identity's
    /// endorsements by: the mean of the five layer strengths, so a full
    /// stack is `1.0` and an empty one `0.0`. Provisional shape.
    pub fn weight(&self) -> Fixed {
        let sum: u128 = self.layers_fixed.iter().map(|s| u128::from(s.0)).sum();
        (sum / layer::COUNT as u128) as Fixed
    }

    /// The strongest layer, fixed point.
    pub fn strongest(&self) -> Fixed {
        self.layers_fixed.iter().map(|s| s.0).max().unwrap_or(0)
    }

    /// True when at least one of the four non-peer layers holds.
    pub fn has_non_peer_layer(&self) -> bool {
        (0..layer::PEER).any(|l| self.layer(l) > 0)
    }
}

// ---------------------------------------------------------------------------
// Evaluation
// ---------------------------------------------------------------------------

/// Evaluate `subject`'s full five-layer stack at `now`.
pub fn evaluate(subject: IdentityId, inputs: &Inputs<'_>, now: UnixMillis) -> Stack {
    let revoked = verified_attestation_revocations(inputs.revocations);
    let mut visited = BTreeSet::new();
    evaluate_inner(subject, inputs, &revoked, now, &mut visited, false)
}

/// Evaluate every subject that appears in `inputs.attestations`, in id
/// order. Convenient for building the propagation graph.
pub fn evaluate_all(inputs: &Inputs<'_>, now: UnixMillis) -> Vec<Stack> {
    let revoked = verified_attestation_revocations(inputs.revocations);
    let subjects: BTreeSet<IdentityId> = inputs
        .attestations
        .iter()
        .map(|a| a.record.subject)
        .collect();
    subjects
        .into_iter()
        .map(|s| {
            let mut visited = BTreeSet::new();
            evaluate_inner(s, inputs, &revoked, now, &mut visited, false)
        })
        .collect()
}

/// A verified revocation of an attestation: `(target hash, revoker, when)`.
type RevokedSet = Vec<(ContentHash, IdentityId, UnixMillis)>;

fn verified_attestation_revocations(revocations: &[SignedRecord<Revocation>]) -> RevokedSet {
    revocations
        .iter()
        .filter(|r| r.record.target_kind == RevocationTarget::Attestation)
        .filter(|r| verify_revocation(r).is_ok())
        .map(|r| (r.record.target.hash, r.record.issuer, r.record.revoked_at))
        .collect()
}

fn evaluate_inner(
    subject: IdentityId,
    inputs: &Inputs<'_>,
    revoked: &RevokedSet,
    now: UnixMillis,
    visited: &mut BTreeSet<IdentityId>,
    prerequisite: bool,
) -> Stack {
    let mut stack = Stack::empty(subject, now);
    if !visited.insert(subject) {
        // Cycle: this identity's standing is already being asked about.
        return stack;
    }

    for att in inputs
        .attestations
        .iter()
        .filter(|a| a.record.subject == subject)
    {
        let l = layer_of(&att.record.claim);
        if prerequisite && l == layer::PEER {
            // Peer endorsements never lend standing to other peer
            // endorsements (module docs).
            continue;
        }
        let hash = att.content_hash().ok();
        match check(att, hash, inputs, revoked, now, visited) {
            Ok(strength) => {
                let hash = hash.expect("Ok implies hashable");
                stack.sources.push(AttestationRef {
                    hash,
                    layer: l,
                    issuer: att.record.issuer,
                    subject,
                    issued_at: att.record.issued_at,
                    expires_at: att.record.expires_at,
                    strength: Scaled(strength),
                });
                let slot = &mut stack.layers_fixed[usize::from(l)];
                if strength > slot.0 {
                    *slot = Scaled(strength);
                }
            }
            Err(reason) => stack.rejected.push(Rejected {
                hash,
                layer: l,
                issuer: att.record.issuer,
                reason,
            }),
        }
    }

    visited.remove(&subject);

    stack.sources.sort_by_key(|a| (a.layer, a.hash));
    stack.rejected.sort_by_key(|a| (a.layer, a.issuer, a.hash));
    for (i, s) in stack.layers_fixed.iter().enumerate() {
        stack.layers[i] = LayerStrength {
            layer: i as u8,
            strength: fixed::to_f64(s.0),
        };
    }
    stack.level = stack.layers_fixed.iter().filter(|s| s.0 > 0).count() as u8;
    stack
}

/// Run every check on one attestation; `Ok` carries the decayed strength.
fn check(
    att: &SignedRecord<Attestation>,
    hash: Option<ContentHash>,
    inputs: &Inputs<'_>,
    revoked: &RevokedSet,
    now: UnixMillis,
    visited: &mut BTreeSet<IdentityId>,
) -> Result<Fixed, RejectReason> {
    let rec = &att.record;
    if rec.v != ATTESTATION_VERSION {
        return Err(RejectReason::UnknownVersion { v: rec.v });
    }
    let hash = hash.ok_or(RejectReason::Unhashable)?;
    verify_attestation(att).map_err(|e| RejectReason::BadSignature {
        detail: e.to_string(),
    })?;
    if let Some((_, by, at)) = revoked
        .iter()
        .find(|(h, by, _)| *h == hash && (*by == rec.issuer || *by == rec.subject))
    {
        return Err(RejectReason::Revoked { by: *by, at: *at });
    }
    if now < rec.issued_at {
        return Err(RejectReason::NotYetValid);
    }
    if let Some(exp) = rec.expires_at {
        if exp <= rec.issued_at {
            return Err(RejectReason::Malformed);
        }
        if now >= exp {
            return Err(RejectReason::Expired);
        }
    }
    issuer_rule(att, inputs, revoked, now, visited)?;
    match layer_of(&rec.claim) {
        layer::DOMAIN | layer::CROSS_PLATFORM => match inputs.proofs.get(&hash) {
            ExternalProof::Verified { at } => {
                if now.saturating_sub(at) > constants::EXTERNAL_PROOF_TTL_MS {
                    return Err(RejectReason::ProofStale { checked_at: at });
                }
            }
            ExternalProof::Unverified => return Err(RejectReason::ProofUnverified),
        },
        _ => {}
    }
    Ok(decay(rec, now))
}

/// Strength at `now` for an attestation that is in force.
///
/// - Press credential: linear, `1.0` at `issued_at` to `0.0` at
///   `expires_at`.
/// - Every other layer: `1.0` until `expires_at`.
/// - No `expires_at`: `1.0`.
///
/// The contract's age-based peer half-life is not applied yet
/// (`docs/ARCHITECTURE.md` §7); peer endorsements hold full until expiry.
pub fn decay(att: &Attestation, now: UnixMillis) -> Fixed {
    match (&att.claim, att.expires_at) {
        (AttestationClaim::PressCredential { .. }, Some(exp)) => {
            let span = exp.saturating_sub(att.issued_at);
            let remaining = exp.saturating_sub(now);
            fixed::ratio(remaining, span)
        }
        _ => SCALE,
    }
}

fn issuer_rule(
    att: &SignedRecord<Attestation>,
    inputs: &Inputs<'_>,
    revoked: &RevokedSet,
    now: UnixMillis,
    visited: &mut BTreeSet<IdentityId>,
) -> Result<(), RejectReason> {
    let rec = &att.record;
    match &rec.claim {
        AttestationClaim::DomainVerified { .. } | AttestationClaim::CrossPlatformLink { .. } => {
            if rec.issuer != rec.subject {
                return Err(RejectReason::IssuerNotSubject);
            }
            Ok(())
        }
        AttestationClaim::PressCredential { .. } => {
            require_kind(inputs, &rec.issuer, IdentityKind::CredentialIssuer)?;
            let issuer = evaluate_inner(rec.issuer, inputs, revoked, now, visited, true);
            if issuer.layer(layer::DOMAIN) == 0 {
                return Err(RejectReason::IssuerLacksStanding {
                    rule: IssuerRule::CredentialIssuerWithDomain,
                });
            }
            Ok(())
        }
        AttestationClaim::OutletEndorsement { .. } => {
            require_kind(inputs, &rec.issuer, IdentityKind::Outlet)?;
            let issuer = evaluate_inner(rec.issuer, inputs, revoked, now, visited, true);
            if issuer.layer(layer::DOMAIN) == 0 {
                return Err(RejectReason::IssuerLacksStanding {
                    rule: IssuerRule::OutletWithDomain,
                });
            }
            Ok(())
        }
        AttestationClaim::PeerEndorsement { .. } => {
            require_kind(inputs, &rec.issuer, IdentityKind::Reporter)?;
            let issuer = evaluate_inner(rec.issuer, inputs, revoked, now, visited, true);
            if !issuer.has_non_peer_layer() {
                return Err(RejectReason::IssuerLacksStanding {
                    rule: IssuerRule::ReporterWithStanding,
                });
            }
            Ok(())
        }
    }
}

fn require_kind(
    inputs: &Inputs<'_>,
    issuer: &IdentityId,
    expected: IdentityKind,
) -> Result<(), RejectReason> {
    let doc = inputs
        .directory
        .document(issuer)
        .ok_or(RejectReason::IssuerUnknown)?;
    verify_identity_document(doc).map_err(|e| RejectReason::IssuerDocumentInvalid {
        detail: e.to_string(),
    })?;
    if doc.record.id != *issuer {
        // A directory keyed wrongly; the document is about someone else.
        return Err(RejectReason::IssuerUnknown);
    }
    if doc.record.kind != expected {
        return Err(RejectReason::IssuerKind {
            expected,
            found: doc.record.kind,
        });
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Bridge to the Score
// ---------------------------------------------------------------------------

/// Turn a reporter's stack and the stacks of the article's *named*
/// sources into the Score's identity evidence: the reporter's non-zero
/// layers, and the strongest layer of each named source. Anonymous
/// sources are not passed and therefore neither help nor cost.
pub fn identity_evidence(reporter: &Stack, named_sources: &[Stack]) -> IdentityEvidence {
    IdentityEvidence {
        reporter_layers: reporter
            .layers
            .iter()
            .filter(|l| l.strength > 0.0)
            .cloned()
            .collect(),
        named_source_best: named_sources
            .iter()
            .map(|s| fixed::to_f64(s.strongest()))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use daylight_identity::Identity;
    use daylight_protocol::{ContentRef, RevocationTarget};

    const DAY: u64 = 24 * 60 * 60 * 1000;

    struct World {
        dir: MemoryDirectory,
        atts: Vec<SignedRecord<Attestation>>,
        revs: Vec<SignedRecord<Revocation>>,
        proofs: ExternalProofs,
    }

    impl World {
        fn new() -> Self {
            Self {
                dir: MemoryDirectory::new(),
                atts: vec![],
                revs: vec![],
                proofs: ExternalProofs::new(),
            }
        }
        fn mint(&mut self, name: &str, kind: IdentityKind) -> Identity {
            let id = Identity::create(name, kind, 1).unwrap();
            self.dir.insert(id.document().clone());
            id
        }
        fn attest(
            &mut self,
            issuer: &Identity,
            subject: IdentityId,
            claim: AttestationClaim,
            issued: UnixMillis,
            expires: Option<UnixMillis>,
        ) -> ContentHash {
            let a = issuer.attest(subject, claim, issued, expires).unwrap();
            let h = a.content_hash().unwrap();
            self.atts.push(a);
            h
        }
        /// Self-issued domain attestation with a fresh proof.
        fn domain(&mut self, who: &Identity, domain: &str, now: UnixMillis) -> ContentHash {
            let h = self.attest(
                who,
                who.id(),
                AttestationClaim::DomainVerified {
                    domain: domain.into(),
                },
                1,
                None,
            );
            self.proofs.verified(h, now);
            h
        }
        fn inputs(&self) -> Inputs<'_> {
            Inputs {
                attestations: &self.atts,
                revocations: &self.revs,
                directory: &self.dir,
                proofs: &self.proofs,
            }
        }
        fn eval(&self, id: IdentityId, now: UnixMillis) -> Stack {
            evaluate(id, &self.inputs(), now)
        }
    }

    fn press() -> AttestationClaim {
        AttestationClaim::PressCredential {
            credential: "ifj-press-card".into(),
            reference: None,
        }
    }
    fn outlet_role() -> AttestationClaim {
        AttestationClaim::OutletEndorsement {
            role: "staff".into(),
        }
    }
    fn peer() -> AttestationClaim {
        AttestationClaim::PeerEndorsement { beat: None }
    }

    #[test]
    fn domain_needs_self_issue_and_external_proof() {
        let now = 100 * DAY;
        let mut w = World::new();
        let r = w.mint("R", IdentityKind::Reporter);
        let other = w.mint("O", IdentityKind::Reporter);

        // Issued by someone else: rejected regardless of proof.
        let h = w.attest(
            &other,
            r.id(),
            AttestationClaim::DomainVerified {
                domain: "r.press".into(),
            },
            1,
            None,
        );
        w.proofs.verified(h, now);
        let s = w.eval(r.id(), now);
        assert_eq!(s.level, 0);
        assert_eq!(s.rejected[0].reason, RejectReason::IssuerNotSubject);

        // Self-issued but no proof supplied: rejected.
        let h2 = w.attest(
            &r,
            r.id(),
            AttestationClaim::DomainVerified {
                domain: "r.press".into(),
            },
            1,
            None,
        );
        let s = w.eval(r.id(), now);
        assert_eq!(s.level, 0);
        assert!(s
            .rejected
            .iter()
            .any(|x| x.reason == RejectReason::ProofUnverified));

        // Stale proof: rejected.
        w.proofs
            .verified(h2, now - constants::EXTERNAL_PROOF_TTL_MS - 1);
        let s = w.eval(r.id(), now);
        assert_eq!(s.level, 0);
        assert!(s
            .rejected
            .iter()
            .any(|x| matches!(x.reason, RejectReason::ProofStale { .. })));

        // Fresh proof: full strength.
        w.proofs.verified(h2, now - 1);
        let s = w.eval(r.id(), now);
        assert_eq!(s.level, 1);
        assert_eq!(s.layer(layer::DOMAIN), SCALE);
        assert_eq!(s.layers[0].strength, 1.0);
        assert_eq!(s.sources.len(), 1);
        assert_eq!(s.sources[0].hash, h2);
    }

    #[test]
    fn wrong_issuer_kind_is_rejected() {
        let now = 10 * DAY;
        let mut w = World::new();
        let r = w.mint("R", IdentityKind::Reporter);
        let fake_issuer = w.mint("F", IdentityKind::Reporter);
        w.domain(&fake_issuer, "f.press", now);
        w.attest(&fake_issuer, r.id(), press(), 1, Some(now + DAY));
        w.attest(&fake_issuer, r.id(), outlet_role(), 1, None);
        let s = w.eval(r.id(), now);
        assert_eq!(s.level, 0);
        assert_eq!(s.rejected.len(), 2);
        for rej in &s.rejected {
            assert!(
                matches!(
                    rej.reason,
                    RejectReason::IssuerKind {
                        found: IdentityKind::Reporter,
                        ..
                    }
                ),
                "{rej:?}"
            );
        }
        // Unknown issuer (not in directory) is also rejected.
        let ghost = Identity::create("G", IdentityKind::Outlet, 1).unwrap();
        w.attest(&ghost, r.id(), outlet_role(), 1, None);
        let s = w.eval(r.id(), now);
        assert!(s
            .rejected
            .iter()
            .any(|x| x.reason == RejectReason::IssuerUnknown));
    }

    #[test]
    fn issuers_need_their_own_standing() {
        let now = 10 * DAY;
        let mut w = World::new();
        let r = w.mint("R", IdentityKind::Reporter);
        let ci = w.mint("IFJ", IdentityKind::CredentialIssuer);
        let outlet = w.mint("East Review", IdentityKind::Outlet);
        let peer_id = w.mint("P", IdentityKind::Reporter);

        w.attest(&ci, r.id(), press(), 1, None);
        w.attest(&outlet, r.id(), outlet_role(), 1, None);
        w.attest(&peer_id, r.id(), peer(), 1, None);
        let s = w.eval(r.id(), now);
        assert_eq!(s.level, 0);
        let rules: Vec<_> = s
            .rejected
            .iter()
            .map(|x| match &x.reason {
                RejectReason::IssuerLacksStanding { rule } => *rule,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            rules,
            vec![
                IssuerRule::CredentialIssuerWithDomain,
                IssuerRule::OutletWithDomain,
                IssuerRule::ReporterWithStanding
            ]
        );

        // Give each issuer a domain: everything counts.
        w.domain(&ci, "ifj.org", now);
        w.domain(&outlet, "eastreview.example", now);
        w.domain(&peer_id, "p.press", now);
        let s = w.eval(r.id(), now);
        assert_eq!(s.level, 3);
        assert_eq!(s.layer(layer::PRESS_CREDENTIAL), SCALE);
        assert_eq!(s.layer(layer::OUTLET), SCALE);
        assert_eq!(s.layer(layer::PEER), SCALE);
        assert!(s.rejected.is_empty());
    }

    #[test]
    fn peer_standing_never_comes_from_peers() {
        // A ring of reporters endorsing each other with nothing else.
        let now = 10 * DAY;
        let mut w = World::new();
        let ids: Vec<Identity> = (0..3)
            .map(|i| w.mint(&format!("S{i}"), IdentityKind::Reporter))
            .collect();
        for i in 0..3 {
            for j in 0..3 {
                if i != j {
                    w.attest(&ids[i], ids[j].id(), peer(), 1, None);
                }
            }
        }
        for id in &ids {
            let s = w.eval(id.id(), now);
            assert_eq!(s.level, 0, "{s:?}");
            assert_eq!(s.rejected.len(), 2);
        }
        // One of them gets a real domain; only *their* endorsements count.
        w.domain(&ids[0], "s0.press", now);
        assert_eq!(w.eval(ids[1].id(), now).layer(layer::PEER), SCALE);
        assert_eq!(w.eval(ids[1].id(), now).level, 1);
        // S0's own peer layer stays empty: S1 and S2 still have no standing.
        let s0 = w.eval(ids[0].id(), now);
        assert_eq!(s0.layer(layer::PEER), 0);
        assert_eq!(s0.level, 1);
    }

    #[test]
    fn revoked_attestation_drops_out() {
        let now = 10 * DAY;
        let mut w = World::new();
        let r = w.mint("R", IdentityKind::Reporter);
        let outlet = w.mint("O", IdentityKind::Outlet);
        w.domain(&outlet, "o.example", now);
        let h = w.attest(&outlet, r.id(), outlet_role(), 1, None);
        assert_eq!(w.eval(r.id(), now).layer(layer::OUTLET), SCALE);

        // A stranger's revocation does nothing.
        let stranger = w.mint("X", IdentityKind::Reporter);
        w.revs.push(
            stranger
                .revoke(
                    ContentRef::local(h),
                    RevocationTarget::Attestation,
                    "lol",
                    5,
                )
                .unwrap(),
        );
        assert_eq!(w.eval(r.id(), now).layer(layer::OUTLET), SCALE);

        // The wrong target kind does nothing.
        w.revs.push(
            outlet
                .revoke(
                    ContentRef::local(h),
                    RevocationTarget::DeviceEnrollment,
                    "?",
                    5,
                )
                .unwrap(),
        );
        assert_eq!(w.eval(r.id(), now).layer(layer::OUTLET), SCALE);

        // The issuer's revocation removes it.
        w.revs.push(
            outlet
                .revoke(
                    ContentRef::local(h),
                    RevocationTarget::Attestation,
                    "left",
                    6,
                )
                .unwrap(),
        );
        let s = w.eval(r.id(), now);
        assert_eq!(s.layer(layer::OUTLET), 0);
        assert_eq!(s.level, 0);
        assert_eq!(
            s.rejected[0].reason,
            RejectReason::Revoked {
                by: outlet.id(),
                at: 6
            }
        );
    }

    #[test]
    fn subject_can_withdraw_a_record_about_itself() {
        let now = 10 * DAY;
        let mut w = World::new();
        let r = w.mint("R", IdentityKind::Reporter);
        let h = w.domain(&r, "r.press", now);
        assert_eq!(w.eval(r.id(), now).level, 1);
        w.revs.push(
            r.revoke(
                ContentRef::local(h),
                RevocationTarget::Attestation,
                "domain sold",
                7,
            )
            .unwrap(),
        );
        assert_eq!(w.eval(r.id(), now).level, 0);
    }

    #[test]
    fn decay_math() {
        let issued = 10 * DAY;
        let expires = 20 * DAY;
        let mut w = World::new();
        let r = w.mint("R", IdentityKind::Reporter);
        let ci = w.mint("IFJ", IdentityKind::CredentialIssuer);
        w.domain(&ci, "ifj.org", issued);
        w.attest(&ci, r.id(), press(), issued, Some(expires));
        let ci_domain_fresh = |w: &mut World, now| {
            // Keep the issuer's proof fresh at each `now` we test.
            let h = w.atts[0].content_hash().unwrap();
            w.proofs.verified(h, now);
        };

        // Before issue: not yet valid.
        ci_domain_fresh(&mut w, issued - 1);
        let s = w.eval(r.id(), issued - 1);
        assert_eq!(s.rejected[0].reason, RejectReason::NotYetValid);
        // At issue: full.
        ci_domain_fresh(&mut w, issued);
        assert_eq!(w.eval(r.id(), issued).layer(layer::PRESS_CREDENTIAL), SCALE);
        // Halfway: 0.5 exactly.
        ci_domain_fresh(&mut w, 15 * DAY);
        assert_eq!(
            w.eval(r.id(), 15 * DAY).layer(layer::PRESS_CREDENTIAL),
            SCALE / 2
        );
        // Quarter remaining: 0.25.
        ci_domain_fresh(&mut w, issued + 7_500 * (DAY / 1000));
        let s = w.eval(r.id(), issued + 7_500 * (DAY / 1000));
        assert_eq!(s.layer(layer::PRESS_CREDENTIAL), SCALE / 4);
        assert_eq!(s.layers[2].strength, 0.25);
        // One millisecond before expiry: tiny but non-zero.
        ci_domain_fresh(&mut w, expires - 1);
        let s = w.eval(r.id(), expires - 1);
        assert!(s.layer(layer::PRESS_CREDENTIAL) > 0);
        assert!(s.layer(layer::PRESS_CREDENTIAL) < SCALE / 1000);
        // At expiry: gone.
        ci_domain_fresh(&mut w, expires);
        let s = w.eval(r.id(), expires);
        assert_eq!(s.layer(layer::PRESS_CREDENTIAL), 0);
        assert_eq!(s.rejected[0].reason, RejectReason::Expired);

        // Outlet with an expiry holds full until the expiry, then drops.
        let outlet = w.mint("O", IdentityKind::Outlet);
        let od = w.domain(&outlet, "o.example", issued);
        w.attest(&outlet, r.id(), outlet_role(), issued, Some(expires));
        w.proofs.verified(od, expires - 1);
        assert_eq!(
            w.eval(r.id(), expires - 1).layer(layer::OUTLET),
            SCALE,
            "outlet endorsement does not decay linearly"
        );
        w.proofs.verified(od, expires);
        assert_eq!(w.eval(r.id(), expires).layer(layer::OUTLET), 0);

        // Press credential without expiry: full.
        let mut w2 = World::new();
        let r2 = w2.mint("R", IdentityKind::Reporter);
        let ci2 = w2.mint("C", IdentityKind::CredentialIssuer);
        // (Issuer proof checked at the evaluation time, so it is fresh.)
        w2.domain(&ci2, "c.org", issued + 400 * DAY);
        w2.attest(&ci2, r2.id(), press(), issued, None);
        assert_eq!(
            w2.eval(r2.id(), issued + 400 * DAY)
                .layer(layer::PRESS_CREDENTIAL),
            SCALE
        );
        // Malformed expiry (<= issued) is rejected.
        w2.attest(&ci2, r2.id(), press(), issued, Some(issued));
        let s = w2.eval(r2.id(), issued);
        assert!(s
            .rejected
            .iter()
            .any(|x| x.reason == RejectReason::Malformed));
    }

    #[test]
    fn strongest_attestation_per_layer_wins_and_level_counts_layers() {
        let now = 15 * DAY;
        let mut w = World::new();
        let r = w.mint("R", IdentityKind::Reporter);
        let a = w.mint("A", IdentityKind::CredentialIssuer);
        let b = w.mint("B", IdentityKind::CredentialIssuer);
        w.domain(&a, "a.org", now);
        w.domain(&b, "b.org", now);
        w.attest(&a, r.id(), press(), 10 * DAY, Some(20 * DAY)); // 0.5 now
        w.attest(&b, r.id(), press(), 10 * DAY, Some(30 * DAY)); // 0.75 now
        let s = w.eval(r.id(), now);
        assert_eq!(s.layer(layer::PRESS_CREDENTIAL), SCALE / 4 * 3);
        assert_eq!(s.sources.len(), 2);
        assert_eq!(s.level, 1);
        assert_eq!(s.weight(), SCALE / 4 * 3 / 5);
    }

    #[test]
    fn tampered_signature_is_rejected() {
        let now = 10 * DAY;
        let mut w = World::new();
        let r = w.mint("R", IdentityKind::Reporter);
        let outlet = w.mint("O", IdentityKind::Outlet);
        w.domain(&outlet, "o.example", now);
        w.attest(&outlet, r.id(), outlet_role(), 1, None);
        // Change the role after signing.
        w.atts.last_mut().unwrap().record.claim = AttestationClaim::OutletEndorsement {
            role: "editor-in-chief".into(),
        };
        let s = w.eval(r.id(), now);
        assert!(matches!(
            s.rejected[0].reason,
            RejectReason::BadSignature { .. }
        ));
        assert_eq!(s.level, 0);
    }

    #[test]
    fn identity_evidence_maps_layers_and_strongest_per_source() {
        let now = 15 * DAY;
        let mut w = World::new();
        let r = w.mint("R", IdentityKind::Reporter);
        let ci = w.mint("C", IdentityKind::CredentialIssuer);
        w.domain(&r, "r.press", now);
        w.domain(&ci, "c.org", now);
        w.attest(&ci, r.id(), press(), 10 * DAY, Some(20 * DAY));
        let reporter = w.eval(r.id(), now);

        let src_a = w.mint("SA", IdentityKind::Source);
        w.domain(&src_a, "sa.example", now);
        let src_a_stack = w.eval(src_a.id(), now);
        let src_b = w.mint("SB", IdentityKind::Source);
        let src_b_stack = w.eval(src_b.id(), now);

        let ev = identity_evidence(&reporter, &[src_a_stack, src_b_stack]);
        assert_eq!(ev.reporter_layers.len(), 2);
        assert_eq!(ev.reporter_layers[0].layer, layer::DOMAIN);
        assert_eq!(ev.reporter_layers[0].strength, 1.0);
        assert_eq!(ev.reporter_layers[1].layer, layer::PRESS_CREDENTIAL);
        assert_eq!(ev.reporter_layers[1].strength, 0.5);
        assert_eq!(ev.named_source_best, vec![1.0, 0.0]);

        // It feeds the Score as designed.
        let report = daylight_score::VerificationReport {
            edit_signals: Default::default(),
            signature_valid: true,
            body_words: 500,
            media: vec![],
            refs_total: 1,
            refs_resolved: 1,
            edits: vec![],
            citations: vec![],
            identity: ev,
        };
        let score = daylight_score::compute(&report);
        // 0.2*1 + 0.2*0.5 = 0.3 * 15 = 4.5; sources mean 0.5 * 5 = 2.5; 7.
        assert_eq!(score.identity, 7);
    }

    #[test]
    fn evaluate_all_covers_every_subject_in_id_order() {
        let now = 10 * DAY;
        let mut w = World::new();
        let a = w.mint("A", IdentityKind::Reporter);
        let b = w.mint("B", IdentityKind::Reporter);
        w.domain(&a, "a.press", now);
        w.domain(&b, "b.press", now);
        let all = evaluate_all(&w.inputs(), now);
        assert_eq!(all.len(), 2);
        assert!(all[0].identity < all[1].identity);
        assert!(all.iter().all(|s| s.level == 1));
    }

    #[test]
    fn stack_json_round_trips() {
        let now = 10 * DAY;
        let mut w = World::new();
        let r = w.mint("R", IdentityKind::Reporter);
        w.domain(&r, "r.press", now);
        let s = w.eval(r.id(), now);
        let json = serde_json::to_string(&s).unwrap();
        let back: Stack = serde_json::from_str(&json).unwrap();
        assert_eq!(back, s);
    }
}
