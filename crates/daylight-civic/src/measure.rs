//! Jurisdiction-neutral identities for civic records (ADR-0023).
//!
//! A measure (a bill, ordinance, resolution, procedure…) is identified
//! by the place it belongs to ([`DivisionId`], an Open Civic Data
//! division id), the body that handles it, the session, and the
//! legislature's own identifier, kept verbatim. Nothing downstream
//! needs to know which country a record came from; the US Congress
//! adapter ([`crate::bill::BillId`], [`crate::congress`]) fills these in.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

use crate::bill::{BillId, BillType};

/// Errors from parsing a [`DivisionId`] or a [`MeasureId`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IdError {
    /// The division id does not follow the Open Civic Data grammar.
    #[error("not an Open Civic Data division id: {0:?}")]
    Division(String),
    /// A measure id part is empty or contains a control character.
    #[error("measure id {0} is empty or not printable")]
    Part(&'static str),
    /// A route path is not four percent-encoded segments.
    #[error("not a measure route: {0:?}")]
    Route(String),
}

/// The prefix every division id starts with.
pub const OCD_PREFIX: &str = "ocd-division/";

/// Division types starting with this prefix are Daylight-namespaced:
/// used only where a place has no Open Civic Data id yet (ADR-0023 §2,
/// seam S-54).
pub const DAYLIGHT_TYPE_PREFIX: &str = "daylight_";

/// An Open Civic Data division id, for example
/// `ocd-division/country:us/state:tx/cd:19` or
/// `ocd-division/country:gb`. Lower-case, validated on construction and
/// on deserialisation, serialised as the plain string.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(try_from = "String", into = "String")]
pub struct DivisionId(String);

impl DivisionId {
    /// Parse and validate: `ocd-division/country:xx` followed by any
    /// number of `/type:id` parts. Types are `[a-z_]+`; ids are
    /// `[a-z0-9_.~%-]+` (the OCD id alphabet, lower-cased). Input is
    /// lower-cased first.
    pub fn parse(s: &str) -> Result<Self, IdError> {
        let lower = s.trim().to_ascii_lowercase();
        let bad = || IdError::Division(s.to_string());
        let rest = lower.strip_prefix(OCD_PREFIX).ok_or_else(bad)?;
        let mut parts = rest.split('/');
        let country = parts.next().ok_or_else(bad)?;
        let code = country.strip_prefix("country:").ok_or_else(bad)?;
        if code.len() != 2 || !code.chars().all(|c| c.is_ascii_lowercase()) {
            return Err(bad());
        }
        for part in parts {
            let (ty, id) = part.split_once(':').ok_or_else(bad)?;
            let ty_ok = !ty.is_empty() && ty.chars().all(|c| c.is_ascii_lowercase() || c == '_');
            let id_ok = !id.is_empty()
                && id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_.~%-".contains(c));
            if !ty_ok || !id_ok {
                return Err(bad());
            }
        }
        Ok(Self(lower))
    }

    /// The whole id.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The ISO 3166-1 alpha-2 country code, lower-case.
    pub fn country(&self) -> &str {
        // Validated: always `ocd-division/country:xx…`.
        &self.0[OCD_PREFIX.len() + "country:".len()..OCD_PREFIX.len() + "country:".len() + 2]
    }

    /// `(type, id)` pairs after the country, in order.
    pub fn parts(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0[OCD_PREFIX.len()..]
            .split('/')
            .skip(1)
            .filter_map(|p| p.split_once(':'))
    }

    /// Is this division the same as, or inside, `other`? Compared by
    /// path prefix: `…/state:tx/cd:19` is within `…/state:tx`.
    pub fn is_within(&self, other: &DivisionId) -> bool {
        self.0 == other.0
            || (self.0.starts_with(&other.0) && self.0.as_bytes().get(other.0.len()) == Some(&b'/'))
    }

    /// Does any part use a Daylight-namespaced type (no OCD id existed)?
    pub fn is_daylight_namespaced(&self) -> bool {
        self.parts()
            .any(|(ty, _)| ty.starts_with(DAYLIGHT_TYPE_PREFIX))
    }

    /// The division for a US state (`None`) or one of its congressional
    /// districts. `district` 0 means at-large and maps to the state.
    pub fn us_congressional(state: &str, district: Option<u8>) -> Self {
        let st = state.trim().to_ascii_lowercase();
        let id = match district {
            Some(d) if d > 0 => format!("{OCD_PREFIX}country:us/state:{st}/cd:{d}"),
            _ => format!("{OCD_PREFIX}country:us/state:{st}"),
        };
        Self(id)
    }

    /// The United States as a whole.
    pub fn us() -> Self {
        Self(format!("{OCD_PREFIX}country:us"))
    }

    /// If this is a US state or congressional district, its USPS code
    /// (upper-case) and district number (`None` = statewide).
    pub fn us_state_district(&self) -> Option<(String, Option<u8>)> {
        if self.country() != "us" {
            return None;
        }
        let mut parts = self.parts();
        let (ty, st) = parts.next()?;
        if ty != "state" || st.len() != 2 {
            return None;
        }
        let district = match parts.next() {
            None => None,
            Some(("cd", n)) => Some(n.parse::<u8>().ok()?),
            Some(_) => return None,
        };
        if parts.next().is_some() {
            return None;
        }
        Some((st.to_ascii_uppercase(), district))
    }
}

impl TryFrom<String> for DivisionId {
    type Error = IdError;
    fn try_from(s: String) -> Result<Self, IdError> {
        Self::parse(&s)
    }
}

impl From<DivisionId> for String {
    fn from(d: DivisionId) -> String {
        d.0
    }
}

impl fmt::Display for DivisionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The body name the US Congress adapter uses.
pub const BODY_US_CONGRESS: &str = "us-congress";

/// Stable identity of a measure in any jurisdiction (ADR-0023 §1). The
/// legislature's own identifier is the truth; Daylight never renames it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MeasureId {
    /// The place the measure belongs to.
    pub division: DivisionId,
    /// The body that handles it, as a short stable slug
    /// (`us-congress`, `uk-parliament`, `oakland-city-council`).
    pub body: String,
    /// The session as the body names it (`119`, `2024-25`, `2026`).
    pub session: String,
    /// The body's own identifier, verbatim (`HR 1`, `Bill 12`, `26-0117`).
    pub local_id: String,
}

impl MeasureId {
    /// Construct, checking that no part is empty or has control
    /// characters. Text is kept verbatim (trimmed).
    pub fn new(
        division: DivisionId,
        body: &str,
        session: &str,
        local_id: &str,
    ) -> Result<Self, IdError> {
        fn part(s: &str, name: &'static str) -> Result<String, IdError> {
            let t = s.trim();
            if t.is_empty() || t.chars().any(char::is_control) {
                return Err(IdError::Part(name));
            }
            Ok(t.to_string())
        }
        Ok(Self {
            division,
            body: part(body, "body")?,
            session: part(session, "session")?,
            local_id: part(local_id, "local_id")?,
        })
    }

    /// The US Congress bill this measure is, if it is one.
    pub fn as_us_congress(&self) -> Option<BillId> {
        if self.body != BODY_US_CONGRESS || self.division != DivisionId::us() {
            return None;
        }
        let congress = self.session.parse::<u16>().ok()?;
        let (ty, num) = self.local_id.split_once(' ')?;
        Some(BillId::new(
            congress,
            BillType::parse(ty)?,
            num.parse().ok()?,
        ))
    }

    /// The reader's route tail: the four parts percent-encoded and
    /// joined by `/` (`ocd-division%2Fcountry%3Aus/us-congress/119/HR%201`).
    /// Reversed by [`MeasureId::from_route`].
    pub fn route(&self) -> String {
        [
            self.division.as_str(),
            &self.body,
            &self.session,
            &self.local_id,
        ]
        .iter()
        .map(|p| percent_encode(p))
        .collect::<Vec<_>>()
        .join("/")
    }

    /// Parse a [`MeasureId::route`] tail.
    pub fn from_route(route: &str) -> Result<Self, IdError> {
        let bad = || IdError::Route(route.to_string());
        let parts: Vec<String> = route
            .trim_matches('/')
            .split('/')
            .map(|p| percent_decode(p).ok_or_else(bad))
            .collect::<Result<_, _>>()?;
        let [division, body, session, local_id] = parts.as_slice() else {
            return Err(bad());
        };
        Self::new(DivisionId::parse(division)?, body, session, local_id)
    }
}

impl From<BillId> for MeasureId {
    fn from(id: BillId) -> Self {
        Self {
            division: DivisionId::us(),
            body: BODY_US_CONGRESS.to_string(),
            session: id.congress.to_string(),
            local_id: format!(
                "{} {}",
                id.bill_type.as_path().to_ascii_uppercase(),
                id.number
            ),
        }
    }
}

impl fmt::Display for MeasureId {
    /// `H.R. 1 (119th)` for a US Congress bill; otherwise the body's own
    /// id and session, `Bill 12 (2024-25)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.as_us_congress() {
            Some(b) => b.fmt(f),
            None => write!(f, "{} ({})", self.local_id, self.session),
        }
    }
}

/// The small normalised stage kind (ADR-0023 §3). Used for alerts and
/// sorting only; the verbatim stage label is what a reader sees.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum StageKind {
    /// Introduced or first read.
    Introduced,
    /// Referred to, heard or reported by a committee.
    Committee,
    /// Amended, or an amendment offered.
    Amended,
    /// Passed one body (chamber, council, house).
    PassedBody,
    /// Failed in one body.
    FailedBody,
    /// Became law, was signed, assented to or adopted finally.
    Enacted,
    /// Vetoed.
    Vetoed,
    /// Withdrawn by its sponsor or the body.
    Withdrawn,
    /// Anything else.
    Other,
}

/// Scheme name for the Biographical Directory of the US Congress id.
pub const PERSON_SCHEME_BIOGUIDE: &str = "bioguide";

/// A public figure's ids, keyed by the source's own scheme
/// (`bioguide`, `uk_parliament`, `wikidata`, …). Daylight never invents
/// an id for a public figure (ADR-0023 §4).
pub type PersonIds = BTreeMap<String, String>;

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn division_grammar() {
        let d = DivisionId::parse("ocd-division/country:US/state:TX/cd:19").unwrap();
        assert_eq!(d.as_str(), "ocd-division/country:us/state:tx/cd:19");
        assert_eq!(d.country(), "us");
        assert_eq!(d.us_state_district(), Some(("TX".into(), Some(19))));
        assert!(d.is_within(&DivisionId::parse("ocd-division/country:us/state:tx").unwrap()));
        assert!(d.is_within(&DivisionId::us()));
        assert!(!DivisionId::parse("ocd-division/country:us/state:txx")
            .unwrap()
            .is_within(&DivisionId::parse("ocd-division/country:us/state:tx").unwrap()));
        for bad in [
            "",
            "country:us",
            "ocd-division/country:usa",
            "ocd-division/country:us/",
            "ocd-division/country:us/state",
            "ocd-division/country:us/sta te:tx",
            "ocd-division/country:us/state:t x",
        ] {
            assert!(DivisionId::parse(bad).is_err(), "{bad:?}");
        }
        let gb = DivisionId::parse("ocd-division/country:gb/daylight_ward:abc-1").unwrap();
        assert!(gb.is_daylight_namespaced());
        assert_eq!(gb.us_state_district(), None);
    }

    #[test]
    fn division_serde_validates() {
        let d: DivisionId = serde_json::from_str("\"ocd-division/country:gb\"").unwrap();
        assert_eq!(
            serde_json::to_string(&d).unwrap(),
            "\"ocd-division/country:gb\""
        );
        assert!(serde_json::from_str::<DivisionId>("\"gb\"").is_err());
    }

    #[test]
    fn us_bill_round_trips() {
        let b = BillId::new(119, BillType::Hjres, 7);
        let m = MeasureId::from(b);
        assert_eq!(m.local_id, "HJRES 7");
        assert_eq!(m.as_us_congress(), Some(b));
        assert_eq!(m.to_string(), "H.J.Res. 7 (119th)");
        assert_eq!(
            MeasureId::from(BillId::new(119, BillType::Hr, 1)).route(),
            "ocd-division%2Fcountry%3Aus/us-congress/119/HR%201"
        );
    }

    #[test]
    fn any_jurisdiction_routes() {
        let m = MeasureId::new(
            DivisionId::parse("ocd-division/country:us/state:ca/place:oakland").unwrap(),
            "oakland-city-council",
            "2026",
            "26-0117",
        )
        .unwrap();
        assert_eq!(m.as_us_congress(), None);
        assert_eq!(m.to_string(), "26-0117 (2026)");
        assert_eq!(MeasureId::from_route(&m.route()).unwrap(), m);

        let de = MeasureId::new(
            DivisionId::parse("ocd-division/country:de").unwrap(),
            "bundestag",
            "21",
            "Drucksache 21/1234 – Größe",
        )
        .unwrap();
        assert_eq!(MeasureId::from_route(&de.route()).unwrap(), de);

        assert!(MeasureId::from_route("a/b/c").is_err());
        assert!(MeasureId::from_route("ocd-division%2Fcountry%3Aus/x/1/%ZZ").is_err());
        assert!(MeasureId::new(DivisionId::us(), " ", "1", "x").is_err());
    }
}
