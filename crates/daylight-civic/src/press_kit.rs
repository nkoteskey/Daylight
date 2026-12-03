//! Auto press kits: "Every pressure campaign generates a sourced,
//! signed story packet for local reporters, linking the civic layer
//! back to Daylight journalism."
//!
//! The packet is a draft in the shape `daylight publish` takes — a
//! Markdown body plus [`daylight_protocol::Citation`]s to every primary
//! source — so a reporter can publish it as a signed publication and
//! it earns a Daylight Score like any other article. The prose is
//! templated receipt language assembled from records (no generative
//! model is involved, per ADR-0015), and every generated sentence
//! passes the hostile-reader check or the kit reports it.

use daylight_protocol::{Citation, CitationKind, CitationTarget};
use serde::{Deserialize, Serialize};

use crate::alerts::Alert;
use crate::bill::BillRecord;
use crate::constituent::DistrictCount;
use crate::date_of;
use crate::hostile_reader::{check_statement, Violation};
use crate::response::LedgerRow;

/// The story packet.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PressKit {
    /// Title (`# Heading` for `daylight publish`).
    pub title: String,
    /// Markdown body, title first.
    pub markdown: String,
    /// One citation per sourced claim.
    pub citations: Vec<Citation>,
    /// Any hostile-reader violations in the generated prose (expected
    /// empty; surfaced rather than silently dropped).
    pub violations: Vec<Violation>,
}

fn url(u: &str) -> CitationTarget {
    CitationTarget::Url {
        url: u.to_string(),
        archived: None,
    }
}

/// Build the packet.
pub fn press_kit(
    record: &BillRecord,
    counts: &[DistrictCount],
    ledger: &[LedgerRow],
    alerts: &[Alert],
) -> PressKit {
    let mut md = String::new();
    let mut citations = Vec::new();
    let mut statements: Vec<String> = Vec::new();

    let title = format!(
        "{}: {} \u{2014} what moved, who weighed in",
        record.id, record.title
    );
    md.push_str(&format!("# {title}\n\n"));

    if let Some(s) = &record.sponsor {
        let seat = s
            .seat
            .clone()
            .map(|d| crate::constituent::DistrictId(d).to_string())
            .unwrap_or_default();
        let line = format!(
            "Sponsor: {} ({}, {}). Official record: {}",
            s.full_name, s.party, seat, record.source_url
        );
        md.push_str(&line);
        md.push_str("\n\n");
        statements.push(line);
        citations.push(Citation {
            claim: format!("{} is sponsored by {}.", record.id, s.full_name),
            target: url(&record.source_url),
            kind: CitationKind::DirectPrimary,
        });
    }

    md.push_str("## What moved\n\n");
    for a in alerts {
        md.push_str(&format!("- {} Source: {}\n", a.headline, a.source_url));
        statements.push(a.headline.clone());
        citations.push(Citation {
            claim: a.headline.clone(),
            target: url(&a.source_url),
            kind: CitationKind::DirectPrimary,
        });
    }
    md.push('\n');

    md.push_str("## Verified constituents\n\n");
    for c in counts {
        let line = format!(
            "- {} {} stances not counted (unverifiable or superseded). Counted {}.",
            c.headline(),
            c.rejected.total(),
            date_of(c.counted_at)
        );
        md.push_str(&line);
        md.push('\n');
        statements.push(line);
    }
    md.push('\n');

    md.push_str("## On the record\n\n");
    for row in ledger {
        md.push_str(&format!(
            "- {} said on {}: \u{201c}{}\u{201d} Source: {}\n",
            row.commitment.who.name,
            row.commitment.made_on,
            row.commitment.text,
            row.commitment.source_url
        ));
        citations.push(Citation {
            claim: format!("{} said: {}", row.commitment.who.name, row.commitment.text),
            target: url(&row.commitment.source_url),
            kind: CitationKind::QuoteAttribution,
        });
        if let Some(v) = &row.vote {
            md.push_str(&format!(
                "  Voted {:?} on {} ({}). Roll call: {}\n",
                v.position, v.voted_on, v.question, v.roll_call_url
            ));
            citations.push(Citation {
                claim: format!(
                    "{} voted {:?} on {}.",
                    row.commitment.who.name, v.position, v.voted_on
                ),
                target: url(&v.roll_call_url),
                kind: CitationKind::DirectPrimary,
            });
        }
        if let Some(m) = row.matched {
            md.push_str(&format!(
                "  Vote matched the commitment: {}.\n",
                if m { "yes" } else { "no" }
            ));
        }
    }
    md.push('\n');

    md.push_str("## Primary sources\n\n");
    for p in &record.primary_sources {
        md.push_str(&format!("- {} \u{2014} {}\n", p.title, p.url));
        citations.push(Citation {
            claim: p.title.clone(),
            target: url(&p.url),
            kind: CitationKind::DirectPrimary,
        });
    }

    let violations = statements
        .iter()
        .flat_map(|s| check_statement(s, true))
        .collect();

    PressKit {
        title,
        markdown: md,
        citations,
        violations,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::detect_alerts;
    use crate::bill::{ActionKind, BillAction, BillId, BillType, Sponsor};
    use crate::constituent::{DistrictId, Position, RejectedCounts};
    use crate::response::{ledger_rows, Commitment, PublicFigure, VotePosition, VoteRecord};
    use chrono::NaiveDate;

    #[test]
    fn kit_is_a_cited_draft_with_receipt_prose() {
        let id: crate::MeasureId = BillId::new(119, BillType::Hr, 1).into();
        let d = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        let record = BillRecord {
            id: id.clone(),
            title: "One Big Beautiful Bill Act".into(),
            sponsor: Some(Sponsor::us_congress(
                "A000375",
                "Rep. Arrington, Jodey C.",
                "R",
                "TX",
                Some(19),
            )),
            cosponsors: vec![],
            policy_area: None,
            introduced_on: None,
            actions: vec![BillAction {
                date: d("2025-05-20"),
                kind: ActionKind::ReportedByCommittee,
                text: "Reported by the Committee on Budget. H. Rept. 119-106.".into(),
                committee: Some("House Committee on the Budget".into()),
                chamber: None,
                action_code: None,
                source_url: "https://www.congress.gov/bill/119th-congress/house-bill/1/all-actions"
                    .into(),
            }],
            versions: vec![],
            amendments: vec![],
            primary_sources: vec![],
            breakdowns: vec![],
            source_url: "https://www.congress.gov/bill/119th-congress/house-bill/1".into(),
            fetched_at: 0,
        };
        let alerts = detect_alerts(None, &record);
        let counts = vec![DistrictCount {
            bill: id.clone(),
            district: DistrictId::parse("TX-19").unwrap(),
            support: 1200,
            oppose: 3400,
            pledged_support: 0,
            pledged_oppose: 0,
            rejected: RejectedCounts::default(),
            counted_at: 1_761_048_000_000,
        }];
        let who = PublicFigure {
            bioguide_id: Some("Z000000".into()),
            name: "Rep. Sample Member".into(),
            office: None,
        };
        let c = Commitment::new(
            who,
            "I will vote no on H.R. 1.",
            d("2025-05-01"),
            "https://example.invalid/t",
            Some(id.clone()),
            Some(Position::Oppose),
            0,
        );
        let votes = vec![VoteRecord {
            bill: id,
            bioguide_id: "Z000000".into(),
            position: VotePosition::Yea,
            voted_on: d("2025-07-03"),
            question: "On Motion to Concur".into(),
            roll_call_url: "https://clerk.house.gov/evs/2025/roll190.xml".into(),
        }];
        let ledger = ledger_rows(&[c], &votes);

        let kit = press_kit(&record, &counts, &ledger, &alerts);
        assert!(kit.violations.is_empty(), "{:?}", kit.violations);
        assert_eq!(kit.citations.len(), 4, "{:#?}", kit.citations);
        assert!(kit
            .markdown
            .starts_with("# H.R. 1 (119th): One Big Beautiful Bill Act"));
        assert!(kit
            .markdown
            .contains("4,600 verified constituents in TX-19: 1,200 support, 3,400 oppose."));
        assert!(kit.markdown.contains("Counted 2025-10-21."));
        assert!(kit.markdown.contains("Vote matched the commitment: no."));
        assert!(kit.markdown.contains("Reported by the Committee on Budget"));
    }
}
