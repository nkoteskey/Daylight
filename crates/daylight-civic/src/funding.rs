//! Follow the beneficiaries: sponsors ↔ FEC and lobbying filings.
//!
//! Every figure here is one number with one source. Industry labels are
//! whatever the filing or the crosswalk says; Daylight adds no
//! adjectives. Fetching FEC / Senate LDA data is the CLI's job; this
//! module holds the records and the symmetry rule.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::measure::MeasureId;
use crate::Money;

/// Base URL of the FEC API (`api.open.fec.gov`). Fetched by the CLI
/// only; see Conflict 15.
pub const FEC_API_BASE: &str = "https://api.open.fec.gov/v1";

/// Public candidate page, the human-checkable source for every figure.
pub fn fec_candidate_page(candidate_id: &str) -> String {
    format!("https://www.fec.gov/data/candidate/{candidate_id}/")
}

/// `/v1/candidates/search/?q=<name>&office=H&state=TX` (without key).
pub fn fec_search_url(name: &str, office: char, state: &str) -> String {
    format!(
        "{FEC_API_BASE}/candidates/search/?q={}&office={office}&state={state}",
        urlencode(name)
    )
}

/// `/v1/candidate/{id}/totals/?cycle=2024` (without key).
pub fn fec_totals_url(candidate_id: &str, cycle: u16) -> String {
    format!("{FEC_API_BASE}/candidate/{candidate_id}/totals/?cycle={cycle}")
}

fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[derive(Debug, Error)]
#[allow(missing_docs)]
pub enum FecParseError {
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("fec api error {code}: {message}")]
    Api { code: String, message: String },
}

#[derive(Deserialize)]
struct FecErrorEnvelope {
    error: FecError,
}
#[derive(Deserialize)]
struct FecError {
    code: String,
    message: String,
}

fn check_fec_error(json: &str) -> Result<(), FecParseError> {
    if let Ok(e) = serde_json::from_str::<FecErrorEnvelope>(json) {
        return Err(FecParseError::Api {
            code: e.error.code,
            message: e.error.message,
        });
    }
    Ok(())
}

/// A candidate as the FEC lists them.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct FecCandidate {
    pub candidate_id: String,
    pub name: String,
    pub office: String,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub district: Option<u8>,
    pub party: String,
    #[serde(default)]
    pub cycles: Vec<u16>,
    #[serde(default)]
    pub principal_committee_ids: Vec<String>,
}

#[derive(Deserialize)]
struct SearchEnvelope {
    #[serde(default)]
    results: Vec<WireCandidate>,
}

#[derive(Deserialize)]
struct WireCandidate {
    candidate_id: String,
    name: String,
    #[serde(default)]
    office: Option<String>,
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    district: Option<String>,
    #[serde(default)]
    party: Option<String>,
    #[serde(default)]
    cycles: Vec<u16>,
    #[serde(default)]
    principal_committees: Vec<WireCommittee>,
}

#[derive(Deserialize)]
struct WireCommittee {
    committee_id: String,
}

/// Parse `/candidates/search/`.
pub fn parse_fec_candidate_search(json: &str) -> Result<Vec<FecCandidate>, FecParseError> {
    check_fec_error(json)?;
    let env: SearchEnvelope = serde_json::from_str(json)?;
    Ok(env
        .results
        .into_iter()
        .map(|w| FecCandidate {
            candidate_id: w.candidate_id,
            name: w.name,
            office: w.office.unwrap_or_default(),
            state: w.state.unwrap_or_default(),
            district: w
                .district
                .and_then(|d| d.trim().parse().ok())
                .filter(|d| *d != 0),
            party: w.party.unwrap_or_default(),
            cycles: w.cycles,
            principal_committee_ids: w
                .principal_committees
                .into_iter()
                .map(|c| c.committee_id)
                .collect(),
        })
        .collect())
}

/// Pick the crosswalk link for a sponsor: the FEC candidate whose
/// office/state/district match. `None` when the search is ambiguous
/// or empty — a wrong link is worse than none.
pub fn crosswalk(
    bioguide_id: &str,
    state: &str,
    district: Option<u8>,
    office: char,
    candidates: &[FecCandidate],
    cycle: u16,
) -> Option<FundingLink> {
    let matches: Vec<&FecCandidate> = candidates
        .iter()
        .filter(|c| {
            c.office.eq_ignore_ascii_case(&office.to_string())
                && c.state.eq_ignore_ascii_case(state)
                && (office != 'H' || c.district == district)
        })
        .collect();
    let [c] = matches.as_slice() else { return None };
    Some(FundingLink {
        bioguide_id: bioguide_id.to_string(),
        fec_candidate_id: c.candidate_id.clone(),
        cycle,
        source_url: fec_candidate_page(&c.candidate_id),
    })
}

#[derive(Deserialize)]
struct TotalsEnvelope {
    #[serde(default)]
    results: Vec<serde_json::Map<String, serde_json::Value>>,
}

/// Figure fields surfaced from `/totals/`, with their FEC field names
/// as the label. One number, one source.
pub const FEC_TOTAL_FIELDS: &[&str] = &[
    "receipts",
    "disbursements",
    "cash_on_hand_end_period",
    "individual_itemized_contributions",
    "individual_unitemized_contributions",
    "other_political_committee_contributions",
];

/// Parse `/candidate/{id}/totals/` into figures for `bioguide_id`.
/// Dollar floats become cents (rounded). `as_of` is the row's
/// `coverage_end_date` when present, else `fallback_as_of`.
pub fn parse_fec_totals(
    json: &str,
    bioguide_id: &str,
    candidate_id: &str,
    fallback_as_of: NaiveDate,
) -> Result<Vec<FundingFigure>, FecParseError> {
    check_fec_error(json)?;
    let env: TotalsEnvelope = serde_json::from_str(json)?;
    let source_url = fec_candidate_page(candidate_id);
    let mut out = Vec::new();
    for row in env.results {
        let cycle = row.get("cycle").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
        let as_of = row
            .get("coverage_end_date")
            .and_then(|v| v.as_str())
            .and_then(|s| NaiveDate::parse_from_str(&s[..s.len().min(10)], "%Y-%m-%d").ok())
            .unwrap_or(fallback_as_of);
        for field in FEC_TOTAL_FIELDS {
            let Some(v) = row.get(*field).and_then(|v| v.as_f64()) else {
                continue;
            };
            out.push(FundingFigure {
                bioguide_id: bioguide_id.to_string(),
                label: format!("{field} ({cycle} cycle)"),
                amount: Money::usd_cents((v * 100.0).round() as i64),
                cycle,
                source_url: source_url.clone(),
                as_of,
            });
        }
    }
    Ok(out)
}

/// A member ↔ FEC candidate crosswalk link.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub struct FundingLink {
    // US Congress only until people join by `PersonIds` (ARCHITECTURE.md §7, S-55).
    pub bioguide_id: String,
    /// FEC candidate id (`H0TX19000`).
    pub fec_candidate_id: String,
    /// Election cycle year.
    pub cycle: u16,
    /// Where the crosswalk / candidate page lives.
    pub source_url: String,
}

/// One figure about one member: `Total raised, 2026 cycle: $1,234,567`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct FundingFigure {
    // US Congress only until people join by `PersonIds` (ARCHITECTURE.md §7, S-55).
    pub bioguide_id: String,
    /// Label exactly as the filing names it (`Total receipts`,
    /// `Contributions from PACs`, `Securities & Investment`).
    pub label: String,
    pub amount: Money,
    pub cycle: u16,
    /// The filing or data page that states this figure.
    pub source_url: String,
    pub as_of: NaiveDate,
}

/// A lobbying registration or report naming this bill.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct LobbyingFiling {
    pub bill: MeasureId,
    /// Registrant / client as the filing names them.
    pub registrant: String,
    pub client: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<Money>,
    pub period: String,
    pub source_url: String,
}

/// A beneficiary statement: which entity gains, per which section,
/// with the text of the section as the basis. Daylight states what
/// the text says, not what anyone intended.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Beneficiary {
    pub bill: MeasureId,
    pub version_hash: String,
    /// Industry / entity name as the source names it.
    pub entity: String,
    /// `sec. 3(b)` etc.
    pub locator: String,
    /// Verbatim excerpt.
    pub basis: String,
    pub source_url: String,
}

/// Symmetry on display: when figures exist for one side of a
/// comparison, the same labels must be present for the other. Returns
/// labels missing for `b` that `a` has, and vice versa.
pub fn symmetry_gaps(a: &[FundingFigure], b: &[FundingFigure]) -> (Vec<String>, Vec<String>) {
    let labels = |xs: &[FundingFigure]| -> Vec<String> {
        let mut v: Vec<String> = xs.iter().map(|f| f.label.clone()).collect();
        v.sort();
        v.dedup();
        v
    };
    let la = labels(a);
    let lb = labels(b);
    let missing_in_b = la.iter().filter(|l| !lb.contains(l)).cloned().collect();
    let missing_in_a = lb.iter().filter(|l| !la.contains(l)).cloned().collect();
    (missing_in_b, missing_in_a)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEARCH: &str = include_str!("../tests/fixtures/fec_candidates_search_arrington.json");
    const TOTALS: &str = include_str!("../tests/fixtures/fec_totals_handmade.json");

    #[test]
    fn real_search_response_parses_and_crosswalks() {
        let cands = parse_fec_candidate_search(SEARCH).unwrap();
        assert_eq!(cands.len(), 1);
        assert_eq!(cands[0].candidate_id, "H6TX19099");
        assert_eq!(cands[0].district, Some(19));
        assert_eq!(cands[0].principal_committee_ids, vec!["C00588657"]);
        let link = crosswalk("A000375", "TX", Some(19), 'H', &cands, 2026).unwrap();
        assert_eq!(link.fec_candidate_id, "H6TX19099");
        assert_eq!(
            link.source_url,
            "https://www.fec.gov/data/candidate/H6TX19099/"
        );
        assert!(
            crosswalk("A000375", "TX", Some(18), 'H', &cands, 2026).is_none(),
            "wrong district must not link"
        );
    }

    #[test]
    fn totals_become_one_figure_per_field_in_cents() {
        let figs = parse_fec_totals(
            TOTALS,
            "A000375",
            "H6TX19099",
            NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
        )
        .unwrap();
        assert_eq!(figs.len(), FEC_TOTAL_FIELDS.len());
        let receipts = figs
            .iter()
            .find(|f| f.label.starts_with("receipts"))
            .unwrap();
        assert_eq!(receipts.amount, Money::usd_cents(123_456_789));
        assert_eq!(receipts.cycle, 2024);
        assert_eq!(
            receipts.as_of,
            NaiveDate::from_ymd_opt(2024, 12, 31).unwrap()
        );
        assert_eq!(receipts.label, "receipts (2024 cycle)");
    }

    #[test]
    fn fec_error_envelope_surfaces() {
        let j = r#"{"error":{"code":"OVER_RATE_LIMIT","message":"slow down"}}"#;
        assert!(matches!(
            parse_fec_candidate_search(j),
            Err(FecParseError::Api { .. })
        ));
    }

    #[test]
    fn urls_encode_names() {
        assert_eq!(
            fec_search_url("Arrington, Jodey", 'H', "TX"),
            "https://api.open.fec.gov/v1/candidates/search/?q=Arrington%2C+Jodey&office=H&state=TX"
        );
    }

    fn fig(who: &str, label: &str, cents: i64) -> FundingFigure {
        FundingFigure {
            bioguide_id: who.into(),
            label: label.into(),
            amount: Money::usd_cents(cents),
            cycle: 2026,
            source_url: "https://www.fec.gov/data/".into(),
            as_of: NaiveDate::from_ymd_opt(2026, 10, 1).unwrap(),
        }
    }

    #[test]
    fn symmetry_gaps_name_what_the_other_side_lacks() {
        let a = vec![
            fig("A", "Total receipts", 100),
            fig("A", "PAC contributions", 50),
        ];
        let b = vec![fig("B", "Total receipts", 90)];
        let (missing_in_b, missing_in_a) = symmetry_gaps(&a, &b);
        assert_eq!(missing_in_b, vec!["PAC contributions"]);
        assert!(missing_in_a.is_empty());
    }
}
