//! Public response tracker + promise ledger.
//!
//! "Did the rep respond, how, and how did they vote. Commitments get
//! signed and time-stamped, so going back on them is visible."
//! "Campaign promises signed and stored, set beside actual votes.
//! Contradictions surface automatically."
//!
//! A [`Commitment`] is a public figure's own words, hashed and
//! time-stamped, with the source. A [`VoteRecord`] is how they voted,
//! with the roll call. [`ledger_rows`] sets them side by side. When a
//! commitment names a bill and a position, the row says whether the
//! vote matched — as a boolean, not an adjective.

use chrono::NaiveDate;
use daylight_protocol::{IdentityId, UnixMillis};
use serde::{Deserialize, Serialize};

use crate::constituent::Position;
use crate::content_hash_hex;
use crate::measure::MeasureId;

/// Who said it. `bioguide_id` when a member of Congress; otherwise a
/// name and the office / organisation as the record states it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct PublicFigure {
    /// Bioguide id for members of Congress.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // US Congress only until people join by `PersonIds` (ARCHITECTURE.md §7, S-55).
    pub bioguide_id: Option<String>,
    /// Name as the record states it.
    pub name: String,
    /// Office or organisation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub office: Option<String>,
}

/// A statement of intent, in the speaker's words.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Commitment {
    /// Who said it.
    pub who: PublicFigure,
    /// Verbatim.
    pub text: String,
    /// When it was said.
    pub made_on: NaiveDate,
    /// Where the words were recorded (transcript, press release, post).
    pub source_url: String,
    /// Bill the commitment concerns, when it names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bill: Option<MeasureId>,
    /// Position the commitment states, when explicit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pledged_position: Option<Position>,
    /// Content hash (hex) of `text`, computed at capture.
    pub text_hash: String,
    /// When Daylight captured it.
    pub captured_at: UnixMillis,
    /// The identity that captured it, when published through Daylight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub captured_by: Option<IdentityId>,
}

impl Commitment {
    /// Construct; hashes the text.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        who: PublicFigure,
        text: impl Into<String>,
        made_on: NaiveDate,
        source_url: impl Into<String>,
        bill: Option<MeasureId>,
        pledged_position: Option<Position>,
        captured_at: UnixMillis,
    ) -> Self {
        let text = text.into();
        let text_hash = content_hash_hex(text.as_bytes());
        Self {
            who,
            text,
            made_on,
            source_url: source_url.into(),
            bill,
            pledged_position,
            text_hash,
            captured_at,
            captured_by: None,
        }
    }

    /// Does the stored hash still match the stored text?
    pub fn hash_matches(&self) -> bool {
        self.text_hash == content_hash_hex(self.text.as_bytes())
    }
}

/// How a member voted on a bill.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum VotePosition {
    /// Yea / Aye.
    Yea,
    /// Nay / No.
    Nay,
    /// Present.
    Present,
    /// Not voting.
    NotVoting,
}

/// A recorded vote.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VoteRecord {
    /// The bill.
    pub bill: MeasureId,
    /// The member.
    // US Congress only until people join by `PersonIds` (ARCHITECTURE.md §7, S-55).
    pub bioguide_id: String,
    /// How they voted.
    pub position: VotePosition,
    /// When.
    pub voted_on: NaiveDate,
    /// What the vote was on, verbatim (`On Passage`, `On Motion to Concur`).
    pub question: String,
    /// Roll call URL (clerk.house.gov / senate.gov).
    pub roll_call_url: String,
}

/// A response from the office, or the absence of one.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OfficeResponse {
    /// The bill.
    pub bill: MeasureId,
    /// The member.
    // US Congress only until people join by `PersonIds` (ARCHITECTURE.md §7, S-55).
    pub bioguide_id: String,
    /// Date the office was sent the verified district count.
    pub sent_on: NaiveDate,
    /// Verbatim response, when one arrived.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_text: Option<String>,
    /// When it arrived.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub responded_on: Option<NaiveDate>,
    /// Where the response can be checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
}

/// One row: a commitment beside the vote on the bill it concerns.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LedgerRow {
    /// What was said.
    pub commitment: Commitment,
    /// How they voted, when a vote exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vote: Option<VoteRecord>,
    /// `Some(true)` when the vote matched the pledged position,
    /// `Some(false)` when it did not, `None` when the commitment names
    /// no position or no vote exists yet. The gap speaks for itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matched: Option<bool>,
}

fn vote_matches(pledged: Position, vote: VotePosition) -> Option<bool> {
    match (pledged, vote) {
        (Position::Support, VotePosition::Yea) | (Position::Oppose, VotePosition::Nay) => {
            Some(true)
        }
        (Position::Support, VotePosition::Nay) | (Position::Oppose, VotePosition::Yea) => {
            Some(false)
        }
        (_, VotePosition::Present) | (_, VotePosition::NotVoting) => Some(false),
    }
}

/// Set every commitment beside the matching vote (same member, same
/// bill; the latest vote on that bill when several exist).
pub fn ledger_rows(commitments: &[Commitment], votes: &[VoteRecord]) -> Vec<LedgerRow> {
    commitments
        .iter()
        .map(|c| {
            let vote = match (&c.bill, &c.who.bioguide_id) {
                (Some(bill), Some(id)) => votes
                    .iter()
                    .filter(|v| &v.bill == bill && &v.bioguide_id == id)
                    .max_by_key(|v| v.voted_on)
                    .cloned(),
                _ => None,
            };
            let matched = match (c.pledged_position, &vote) {
                (Some(p), Some(v)) => vote_matches(p, v.position),
                _ => None,
            };
            LedgerRow {
                commitment: c.clone(),
                vote,
                matched,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bill::BillType;

    const TS: UnixMillis = 1_761_048_000_000;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }
    fn rep() -> PublicFigure {
        PublicFigure {
            bioguide_id: Some("A000375".into()),
            name: "Rep. A".into(),
            office: Some("U.S. House, TX-19".into()),
        }
    }
    fn bill() -> MeasureId {
        crate::bill::BillId::new(119, BillType::Hr, 1).into()
    }

    #[test]
    fn commitment_hash_tracks_text() {
        let mut c = Commitment::new(
            rep(),
            "I will vote no on H.R. 1.",
            d("2025-05-01"),
            "https://example.gov/transcript",
            Some(bill()),
            Some(Position::Oppose),
            TS,
        );
        assert!(c.hash_matches());
        c.text = "I will vote yes on H.R. 1.".into();
        assert!(!c.hash_matches());
    }

    #[test]
    fn ledger_sets_commitment_beside_latest_vote() {
        let c = Commitment::new(
            rep(),
            "I will vote no on H.R. 1.",
            d("2025-05-01"),
            "https://example.gov/transcript",
            Some(bill()),
            Some(Position::Oppose),
            TS,
        );
        let votes = vec![
            VoteRecord {
                bill: bill(),
                bioguide_id: "A000375".into(),
                position: VotePosition::Nay,
                voted_on: d("2025-05-22"),
                question: "On Passage".into(),
                roll_call_url: "https://clerk.house.gov/evs/2025/roll145.xml".into(),
            },
            VoteRecord {
                bill: bill(),
                bioguide_id: "A000375".into(),
                position: VotePosition::Yea,
                voted_on: d("2025-07-03"),
                question: "On Motion to Concur in the Senate Amendment".into(),
                roll_call_url: "https://clerk.house.gov/evs/2025/roll190.xml".into(),
            },
        ];
        let rows = ledger_rows(&[c], &votes);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].vote.as_ref().unwrap().voted_on, d("2025-07-03"));
        assert_eq!(rows[0].matched, Some(false));
    }

    #[test]
    fn no_position_or_no_vote_yields_no_verdict() {
        let vague = Commitment::new(
            rep(),
            "I'll look closely at H.R. 1.",
            d("2025-05-01"),
            "https://example.gov/x",
            Some(bill()),
            None,
            TS,
        );
        let unvoted = Commitment::new(
            rep(),
            "I will vote yes.",
            d("2025-05-01"),
            "https://example.gov/x",
            Some(crate::bill::BillId::new(119, BillType::S, 5).into()),
            Some(Position::Support),
            TS,
        );
        let votes = vec![VoteRecord {
            bill: bill(),
            bioguide_id: "A000375".into(),
            position: VotePosition::Yea,
            voted_on: d("2025-07-03"),
            question: "On Passage".into(),
            roll_call_url: "https://clerk.house.gov/x".into(),
        }];
        let rows = ledger_rows(&[vague, unvoted], &votes);
        assert_eq!(rows[0].matched, None);
        assert!(rows[0].vote.is_some());
        assert_eq!(rows[1].matched, None);
        assert!(rows[1].vote.is_none());
    }

    #[test]
    fn not_voting_does_not_match_a_pledge() {
        assert_eq!(
            vote_matches(Position::Support, VotePosition::NotVoting),
            Some(false)
        );
        assert_eq!(
            vote_matches(Position::Oppose, VotePosition::Nay),
            Some(true)
        );
    }
}
