//! Early-warning alerts: "people learn when a bill moves … while it
//! still matters."
//!
//! [`detect_alerts`] compares a previously-seen [`BillRecord`] with a
//! freshly-fetched one and emits one [`Alert`] per new official action
//! of a tracked kind and one per new text version (with the diff
//! against its predecessor). Alert copy is the verbatim action text
//! plus the date and a source link — never a characterisation.
//!
//! Routing is by [`Subscription`]: a Daylight identity follows a bill,
//! a sponsor, a policy area, or every bill touched by their own
//! district's members. Delivery is behind [`AlertSink`]; the x0x
//! gossip implementation lives in `daylight-agent` (no direct
//! agent-to-agent HTTP here or anywhere).

use chrono::NaiveDate;
use daylight_protocol::IdentityId;
use serde::{Deserialize, Serialize};

use crate::bill::{ActionKind, BillAction, BillRecord};
use crate::constituent::DistrictId;
use crate::diff::{diff_versions, DiffSummary};
use crate::measure::MeasureId;

fn millis_to_date(ms: u64) -> NaiveDate {
    chrono::DateTime::from_timestamp_millis(ms as i64)
        .map(|d| d.date_naive())
        .unwrap_or_default()
}

/// What moved.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum AlertKind {
    Introduced,
    ReferredToCommittee,
    CommitteeHearing,
    CommitteeMarkup,
    ReportedByCommittee,
    AmendmentOffered,
    AmendmentAdopted,
    AmendmentRejected,
    PlacedOnCalendar,
    FloorVoteScheduled,
    PassedChamber,
    FailedChamber,
    PresentedToPresident,
    Signed,
    Vetoed,
    BecameLaw,
    /// A new text version appeared; carries the diff.
    TextChanged,
}

impl AlertKind {
    /// Which official actions warrant an alert. `Other` (procedural
    /// noise such as "motion to reconsider laid on the table") does not.
    pub fn from_action(kind: ActionKind) -> Option<Self> {
        Some(match kind {
            ActionKind::Introduced => Self::Introduced,
            ActionKind::ReferredToCommittee => Self::ReferredToCommittee,
            ActionKind::CommitteeHearing => Self::CommitteeHearing,
            ActionKind::CommitteeMarkup => Self::CommitteeMarkup,
            ActionKind::ReportedByCommittee => Self::ReportedByCommittee,
            ActionKind::AmendmentOffered => Self::AmendmentOffered,
            ActionKind::AmendmentAdopted => Self::AmendmentAdopted,
            ActionKind::AmendmentRejected => Self::AmendmentRejected,
            ActionKind::PlacedOnCalendar => Self::PlacedOnCalendar,
            ActionKind::FloorVoteScheduled => Self::FloorVoteScheduled,
            ActionKind::PassedChamber => Self::PassedChamber,
            ActionKind::FailedChamber => Self::FailedChamber,
            ActionKind::PresentedToPresident => Self::PresentedToPresident,
            ActionKind::Signed => Self::Signed,
            ActionKind::Vetoed => Self::Vetoed,
            ActionKind::BecameLaw => Self::BecameLaw,
            ActionKind::Other => return None,
        })
    }

    /// Is this the kind of event where pressure still matters
    /// ("pressure works best early, before votes are locked")?
    pub fn is_early(&self) -> bool {
        matches!(
            self,
            Self::Introduced
                | Self::ReferredToCommittee
                | Self::CommitteeHearing
                | Self::CommitteeMarkup
                | Self::AmendmentOffered
                | Self::PlacedOnCalendar
                | Self::FloorVoteScheduled
                | Self::TextChanged
        )
    }
}

/// One early-warning alert.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Alert {
    pub bill: MeasureId,
    pub kind: AlertKind,
    pub occurred_on: NaiveDate,
    /// `H.R. 1 (119th): Referred to the House Committee on Ways and Means. [2025-05-20]`
    pub headline: String,
    pub source_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub committee: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<DiffSummary>,
}

impl Alert {
    fn from_action(bill: MeasureId, action: &BillAction) -> Option<Self> {
        let kind = AlertKind::from_action(action.kind)?;
        Some(Self {
            headline: format!("{bill}: {} [{}]", action.text.trim(), action.date),
            bill,
            kind,
            occurred_on: action.date,
            source_url: action.source_url.clone(),
            committee: action.committee.clone(),
            diff: None,
        })
    }
}

/// Compare the previously-seen record (if any) with the fresh one.
/// Returns alerts in chronological order.
pub fn detect_alerts(prev: Option<&BillRecord>, next: &BillRecord) -> Vec<Alert> {
    let mut out = Vec::new();

    for action in &next.actions {
        let seen = prev.is_some_and(|p| {
            p.actions
                .iter()
                .any(|a| a.date == action.date && a.text == action.text)
        });
        if seen {
            continue;
        }
        if let Some(alert) = Alert::from_action(next.id.clone(), action) {
            out.push(alert);
        }
    }

    for (i, version) in next.versions.iter().enumerate() {
        let seen =
            prev.is_some_and(|p| p.versions.iter().any(|v| v.text_hash == version.text_hash));
        if seen {
            continue;
        }
        let predecessor = i
            .checked_sub(1)
            .and_then(|j| next.versions.get(j))
            .or_else(|| prev.and_then(|p| p.latest_version()));
        let diff = predecessor.map(|p| diff_versions(p, version));
        let occurred_on = millis_to_date(version.date.unwrap_or(version.fetched_at));
        let headline = match &diff {
            Some(d) => format!(
                "{}: new text version \u{201c}{}\u{201d}, {} [{}]",
                next.id,
                version.label,
                d.headline(),
                occurred_on
            ),
            None => format!(
                "{}: first text version \u{201c}{}\u{201d} [{}]",
                next.id, version.label, occurred_on
            ),
        };
        out.push(Alert {
            bill: next.id.clone(),
            kind: AlertKind::TextChanged,
            occurred_on,
            headline,
            source_url: version.source_url.clone(),
            committee: None,
            diff,
        });
    }

    for am in &next.amendments {
        let seen = prev.is_some_and(|p| {
            p.amendments
                .iter()
                .any(|x| x.amendment_type == am.amendment_type && x.number == am.number)
        });
        if seen {
            continue;
        }
        let occurred_on = am
            .latest_action_date
            .unwrap_or_else(|| millis_to_date(next.fetched_at));
        let what = am
            .latest_action_text
            .clone()
            .or_else(|| am.purpose.clone())
            .unwrap_or_else(|| "listed".to_string());
        out.push(Alert {
            bill: next.id.clone(),
            kind: AlertKind::AmendmentOffered,
            occurred_on,
            headline: format!(
                "{}: {} \u{2014} {} [{}]",
                next.id,
                am.citation(),
                what.trim(),
                occurred_on
            ),
            source_url: am.source_url.clone(),
            committee: None,
            diff: None,
        });
    }

    out.sort_by_key(|a| a.occurred_on);
    out
}

/// What a subscriber follows.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "scope", rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum SubscriptionScope {
    Bill {
        bill: MeasureId,
    },
    /// Every bill sponsored or cosponsored by this member.
    Sponsor {
        /// Bioguide id: US Congress only until people join by `PersonIds`
        /// (ARCHITECTURE.md §7, S-55).
        bioguide_id: String,
    },
    /// Every bill sponsored or cosponsored by a member of this district
    /// (or state, for a statewide id).
    District {
        district: DistrictId,
    },
    PolicyArea {
        name: String,
    },
}

/// A follow by a Daylight identity.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Subscription {
    /// Who follows.
    pub subscriber: IdentityId,
    pub scope: SubscriptionScope,
    /// Only early-stage events (committee, amendments, scheduling,
    /// text changes). Default `false` = every tracked event.
    #[serde(default)]
    pub early_only: bool,
}

impl Subscription {
    /// Does `alert` on `record` fall under this subscription?
    pub fn matches(&self, record: &BillRecord, alert: &Alert) -> bool {
        if self.early_only && !alert.kind.is_early() {
            return false;
        }
        match &self.scope {
            SubscriptionScope::Bill { bill } => *bill == record.id,
            SubscriptionScope::Sponsor { bioguide_id } => record
                .all_sponsors()
                .any(|s| s.bioguide_id() == Some(bioguide_id.as_str())),
            SubscriptionScope::District { district } => record.all_sponsors().any(|s| {
                s.seat
                    .as_ref()
                    .is_some_and(|seat| seat.is_within(district.division()))
            }),
            SubscriptionScope::PolicyArea { name } => record
                .policy_area
                .as_deref()
                .is_some_and(|p| p.eq_ignore_ascii_case(name)),
        }
    }
}

/// An alert addressed to one subscriber.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Delivery {
    /// The subscriber.
    pub subscriber: IdentityId,
    pub alert: Alert,
}

/// Fan alerts out to matching subscriptions. One delivery per
/// (subscriber, alert) even when several of their subscriptions match.
pub fn route_alerts(record: &BillRecord, alerts: &[Alert], subs: &[Subscription]) -> Vec<Delivery> {
    let mut out: Vec<Delivery> = Vec::new();
    for alert in alerts {
        for sub in subs {
            if !sub.matches(record, alert) {
                continue;
            }
            let dup = out
                .iter()
                .any(|d| d.subscriber == sub.subscriber && d.alert == *alert);
            if !dup {
                out.push(Delivery {
                    subscriber: sub.subscriber,
                    alert: alert.clone(),
                });
            }
        }
    }
    out
}

/// Where deliveries go. `daylight-agent` implements this over x0x
/// gossip; tests and the CLI use [`InMemorySink`].
pub trait AlertSink {
    /// Deliver one alert to one subscriber.
    fn deliver(&self, delivery: &Delivery) -> Result<(), String>;
}

/// Collects deliveries in memory.
#[derive(Default)]
pub struct InMemorySink {
    delivered: std::sync::Mutex<Vec<Delivery>>,
}

impl InMemorySink {
    /// Empty sink.
    pub fn new() -> Self {
        Self::default()
    }

    /// Everything delivered so far.
    pub fn delivered(&self) -> Vec<Delivery> {
        self.delivered.lock().expect("lock poisoned").clone()
    }
}

impl AlertSink for InMemorySink {
    fn deliver(&self, delivery: &Delivery) -> Result<(), String> {
        self.delivered
            .lock()
            .expect("lock poisoned")
            .push(delivery.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bill::{BillType, BillVersion, Sponsor};
    use crate::millis_of_rfc3339;

    fn ts(s: &str) -> u64 {
        millis_of_rfc3339(s).unwrap()
    }
    fn who(n: u8) -> IdentityId {
        IdentityId::from_bytes([n; 32])
    }
    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn action(date: &str, kind: ActionKind, text: &str, committee: Option<&str>) -> BillAction {
        BillAction {
            date: d(date),
            kind,
            text: text.into(),
            committee: committee.map(Into::into),
            chamber: None,
            action_code: None,
            source_url: "https://www.congress.gov/bill/119th-congress/house-bill/1/all-actions"
                .into(),
        }
    }

    fn record(actions: Vec<BillAction>, versions: Vec<BillVersion>) -> BillRecord {
        BillRecord {
            id: crate::bill::BillId::new(119, BillType::Hr, 1).into(),
            title: "Test".into(),
            sponsor: Some(Sponsor::us_congress(
                "A000375",
                "Rep. A",
                "R",
                "TX",
                Some(19),
            )),
            cosponsors: vec![],
            policy_area: Some("Taxation".into()),
            introduced_on: Some(d("2025-05-20")),
            actions,
            versions,
            amendments: vec![],
            primary_sources: vec![],
            breakdowns: vec![],
            source_url: "https://www.congress.gov/bill/119th-congress/house-bill/1".into(),
            fetched_at: ts("2026-10-21T12:00:00Z"),
        }
    }

    #[test]
    fn first_sighting_alerts_every_tracked_action_and_skips_noise() {
        let next = record(
            vec![
                action(
                    "2025-05-20",
                    ActionKind::Introduced,
                    "Introduced in House",
                    None,
                ),
                action(
                    "2025-05-20",
                    ActionKind::ReferredToCommittee,
                    "Referred to the House Committee on Ways and Means.",
                    Some("House Committee on Ways and Means"),
                ),
                action(
                    "2025-05-21",
                    ActionKind::Other,
                    "Motion to reconsider laid on the table.",
                    None,
                ),
            ],
            vec![],
        );
        let alerts = detect_alerts(None, &next);
        assert_eq!(alerts.len(), 2);
        assert_eq!(alerts[1].kind, AlertKind::ReferredToCommittee);
        assert_eq!(
            alerts[1].committee.as_deref(),
            Some("House Committee on Ways and Means")
        );
        assert_eq!(
            alerts[1].headline,
            "H.R. 1 (119th): Referred to the House Committee on Ways and Means. [2025-05-20]"
        );
    }

    #[test]
    fn only_new_actions_alert_on_refresh() {
        let prev = record(
            vec![action(
                "2025-05-20",
                ActionKind::Introduced,
                "Introduced in House",
                None,
            )],
            vec![],
        );
        let mut next = prev.clone();
        next.actions.push(action(
            "2025-06-01",
            ActionKind::CommitteeHearing,
            "Committee Hearings Held.",
            None,
        ));
        let alerts = detect_alerts(Some(&prev), &next);
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0].kind, AlertKind::CommitteeHearing);
        assert!(alerts[0].kind.is_early());
    }

    #[test]
    fn new_text_version_alerts_with_diff_against_predecessor() {
        let v1 = BillVersion::new(
            "Introduced in House",
            Some("ih".into()),
            Some(ts("2025-05-20T00:00:00Z")),
            "SEC. 1.\nSEC. 2.\n",
            "https://www.congress.gov/x/ih",
            ts("2025-05-21T00:00:00Z"),
        );
        let v2 = BillVersion::new(
            "Reported in House",
            Some("rh".into()),
            Some(ts("2025-06-10T00:00:00Z")),
            "SEC. 1.\nSEC. 2.\nSEC. 3. Exemption.\n",
            "https://www.congress.gov/x/rh",
            ts("2025-06-11T00:00:00Z"),
        );
        let prev = record(vec![], vec![v1.clone()]);
        let next = record(vec![], vec![v1, v2]);
        let alerts = detect_alerts(Some(&prev), &next);
        assert_eq!(alerts.len(), 1);
        let a = &alerts[0];
        assert_eq!(a.kind, AlertKind::TextChanged);
        assert_eq!(a.occurred_on, d("2025-06-10"));
        let diff = a.diff.as_ref().unwrap();
        assert_eq!(diff.lines_added, 1);
        assert!(a.headline.contains("Reported in House"));
        assert!(a.headline.contains("+1 \u{2212}0 lines"));
    }

    #[test]
    fn new_amendment_alerts_once() {
        use crate::bill::AmendmentRef;
        let am = AmendmentRef {
            congress: 119,
            amendment_type: "SAMDT".into(),
            number: "2359".into(),
            purpose: Some("To strike section 70302.".into()),
            description: None,
            latest_action_date: Some(d("2025-06-30")),
            latest_action_text: Some(
                "Amendment SA 2359 proposed by Senator Thune for Senator Graham.".into(),
            ),
            source_url: "https://www.congress.gov/amendment/119th-congress/senate-amendment/2359"
                .into(),
        };
        let prev = record(vec![], vec![]);
        let mut next = prev.clone();
        next.amendments.push(am);
        let alerts = detect_alerts(Some(&prev), &next);
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0].kind, AlertKind::AmendmentOffered);
        assert_eq!(
            alerts[0].headline,
            "H.R. 1 (119th): S.Amdt. 2359 \u{2014} Amendment SA 2359 proposed by Senator Thune for Senator Graham. [2025-06-30]"
        );
        assert!(detect_alerts(Some(&next), &next).is_empty(), "already seen");
    }

    #[test]
    fn routing_matches_bill_sponsor_district_and_policy_area_without_duplicates() {
        let next = record(
            vec![action(
                "2025-05-20",
                ActionKind::Introduced,
                "Introduced in House",
                None,
            )],
            vec![],
        );
        let alerts = detect_alerts(None, &next);
        let subs = vec![
            Subscription {
                subscriber: who(1),
                scope: SubscriptionScope::Bill {
                    bill: next.id.clone(),
                },
                early_only: false,
            },
            Subscription {
                subscriber: who(1),
                scope: SubscriptionScope::Sponsor {
                    bioguide_id: "A000375".into(),
                },
                early_only: false,
            },
            Subscription {
                subscriber: who(2),
                scope: SubscriptionScope::District {
                    district: DistrictId::parse("TX-19").unwrap(),
                },
                early_only: false,
            },
            Subscription {
                subscriber: who(3),
                scope: SubscriptionScope::District {
                    district: DistrictId::parse("TX").unwrap(),
                },
                early_only: false,
            },
            Subscription {
                subscriber: who(4),
                scope: SubscriptionScope::PolicyArea {
                    name: "taxation".into(),
                },
                early_only: false,
            },
            Subscription {
                subscriber: who(5),
                scope: SubscriptionScope::District {
                    district: DistrictId::parse("CA-12").unwrap(),
                },
                early_only: false,
            },
        ];
        let deliveries = route_alerts(&next, &alerts, &subs);
        let mut got: Vec<_> = deliveries.iter().map(|d| d.subscriber).collect();
        got.sort_unstable();
        assert_eq!(got, vec![who(1), who(2), who(3), who(4)]);
    }

    #[test]
    fn early_only_subscriptions_skip_late_events() {
        let next = record(
            vec![action(
                "2025-07-04",
                ActionKind::BecameLaw,
                "Became Public Law No: 119-21.",
                None,
            )],
            vec![],
        );
        let alerts = detect_alerts(None, &next);
        let subs = vec![Subscription {
            subscriber: who(1),
            scope: SubscriptionScope::Bill {
                bill: next.id.clone(),
            },
            early_only: true,
        }];
        assert!(route_alerts(&next, &alerts, &subs).is_empty());
    }

    #[test]
    fn in_memory_sink_collects() {
        let sink = InMemorySink::new();
        let next = record(
            vec![action(
                "2025-05-20",
                ActionKind::Introduced,
                "Introduced in House",
                None,
            )],
            vec![],
        );
        let alerts = detect_alerts(None, &next);
        let d = Delivery {
            subscriber: who(1),
            alert: alerts[0].clone(),
        };
        sink.deliver(&d).unwrap();
        assert_eq!(sink.delivered(), vec![d]);
    }
}
