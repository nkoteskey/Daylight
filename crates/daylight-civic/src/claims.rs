//! Claim ledger + power accountability.
//!
//! "Every factual claim by a public figure or outlet is logged.
//! Corrections, or the lack of them, stay permanent, building a
//! visible reliability record." Applied to public power — the
//! wealthy, foundations, corporations, unions, nonprofits, politicians
//! alike. Rules: power, not wealth. Public records only. Claims
//! against evidence, never opinions. Same treatment for everyone.
//!
//! A [`Claim`] is what was said, with its source. [`Evidence`] is what
//! the public record shows, with its source (a 990, an FEC filing, a
//! roll call). A [`Correction`] is the speaker's own later statement.
//! [`reliability`] counts; it does not judge.

use chrono::NaiveDate;
use daylight_protocol::UnixMillis;
use serde::{Deserialize, Serialize};

use crate::content_hash_hex;
use crate::response::PublicFigure;
use crate::Money;

/// What kind of public actor made the claim. Stated so the same
/// treatment visibly applies to each.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum SpeakerKind {
    Politician,
    Outlet,
    Foundation,
    Corporation,
    Union,
    Nonprofit,
    Individual,
}

/// A factual claim, verbatim.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Claim {
    /// Content hash of `(speaker name, text, made_on)`; stable key for
    /// evidence and corrections.
    pub id: String,
    /// Who said it.
    pub speaker: PublicFigure,
    /// What kind of actor.
    pub kind: SpeakerKind,
    /// Verbatim.
    pub text: String,
    /// When.
    pub made_on: NaiveDate,
    /// Where the words were recorded.
    pub source_url: String,
    /// The number the claim asserts, when it asserts one
    /// (`Pledged $500 million`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_claimed: Option<Money>,
    /// When Daylight captured it.
    pub captured_at: UnixMillis,
}

impl Claim {
    /// Construct; derives the id.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        speaker: PublicFigure,
        kind: SpeakerKind,
        text: impl Into<String>,
        made_on: NaiveDate,
        source_url: impl Into<String>,
        amount_claimed: Option<Money>,
        captured_at: UnixMillis,
    ) -> Self {
        let text = text.into();
        let id = content_hash_hex(format!("{}|{}|{}", speaker.name, text, made_on).as_bytes());
        Self {
            id,
            speaker,
            kind,
            text,
            made_on,
            source_url: source_url.into(),
            amount_claimed,
            captured_at,
        }
    }
}

/// What the public record shows about a claim.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Evidence {
    /// The claim it bears on.
    pub claim_id: String,
    /// Plain description of the figure (`Grants paid, FY2025, Form 990 Part I line 13`).
    pub label: String,
    /// The figure, when the evidence states one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<Money>,
    /// Where the document lives.
    pub source_url: String,
    /// Content hash of the document as fetched, when captured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_hash: Option<String>,
    /// When recorded.
    pub recorded_on: NaiveDate,
}

/// The speaker's own later correction.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Correction {
    /// The claim corrected.
    pub claim_id: String,
    /// Verbatim.
    pub text: String,
    /// When.
    pub made_on: NaiveDate,
    /// Where.
    pub source_url: String,
}

/// One claim with its evidence and corrections side by side.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClaimRow {
    /// The claim.
    pub claim: Claim,
    /// What the record shows.
    pub evidence: Vec<Evidence>,
    /// The speaker's corrections.
    pub corrections: Vec<Correction>,
    /// `Some(true)` when any evidence figure differs from the claimed
    /// figure; `Some(false)` when all evidence figures equal it;
    /// `None` when no figures are available to compare.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub figures_differ: Option<bool>,
}

/// Counts only.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct ReliabilityRecord {
    pub claims: u32,
    pub with_evidence: u32,
    pub figures_differ: u32,
    pub corrected: u32,
    /// Figures differ and no correction has been made.
    pub differ_uncorrected: u32,
}

/// Build rows for one speaker.
pub fn rows_for(
    claims: &[Claim],
    evidence: &[Evidence],
    corrections: &[Correction],
) -> Vec<ClaimRow> {
    claims
        .iter()
        .map(|c| {
            let ev: Vec<Evidence> = evidence
                .iter()
                .filter(|e| e.claim_id == c.id)
                .cloned()
                .collect();
            let co: Vec<Correction> = corrections
                .iter()
                .filter(|x| x.claim_id == c.id)
                .cloned()
                .collect();
            let figures_differ = match &c.amount_claimed {
                Some(claimed) => {
                    let figs: Vec<&Money> = ev.iter().filter_map(|e| e.amount.as_ref()).collect();
                    if figs.is_empty() {
                        None
                    } else {
                        Some(figs.iter().any(|f| *f != claimed))
                    }
                }
                None => None,
            };
            ClaimRow {
                claim: c.clone(),
                evidence: ev,
                corrections: co,
                figures_differ,
            }
        })
        .collect()
}

/// Count a speaker's record.
pub fn reliability(rows: &[ClaimRow]) -> ReliabilityRecord {
    let mut r = ReliabilityRecord {
        claims: rows.len() as u32,
        ..Default::default()
    };
    for row in rows {
        if !row.evidence.is_empty() {
            r.with_evidence += 1;
        }
        let corrected = !row.corrections.is_empty();
        if corrected {
            r.corrected += 1;
        }
        if row.figures_differ == Some(true) {
            r.figures_differ += 1;
            if !corrected {
                r.differ_uncorrected += 1;
            }
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    const TS: UnixMillis = 1_761_048_000_000;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }
    fn foundation() -> PublicFigure {
        PublicFigure {
            bioguide_id: None,
            name: "Example Foundation".into(),
            office: None,
        }
    }

    #[test]
    fn pledged_vs_paid_out_shows_the_gap_without_adjectives() {
        let claim = Claim::new(
            foundation(),
            SpeakerKind::Foundation,
            "We have pledged $500 million to the program.",
            d("2024-03-01"),
            "https://example.org/press",
            Some(Money::usd_cents(50_000_000_000)),
            TS,
        );
        let ev = Evidence {
            claim_id: claim.id.clone(),
            label: "Grants paid, FY2025, Form 990 Part I line 13".into(),
            amount: Some(Money::usd_cents(4_000_000_000)),
            source_url: "https://apps.irs.gov/x".into(),
            document_hash: None,
            recorded_on: d("2026-01-15"),
        };
        let rows = rows_for(&[claim], &[ev], &[]);
        assert_eq!(rows[0].figures_differ, Some(true));
        let r = reliability(&rows);
        assert_eq!(
            r,
            ReliabilityRecord {
                claims: 1,
                with_evidence: 1,
                figures_differ: 1,
                corrected: 0,
                differ_uncorrected: 1
            }
        );
    }

    #[test]
    fn correction_is_recorded_and_matching_figures_do_not_differ() {
        let claim = Claim::new(
            foundation(),
            SpeakerKind::Foundation,
            "We paid out $40 million.",
            d("2025-03-01"),
            "https://example.org/press",
            Some(Money::usd_cents(4_000_000_000)),
            TS,
        );
        let ev = Evidence {
            claim_id: claim.id.clone(),
            label: "Grants paid".into(),
            amount: Some(Money::usd_cents(4_000_000_000)),
            source_url: "https://apps.irs.gov/x".into(),
            document_hash: None,
            recorded_on: d("2026-01-15"),
        };
        let co = Correction {
            claim_id: claim.id.clone(),
            text: "Clarification: of which $12 million was paid in FY2024.".into(),
            made_on: d("2025-04-01"),
            source_url: "https://example.org/correction".into(),
        };
        let rows = rows_for(&[claim], &[ev], &[co]);
        assert_eq!(rows[0].figures_differ, Some(false));
        assert_eq!(rows[0].corrections.len(), 1);
        let r = reliability(&rows);
        assert_eq!(r.corrected, 1);
        assert_eq!(r.differ_uncorrected, 0);
    }

    #[test]
    fn claim_without_figures_has_no_comparison() {
        let claim = Claim::new(
            foundation(),
            SpeakerKind::Nonprofit,
            "We support the bill.",
            d("2025-03-01"),
            "https://example.org/x",
            None,
            TS,
        );
        let rows = rows_for(&[claim], &[], &[]);
        assert_eq!(rows[0].figures_differ, None);
        assert_eq!(reliability(&rows).with_evidence, 0);
    }
}
