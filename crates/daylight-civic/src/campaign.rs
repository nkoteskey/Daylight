//! Anti-astroturf checks: "One human, one voice. No bots, no farms.
//! Integrity is the whole product."
//!
//! [`detect_anomalies`] looks only at timestamps, issuers and counts —
//! never at who signed. It returns flags for human review and for
//! display **beside** the count; it never changes the count itself
//! (the hostile reader sees the number and the flag, and judges).
//! Hard limits live in [`RateLimits`] and are enforced at intake.

use std::collections::{BTreeMap, HashMap};

use daylight_protocol::{IdentityId, UnixMillis};
use serde::{Deserialize, Serialize};

use crate::constituent::{DistrictAttestation, DistrictId, Stance};

const DAY_MS: UnixMillis = 86_400_000;

/// Thresholds. Defaults are provisional (owner item in
/// `docs/DESIGN_CONTRACT_CIVIC.md`).
#[derive(Debug, Clone, Copy)]
pub struct AnomalyPolicy {
    /// Window for burst detection, milliseconds.
    pub burst_window_ms: UnixMillis,
    /// A window counts as a burst when it holds more than
    /// `burst_multiplier × median window count` stances…
    pub burst_multiplier: f64,
    /// …and at least this many.
    pub burst_min: u32,
    /// One issuer vouching for more than this share of attestations…
    pub issuer_share: f64,
    /// …once at least this many attestations exist.
    pub issuer_min: u32,
    /// Stances signed in the same second, flagged at this count.
    pub same_second_min: u32,
    /// Attestation issued and stance signed within this many milliseconds…
    pub fast_follow_ms: UnixMillis,
    /// …for more than this share of stances.
    pub fast_follow_share: f64,
}

impl Default for AnomalyPolicy {
    fn default() -> Self {
        Self {
            burst_window_ms: 3_600_000,
            burst_multiplier: 5.0,
            burst_min: 25,
            issuer_share: 0.8,
            issuer_min: 50,
            same_second_min: 10,
            fast_follow_ms: 60_000,
            fast_follow_share: 0.5,
        }
    }
}

/// Intake limits (enforced before a record is accepted).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct RateLimits {
    /// Stances one subject may sign per bill per day (latest wins
    /// anyway; this bounds churn).
    pub stances_per_subject_per_day: u32,
    /// Attestations one issuer may sign per day.
    pub attestations_per_issuer_per_day: u32,
}

impl Default for RateLimits {
    fn default() -> Self {
        Self {
            stances_per_subject_per_day: 5,
            attestations_per_issuer_per_day: 500,
        }
    }
}

/// A flag for human review. Shown beside the count; never changes it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Anomaly {
    /// Many stances in one window against a quiet baseline.
    Burst {
        /// Start of the window.
        window_start: UnixMillis,
        /// Stances in it.
        count: u32,
        /// Median stances per window over the whole period.
        median_per_window: f64,
    },
    /// One issuer vouches for most of the district.
    IssuerConcentration {
        /// The issuer (issuers are public identities).
        issuer: IdentityId,
        /// Their share of attestations.
        share: f64,
        /// Their count.
        count: u32,
    },
    /// Many stances share a signing second.
    TimestampCluster {
        /// The second.
        at: UnixMillis,
        /// Stances in it.
        count: u32,
    },
    /// Most stances were signed within seconds of the attestation.
    FastFollow {
        /// Share of stances.
        share: f64,
        /// Their count.
        count: u32,
    },
}

/// Run every check over the stances + attestations of one district.
pub fn detect_anomalies(
    district: &DistrictId,
    stances: &[Stance],
    attestations: &[DistrictAttestation],
    policy: &AnomalyPolicy,
) -> Vec<Anomaly> {
    let stances: Vec<&Stance> = stances.iter().filter(|s| &s.district == district).collect();
    let attestations: Vec<&DistrictAttestation> = attestations
        .iter()
        .filter(|a| &a.district == district)
        .collect();
    let mut out = Vec::new();

    // Burst: bucket by window, compare the max bucket with the median.
    if !stances.is_empty() {
        let w = policy.burst_window_ms.max(1);
        let mut buckets: BTreeMap<UnixMillis, u32> = BTreeMap::new();
        for s in &stances {
            *buckets.entry(s.signed_at / w).or_insert(0) += 1;
        }
        let mut counts: Vec<u32> = buckets.values().copied().collect();
        counts.sort_unstable();
        let median = if counts.len() % 2 == 1 {
            counts[counts.len() / 2] as f64
        } else {
            (counts[counts.len() / 2 - 1] as f64 + counts[counts.len() / 2] as f64) / 2.0
        };
        for (bucket, count) in &buckets {
            if *count >= policy.burst_min
                && (*count as f64) > policy.burst_multiplier * median.max(1.0)
            {
                out.push(Anomaly::Burst {
                    window_start: bucket * w,
                    count: *count,
                    median_per_window: median,
                });
            }
        }
    }

    // Issuer concentration.
    if attestations.len() as u32 >= policy.issuer_min {
        let mut by_issuer: HashMap<IdentityId, u32> = HashMap::new();
        for a in &attestations {
            *by_issuer.entry(a.issuer).or_insert(0) += 1;
        }
        for (issuer, count) in by_issuer {
            let share = count as f64 / attestations.len() as f64;
            if share > policy.issuer_share {
                out.push(Anomaly::IssuerConcentration {
                    issuer,
                    share,
                    count,
                });
            }
        }
    }

    // Same-second clusters.
    let mut by_second: BTreeMap<UnixMillis, u32> = BTreeMap::new();
    for s in &stances {
        *by_second.entry(s.signed_at / 1000).or_insert(0) += 1;
    }
    for (sec, count) in by_second {
        if count >= policy.same_second_min {
            out.push(Anomaly::TimestampCluster {
                at: sec * 1000,
                count,
            });
        }
    }

    // Fast follow: attestation → stance within the window.
    if !stances.is_empty() {
        let latest_att: HashMap<IdentityId, UnixMillis> =
            attestations.iter().fold(HashMap::new(), |mut m, a| {
                let e = m.entry(a.subject).or_insert(a.issued_at);
                if a.issued_at > *e {
                    *e = a.issued_at;
                }
                m
            });
        let fast = stances
            .iter()
            .filter(|s| {
                latest_att
                    .get(&s.subject)
                    .is_some_and(|t| s.signed_at.abs_diff(*t) <= policy.fast_follow_ms)
            })
            .count() as u32;
        let share = fast as f64 / stances.len() as f64;
        if fast > 0 && share > policy.fast_follow_share {
            out.push(Anomaly::FastFollow { share, count: fast });
        }
    }

    out
}

/// Would accepting `candidate` exceed the per-subject daily limit?
pub fn stance_over_limit(existing: &[Stance], candidate: &Stance, limits: &RateLimits) -> bool {
    let day_ago = candidate.signed_at.saturating_sub(DAY_MS);
    let n = existing
        .iter()
        .filter(|s| {
            s.subject == candidate.subject
                && s.bill == candidate.bill
                && s.signed_at > day_ago
                && s.signed_at <= candidate.signed_at
        })
        .count() as u32;
    n >= limits.stances_per_subject_per_day
}

/// Would accepting `candidate` exceed the per-issuer daily limit?
pub fn attestation_over_limit(
    existing: &[DistrictAttestation],
    candidate: &DistrictAttestation,
    limits: &RateLimits,
) -> bool {
    let day_ago = candidate.issued_at.saturating_sub(DAY_MS);
    let n = existing
        .iter()
        .filter(|a| {
            a.issuer == candidate.issuer
                && a.issued_at > day_ago
                && a.issued_at <= candidate.issued_at
        })
        .count() as u32;
    n >= limits.attestations_per_issuer_per_day
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bill::{BillId, BillType};
    use crate::constituent::{AttestationMethod, Position};

    const H: UnixMillis = 3_600_000;
    const BASE: UnixMillis = 1_761_048_000_000;

    fn id(n: u64) -> IdentityId {
        let mut b = [0u8; 32];
        b[..8].copy_from_slice(&n.to_be_bytes());
        IdentityId::from_bytes(b)
    }
    fn d() -> DistrictId {
        DistrictId::parse("CA-12").unwrap()
    }
    fn stance(subject: u64, at: UnixMillis) -> Stance {
        Stance {
            bill: BillId::new(119, BillType::Hr, 1).into(),
            subject: id(subject),
            district: d(),
            position: Position::Support,
            pledged: false,
            signed_at: at,
        }
    }
    fn att(subject: u64, issuer: u64, at: UnixMillis) -> DistrictAttestation {
        DistrictAttestation {
            subject: id(subject),
            district: d(),
            issuer: id(issuer),
            method: AttestationMethod::VoterRollMatch,
            issued_at: at,
            expires_at: at + 365 * DAY_MS,
        }
    }

    #[test]
    fn quiet_district_has_no_anomalies() {
        let stances: Vec<Stance> = (0..30).map(|i| stance(i, BASE + i * 3 * H)).collect();
        let atts: Vec<DistrictAttestation> = (0..30)
            .map(|i| att(i, 1000 + i % 5, BASE - 10 * DAY_MS))
            .collect();
        assert!(detect_anomalies(&d(), &stances, &atts, &AnomalyPolicy::default()).is_empty());
    }

    #[test]
    fn burst_and_same_second_cluster_flag() {
        let mut stances: Vec<Stance> = (0..20).map(|i| stance(i, BASE + i * 2 * H)).collect();
        let burst_at = BASE + 100 * H;
        stances.extend((100..140).map(|i| stance(i, burst_at)));
        let found = detect_anomalies(&d(), &stances, &[], &AnomalyPolicy::default());
        assert!(
            found
                .iter()
                .any(|a| matches!(a, Anomaly::Burst { count: 40, .. })),
            "{found:?}"
        );
        assert!(
            found
                .iter()
                .any(|a| matches!(a, Anomaly::TimestampCluster { count: 40, .. })),
            "{found:?}"
        );
    }

    #[test]
    fn issuer_concentration_and_fast_follow_flag() {
        let atts: Vec<DistrictAttestation> = (0..60)
            .map(|i| att(i, if i < 55 { 7 } else { 8 }, BASE))
            .collect();
        let stances: Vec<Stance> = (0..60).map(|i| stance(i, BASE + 5_000)).collect();
        let policy = AnomalyPolicy {
            same_second_min: 1000,
            burst_min: 1000,
            ..Default::default()
        };
        let found = detect_anomalies(&d(), &stances, &atts, &policy);
        assert!(
            found.iter().any(|a| matches!(
                a,
                Anomaly::IssuerConcentration { issuer, count: 55, .. } if *issuer == id(7)
            )),
            "{found:?}"
        );
        assert!(
            found
                .iter()
                .any(|a| matches!(a, Anomaly::FastFollow { count: 60, .. })),
            "{found:?}"
        );
    }

    #[test]
    fn rate_limits() {
        let existing: Vec<Stance> = (0..5).map(|i| stance(1, BASE + i * 60_000)).collect();
        assert!(stance_over_limit(
            &existing,
            &stance(1, BASE + 600_000),
            &RateLimits::default()
        ));
        assert!(!stance_over_limit(
            &existing,
            &stance(1, BASE + 2 * DAY_MS),
            &RateLimits::default()
        ));

        let atts: Vec<DistrictAttestation> = (0..500).map(|i| att(i, 7, BASE)).collect();
        assert!(attestation_over_limit(
            &atts,
            &att(999, 7, BASE + H),
            &RateLimits::default()
        ));
        assert!(!attestation_over_limit(
            &atts,
            &att(999, 8, BASE + H),
            &RateLimits::default()
        ));
    }
}
