//! Impact receipts: "show when pressure changed an outcome. Visible
//! wins keep people engaged."
//!
//! A receipt sets four public facts side by side — what the district
//! said (count), when the office was told, what the office answered,
//! how the member voted — and the bill's outcome. It states no
//! causation; the sequence speaks for itself.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::bill::BillAction;
use crate::constituent::DistrictCount;
use crate::response::{OfficeResponse, VotePosition, VoteRecord};

/// Count → sent → response → vote → outcome, as dated facts.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImpactReceipt {
    /// What the district said.
    pub count: DistrictCount,
    /// When the office was told.
    pub sent_on: NaiveDate,
    /// What the office answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response: Option<OfficeResponse>,
    /// How the member voted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vote: Option<VoteRecord>,
    /// The bill's outcome.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<BillAction>,
}

impl ImpactReceipt {
    /// Construct.
    pub fn new(
        count: DistrictCount,
        sent_on: NaiveDate,
        response: Option<OfficeResponse>,
        vote: Option<VoteRecord>,
        outcome: Option<BillAction>,
    ) -> Self {
        Self {
            count,
            sent_on,
            response,
            vote,
            outcome,
        }
    }

    /// Receipt lines, in order, each a fact with a date.
    pub fn lines(&self) -> Vec<String> {
        let mut v = vec![
            self.count.headline(),
            format!("Sent to the office on {}.", self.sent_on),
        ];
        v.push(match &self.response {
            Some(r) => match (&r.responded_on, &r.response_text) {
                (Some(on), Some(text)) => {
                    format!("Office responded on {on}: \u{201c}{text}\u{201d}")
                }
                (Some(on), None) => format!("Office responded on {on}."),
                _ => "No response on record.".to_string(),
            },
            None => "No response on record.".to_string(),
        });
        v.push(match &self.vote {
            Some(vote) => format!(
                "Voted {} on {} ({}).",
                match vote.position {
                    VotePosition::Yea => "yea",
                    VotePosition::Nay => "nay",
                    VotePosition::Present => "present",
                    VotePosition::NotVoting => "not voting",
                },
                vote.voted_on,
                vote.question
            ),
            None => "No recorded vote yet.".to_string(),
        });
        v.push(match &self.outcome {
            Some(a) => format!("Outcome: {} [{}]", a.text.trim(), a.date),
            None => "Outcome: pending.".to_string(),
        });
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bill::{ActionKind, BillId, BillType};
    use crate::constituent::{DistrictId, RejectedCounts};

    #[test]
    fn lines_are_facts_with_dates() {
        let bill: crate::MeasureId = BillId::new(119, BillType::Hr, 1).into();
        let count = DistrictCount {
            bill: bill.clone(),
            district: DistrictId::parse("TX-19").unwrap(),
            support: 1_200,
            oppose: 3_400,
            pledged_support: 0,
            pledged_oppose: 900,
            rejected: RejectedCounts::default(),
            counted_at: 0,
        };
        let d = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        let r = ImpactReceipt::new(
            count,
            d("2025-05-21"),
            Some(OfficeResponse {
                bill: bill.clone(),
                bioguide_id: "A000375".into(),
                sent_on: d("2025-05-21"),
                response_text: Some("Thank you for your input.".into()),
                responded_on: Some(d("2025-05-23")),
                source_url: None,
            }),
            Some(VoteRecord {
                bill,
                bioguide_id: "A000375".into(),
                position: VotePosition::Yea,
                voted_on: d("2025-05-22"),
                question: "On Passage".into(),
                roll_call_url: "https://clerk.house.gov/evs/2025/roll145.xml".into(),
            }),
            Some(BillAction {
                date: d("2025-07-04"),
                kind: ActionKind::BecameLaw,
                text: "Became Public Law No: 119-21.".into(),
                committee: None,
                chamber: None,
                action_code: None,
                source_url: "x".into(),
            }),
        );
        let lines = r.lines();
        assert_eq!(
            lines[0],
            "4,600 verified constituents in TX-19: 1,200 support, 3,400 oppose."
        );
        assert_eq!(lines[1], "Sent to the office on 2025-05-21.");
        assert!(lines[2].starts_with("Office responded on 2025-05-23"));
        assert_eq!(lines[3], "Voted yea on 2025-05-22 (On Passage).");
        assert_eq!(
            lines[4],
            "Outcome: Became Public Law No: 119-21. [2025-07-04]"
        );
        for l in &lines {
            assert!(
                crate::hostile_reader::check_statement(l, true).is_empty(),
                "{l}"
            );
        }
    }
}
