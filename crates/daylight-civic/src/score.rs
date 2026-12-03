//! The Daylight Score applied to a bill (ADR-0021).
//!
//! "Score each bill with a version of the Daylight Score." The five
//! pillars are **locked** (NORTH_STAR Do Not Touch); this module maps
//! each one onto the bill record rather than inventing new ones:
//!
//! | Pillar | For an article | For a bill |
//! |---|---|---|
//! | Capture Provenance | C2PA chain on media | every text version was captured from the official record and its hash still matches |
//! | Storage Integrity | content refs resolve | every version is stored through `daylight-storage` (has a `ContentRef`) |
//! | Identity Verification | byline attestation stack | sponsor identity resolves to the official record (bioguide) and to FEC filings |
//! | Edit Integrity | public scrubbable edit history | every version is a signed snapshot; diffs between drafts are public |
//! | Citation Density | citations per claim | breakdown statements with a source, and linked primary sources |
//!
//! Constants are provisional in exactly the way `daylight-score`'s
//! article constants are (S-5). Output is `daylight_protocol::Score`
//! so the chain rule renders it unchanged; [`pillar_facts`] gives the
//! copy under each link.
//!
//! Context notes never enter this function. There is no parameter for
//! them, by design (`docs/DESIGN_CONTRACT_CIVIC.md`).

use daylight_protocol::{Score, PILLAR_MAX};
use serde::{Deserialize, Serialize};

use crate::bill::{verify_breakdown, BillRecord};
use crate::funding::FundingLink;

/// Everything the bill score reads.
pub struct BillScoreInputs<'a> {
    /// The bill.
    pub record: &'a BillRecord,
    /// FEC crosswalk links for the bill's sponsors.
    pub funding_links: &'a [FundingLink],
}

/// Provisional constants (S-5).
pub mod constants {
    /// Identity pillar points for a sponsor identified by bioguide id.
    pub const IDENTITY_SPONSOR_BASE: f64 = 10.0;
    /// Identity pillar points available for FEC-linked sponsors.
    pub const IDENTITY_FEC_MAX: f64 = 10.0;
    /// Citation pillar points per linked primary source when no
    /// breakdown exists.
    pub const CITATIONS_PER_PRIMARY_SOURCE: u8 = 4;
}

/// Compute the five pillars for a bill record.
pub fn compute_bill_score(inputs: &BillScoreInputs<'_>) -> Score {
    Score {
        capture: compute_capture(inputs.record),
        storage: compute_storage(inputs.record),
        identity: compute_identity(inputs.record, inputs.funding_links),
        edits: compute_edits(inputs.record),
        citations: compute_citations(inputs.record),
    }
}

/// The copy under one link of the chain rule, for a bill.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BillPillarFact {
    /// `capture` | `storage` | `identity` | `edits` | `citations`.
    pub pillar: &'static str,
    /// One sentence stating what is known. Never a verdict.
    pub fact: String,
    /// Supporting lines.
    pub details: Vec<String>,
}

/// What each pillar value rests on, as checked facts.
pub fn pillar_facts(inputs: &BillScoreInputs<'_>) -> Vec<BillPillarFact> {
    let r = inputs.record;
    let n = r.versions.len();
    let captured = r
        .versions
        .iter()
        .filter(|v| v.hash_matches() && is_official(&v.source_url))
        .count();
    let stored = r.versions.iter().filter(|v| v.content.is_some()).count();
    let signed = r.versions.iter().filter(|v| v.signature_valid()).count();
    let sponsors: Vec<&str> = r
        .all_sponsors()
        .map(|s| s.bioguide_id().unwrap_or_default())
        .collect();
    let linked = sponsors
        .iter()
        .filter(|id| inputs.funding_links.iter().any(|l| &l.bioguide_id == *id))
        .count();
    let (cited, statements) = statement_counts(r);
    vec![
        BillPillarFact {
            pillar: "capture",
            fact: format!(
                "{captured} of {n} text versions captured from the official record with matching hashes."
            ),
            details: r
                .versions
                .iter()
                .map(|v| {
                    format!(
                        "{}: {} — {}",
                        v.label,
                        if v.hash_matches() {
                            "hash matches"
                        } else {
                            "hash does not match"
                        },
                        v.source_url
                    )
                })
                .collect(),
        },
        BillPillarFact {
            pillar: "storage",
            fact: format!("{stored} of {n} versions stored through daylight-storage."),
            details: vec![],
        },
        BillPillarFact {
            pillar: "identity",
            fact: match &r.sponsor {
                Some(s) => match s.person_ids.iter().next() {
                    Some((scheme, id)) => format!(
                        "Sponsor {} resolves to {scheme} {id}; {linked} of {} sponsors linked to FEC records.",
                        s.full_name,
                        sponsors.len()
                    ),
                    None => format!(
                        "Sponsor {} has no official id in the record; {linked} of {} sponsors linked to FEC records.",
                        s.full_name,
                        sponsors.len()
                    ),
                },
                None => "No sponsor in the record.".to_string(),
            },
            details: vec![],
        },
        BillPillarFact {
            pillar: "edits",
            fact: format!(
                "{signed} of {n} versions carry a valid publisher signature; every change between drafts is a public diff."
            ),
            details: vec![],
        },
        BillPillarFact {
            pillar: "citations",
            fact: if statements == 0 {
                format!(
                    "{} primary sources linked; no breakdown yet.",
                    r.primary_sources.len()
                )
            } else {
                format!("{cited} of {statements} breakdown statements cite a source.")
            },
            details: r
                .primary_sources
                .iter()
                .map(|p| format!("{} — {}", p.title, p.url))
                .collect(),
        },
    ]
}

fn fraction_to_pillar(num: usize, den: usize) -> u8 {
    if den == 0 {
        return 0;
    }
    ((num as f64 / den as f64) * PILLAR_MAX as f64)
        .round()
        .clamp(0.0, PILLAR_MAX as f64) as u8
}

/// Fraction of versions captured from an official congress.gov URL
/// whose stored hash still matches the stored text. No versions → 0:
/// a bill with no captured text has no capture provenance.
pub fn compute_capture(record: &BillRecord) -> u8 {
    let ok = record
        .versions
        .iter()
        .filter(|v| v.hash_matches() && is_official(&v.source_url))
        .count();
    fraction_to_pillar(ok, record.versions.len())
}

fn is_official(url: &str) -> bool {
    url.starts_with("https://www.congress.gov/")
        || url.starts_with("https://api.congress.gov/")
        || url.starts_with("https://www.govinfo.gov/")
}

/// Fraction of versions stored through `daylight-storage`.
pub fn compute_storage(record: &BillRecord) -> u8 {
    let stored = record
        .versions
        .iter()
        .filter(|v| v.content.is_some())
        .count();
    fraction_to_pillar(stored, record.versions.len())
}

/// Base points when the sponsor is identified by bioguide id in the
/// official record, plus points scaled by the fraction of sponsors and
/// cosponsors with an FEC crosswalk link.
pub fn compute_identity(record: &BillRecord, funding_links: &[FundingLink]) -> u8 {
    let Some(sponsor) = &record.sponsor else {
        return 0;
    };
    let base = if sponsor.person_ids.values().all(|v| v.is_empty()) {
        0.0
    } else {
        constants::IDENTITY_SPONSOR_BASE
    };
    let all: Vec<&str> = record
        .all_sponsors()
        .map(|s| s.bioguide_id().unwrap_or_default())
        .collect();
    let linked = all
        .iter()
        .filter(|id| funding_links.iter().any(|l| &l.bioguide_id == *id))
        .count();
    let fec = if all.is_empty() {
        0.0
    } else {
        (linked as f64 / all.len() as f64) * constants::IDENTITY_FEC_MAX
    };
    (base + fec).round().clamp(0.0, PILLAR_MAX as f64) as u8
}

/// Fraction of versions that carry a valid publisher signature (signed
/// snapshots make every diff between drafts attributable).
pub fn compute_edits(record: &BillRecord) -> u8 {
    let signed = record
        .versions
        .iter()
        .filter(|v| v.signature_valid())
        .count();
    fraction_to_pillar(signed, record.versions.len())
}

fn statement_counts(record: &BillRecord) -> (usize, usize) {
    let statements: Vec<_> = record
        .breakdowns
        .iter()
        .filter(|b| verify_breakdown(b).is_ok())
        .flat_map(|b| b.record.statements.iter())
        .collect();
    let cited = statements
        .iter()
        .filter(|s| !s.source_url.is_empty())
        .count();
    (cited, statements.len())
}

/// With verified breakdowns present: fraction of statements that cite
/// a source, scaled to the pillar. Without: points per linked primary
/// source, capped (provisional, mirrors the article stub's shape).
pub fn compute_citations(record: &BillRecord) -> u8 {
    let (cited, statements) = statement_counts(record);
    if statements == 0 {
        return (record.primary_sources.len() as u8)
            .saturating_mul(constants::CITATIONS_PER_PRIMARY_SOURCE)
            .min(PILLAR_MAX);
    }
    fraction_to_pillar(cited, statements)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bill::{
        BillId, BillType, BillVersion, Breakdown, PrimarySource, PrimarySourceKind, Sponsor,
        Statement,
    };
    use crate::testutil::Signer;
    use daylight_protocol::{contexts, AuthorshipDeclaration, ContentHash, ContentRef};

    const TS: u64 = 1_761_048_000_000;

    fn record(versions: Vec<BillVersion>) -> BillRecord {
        BillRecord {
            id: BillId::new(119, BillType::Hr, 1).into(),
            title: "t".into(),
            sponsor: Some(Sponsor::us_congress(
                "A000375",
                "Rep. A",
                "R",
                "TX",
                Some(19),
            )),
            cosponsors: vec![Sponsor::us_congress(
                "B000001",
                "Rep. B",
                "D",
                "CA",
                Some(12),
            )],
            policy_area: None,
            introduced_on: None,
            actions: vec![],
            versions,
            amendments: vec![],
            primary_sources: vec![],
            breakdowns: vec![],
            source_url: "https://www.congress.gov/bill/119th-congress/house-bill/1".into(),
            fetched_at: TS,
        }
    }

    fn official(text: &str) -> BillVersion {
        BillVersion::new(
            "Introduced in House",
            Some("ih".into()),
            None,
            text,
            "https://www.congress.gov/119/bills/hr1/BILLS-119hr1ih.htm",
            TS,
        )
    }

    fn stored(v: &mut BillVersion) {
        v.content = Some(ContentRef::local(ContentHash::of(v.text.as_bytes())));
    }

    #[test]
    fn empty_record_scores_only_identity_base() {
        let s = compute_bill_score(&BillScoreInputs {
            record: &record(vec![]),
            funding_links: &[],
        });
        assert_eq!(s.as_array(), [0, 0, 10, 0, 0]);
    }

    #[test]
    fn fully_captured_stored_signed_linked_bill_scores_100() {
        let publisher = Signer::new();
        let mut v1 = official("SEC. 1.");
        stored(&mut v1);
        v1.sign_with(&publisher.kp, publisher.id).unwrap();
        let mut v2 = official("SEC. 1.\nSEC. 2.");
        stored(&mut v2);
        v2.sign_with(&publisher.kp, publisher.id).unwrap();
        let mut r = record(vec![v1, v2]);
        r.primary_sources = (0..5)
            .map(|i| PrimarySource {
                kind: PrimarySourceKind::CrsSummary,
                title: format!("s{i}"),
                url: format!("https://crsreports.congress.gov/{i}"),
                document_hash: None,
            })
            .collect();
        let links = vec![
            FundingLink {
                bioguide_id: "A000375".into(),
                fec_candidate_id: "H6TX19099".into(),
                cycle: 2026,
                source_url: "https://www.fec.gov/data/candidate/H6TX19099/".into(),
            },
            FundingLink {
                bioguide_id: "B000001".into(),
                fec_candidate_id: "H0CA12000".into(),
                cycle: 2026,
                source_url: "https://www.fec.gov/data/candidate/H0CA12000/".into(),
            },
        ];
        let s = compute_bill_score(&BillScoreInputs {
            record: &r,
            funding_links: &links,
        });
        assert_eq!(s.as_array(), [20, 20, 20, 20, 20]);
        let facts = pillar_facts(&BillScoreInputs {
            record: &r,
            funding_links: &links,
        });
        assert_eq!(facts.len(), 5);
        assert!(facts[0].fact.starts_with("2 of 2 text versions captured"));
        assert!(facts[3]
            .fact
            .starts_with("2 of 2 versions carry a valid publisher signature"));
    }

    #[test]
    fn tampered_text_lowers_capture_and_unsigned_lowers_edits() {
        let publisher = Signer::new();
        let mut v1 = official("a");
        v1.sign_with(&publisher.kp, publisher.id).unwrap();
        let mut v2 = official("b");
        v2.text.push_str(" (quietly edited)");
        let r = record(vec![v1, v2]);
        let s = compute_bill_score(&BillScoreInputs {
            record: &r,
            funding_links: &[],
        });
        assert_eq!(s.capture, 10, "one of two versions still matches its hash");
        assert_eq!(s.edits, 10, "one of two versions is signed");
        assert_eq!(s.storage, 0);
    }

    #[test]
    fn unofficial_source_does_not_count_as_capture() {
        let v = BillVersion::new(
            "x",
            None,
            None,
            "text",
            "https://example.invalid/leak.txt",
            TS,
        );
        assert_eq!(compute_capture(&record(vec![v])), 0);
    }

    #[test]
    fn citations_use_verified_breakdown_statement_sourcing_when_present() {
        let author = Signer::new();
        let mut r = record(vec![]);
        r.primary_sources.push(PrimarySource {
            kind: PrimarySourceKind::CboEstimate,
            title: "CBO".into(),
            url: "https://www.cbo.gov/x".into(),
            document_hash: None,
        });
        assert_eq!(compute_citations(&r), 4);
        let b = Breakdown {
            bill: r.id.clone(),
            version_hash: "h".into(),
            author: author.id,
            perspective: "Renters".into(),
            statements: vec![
                Statement {
                    text: "a".into(),
                    source_url: "https://www.congress.gov/x".into(),
                    locator: None,
                },
                Statement {
                    text: "b".into(),
                    source_url: String::new(),
                    locator: None,
                },
            ],
            authorship: AuthorshipDeclaration::v1(),
            signed_at: TS,
        };
        r.breakdowns
            .push(author.sign(contexts::CIVIC_BREAKDOWN, b.clone()));
        assert_eq!(compute_citations(&r), 10);

        // An unverifiable breakdown (signed by someone else) is ignored.
        r.breakdowns = vec![Signer::new().sign(contexts::CIVIC_BREAKDOWN, b)];
        assert_eq!(compute_citations(&r), 4);
    }
}
