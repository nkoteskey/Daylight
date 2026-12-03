//! Cross-partisan consensus maps: "show agreement across party lines
//! among verified constituents. Bipartisan pressure is the hardest
//! kind to dismiss."
//!
//! Constituents never state a party (privacy). The map groups
//! **districts** by the party of the member who represents them, so
//! "both parties' districts lean the same way" is computable from
//! public record plus identity-free counts.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::constituent::{DistrictCount, DistrictId, Position};

/// One party's districts, summed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PartyRow {
    /// Party letter of the representing member, as the record states it.
    pub party: String,
    /// Districts represented by that party among the counts.
    pub districts: Vec<DistrictId>,
    /// Verified supporters across them.
    pub support: u32,
    /// Verified opponents across them.
    pub oppose: u32,
    /// Majority direction, `None` when tied or empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leans: Option<Position>,
}

/// The map.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConsensusMap {
    /// One row per party.
    pub rows: Vec<PartyRow>,
    /// Parties whose districts lean the same way as every other listed
    /// party; empty unless ≥ 2 parties agree.
    pub agreeing_parties: Vec<String>,
    /// The shared direction, when any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<Position>,
    /// Districts with no representative party on record.
    pub unmapped_districts: Vec<DistrictId>,
}

fn lean(support: u32, oppose: u32) -> Option<Position> {
    match support.cmp(&oppose) {
        std::cmp::Ordering::Greater => Some(Position::Support),
        std::cmp::Ordering::Less => Some(Position::Oppose),
        std::cmp::Ordering::Equal => None,
    }
}

/// Build the map. `rep_party` maps each district to its representing
/// member's party (from Congress.gov member data).
pub fn cross_partisan(
    counts: &[DistrictCount],
    rep_party: &BTreeMap<DistrictId, String>,
) -> ConsensusMap {
    let mut by_party: BTreeMap<String, PartyRow> = BTreeMap::new();
    let mut unmapped = Vec::new();
    for c in counts {
        match rep_party.get(&c.district) {
            Some(p) => {
                let row = by_party.entry(p.clone()).or_insert_with(|| PartyRow {
                    party: p.clone(),
                    districts: vec![],
                    support: 0,
                    oppose: 0,
                    leans: None,
                });
                row.districts.push(c.district.clone());
                row.support += c.support;
                row.oppose += c.oppose;
            }
            None => unmapped.push(c.district.clone()),
        }
    }
    let mut rows: Vec<PartyRow> = by_party.into_values().collect();
    for r in &mut rows {
        r.leans = lean(r.support, r.oppose);
    }
    let leaning: Vec<&PartyRow> = rows.iter().filter(|r| r.leans.is_some()).collect();
    let (agreeing_parties, direction) = match leaning.first().and_then(|r| r.leans) {
        Some(dir) if leaning.len() >= 2 && leaning.iter().all(|r| r.leans == Some(dir)) => {
            (leaning.iter().map(|r| r.party.clone()).collect(), Some(dir))
        }
        _ => (vec![], None),
    };
    ConsensusMap {
        rows,
        agreeing_parties,
        direction,
        unmapped_districts: unmapped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bill::{BillId, BillType};
    use crate::constituent::RejectedCounts;

    fn count(d: &str, support: u32, oppose: u32) -> DistrictCount {
        DistrictCount {
            bill: BillId::new(119, BillType::Hr, 1).into(),
            district: DistrictId::parse(d).unwrap(),
            support,
            oppose,
            pledged_support: 0,
            pledged_oppose: 0,
            rejected: RejectedCounts::default(),
            counted_at: 0,
        }
    }

    fn parties() -> BTreeMap<DistrictId, String> {
        [("TX-19", "R"), ("CA-12", "D"), ("AK", "R"), ("VT", "I")]
            .into_iter()
            .map(|(d, p)| (DistrictId::parse(d).unwrap(), p.to_string()))
            .collect()
    }

    #[test]
    fn agreement_across_parties_is_reported() {
        let counts = vec![
            count("TX-19", 300, 100),
            count("CA-12", 900, 200),
            count("AK", 50, 10),
            count("VT", 10, 10),
            count("ZZ-01", 5, 0),
        ];
        let m = cross_partisan(&counts, &parties());
        assert_eq!(m.direction, Some(Position::Support));
        assert_eq!(m.agreeing_parties, vec!["D", "R"]);
        assert_eq!(
            m.unmapped_districts,
            vec![DistrictId::parse("ZZ-01").unwrap()]
        );
        let r = m.rows.iter().find(|r| r.party == "R").unwrap();
        assert_eq!((r.support, r.oppose), (350, 110));
        assert_eq!(
            m.rows.iter().find(|r| r.party == "I").unwrap().leans,
            None,
            "tie has no lean"
        );
    }

    #[test]
    fn disagreement_yields_no_consensus() {
        let counts = vec![count("TX-19", 100, 300), count("CA-12", 900, 200)];
        let m = cross_partisan(&counts, &parties());
        assert!(m.agreeing_parties.is_empty());
        assert_eq!(m.direction, None);
    }
}
