//! Parses real Congress.gov API v3 responses captured 2026-10-23 for
//! H.R. 1 (119th) — the `/actions` (first page, 8 entries) and `/text`
//! endpoints — and runs the early-warning pipeline over them.

use chrono::NaiveDate;
use daylight_civic::alerts::{detect_alerts, AlertKind};
use daylight_civic::bill::{ActionKind, BillId, BillType, BillVersion};
use daylight_civic::congress::{parse_actions, parse_text_versions};

const ACTIONS: &str = include_str!("fixtures/congress_actions_119_hr1.json");
const TEXT: &str = include_str!("fixtures/congress_text_119_hr1.json");

fn hr1() -> BillId {
    BillId::new(119, BillType::Hr, 1)
}

#[test]
fn actions_parse_dedupe_classify_and_keep_roll_call_links() {
    let actions = parse_actions(&hr1(), ACTIONS).expect("parse");
    // 8 wire entries: "Became Public Law", "Signed by President" and
    // "Presented to President" each appear twice → 5 distinct.
    assert_eq!(actions.len(), 5, "{actions:#?}");
    // Oldest first.
    assert_eq!(
        actions[0].date,
        NaiveDate::from_ymd_opt(2025, 7, 3).unwrap()
    );
    assert_eq!(actions.last().unwrap().kind, ActionKind::BecameLaw);

    let vote = actions
        .iter()
        .find(|a| {
            a.text
                .starts_with("On motion that the House agree to the Senate amendment")
        })
        .expect("recorded vote action");
    assert_eq!(
        vote.source_url,
        "https://clerk.house.gov/evs/2025/roll190.xml"
    );
    assert_eq!(vote.chamber.as_deref(), Some("House"));
    assert_eq!(
        vote.kind,
        ActionKind::PassedChamber,
        "House agreeing to the Senate amendment is final House passage"
    );

    let kinds: Vec<ActionKind> = actions.iter().map(|a| a.kind).collect();
    assert!(kinds.contains(&ActionKind::PresentedToPresident));
    assert!(kinds.contains(&ActionKind::Signed));
    assert!(kinds.contains(&ActionKind::BecameLaw));

    let signed = actions
        .iter()
        .find(|a| a.kind == ActionKind::Signed)
        .unwrap();
    assert_eq!(signed.text, "Signed by President.");
    assert!(signed.source_url.ends_with("/house-bill/1/all-actions"));
}

#[test]
fn text_versions_parse_in_stage_order_with_codes() {
    let versions = parse_text_versions(TEXT).expect("parse");
    let codes: Vec<Option<&str>> = versions.iter().map(|v| v.code.as_deref()).collect();
    assert_eq!(
        codes,
        vec![
            Some("rh"),
            Some("eh"),
            Some("pcs"),
            Some("eas"),
            Some("enr"),
            Some("pl")
        ]
    );
    let labels: Vec<&str> = versions.iter().map(|v| v.label.as_str()).collect();
    assert_eq!(
        labels,
        vec![
            "Reported in House",
            "Engrossed in House",
            "Placed on Calendar Senate",
            "Engrossed Amendment Senate",
            "Enrolled Bill",
            "Public Law"
        ]
    );
    assert_eq!(
        versions[0].formatted_text_url.as_deref(),
        Some("https://www.congress.gov/119/bills/hr1/BILLS-119hr1rh.htm")
    );
    assert!(
        versions[4].date.is_none(),
        "enrolled bill carries no date in the record"
    );
    assert!(versions[5].pdf_url.is_some());
}

#[test]
fn end_to_end_alerts_from_fixtures() {
    let actions = parse_actions(&hr1(), ACTIONS).unwrap();
    let refs = parse_text_versions(TEXT).unwrap();

    // Pretend we fetched the first two versions' text.
    let now: u64 = 1_761_048_000_000;
    let versions: Vec<BillVersion> = refs
        .iter()
        .take(2)
        .enumerate()
        .map(|(i, r)| {
            BillVersion::new(
                r.label.clone(),
                r.code.clone(),
                r.date,
                format!(
                    "SEC. 1. SHORT TITLE.\n{}",
                    if i == 1 {
                        "SEC. 2. Added in engrossment.\n"
                    } else {
                        ""
                    }
                ),
                r.formatted_text_url.clone().unwrap(),
                now,
            )
        })
        .collect();

    let record = daylight_civic::bill::BillRecord {
        id: hr1().into(),
        title: "One Big Beautiful Bill Act".into(),
        sponsor: None,
        cosponsors: vec![],
        policy_area: None,
        introduced_on: None,
        actions,
        versions,
        amendments: vec![],
        primary_sources: vec![],
        breakdowns: vec![],
        source_url: daylight_civic::congress::bill_page_url(&hr1()),
        fetched_at: now,
    };

    let alerts = detect_alerts(None, &record);
    let kinds: Vec<AlertKind> = alerts.iter().map(|a| a.kind).collect();
    assert_eq!(
        kinds,
        vec![
            AlertKind::TextChanged,
            AlertKind::TextChanged,
            AlertKind::PassedChamber,
            AlertKind::PresentedToPresident,
            AlertKind::Signed,
            AlertKind::BecameLaw,
        ],
        "{alerts:#?}"
    );
    let second = &alerts[1];
    assert_eq!(second.diff.as_ref().unwrap().lines_added, 1);
    assert!(second.headline.starts_with("H.R. 1 (119th): new text version \u{201c}Engrossed in House\u{201d}, +1 \u{2212}0 lines across 1 hunk"));
}
