//! What the scheduled civic fetcher (S-53) should re-fetch, and the
//! newest-first list it leaves behind. Pure: no I/O, no clock. The CLI
//! (`daylight bill sync`) does the fetching, signing and writing.
//!
//! "Newest" is the most recent official action (owner, 2026-11-07): a
//! bill returns to the top when it gets a new text, vote or committee
//! step.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use daylight_protocol::{IdentityId, UnixMillis};
use serde::{Deserialize, Serialize};

use crate::bill::{BillRecord, BillVersion};
use crate::congress::{newest_by_latest_action, BillListItem};
use crate::measure::MeasureId;

/// What the fetcher last saw for one bill.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HeldBill {
    /// Latest official action date as last listed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_action_date: Option<NaiveDate>,
    /// Latest official action text as last listed, verbatim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_action_text: Option<String>,
    /// Congress.gov's update stamp as last listed, verbatim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_date: Option<String>,
    /// When this bill was last fetched.
    pub fetched_at: UnixMillis,
}

impl HeldBill {
    /// The held entry for a list row fetched at `fetched_at`.
    pub fn from_item(item: &BillListItem, fetched_at: UnixMillis) -> Self {
        Self {
            latest_action_date: item.latest_action_date,
            latest_action_text: item.latest_action_text.clone(),
            update_date: item.update_date.clone(),
            fetched_at,
        }
    }

    fn same_as(&self, item: &BillListItem) -> bool {
        self.latest_action_date == item.latest_action_date
            && self.latest_action_text == item.latest_action_text
            && self.update_date == item.update_date
    }
}

/// The fetcher's memory between runs, keyed by [`MeasureId::route`].
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SyncState {
    /// One entry per bill fetched at least once.
    #[serde(default)]
    pub bills: BTreeMap<String, HeldBill>,
}

/// Which of the `limit` newest bills (by latest official action) need
/// fetching: those not held yet and those whose listed action or update
/// stamp changed. Returned newest first.
pub fn plan(items: &[BillListItem], state: &SyncState, limit: usize) -> Vec<BillListItem> {
    let mut items = items.to_vec();
    newest_by_latest_action(&mut items);
    items
        .into_iter()
        .take(limit)
        .filter(|i| {
            let route = MeasureId::from(i.id).route();
            !state.bills.get(&route).is_some_and(|h| h.same_as(i))
        })
        .collect()
}

/// A held version that can be kept as is instead of re-fetching its
/// text: same source URL, text still matches its hash, and a valid
/// signature by `signer`. Anything else is fetched again.
pub fn reusable_version<'a>(
    prev: Option<&'a BillRecord>,
    source_url: &str,
    signer: IdentityId,
) -> Option<&'a BillVersion> {
    prev?.versions.iter().find(|v| {
        v.source_url == source_url
            && v.hash_matches()
            && v.publisher == Some(signer)
            && v.signature_valid()
    })
}

/// One row of the newest-first list the reader will show.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IndexRow {
    /// [`MeasureId::route`].
    pub route: String,
    /// `H.R. 1 (119th)`.
    pub citation: String,
    /// Official title.
    pub title: String,
    /// Latest official action date, when any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_action_date: Option<NaiveDate>,
    /// Latest official action text, verbatim, when any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_action_text: Option<String>,
    /// Official record URL.
    pub source_url: String,
}

/// The list rows for `records`, newest official action first (then by
/// route, so the order is stable).
pub fn index_rows<'a>(records: impl IntoIterator<Item = &'a BillRecord>) -> Vec<IndexRow> {
    let mut rows: Vec<IndexRow> = records
        .into_iter()
        .map(|r| {
            let latest = r.latest_action();
            IndexRow {
                route: r.id.route(),
                citation: r.id.to_string(),
                title: r.title.clone(),
                latest_action_date: latest.map(|a| a.date),
                latest_action_text: latest.map(|a| a.text.clone()),
                source_url: r.source_url.clone(),
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.latest_action_date
            .cmp(&a.latest_action_date)
            .then_with(|| a.route.cmp(&b.route))
    });
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bill::{ActionKind, BillAction, BillId, BillType};
    use crate::testutil::Signer;

    fn item(n: u32, date: Option<(i32, u32, u32)>, text: &str) -> BillListItem {
        BillListItem {
            id: BillId::new(119, BillType::Hr, n),
            title: format!("Bill {n}"),
            latest_action_date: date.map(|(y, m, d)| NaiveDate::from_ymd_opt(y, m, d).unwrap()),
            latest_action_text: Some(text.into()),
            update_date: Some("2025-07-01T00:00:00Z".into()),
        }
    }

    #[test]
    fn plans_only_new_or_changed_among_the_newest() {
        let items = vec![
            item(1, Some((2025, 7, 4)), "Became Public Law No: 119-21."),
            item(2, Some((2025, 7, 10)), "Referred."),
            item(3, Some((2025, 1, 3)), "Introduced."),
            item(4, None, "x"),
        ];
        let mut state = SyncState::default();
        let first = plan(&items, &state, 3);
        let ids: Vec<u32> = first.iter().map(|i| i.id.number).collect();
        assert_eq!(ids, [2, 1, 3], "newest action first, capped at the limit");

        for i in &first {
            state
                .bills
                .insert(MeasureId::from(i.id).route(), HeldBill::from_item(i, 1));
        }
        assert!(plan(&items, &state, 3).is_empty(), "nothing changed");

        let mut moved = items.clone();
        moved[2] = item(3, Some((2025, 7, 20)), "Passed House.");
        let again = plan(&moved, &state, 3);
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].id.number, 3, "a new action brings a bill back");
    }

    #[test]
    fn reuses_only_intact_versions_signed_by_the_fetcher() {
        let civic = Signer::new();
        let other = Signer::new();
        let mut v = BillVersion::new("Introduced in House", None, None, "SEC. 1.", "u1", 0);
        v.sign_with(&civic.kp, civic.id).unwrap();
        let mut w = BillVersion::new("Reported in House", None, None, "SEC. 1. 2.", "u2", 0);
        w.sign_with(&other.kp, other.id).unwrap();
        let mut tampered = v.clone();
        tampered.source_url = "u3".into();
        tampered.text.push('!');
        let r = BillRecord {
            id: BillId::new(119, BillType::Hr, 1).into(),
            title: "t".into(),
            sponsor: None,
            cosponsors: vec![],
            policy_area: None,
            introduced_on: None,
            actions: vec![],
            versions: vec![v, w, tampered],
            amendments: vec![],
            primary_sources: vec![],
            breakdowns: vec![],
            source_url: "s".into(),
            fetched_at: 0,
        };
        assert!(reusable_version(Some(&r), "u1", civic.id).is_some());
        assert!(
            reusable_version(Some(&r), "u2", civic.id).is_none(),
            "another signer"
        );
        assert!(
            reusable_version(Some(&r), "u3", civic.id).is_none(),
            "text no longer matches"
        );
        assert!(reusable_version(None, "u1", civic.id).is_none());
    }

    #[test]
    fn index_is_newest_action_first() {
        let rec = |n: u32, d: u32| BillRecord {
            id: BillId::new(119, BillType::Hr, n).into(),
            title: format!("Bill {n}"),
            sponsor: None,
            cosponsors: vec![],
            policy_area: None,
            introduced_on: None,
            actions: vec![BillAction {
                date: NaiveDate::from_ymd_opt(2025, 7, d).unwrap(),
                kind: ActionKind::Introduced,
                text: format!("Action {n}"),
                committee: None,
                chamber: None,
                action_code: None,
                source_url: "s".into(),
            }],
            versions: vec![],
            amendments: vec![],
            primary_sources: vec![],
            breakdowns: vec![],
            source_url: "s".into(),
            fetched_at: 0,
        };
        let records = [rec(1, 4), rec(2, 10), rec(3, 1)];
        let rows = index_rows(&records);
        let order: Vec<&str> = rows.iter().map(|r| r.citation.as_str()).collect();
        assert_eq!(
            order,
            ["H.R. 2 (119th)", "H.R. 1 (119th)", "H.R. 3 (119th)"]
        );
        assert_eq!(rows[0].latest_action_text.as_deref(), Some("Action 2"));
    }
}
