//! A public, deterministic EigenTrust pass over the endorsement graph.
//!
//! ## The graph
//!
//! Nodes are identities. An edge `issuer → subject` exists for every
//! Outlet Endorsement or Peer Endorsement that survived stack evaluation
//! ([`crate::stack::evaluate`]). Its weight is the attestation's decayed
//! strength multiplied by the **issuer's** own stack weight
//! ([`crate::stack::Stack::weight`]): "the weight of any endorsement is
//! bounded by the endorser's own attestation-stack strength"
//! (`docs/DESIGN_CONTRACT_VERIFICATION.md`, layer 5).
//!
//! ## The iteration
//!
//! Standard EigenTrust with a pre-trusted seed distribution `p` and
//! damping `a`:
//!
//! ```text
//! t₀      = p
//! tₖ₊₁[j] = (1 − a) · ( Σᵢ tₖ[i] · c[i][j]  +  Σ_{i dangling} tₖ[i] · p[j] )  +  a · p[j]
//! c[i][j] = w[i][j] / Σⱼ w[i][j]
//! ```
//!
//! An identity with no out-edges ("dangling") hands its mass back to the
//! seeds rather than losing it. Iteration stops when no score moves by
//! more than [`constants::CONVERGENCE_EPSILON`] or after
//! [`constants::MAX_ITERATIONS`], whichever is first; the count is
//! reported.
//!
//! ## Why it is reproducible everywhere
//!
//! - Every number is a [`Fixed`] integer (`1.0 == SCALE`); intermediates
//!   are `u128`/`i128`. No floating point touches the iteration, so there
//!   is no rounding-mode, FMA, or summation-order variance.
//! - Identities are processed in the byte order of their ids; edges are
//!   held in a [`BTreeSet`]; seeds in a [`BTreeMap`]. Insertion order
//!   cannot leak into the result.
//! - The parameters travel with the output ([`PropagatedTrust::params`],
//!   [`PropagatedTrust::seeds`]) so another client can recompute and
//!   compare.
//!
//! ## What the number is, and is not
//!
//! `scores` is the stationary distribution: each value is the share of
//! seed-rooted endorsement mass that reaches the identity, in `0..=SCALE`,
//! summing to at most `SCALE`. It is **never** an input to the Daylight
//! Score. It is one optional filter a reader may turn on, with the seeds
//! and every contributing edge in view ([`PropagatedTrust::explain`]).
//! Any identity with no endorsement path from a seed is exactly zero: a
//! ring of identities endorsing each other manufactures nothing.

use std::collections::{BTreeMap, BTreeSet};

use daylight_protocol::{ContentHash, IdentityId, IdentityKind};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::fixed::{self, Fixed, Scaled, SCALE};
use crate::stack::{layer, Directory, Stack};

/// Provisional propagation parameters. **Owner sign-off pending** for
/// every value (`docs/ARCHITECTURE.md` §7). A client may pass its own
/// [`Params`] and [`Seeds`]; the defaults exist so that two clients that
/// change nothing agree.
pub mod constants {
    use crate::fixed::{Fixed, SCALE};

    /// Damping `a`: the share of every step that returns to the seeds.
    /// `0.15`, the value the EigenTrust paper and PageRank both use.
    pub const DAMPING: Fixed = SCALE * 15 / 100;
    /// Iteration cap. With `a = 0.15` the residual shrinks by at least
    /// `0.85` per step, so `CONVERGENCE_EPSILON` is reached within ~130
    /// steps from any start (`0.85^130 < 1e-9`); 200 leaves headroom and
    /// is still a trivial amount of integer work.
    pub const MAX_ITERATIONS: u32 = 200;
    /// Stop when no score changes by more than this: `1e-9` (1 000 units
    /// of a `1e-12` scale).
    pub const CONVERGENCE_EPSILON: Fixed = 1_000;
    /// Weight given to every seed by [`super::default_seeds`].
    pub const SEED_WEIGHT: Fixed = SCALE;
}

/// Tunables for one run. Serialized with the result so a recomputation
/// can be checked against it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Params {
    /// Damping `a` in `0..=SCALE`.
    pub damping: Scaled,
    /// Iteration cap.
    pub max_iterations: u32,
    /// Convergence threshold in fixed-point units.
    pub epsilon: Scaled,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            damping: Scaled(constants::DAMPING),
            max_iterations: constants::MAX_ITERATIONS,
            epsilon: Scaled(constants::CONVERGENCE_EPSILON),
        }
    }
}

/// Errors building inputs.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum PropagateError {
    /// `damping` must be in `0..=SCALE`.
    #[error("damping {0} exceeds SCALE")]
    DampingOutOfRange(Fixed),
    /// A seed weight was zero.
    #[error("seed {0} has zero weight")]
    ZeroSeedWeight(IdentityId),
}

/// The pre-trusted identities and their relative weights. Public by
/// design: the default set is derivable from the records
/// ([`default_seeds`]), and a client may substitute any other.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seeds {
    entries: BTreeMap<IdentityId, Scaled>,
}

impl Seeds {
    /// No seeds: every score is zero.
    pub fn none() -> Self {
        Self::default()
    }

    /// Build from `(identity, weight)` pairs in any order. Duplicate ids
    /// keep the larger weight.
    pub fn new(
        pairs: impl IntoIterator<Item = (IdentityId, Fixed)>,
    ) -> Result<Self, PropagateError> {
        let mut entries = BTreeMap::new();
        for (id, w) in pairs {
            if w == 0 {
                return Err(PropagateError::ZeroSeedWeight(id));
            }
            let slot = entries.entry(id).or_insert(Scaled(0));
            if w > slot.0 {
                *slot = Scaled(w);
            }
        }
        Ok(Self { entries })
    }

    /// Equal weight for every id.
    pub fn equal(ids: impl IntoIterator<Item = IdentityId>) -> Self {
        Self {
            entries: ids
                .into_iter()
                .map(|id| (id, Scaled(constants::SEED_WEIGHT)))
                .collect(),
        }
    }

    /// The seeds in id order.
    pub fn iter(&self) -> impl Iterator<Item = (&IdentityId, Fixed)> {
        self.entries.iter().map(|(id, w)| (id, w.0))
    }

    /// Number of seeds.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when there are no seeds.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether an id is a seed.
    pub fn contains(&self, id: &IdentityId) -> bool {
        self.entries.contains_key(id)
    }
}

/// The default seed rule from `docs/PRODUCT_PLAN.md` §1.2: credential
/// issuers and outlets, each holding a verified Domain layer. Equal
/// weights. The directory supplies the kinds; the stacks supply the
/// layers; nothing else is consulted.
pub fn default_seeds(stacks: &[Stack], directory: &dyn Directory) -> Seeds {
    Seeds::equal(stacks.iter().filter_map(|s| {
        let kind = directory.document(&s.identity)?.record.kind;
        let seedable = matches!(kind, IdentityKind::CredentialIssuer | IdentityKind::Outlet);
        (seedable && s.layer(layer::DOMAIN) > 0).then_some(s.identity)
    }))
}

/// One endorsement edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Edge {
    /// The endorser.
    pub from: IdentityId,
    /// The endorsed.
    pub to: IdentityId,
    /// Content hash of the attestation behind the edge.
    pub attestation: ContentHash,
    /// Layer index (Outlet or Peer).
    pub layer: u8,
    /// `attestation strength × issuer stack weight`, fixed point.
    pub weight: Scaled,
}

/// The endorsement graph. A set, so the same edge added twice is one
/// edge and insertion order is irrelevant.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Graph {
    edges: BTreeSet<Edge>,
}

impl Graph {
    /// Empty.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add an edge. Returns `false` if it was already present.
    pub fn add(&mut self, edge: Edge) -> bool {
        self.edges.insert(edge)
    }

    /// Build from evaluated stacks: every counted Outlet or Peer
    /// attestation becomes an edge weighted by the issuer's stack weight.
    /// An issuer with no stack in `stacks` has weight zero, so its edges
    /// carry nothing (they are kept, so `explain` can show them).
    pub fn from_stacks(stacks: &[Stack]) -> Self {
        let weights: BTreeMap<IdentityId, Fixed> =
            stacks.iter().map(|s| (s.identity, s.weight())).collect();
        let mut g = Self::new();
        for s in stacks {
            for src in &s.sources {
                if src.layer != layer::OUTLET && src.layer != layer::PEER {
                    continue;
                }
                let issuer_weight = weights.get(&src.issuer).copied().unwrap_or(0);
                g.add(Edge {
                    from: src.issuer,
                    to: src.subject,
                    attestation: src.hash,
                    layer: src.layer,
                    weight: Scaled(fixed::mul(src.strength.0, issuer_weight)),
                });
            }
        }
        g
    }

    /// The edges in canonical order.
    pub fn edges(&self) -> impl Iterator<Item = &Edge> {
        self.edges.iter()
    }

    /// Number of edges.
    pub fn len(&self) -> usize {
        self.edges.len()
    }

    /// True when there are no edges.
    pub fn is_empty(&self) -> bool {
        self.edges.is_empty()
    }
}

/// The result of one propagation run, with everything needed to
/// recompute or explain it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropagatedTrust {
    /// Score per identity, `0..=SCALE`, in id order. Identities not in
    /// the graph or seeds are absent (and would be zero).
    pub scores: BTreeMap<IdentityId, Scaled>,
    /// Parameters used.
    pub params: Params,
    /// Seeds used.
    pub seeds: Seeds,
    /// The edges the run saw, in canonical order.
    pub edges: Vec<Edge>,
    /// Iterations performed.
    pub iterations: u32,
    /// Whether the run stopped on `epsilon` (true) or on the cap (false).
    pub converged: bool,
}

/// One edge's contribution to an identity's score, as of the final
/// iteration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EdgeContribution {
    /// The edge.
    pub edge: Edge,
    /// The endorser's score.
    pub from_score: Scaled,
    /// `edge.weight / Σ endorser's out-weights`, fixed point.
    pub share: Scaled,
    /// `(1 − a) · from_score · share`.
    pub contribution: Scaled,
}

/// "How is this computed" for one identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Explanation {
    /// The identity.
    pub identity: IdentityId,
    /// Its score.
    pub score: Scaled,
    /// `a · p[identity]`: what it gets for being a seed (zero otherwise).
    pub seed_term: Scaled,
    /// `(1 − a) · (Σ dangling mass) · p[identity]`: what it gets from
    /// endorsers with no endorsements of their own returning mass to the
    /// seeds (zero for non-seeds).
    pub dangling_term: Scaled,
    /// Every incoming edge, in canonical order.
    pub edges: Vec<EdgeContribution>,
}

impl PropagatedTrust {
    /// The score for an id; zero when absent.
    pub fn score(&self, id: &IdentityId) -> Fixed {
        self.scores.get(id).map(|s| s.0).unwrap_or(0)
    }

    /// Recompute one identity's score from the final state, listing the
    /// pieces. The pieces sum to the score up to integer truncation.
    pub fn explain(&self, id: &IdentityId) -> Explanation {
        let a = self.params.damping.0;
        let one_minus_a = SCALE - a;
        let p = seed_distribution(&self.seeds);
        let out_sum = out_sums(&self.edges);
        let p_id = p.get(id).copied().unwrap_or(0);

        let dangling_mass: u128 = self
            .scores
            .iter()
            .filter(|(i, _)| out_sum.get(i).copied().unwrap_or(0) == 0)
            .map(|(_, s)| u128::from(s.0))
            .sum();
        let dangling_term = fixed::mul(
            one_minus_a,
            ((dangling_mass * u128::from(p_id)) / u128::from(SCALE)) as Fixed,
        );

        let edges = self
            .edges
            .iter()
            .filter(|e| e.to == *id)
            .map(|e| {
                let from_score = self.score(&e.from);
                let total = out_sum.get(&e.from).copied().unwrap_or(0);
                let share = fixed::ratio(e.weight.0, total);
                let contribution = fixed::mul(one_minus_a, fixed::mul(from_score, share));
                EdgeContribution {
                    edge: *e,
                    from_score: Scaled(from_score),
                    share: Scaled(share),
                    contribution: Scaled(contribution),
                }
            })
            .collect();

        Explanation {
            identity: *id,
            score: Scaled(self.score(id)),
            seed_term: Scaled(fixed::mul(a, p_id)),
            dangling_term: Scaled(dangling_term),
            edges,
        }
    }
}

/// Normalize seeds to a distribution summing to `SCALE` (up to
/// truncation).
fn seed_distribution(seeds: &Seeds) -> BTreeMap<IdentityId, Fixed> {
    let total: u128 = seeds.iter().map(|(_, w)| u128::from(w)).sum();
    if total == 0 {
        return BTreeMap::new();
    }
    seeds
        .iter()
        .map(|(id, w)| (*id, ((u128::from(w) * u128::from(SCALE)) / total) as Fixed))
        .collect()
}

fn out_sums(edges: &[Edge]) -> BTreeMap<IdentityId, Fixed> {
    let mut m = BTreeMap::new();
    for e in edges {
        let s: &mut Fixed = m.entry(e.from).or_insert(0);
        *s = s.saturating_add(e.weight.0);
    }
    m
}

/// Run the propagation.
pub fn propagate(
    graph: &Graph,
    seeds: &Seeds,
    params: Params,
) -> Result<PropagatedTrust, PropagateError> {
    if params.damping.0 > SCALE {
        return Err(PropagateError::DampingOutOfRange(params.damping.0));
    }
    let a = u128::from(params.damping.0);
    let one_minus_a = u128::from(SCALE) - a;
    let scale = u128::from(SCALE);

    // Node set in id order.
    let mut ids: BTreeSet<IdentityId> = BTreeSet::new();
    for e in graph.edges() {
        ids.insert(e.from);
        ids.insert(e.to);
    }
    for (id, _) in seeds.iter() {
        ids.insert(*id);
    }
    let ids: Vec<IdentityId> = ids.into_iter().collect();
    let index: BTreeMap<IdentityId, usize> =
        ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
    let n = ids.len();

    // Seed distribution and adjacency.
    let p_map = seed_distribution(seeds);
    let p: Vec<u128> = ids
        .iter()
        .map(|id| u128::from(p_map.get(id).copied().unwrap_or(0)))
        .collect();
    let edges: Vec<Edge> = graph.edges().copied().collect();
    let mut out_sum = vec![0u128; n];
    for e in &edges {
        out_sum[index[&e.from]] += u128::from(e.weight.0);
    }

    let mut t: Vec<u128> = p.clone();
    let mut iterations = 0;
    let mut converged = false;
    let epsilon = u128::from(params.epsilon.0);

    while iterations < params.max_iterations {
        iterations += 1;
        let mut next = vec![0u128; n];
        // Endorsement flow along edges, in canonical edge order.
        for e in &edges {
            let i = index[&e.from];
            let j = index[&e.to];
            if out_sum[i] == 0 || e.weight.0 == 0 {
                continue;
            }
            // t[i] · w / out_sum[i]; t and w are both ≤ SCALE so the
            // product fits comfortably in u128.
            next[j] += (t[i] * u128::from(e.weight.0)) / out_sum[i];
        }
        // Dangling mass returns to the seeds.
        let dangling: u128 = (0..n).filter(|&i| out_sum[i] == 0).map(|i| t[i]).sum();
        for j in 0..n {
            let flow = next[j] + (dangling * p[j]) / scale;
            next[j] = (one_minus_a * flow) / scale + (a * p[j]) / scale;
        }
        let delta = (0..n).map(|i| next[i].abs_diff(t[i])).max().unwrap_or(0);
        t = next;
        if delta <= epsilon {
            converged = true;
            break;
        }
    }

    let scores = ids
        .iter()
        .enumerate()
        .map(|(i, id)| (*id, Scaled(t[i].min(scale) as Fixed)))
        .collect();

    Ok(PropagatedTrust {
        scores,
        params,
        seeds: seeds.clone(),
        edges,
        iterations,
        converged,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u8) -> IdentityId {
        IdentityId::from_bytes([n; 32])
    }
    fn hash(n: u8) -> ContentHash {
        ContentHash::from_bytes([n; 32])
    }
    fn edge(from: u8, to: u8, weight: Fixed) -> Edge {
        Edge {
            from: id(from),
            to: id(to),
            attestation: hash(from ^ to),
            layer: layer::PEER,
            weight: Scaled(weight),
        }
    }

    #[test]
    fn insertion_order_does_not_change_anything() {
        let edges = [
            edge(1, 2, SCALE),
            edge(1, 3, SCALE / 2),
            edge(2, 3, SCALE),
            edge(3, 1, SCALE / 4),
            edge(3, 4, SCALE),
            edge(4, 2, SCALE / 3),
        ];
        let mut g1 = Graph::new();
        for e in edges.iter() {
            g1.add(*e);
        }
        let mut g2 = Graph::new();
        for e in edges.iter().rev() {
            g2.add(*e);
        }
        let s1 = Seeds::new([(id(1), SCALE), (id(4), SCALE / 2)]).unwrap();
        let s2 = Seeds::new([(id(4), SCALE / 2), (id(1), SCALE)]).unwrap();
        assert_eq!(g1, g2);
        assert_eq!(s1, s2);
        let r1 = propagate(&g1, &s1, Params::default()).unwrap();
        let r2 = propagate(&g2, &s2, Params::default()).unwrap();
        assert_eq!(r1, r2);
        assert_eq!(
            serde_json::to_string(&r1).unwrap(),
            serde_json::to_string(&r2).unwrap()
        );
        assert!(r1.converged);
        // Mass is conserved up to truncation.
        let total: u64 = r1.scores.values().map(|s| s.0).sum();
        assert!(total <= SCALE);
        assert!(total > SCALE - 10_000, "{total}");
    }

    #[test]
    fn output_json_is_stable() {
        let mut g = Graph::new();
        g.add(edge(1, 2, SCALE));
        g.add(edge(2, 3, SCALE / 2));
        let seeds = Seeds::new([(id(1), SCALE)]).unwrap();
        let r = propagate(&g, &seeds, Params::default()).unwrap();
        let json = serde_json::to_string(&r).unwrap();
        // Pinned bytes. Analytically: t1 = a / (1 - (1-a)^3) with the
        // dangling node 3 returning its mass to the seed, t2 = 0.85 t1,
        // t3 = 0.85 t2; a change here is a change to the public formula.
        let expected = concat!(
            "{\"scores\":{\"0101010101010101010101010101010101010101010101010101010101010101\":38",
            "8726919031,\"0202020202020202020202020202020202020202020202020202020202020202\":33",
            "0417881176,\"0303030303030303030303030303030303030303030303030303030303030303\":28",
            "0855199785},\"params\":{\"damping\":150000000000,\"max_iterations\":200,\"epsilon\":1000",
            "},\"seeds\":{\"entries\":{\"010101010101010101010101010101010101010101010101010101010",
            "1010101\":1000000000000}},\"edges\":[{\"from\":\"0101010101010101010101010101010101010",
            "101010101010101010101010101\",\"to\":\"020202020202020202020202020202020202020202020",
            "2020202020202020202\",\"attestation\":\"03030303030303030303030303030303030303030303",
            "03030303030303030303\",\"layer\":4,\"weight\":1000000000000},{\"from\":\"020202020202020",
            "2020202020202020202020202020202020202020202020202\",\"to\":\"03030303030303030303030",
            "30303030303030303030303030303030303030303\",\"attestation\":\"0101010101010101010101",
            "010101010101010101010101010101010101010101\",\"layer\":4,\"weight\":500000000000}],\"i",
            "terations\":128,\"converged\":true}",
        );
        assert_eq!(json, expected);
        let back: PropagatedTrust = serde_json::from_str(&json).unwrap();
        assert_eq!(back, r);
    }

    #[test]
    fn explain_lists_the_edges_and_sums_to_the_score() {
        let mut g = Graph::new();
        g.add(edge(1, 2, SCALE));
        g.add(edge(1, 3, SCALE));
        g.add(edge(3, 2, SCALE / 2));
        let seeds = Seeds::new([(id(1), SCALE)]).unwrap();
        let r = propagate(&g, &seeds, Params::default()).unwrap();

        let x = r.explain(&id(2));
        assert_eq!(x.edges.len(), 2);
        assert_eq!(x.edges[0].edge.from, id(1));
        assert_eq!(x.edges[0].share.0, SCALE / 2);
        assert_eq!(x.edges[1].edge.from, id(3));
        assert_eq!(x.edges[1].share.0, SCALE);
        assert_eq!(x.seed_term.0, 0);
        assert_eq!(x.dangling_term.0, 0);
        // The explanation is one more step from the final state, so it
        // matches the score to within the convergence threshold.
        let tol = constants::CONVERGENCE_EPSILON + 8;
        let sum = x.edges.iter().map(|c| c.contribution.0).sum::<u64>();
        assert!(x.score.0.abs_diff(sum) <= tol, "{} vs {}", x.score.0, sum);

        // The seed's explanation carries the seed term and dangling
        // return from node 2 (which endorses nobody).
        let x1 = r.explain(&id(1));
        assert_eq!(x1.seed_term.0, constants::DAMPING);
        assert!(x1.dangling_term.0 > 0);
        assert!(x1.edges.is_empty());
        let sum = x1.seed_term.0 + x1.dangling_term.0;
        assert!(x1.score.0.abs_diff(sum) <= tol, "{} vs {}", x1.score.0, sum);

        // Unknown identity: zero, no edges.
        let x9 = r.explain(&id(9));
        assert_eq!(x9.score.0, 0);
        assert!(x9.edges.is_empty());
    }

    #[test]
    fn sybil_ring_without_seed_path_is_exactly_zero() {
        let mut g = Graph::new();
        // A seed endorses one honest identity.
        g.add(edge(1, 2, SCALE));
        // A ring of five endorsing each other heavily, nobody reaches it.
        for i in 10u8..15 {
            for j in 10u8..15 {
                if i != j {
                    g.add(edge(i, j, SCALE));
                }
            }
        }
        // The ring even endorses the honest identity; that gives it no
        // standing of its own.
        g.add(edge(10, 2, SCALE));
        let seeds = Seeds::new([(id(1), SCALE)]).unwrap();
        let r = propagate(&g, &seeds, Params::default()).unwrap();
        for i in 10u8..15 {
            assert_eq!(r.score(&id(i)), 0, "ring member {i}");
        }
        assert!(r.score(&id(2)) > 0);
        assert!(r.score(&id(1)) > 0);
        for i in 10u8..15 {
            assert_eq!(r.explain(&id(i)).score.0, 0);
        }
    }

    #[test]
    fn no_seeds_means_all_zero_and_zero_weight_seed_is_an_error() {
        let mut g = Graph::new();
        g.add(edge(1, 2, SCALE));
        let r = propagate(&g, &Seeds::none(), Params::default()).unwrap();
        assert!(r.scores.values().all(|s| s.0 == 0));
        assert_eq!(
            Seeds::new([(id(1), 0)]),
            Err(PropagateError::ZeroSeedWeight(id(1)))
        );
        let bad = Params {
            damping: Scaled(SCALE + 1),
            ..Params::default()
        };
        assert_eq!(
            propagate(&g, &Seeds::equal([id(1)]), bad),
            Err(PropagateError::DampingOutOfRange(SCALE + 1))
        );
    }

    #[test]
    fn stronger_endorser_carries_more_weight() {
        // 1 (seed) endorses 2 and 3 equally; 2 endorses 4 with a full
        // weight edge, 3 endorses 5 with a quarter-weight edge. 4 and 5
        // get the same share of their endorsers (each is the sole
        // out-edge), so what differs is the graph shape above them — use
        // instead two endorsers of 4 with different weights.
        let mut g = Graph::new();
        g.add(edge(1, 2, SCALE));
        g.add(edge(1, 3, SCALE));
        g.add(edge(2, 4, SCALE)); // strong endorser → 4
        g.add(edge(2, 5, SCALE / 4)); // same endorser, weaker edge → 5
        let seeds = Seeds::equal([id(1)]);
        let r = propagate(&g, &seeds, Params::default()).unwrap();
        assert!(r.score(&id(4)) > r.score(&id(5)));
        assert_eq!(r.explain(&id(4)).edges[0].share.0, SCALE * 4 / 5);
        assert_eq!(r.explain(&id(5)).edges[0].share.0, SCALE / 5);
    }

    #[test]
    fn hits_iteration_cap_when_epsilon_is_zero() {
        let mut g = Graph::new();
        g.add(edge(1, 2, SCALE));
        g.add(edge(2, 1, SCALE));
        let p = Params {
            epsilon: Scaled(0),
            max_iterations: 5,
            ..Params::default()
        };
        let r = propagate(&g, &Seeds::equal([id(1)]), p).unwrap();
        assert_eq!(r.iterations, 5);
        // A two-cycle with damping oscillates toward a fixed point; with
        // epsilon 0 it may or may not land exactly, but the cap holds.
        assert!(r.iterations <= 5);
    }
}
