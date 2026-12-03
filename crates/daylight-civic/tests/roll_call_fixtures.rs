//! Roll-call parsing against a real (trimmed) House Clerk file and a
//! hand-authored Senate file (see `fixtures/README.md`).

use std::collections::HashMap;

use chrono::NaiveDate;
use daylight_civic::bill::{BillId, BillType, Chamber};
use daylight_civic::response::VotePosition;
use daylight_civic::votes::{parse_roll_call, to_vote_records};

const HOUSE: &str = include_str!("fixtures/house_roll_119_1_190_trimmed.xml");
const SENATE: &str = include_str!("fixtures/senate_roll_119_1_00376_handmade.xml");

#[test]
fn house_roll_call_parses_metadata_totals_and_members() {
    let rc = parse_roll_call(HOUSE, "https://clerk.house.gov/evs/2025/roll190.xml").unwrap();
    assert_eq!(rc.chamber, Chamber::House);
    assert_eq!(rc.congress, 119);
    assert_eq!(rc.number, 190);
    assert_eq!(rc.question, "On Motion to Concur in the Senate Amendment");
    assert_eq!(rc.result.as_deref(), Some("Passed"));
    assert_eq!(rc.date, NaiveDate::from_ymd_opt(2025, 7, 3).unwrap());
    assert_eq!(rc.legis_num.as_deref(), Some("H R 1"));
    assert_eq!(rc.bill, Some(BillId::new(119, BillType::Hr, 1).into()));

    // Header totals are verbatim from the full file.
    let rep = rc.totals.iter().find(|t| t.party == "Republican").unwrap();
    assert_eq!((rep.yea, rep.nay), (218, 2));
    let dem = rc.totals.iter().find(|t| t.party == "Democratic").unwrap();
    assert_eq!((dem.yea, dem.nay), (0, 212));

    // Trimmed member list: 4 Aye, 3 No.
    assert_eq!(rc.votes.len(), 7);
    assert_eq!(rc.tally(), (4, 3, 0, 0));
    let sponsor = rc
        .votes
        .iter()
        .find(|v| v.member.bioguide_id.as_deref() == Some("A000375"))
        .unwrap();
    assert_eq!(sponsor.position, VotePosition::Yea);
    assert_eq!(sponsor.member.party, "R");
    assert_eq!(sponsor.member.state, "TX");

    let (records, unresolved) = to_vote_records(&rc, &HashMap::new());
    assert_eq!(records.len(), 7);
    assert_eq!(unresolved, 0);
    assert_eq!(
        records[0].roll_call_url,
        "https://clerk.house.gov/evs/2025/roll190.xml"
    );
    assert_eq!(records[0].question, rc.question);
}

#[test]
fn senate_roll_call_parses_and_resolves_through_lis_crosswalk() {
    let url =
        "https://www.senate.gov/legislative/LIS/roll_call_votes/vote1191/vote_119_1_00376.xml";
    let rc = parse_roll_call(SENATE, url).unwrap();
    assert_eq!(rc.chamber, Chamber::Senate);
    assert_eq!(rc.number, 376);
    assert_eq!(rc.date, NaiveDate::from_ymd_opt(2025, 7, 1).unwrap());
    assert_eq!(rc.bill, Some(BillId::new(119, BillType::Hr, 1).into()));
    assert_eq!(rc.question, "On Passage of the Bill (H.R. 1, As Amended)");
    assert_eq!(rc.result.as_deref(), Some("Bill Passed (51-50)"));
    assert_eq!(rc.totals[0].yea, 50);
    assert_eq!(rc.votes.len(), 6);
    assert_eq!(rc.tally(), (2, 3, 0, 1));
    assert!(rc
        .votes
        .iter()
        .all(|v| v.member.bioguide_id.is_none() && v.member.lis_id.is_some()));

    let crosswalk: HashMap<String, String> = [("S436", "A000380"), ("S252", "C001035")]
        .into_iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    let (records, unresolved) = to_vote_records(&rc, &crosswalk);
    assert_eq!(records.len(), 2);
    assert_eq!(
        unresolved, 4,
        "members without a crosswalk entry are counted, not dropped silently"
    );
    let collins = records.iter().find(|r| r.bioguide_id == "C001035").unwrap();
    assert_eq!(collins.position, VotePosition::Nay);
}
