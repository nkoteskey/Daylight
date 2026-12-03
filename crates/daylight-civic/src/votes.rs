//! Roll-call votes: House Clerk and Senate XML → [`RollCall`] →
//! [`VoteRecord`]s for the response tracker.
//!
//! Sources (fetched by the CLI, parsed here):
//! - House: `https://clerk.house.gov/evs/{year}/roll{NNN}.xml`
//!   (`<rollcall-vote>`; members keyed by bioguide `name-id`).
//! - Senate: `https://www.senate.gov/legislative/LIS/roll_call_votes/
//!   vote{congress}{session}/vote_{congress}_{session}_{NNNNN}.xml`
//!   (`<roll_call_vote>`; members keyed by LIS id — a crosswalk to
//!   bioguide ids is needed to join with Congress.gov sponsors).
//!
//! Every parsed vote keeps the question and result text verbatim and
//! the URL it came from.

use std::collections::HashMap;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::bill::{BillId, BillType, Chamber};
use crate::measure::MeasureId;
use crate::response::{VotePosition, VoteRecord};

#[derive(Debug, Error)]
#[allow(missing_docs)]
pub enum VoteParseError {
    #[error("xml: {0}")]
    Xml(#[from] roxmltree::Error),
    #[error("unrecognised roll-call document (root element {0:?})")]
    UnknownRoot(String),
    #[error("missing element {0}")]
    Missing(&'static str),
    #[error("bad date {0:?}")]
    BadDate(String),
    #[error("bad number {0:?}")]
    BadNumber(String),
    #[error("unknown vote value {0:?}")]
    UnknownVote(String),
}

/// Result alias.
pub type Result<T> = std::result::Result<T, VoteParseError>;

/// A member as the roll call names them. One of the ids is present
/// depending on the chamber.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub struct MemberRef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bioguide_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lis_id: Option<String>,
    pub name: String,
    pub party: String,
    pub state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct MemberVote {
    pub member: MemberRef,
    pub position: VotePosition,
}

/// Per-party totals exactly as the record states them.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct PartyTotals {
    pub party: String,
    pub yea: u32,
    pub nay: u32,
    pub present: u32,
    pub not_voting: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct RollCall {
    pub chamber: Chamber,
    pub congress: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    pub number: u32,
    /// Verbatim question (`On Motion to Concur in the Senate Amendment`).
    pub question: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    /// Bill as the record names it (`H R 1`, `H.R. 1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legis_num: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bill: Option<MeasureId>,
    pub date: NaiveDate,
    pub totals: Vec<PartyTotals>,
    pub votes: Vec<MemberVote>,
    pub source_url: String,
}

impl RollCall {
    /// Chamber-wide totals summed from `votes` (not from the header).
    pub fn tally(&self) -> (u32, u32, u32, u32) {
        let mut t = (0, 0, 0, 0);
        for v in &self.votes {
            match v.position {
                VotePosition::Yea => t.0 += 1,
                VotePosition::Nay => t.1 += 1,
                VotePosition::Present => t.2 += 1,
                VotePosition::NotVoting => t.3 += 1,
            }
        }
        t
    }
}

/// Parse either chamber's XML by inspecting the root element.
pub fn parse_roll_call(xml: &str, source_url: &str) -> Result<RollCall> {
    let doc = roxmltree::Document::parse(xml)?;
    match doc.root_element().tag_name().name() {
        "rollcall-vote" => parse_house(&doc, source_url),
        "roll_call_vote" => parse_senate(&doc, source_url),
        other => Err(VoteParseError::UnknownRoot(other.to_string())),
    }
}

/// Parse a House Clerk `rollcall-vote` document.
pub fn parse_house_roll_call(xml: &str, source_url: &str) -> Result<RollCall> {
    let doc = roxmltree::Document::parse(xml)?;
    parse_house(&doc, source_url)
}

/// Parse a Senate `roll_call_vote` document.
pub fn parse_senate_roll_call(xml: &str, source_url: &str) -> Result<RollCall> {
    let doc = roxmltree::Document::parse(xml)?;
    parse_senate(&doc, source_url)
}

/// Map a vote string from either chamber.
pub fn parse_position(s: &str) -> Result<VotePosition> {
    Ok(match s.trim().to_ascii_lowercase().as_str() {
        "aye" | "yea" | "yes" | "guilty" => VotePosition::Yea,
        "no" | "nay" | "not guilty" => VotePosition::Nay,
        "present" | "present, giving live pair" => VotePosition::Present,
        "not voting" | "absent" => VotePosition::NotVoting,
        other => return Err(VoteParseError::UnknownVote(other.to_string())),
    })
}

/// `H R 1` / `H RES 5` / `H J RES 7` / `S 2` / `S CON RES 3` → [`BillId`].
pub fn bill_from_legis_num(legis: &str, congress: u16) -> Option<BillId> {
    let cleaned: String = legis
        .chars()
        .map(|c| if c == '.' { ' ' } else { c })
        .collect();
    let parts: Vec<&str> = cleaned.split_whitespace().collect();
    let (num_str, kind_parts) = parts.split_last()?;
    let number: u32 = num_str.parse().ok()?;
    let kind: String = kind_parts
        .iter()
        .map(|p| p.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join("");
    let bill_type = BillType::parse(&kind)?;
    Some(BillId::new(congress, bill_type, number))
}

fn text_of<'a>(node: roxmltree::Node<'a, 'a>, tag: &'static str) -> Option<String> {
    node.descendants()
        .find(|n| n.has_tag_name(tag))
        .and_then(|n| n.text())
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
}

fn req<'a>(node: roxmltree::Node<'a, 'a>, tag: &'static str) -> Result<String> {
    text_of(node, tag).ok_or(VoteParseError::Missing(tag))
}

fn parse_u32(s: &str) -> Result<u32> {
    s.trim()
        .parse()
        .map_err(|_| VoteParseError::BadNumber(s.to_string()))
}

/// `3-Jul-2025` → date.
fn parse_house_date(s: &str) -> Result<NaiveDate> {
    let mut parts = s.trim().split('-');
    let (d, m, y) = (parts.next(), parts.next(), parts.next());
    let (Some(d), Some(m), Some(y)) = (d, m, y) else {
        return Err(VoteParseError::BadDate(s.to_string()));
    };
    let padded = format!("{:0>2}-{}-{}", d, m, y);
    NaiveDate::parse_from_str(&padded, "%d-%b-%Y")
        .map_err(|_| VoteParseError::BadDate(s.to_string()))
}

/// `July 1, 2025, 12:04 PM` → date.
fn parse_senate_date(s: &str) -> Result<NaiveDate> {
    let mut parts = s.splitn(3, ',');
    let (Some(a), Some(b)) = (parts.next(), parts.next()) else {
        return Err(VoteParseError::BadDate(s.to_string()));
    };
    let joined = format!("{},{}", a.trim(), b.trim_end());
    NaiveDate::parse_from_str(joined.trim(), "%B %d, %Y")
        .map_err(|_| VoteParseError::BadDate(s.to_string()))
}

fn parse_house(doc: &roxmltree::Document<'_>, source_url: &str) -> Result<RollCall> {
    let root = doc.root_element();
    let meta = root
        .children()
        .find(|n| n.has_tag_name("vote-metadata"))
        .ok_or(VoteParseError::Missing("vote-metadata"))?;
    let congress = parse_u32(&req(meta, "congress")?)? as u16;
    let number = parse_u32(&req(meta, "rollcall-num")?)?;
    let legis_num = text_of(meta, "legis-num");
    let date = parse_house_date(&req(meta, "action-date")?)?;

    let totals = meta
        .descendants()
        .filter(|n| n.has_tag_name("totals-by-party"))
        .map(|n| {
            Ok(PartyTotals {
                party: req(n, "party")?,
                yea: parse_u32(&req(n, "yea-total")?)?,
                nay: parse_u32(&req(n, "nay-total")?)?,
                present: parse_u32(&req(n, "present-total")?)?,
                not_voting: parse_u32(&req(n, "not-voting-total")?)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    let votes = root
        .descendants()
        .filter(|n| n.has_tag_name("recorded-vote"))
        .map(|rv| {
            let leg = rv
                .children()
                .find(|n| n.has_tag_name("legislator"))
                .ok_or(VoteParseError::Missing("legislator"))?;
            let member = MemberRef {
                bioguide_id: leg.attribute("name-id").map(str::to_string),
                lis_id: None,
                name: leg.text().unwrap_or("").trim().to_string(),
                party: leg.attribute("party").unwrap_or("").to_string(),
                state: leg.attribute("state").unwrap_or("").to_string(),
            };
            let position = parse_position(&req(rv, "vote")?)?;
            Ok(MemberVote { member, position })
        })
        .collect::<Result<Vec<_>>>()?;

    Ok(RollCall {
        chamber: Chamber::House,
        congress,
        session: text_of(meta, "session"),
        number,
        question: req(meta, "vote-question")?,
        result: text_of(meta, "vote-result"),
        bill: legis_num
            .as_deref()
            .and_then(|l| bill_from_legis_num(l, congress))
            .map(MeasureId::from),
        legis_num,
        date,
        totals,
        votes,
        source_url: source_url.to_string(),
    })
}

fn parse_senate(doc: &roxmltree::Document<'_>, source_url: &str) -> Result<RollCall> {
    let root = doc.root_element();
    let congress = parse_u32(&req(root, "congress")?)? as u16;
    let number = parse_u32(&req(root, "vote_number")?)?;
    let date = parse_senate_date(&req(root, "vote_date")?)?;
    let bill = root
        .children()
        .find(|n| n.has_tag_name("document"))
        .and_then(|d| {
            let t = text_of(d, "document_type")?;
            let n = text_of(d, "document_number")?;
            let c = text_of(d, "document_congress")
                .and_then(|c| c.parse::<u16>().ok())
                .unwrap_or(congress);
            Some(BillId::new(c, BillType::parse(&t)?, n.parse().ok()?))
        });
    let legis_num = root
        .children()
        .find(|n| n.has_tag_name("document"))
        .and_then(|d| text_of(d, "document_name"));

    let totals = root
        .children()
        .find(|n| n.has_tag_name("count"))
        .map(|c| -> Result<Vec<PartyTotals>> {
            Ok(vec![PartyTotals {
                party: "All".into(),
                yea: parse_u32(&req(c, "yeas")?)?,
                nay: parse_u32(&req(c, "nays")?)?,
                present: parse_u32(&req(c, "present")?)?,
                not_voting: parse_u32(&req(c, "absent")?)?,
            }])
        })
        .transpose()?
        .unwrap_or_default();

    let votes = root
        .descendants()
        .filter(|n| n.has_tag_name("member"))
        .map(|m| {
            let last = text_of(m, "last_name").unwrap_or_default();
            let first = text_of(m, "first_name").unwrap_or_default();
            let member = MemberRef {
                bioguide_id: None,
                lis_id: text_of(m, "lis_member_id"),
                name: text_of(m, "member_full").unwrap_or_else(|| format!("{last}, {first}")),
                party: text_of(m, "party").unwrap_or_default(),
                state: text_of(m, "state").unwrap_or_default(),
            };
            let position = parse_position(&req(m, "vote_cast")?)?;
            Ok(MemberVote { member, position })
        })
        .collect::<Result<Vec<_>>>()?;

    Ok(RollCall {
        chamber: Chamber::Senate,
        congress,
        session: text_of(root, "session"),
        number,
        question: text_of(root, "vote_question_text")
            .or_else(|| text_of(root, "question"))
            .ok_or(VoteParseError::Missing("question"))?,
        result: text_of(root, "vote_result_text").or_else(|| text_of(root, "vote_result")),
        bill: bill.map(MeasureId::from),
        legis_num,
        date,
        totals,
        votes,
        source_url: source_url.to_string(),
    })
}

/// Turn a roll call into bioguide-keyed [`VoteRecord`]s. Senate members
/// are resolved through `lis_to_bioguide`; unresolved members are
/// counted, not dropped silently.
pub fn to_vote_records(
    rc: &RollCall,
    lis_to_bioguide: &HashMap<String, String>,
) -> (Vec<VoteRecord>, usize) {
    let Some(bill) = &rc.bill else {
        return (vec![], rc.votes.len());
    };
    let mut out = Vec::with_capacity(rc.votes.len());
    let mut unresolved = 0;
    for v in &rc.votes {
        let id = v.member.bioguide_id.clone().or_else(|| {
            v.member
                .lis_id
                .as_ref()
                .and_then(|l| lis_to_bioguide.get(l).cloned())
        });
        match id {
            Some(bioguide_id) => out.push(VoteRecord {
                bill: bill.clone(),
                bioguide_id,
                position: v.position,
                voted_on: rc.date,
                question: rc.question.clone(),
                roll_call_url: rc.source_url.clone(),
            }),
            None => unresolved += 1,
        }
    }
    (out, unresolved)
}

/// Canonical URLs for a roll call.
pub fn house_roll_call_url(year: i32, number: u32) -> String {
    format!("https://clerk.house.gov/evs/{year}/roll{number:03}.xml")
}

/// Canonical senate.gov URL for a roll call.
pub fn senate_roll_call_url(congress: u16, session: u8, number: u32) -> String {
    format!(
        "https://www.senate.gov/legislative/LIS/roll_call_votes/vote{congress}{session}/vote_{congress}_{session}_{number:05}.xml"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legis_num_variants() {
        assert_eq!(
            bill_from_legis_num("H R 1", 119),
            Some(BillId::new(119, BillType::Hr, 1))
        );
        assert_eq!(
            bill_from_legis_num("H J RES 7", 119),
            Some(BillId::new(119, BillType::Hjres, 7))
        );
        assert_eq!(
            bill_from_legis_num("S CON RES 3", 118),
            Some(BillId::new(118, BillType::Sconres, 3))
        );
        assert_eq!(
            bill_from_legis_num("H.R. 1", 119),
            Some(BillId::new(119, BillType::Hr, 1))
        );
        assert_eq!(bill_from_legis_num("QUORUM", 119), None);
    }

    #[test]
    fn positions_from_both_chambers() {
        assert_eq!(parse_position("Aye").unwrap(), VotePosition::Yea);
        assert_eq!(parse_position("No").unwrap(), VotePosition::Nay);
        assert_eq!(parse_position("Yea").unwrap(), VotePosition::Yea);
        assert_eq!(parse_position("Nay").unwrap(), VotePosition::Nay);
        assert_eq!(
            parse_position("Not Voting").unwrap(),
            VotePosition::NotVoting
        );
        assert!(parse_position("Maybe").is_err());
    }

    #[test]
    fn dates() {
        assert_eq!(
            parse_house_date("3-Jul-2025").unwrap(),
            NaiveDate::from_ymd_opt(2025, 7, 3).unwrap()
        );
        assert_eq!(
            parse_house_date("22-May-2025").unwrap(),
            NaiveDate::from_ymd_opt(2025, 5, 22).unwrap()
        );
        assert_eq!(
            parse_senate_date("July 1, 2025, 12:04 PM").unwrap(),
            NaiveDate::from_ymd_opt(2025, 7, 1).unwrap()
        );
    }

    #[test]
    fn urls() {
        assert_eq!(
            house_roll_call_url(2025, 190),
            "https://clerk.house.gov/evs/2025/roll190.xml"
        );
        assert_eq!(
            senate_roll_call_url(119, 1, 376),
            "https://www.senate.gov/legislative/LIS/roll_call_votes/vote1191/vote_119_1_00376.xml"
        );
    }

    #[test]
    fn unknown_root_is_rejected() {
        match parse_roll_call("<html><body>Unauthorized</body></html>", "x") {
            Err(VoteParseError::UnknownRoot(r)) => assert_eq!(r, "html"),
            other => panic!("{other:?}"),
        }
    }
}
