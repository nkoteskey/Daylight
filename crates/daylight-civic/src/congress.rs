//! Congress.gov API v3 — endpoint builders and response parsers.
//!
//! **No HTTP here.** The crate parses what the API returns; the CLI /
//! agent layer fetches it. That keeps the single open-web call site
//! auditable against the verifier's four-word-addressing invariant
//! (Congress.gov is an external primary source, in the same category as
//! `CitationTarget::ExternalUrl`).
//!
//! Shapes follow <https://api.congress.gov/> (`/bill/{congress}/{type}/{number}`,
//! `/actions`, `/cosponsors`, `/text`). Unknown fields are ignored so
//! upstream additions never break parsing.

use chrono::NaiveDate;
use daylight_protocol::UnixMillis;
use serde::Deserialize;
use thiserror::Error;

use crate::{millis_of_date, millis_of_rfc3339};

use crate::bill::{
    ActionKind, AmendmentRef, BillAction, BillId, BillRecord, BillType, Chamber, Sponsor,
};

/// Base URL of the public API. Callers append [`Endpoints`] paths and
/// their own `api_key` query parameter (never stored in a record).
pub const API_BASE: &str = "https://api.congress.gov/v3";

/// Public bill page on congress.gov — the human-checkable source URL
/// recorded on actions that carry no more specific link.
pub fn bill_page_url(id: &BillId) -> String {
    let chamber = match id.bill_type {
        BillType::Hr => "house-bill",
        BillType::S => "senate-bill",
        BillType::Hjres => "house-joint-resolution",
        BillType::Sjres => "senate-joint-resolution",
        BillType::Hconres => "house-concurrent-resolution",
        BillType::Sconres => "senate-concurrent-resolution",
        BillType::Hres => "house-resolution",
        BillType::Sres => "senate-resolution",
    };
    format!(
        "https://www.congress.gov/bill/{}-congress/{}/{}",
        ordinal_slug(id.congress),
        chamber,
        id.number
    )
}

fn ordinal_slug(n: u16) -> String {
    let suffix = match (n % 10, n % 100) {
        (1, 11) | (2, 12) | (3, 13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// The API URLs for one bill (without `api_key`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Endpoints {
    pub detail: String,
    pub actions: String,
    pub cosponsors: String,
    pub text: String,
    pub amendments: String,
}

/// The bill list, most recently updated first (`/bill` or
/// `/bill/{congress}`), one page of `limit` (at most 250) from `offset`.
/// Congress.gov sorts by update date; [`newest_by_latest_action`] then
/// orders by the latest official action, which is what "newest" means
/// for the reader (owner, 2026-11-07).
pub fn recent_bills_url(congress: Option<u16>, limit: u16, offset: u32) -> String {
    let path = match congress {
        Some(c) => format!("{API_BASE}/bill/{c}"),
        None => format!("{API_BASE}/bill"),
    };
    format!(
        "{path}?format=json&sort=updateDate+desc&limit={}&offset={offset}",
        limit.clamp(1, 250)
    )
}

/// One row of the bill list: enough to decide whether to re-fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BillListItem {
    /// The bill.
    pub id: BillId,
    /// Title as listed.
    pub title: String,
    /// Date of the latest official action, when listed.
    pub latest_action_date: Option<NaiveDate>,
    /// Verbatim latest action text, when listed.
    pub latest_action_text: Option<String>,
    /// Congress.gov's own update stamp, verbatim, when listed.
    pub update_date: Option<String>,
}

/// Order a bill list newest first by latest official action (then by
/// update stamp, then by id, so the order is stable). Rows without an
/// action date go last.
pub fn newest_by_latest_action(items: &mut [BillListItem]) {
    items.sort_by(|a, b| {
        b.latest_action_date
            .cmp(&a.latest_action_date)
            .then_with(|| b.update_date.cmp(&a.update_date))
            .then_with(|| a.id.api_path().cmp(&b.id.api_path()))
    });
}

impl Endpoints {
    /// The five endpoints for `id`.
    pub fn for_bill(id: &BillId) -> Self {
        let p = id.api_path();
        Self {
            detail: format!("{API_BASE}/bill/{p}?format=json"),
            actions: format!("{API_BASE}/bill/{p}/actions?format=json&limit=250"),
            cosponsors: format!("{API_BASE}/bill/{p}/cosponsors?format=json&limit=250"),
            text: format!("{API_BASE}/bill/{p}/text?format=json"),
            amendments: format!("{API_BASE}/bill/{p}/amendments?format=json&limit=250"),
        }
    }
}

#[derive(Debug, Error)]
#[allow(missing_docs)]
pub enum ParseError {
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("api error {code}: {message}")]
    Api { code: String, message: String },
    #[error("unknown bill type {0:?}")]
    UnknownBillType(String),
    #[error("bill number {0:?} is not an integer")]
    BadNumber(String),
    #[error("bad date {0:?}")]
    BadDate(String),
    /// Not well-formed XML, or not the expected document.
    #[error("xml: {0}")]
    Xml(String),
}

/// Result alias.
pub type Result<T> = std::result::Result<T, ParseError>;

// ---------------------------------------------------------------- wire shapes

#[derive(Deserialize)]
struct ApiErrorEnvelope {
    error: ApiError,
}
#[derive(Deserialize)]
struct ApiError {
    code: String,
    message: String,
}

fn check_api_error(json: &str) -> Result<()> {
    if let Ok(e) = serde_json::from_str::<ApiErrorEnvelope>(json) {
        return Err(ParseError::Api {
            code: e.error.code,
            message: e.error.message,
        });
    }
    Ok(())
}

#[derive(Deserialize)]
struct DetailEnvelope {
    bill: DetailBill,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DetailBill {
    congress: u16,
    #[serde(rename = "type")]
    bill_type: String,
    number: String,
    title: String,
    #[serde(default)]
    introduced_date: Option<String>,
    #[serde(default)]
    policy_area: Option<PolicyArea>,
    #[serde(default)]
    sponsors: Vec<WireSponsor>,
}

#[derive(Deserialize)]
struct PolicyArea {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireSponsor {
    bioguide_id: String,
    full_name: String,
    #[serde(default)]
    party: Option<String>,
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    district: Option<u8>,
}

impl From<WireSponsor> for Sponsor {
    fn from(w: WireSponsor) -> Self {
        Sponsor::us_congress(
            &w.bioguide_id,
            &w.full_name,
            w.party.as_deref().unwrap_or_default(),
            w.state.as_deref().unwrap_or_default(),
            w.district,
        )
    }
}

#[derive(Deserialize)]
struct CosponsorsEnvelope {
    #[serde(default)]
    cosponsors: Vec<WireSponsor>,
}

#[derive(Deserialize)]
struct ActionsEnvelope {
    #[serde(default)]
    actions: Vec<WireAction>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireAction {
    action_date: String,
    text: String,
    #[serde(default)]
    action_code: Option<String>,
    #[serde(rename = "type", default)]
    action_type: Option<String>,
    #[serde(default)]
    committees: Vec<WireCommittee>,
    #[serde(default)]
    recorded_votes: Vec<WireRecordedVote>,
    #[serde(default)]
    source_system: Option<WireSourceSystem>,
}

#[derive(Deserialize)]
struct WireCommittee {
    name: String,
}

#[derive(Deserialize)]
struct WireRecordedVote {
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    chamber: Option<String>,
}

#[derive(Deserialize)]
struct WireSourceSystem {
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TextEnvelope {
    #[serde(default)]
    text_versions: Vec<WireTextVersion>,
}

#[derive(Deserialize)]
struct WireTextVersion {
    #[serde(default)]
    date: Option<String>,
    #[serde(rename = "type")]
    label: String,
    #[serde(default)]
    formats: Vec<WireFormat>,
}

#[derive(Deserialize)]
struct WireFormat {
    #[serde(rename = "type")]
    kind: String,
    url: String,
}

#[derive(Deserialize)]
struct ListEnvelope {
    #[serde(default)]
    bills: Vec<ListBill>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListBill {
    congress: u16,
    #[serde(rename = "type")]
    bill_type: String,
    number: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    latest_action: Option<ListAction>,
    #[serde(default)]
    update_date: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListAction {
    #[serde(default)]
    action_date: Option<String>,
    #[serde(default)]
    text: Option<String>,
}

// ---------------------------------------------------------------- parsers

/// Parse a `/bill` list page. Rows with a bill type this crate does not
/// know (none today) are skipped rather than failing the page.
pub fn parse_bill_list(json: &str) -> Result<Vec<BillListItem>> {
    check_api_error(json)?;
    let env: ListEnvelope = serde_json::from_str(json)?;
    let mut out = Vec::with_capacity(env.bills.len());
    for b in env.bills {
        let Some(bill_type) = BillType::parse(&b.bill_type) else {
            continue;
        };
        let number: u32 = b
            .number
            .trim()
            .parse()
            .map_err(|_| ParseError::BadNumber(b.number.clone()))?;
        let (date, text) = match b.latest_action {
            Some(a) => (a.action_date, a.text),
            None => (None, None),
        };
        out.push(BillListItem {
            id: BillId::new(b.congress, bill_type, number),
            title: b.title,
            latest_action_date: match date {
                Some(d) => Some(parse_date(&d)?),
                None => None,
            },
            latest_action_text: text,
            update_date: b.update_date,
        });
    }
    Ok(out)
}

/// Parse `/bill/{congress}/{type}/{number}` into a record skeleton
/// (no actions / versions yet — those come from their own endpoints).
pub fn parse_bill_detail(json: &str, fetched_at: UnixMillis) -> Result<BillRecord> {
    check_api_error(json)?;
    let env: DetailEnvelope = serde_json::from_str(json)?;
    let b = env.bill;
    let bill_type = BillType::parse(&b.bill_type)
        .ok_or_else(|| ParseError::UnknownBillType(b.bill_type.clone()))?;
    let number: u32 = b
        .number
        .trim()
        .parse()
        .map_err(|_| ParseError::BadNumber(b.number.clone()))?;
    let id = BillId::new(b.congress, bill_type, number);
    let introduced_on = match b.introduced_date {
        Some(d) => Some(parse_date(&d)?),
        None => None,
    };
    let mut sponsors = b.sponsors.into_iter().map(Sponsor::from);
    Ok(BillRecord {
        source_url: bill_page_url(&id),
        id: id.into(),
        title: b.title,
        sponsor: sponsors.next(),
        cosponsors: sponsors.collect(),
        policy_area: b.policy_area.map(|p| p.name),
        introduced_on,
        actions: vec![],
        versions: vec![],
        amendments: vec![],
        primary_sources: vec![],
        breakdowns: vec![],
        fetched_at,
    })
}

/// Parse `/cosponsors`.
pub fn parse_cosponsors(json: &str) -> Result<Vec<Sponsor>> {
    check_api_error(json)?;
    let env: CosponsorsEnvelope = serde_json::from_str(json)?;
    Ok(env.cosponsors.into_iter().map(Sponsor::from).collect())
}

/// Parse `/actions` into chronological (oldest-first), de-duplicated
/// actions. The API returns newest first and often lists the same
/// event twice (House floor feed + Library of Congress feed); one
/// `(date, text)` pair is kept.
pub fn parse_actions(id: &BillId, json: &str) -> Result<Vec<BillAction>> {
    check_api_error(json)?;
    let env: ActionsEnvelope = serde_json::from_str(json)?;
    let page = bill_page_url(id);
    let mut out: Vec<BillAction> = Vec::with_capacity(env.actions.len());
    for a in env.actions {
        let date = parse_date(&a.action_date)?;
        let kind = classify_action(&a.text, a.action_code.as_deref(), a.action_type.as_deref());
        let committee = a
            .committees
            .first()
            .map(|c| c.name.clone())
            .or_else(|| committee_from_text(&a.text));
        let chamber = a
            .recorded_votes
            .first()
            .and_then(|v| v.chamber.as_deref())
            .and_then(chamber_from_str)
            .or_else(|| {
                a.source_system
                    .as_ref()
                    .and_then(|s| s.name.as_deref())
                    .and_then(chamber_from_str)
            })
            .or_else(|| chamber_from_action_code(a.action_code.as_deref()));
        let source_url = a
            .recorded_votes
            .iter()
            .find_map(|v| v.url.clone())
            .unwrap_or_else(|| format!("{page}/all-actions"));
        let action = BillAction {
            date,
            kind,
            text: a.text,
            committee,
            chamber: chamber.map(|c| c.label().to_string()),
            action_code: a.action_code,
            source_url,
        };
        if !out
            .iter()
            .any(|x| x.date == action.date && x.text == action.text)
        {
            out.push(action);
        }
    }
    // API order is newest-first; keep insertion order within a day
    // (stable sort) after reversing so same-day events read forward.
    out.reverse();
    out.sort_by_key(|a| a.date);
    Ok(out)
}

/// A text version as listed by `/text` — links only; the text itself
/// is fetched separately and wrapped in [`crate::bill::BillVersion`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct TextVersionRef {
    pub label: String,
    pub date: Option<UnixMillis>,
    /// Derived from the URL (`BILLS-119hr1enr.htm` → `enr`).
    pub code: Option<String>,
    pub formatted_text_url: Option<String>,
    pub pdf_url: Option<String>,
    pub xml_url: Option<String>,
}

/// Parse `/text` into oldest-first version references.
pub fn parse_text_versions(json: &str) -> Result<Vec<TextVersionRef>> {
    check_api_error(json)?;
    let env: TextEnvelope = serde_json::from_str(json)?;
    let mut out = Vec::with_capacity(env.text_versions.len());
    for v in env.text_versions {
        let date = match v.date {
            Some(d) => Some(parse_datetime(&d)?),
            None => None,
        };
        let mut r = TextVersionRef {
            label: v.label,
            date,
            code: None,
            formatted_text_url: None,
            pdf_url: None,
            xml_url: None,
        };
        for f in v.formats {
            match f.kind.as_str() {
                "Formatted Text" => r.formatted_text_url = Some(f.url),
                "PDF" => r.pdf_url = Some(f.url),
                "Formatted XML" => r.xml_url = Some(f.url),
                _ => {}
            }
        }
        r.code = r
            .formatted_text_url
            .as_deref()
            .or(r.pdf_url.as_deref())
            .or(r.xml_url.as_deref())
            .and_then(version_code_from_url);
        out.push(r);
    }
    // The API lists versions in an order that is neither chronological
    // nor stage-ordered (an undated "Enrolled Bill" first, "Public Law"
    // last). Order by legislative stage, then date, then API position.
    out.reverse();
    let mut indexed: Vec<(usize, TextVersionRef)> = out.into_iter().enumerate().collect();
    indexed.sort_by_key(|(i, r)| (stage_rank(r.code.as_deref()), r.date, *i));
    Ok(indexed.into_iter().map(|(_, r)| r).collect())
}

/// Legislative stage of a version code, for ordering. Unknown codes
/// sort by date among the reported/engrossed stages.
pub fn stage_rank(code: Option<&str>) -> u8 {
    match code.map(|c| c.to_ascii_lowercase()).as_deref() {
        Some("ih") | Some("is") => 0,
        Some("rh") | Some("rs") | Some("rih") | Some("ris") => 1,
        Some("eh") | Some("es") => 2,
        Some("rfh") | Some("rfs") | Some("rdh") | Some("rds") => 3,
        Some("pch") | Some("pcs") => 4,
        Some("eah") | Some("eas") => 5,
        Some("enr") => 6,
        Some("pl") => 7,
        _ => 2,
    }
}

/// `…/BILLS-119hr1enr.htm` → `enr`; `…/BILLS-119hr1ih.htm` → `ih`.
pub fn version_code_from_url(url: &str) -> Option<String> {
    let file = url.rsplit('/').next()?;
    let stem = file.split('.').next()?;
    // Enacted text lives under `/plaws/` as `PLAW-119publ21`.
    if stem.starts_with("PLAW-") {
        return Some("pl".into());
    }
    let rest = stem.strip_prefix("BILLS-")?;
    // Strip leading congress digits, then the bill type letters, then
    // the number digits; what remains is the version code.
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let code: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    if code.is_empty() {
        None
    } else {
        Some(code)
    }
}

/// Reduce the Congress.gov `.htm` bill text (a `<pre>` block) to plain
/// text: tags stripped, common entities decoded, whitespace preserved.
pub fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    let mut chars = html.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if in_tag => {}
            '&' => {
                let mut ent = String::new();
                while let Some(&n) = chars.peek() {
                    chars.next();
                    if n == ';' {
                        break;
                    }
                    ent.push(n);
                    if ent.len() > 8 {
                        break;
                    }
                }
                out.push_str(match ent.as_str() {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "quot" => "\"",
                    "#39" | "apos" => "'",
                    "nbsp" => " ",
                    _ => "",
                });
            }
            _ => out.push(c),
        }
    }
    out
}

#[derive(Deserialize)]
struct AmendmentsEnvelope {
    #[serde(default)]
    amendments: Vec<WireAmendment>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireAmendment {
    congress: u16,
    number: String,
    #[serde(rename = "type")]
    amendment_type: String,
    #[serde(default)]
    purpose: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    latest_action: Option<WireLatestAction>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireLatestAction {
    #[serde(default)]
    action_date: Option<String>,
    #[serde(default)]
    text: Option<String>,
}

/// Public congress.gov page for an amendment.
pub fn amendment_page_url(congress: u16, amendment_type: &str, number: &str) -> String {
    let chamber = if amendment_type.to_ascii_uppercase().starts_with('S') {
        "senate-amendment"
    } else {
        "house-amendment"
    };
    format!(
        "https://www.congress.gov/amendment/{}-congress/{}/{}",
        ordinal_slug(congress),
        chamber,
        number
    )
}

/// Parse `/amendments` (oldest latest-action first).
pub fn parse_amendments(json: &str) -> Result<Vec<AmendmentRef>> {
    check_api_error(json)?;
    let env: AmendmentsEnvelope = serde_json::from_str(json)?;
    let mut out = Vec::with_capacity(env.amendments.len());
    for a in env.amendments {
        let (date, text) = match a.latest_action {
            Some(la) => (
                match la.action_date {
                    Some(d) => Some(parse_date(&d)?),
                    None => None,
                },
                la.text,
            ),
            None => (None, None),
        };
        out.push(AmendmentRef {
            source_url: amendment_page_url(a.congress, &a.amendment_type, &a.number),
            congress: a.congress,
            amendment_type: a.amendment_type,
            number: a.number,
            purpose: a.purpose,
            description: a.description,
            latest_action_date: date,
            latest_action_text: text,
        });
    }
    out.sort_by_key(|a| a.latest_action_date);
    Ok(out)
}

// ---------------------------------------------------------------- classify

/// Classify an official action from its text (primary) and code /
/// type (hints). Verbatim text is always kept beside the result.
pub fn classify_action(text: &str, code: Option<&str>, action_type: Option<&str>) -> ActionKind {
    let t = text.to_ascii_lowercase();
    let has = |s: &str| t.contains(s);

    if has("became public law") {
        return ActionKind::BecameLaw;
    }
    if has("vetoed") {
        return ActionKind::Vetoed;
    }
    if has("signed by president") {
        return ActionKind::Signed;
    }
    if has("presented to president") {
        return ActionKind::PresentedToPresident;
    }
    // A chamber agreeing to the other chamber's amendment (or a
    // conference report) is final passage in that chamber, not an
    // amendment event.
    if (has("agree to the senate amendment")
        || has("agree to the house amendment")
        || has("concur")
        || has("conference report"))
        && has("agreed to")
    {
        return ActionKind::PassedChamber;
    }
    if has("amendment") {
        if has("failed") || has("not agreed to") || has("rejected") {
            return ActionKind::AmendmentRejected;
        }
        if has("agreed to") || has("adopted") {
            return ActionKind::AmendmentAdopted;
        }
        if has("offered") || has("submitted") || has("proposed") || has("introduced") {
            return ActionKind::AmendmentOffered;
        }
    }
    if has("failed of passage") || (has("on passage") && has("failed")) || has("failed to pass") {
        return ActionKind::FailedChamber;
    }
    if has("passed") || has("passed/agreed to") || (has("on passage") && has("passed")) {
        return ActionKind::PassedChamber;
    }
    if has("cloture")
        || has("rule provides for consideration")
        || has("motion to proceed")
        || has("scheduled for")
    {
        return ActionKind::FloorVoteScheduled;
    }
    if has("placed on") && has("calendar") {
        return ActionKind::PlacedOnCalendar;
    }
    if has("reported by") || has("ordered to be reported") || has("committee reported") {
        return ActionKind::ReportedByCommittee;
    }
    if has("mark-up") || has("markup") {
        return ActionKind::CommitteeMarkup;
    }
    if has("hearing") {
        return ActionKind::CommitteeHearing;
    }
    if has("referred to") && has("committee") {
        return ActionKind::ReferredToCommittee;
    }
    if has("introduced in") {
        return ActionKind::Introduced;
    }
    match (code, action_type) {
        (Some("Intro-H") | Some("Intro-S") | Some("1000") | Some("10000"), _) => {
            ActionKind::Introduced
        }
        (Some("H11100") | Some("11000"), _) => ActionKind::ReferredToCommittee,
        (Some("H12100") | Some("H12200") | Some("14000"), _) => ActionKind::ReportedByCommittee,
        (Some("8000") | Some("17000"), _) => ActionKind::PassedChamber,
        (Some("28000"), _) => ActionKind::PresentedToPresident,
        (Some("36000"), _) => ActionKind::BecameLaw,
        (_, Some("IntroReferral")) if has("referred") => ActionKind::ReferredToCommittee,
        _ => ActionKind::Other,
    }
}

/// `Referred to the House Committee on Ways and Means.` →
/// `House Committee on Ways and Means`.
pub fn committee_from_text(text: &str) -> Option<String> {
    let idx = text.find("Committee on ")?;
    let start = text[..idx].rfind("the ").map(|i| i + 4).unwrap_or(idx);
    let tail = &text[start..];
    let end = tail.find(['.', ';', ',']).unwrap_or(tail.len());
    let name = tail[..end].trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

pub(crate) fn chamber_from_str(s: &str) -> Option<Chamber> {
    let l = s.to_ascii_lowercase();
    if l.contains("house") {
        Some(Chamber::House)
    } else if l.contains("senate") {
        Some(Chamber::Senate)
    } else {
        None
    }
}

pub(crate) fn chamber_from_action_code(code: Option<&str>) -> Option<Chamber> {
    match code?.chars().next()? {
        'H' => Some(Chamber::House),
        'S' => Some(Chamber::Senate),
        _ => None,
    }
}

pub(crate) fn parse_date(s: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").map_err(|_| ParseError::BadDate(s.to_string()))
}

pub(crate) fn parse_datetime(s: &str) -> Result<UnixMillis> {
    if let Some(ms) = millis_of_rfc3339(s) {
        return Ok(ms);
    }
    parse_date(s).map(millis_of_date)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints_follow_api_shape() {
        let e = Endpoints::for_bill(&BillId::new(119, BillType::Hr, 1));
        assert_eq!(
            e.detail,
            "https://api.congress.gov/v3/bill/119/hr/1?format=json"
        );
        assert!(e
            .actions
            .ends_with("/bill/119/hr/1/actions?format=json&limit=250"));
        assert_eq!(
            bill_page_url(&BillId::new(119, BillType::Hr, 1)),
            "https://www.congress.gov/bill/119th-congress/house-bill/1"
        );
    }

    #[test]
    fn api_error_envelope_surfaces() {
        let j = r#"{"error":{"code":"OVER_RATE_LIMIT","message":"slow down"}}"#;
        match parse_actions(&BillId::new(119, BillType::Hr, 1), j) {
            Err(ParseError::Api { code, .. }) => assert_eq!(code, "OVER_RATE_LIMIT"),
            other => panic!("expected Api error, got {other:?}"),
        }
    }

    #[test]
    fn classify_covers_the_early_warning_events() {
        use ActionKind::*;
        assert_eq!(
            classify_action(
                "Introduced in House",
                Some("Intro-H"),
                Some("IntroReferral")
            ),
            Introduced
        );
        assert_eq!(
            classify_action(
                "Referred to the House Committee on Ways and Means.",
                Some("H11100"),
                None
            ),
            ReferredToCommittee
        );
        assert_eq!(
            classify_action("Committee Hearings Held.", None, Some("Committee")),
            CommitteeHearing
        );
        assert_eq!(
            classify_action(
                "Committee Consideration and Mark-up Session Held.",
                None,
                None
            ),
            CommitteeMarkup
        );
        assert_eq!(
            classify_action(
                "Reported by the Committee on Ways and Means. H. Rept. 119-1.",
                Some("H12200"),
                None
            ),
            ReportedByCommittee
        );
        assert_eq!(
            classify_action(
                "Placed on the Union Calendar, Calendar No. 12.",
                None,
                Some("Calendars")
            ),
            PlacedOnCalendar
        );
        assert_eq!(
            classify_action(
                "Rule provides for consideration of H.R. 1.",
                None,
                Some("Floor")
            ),
            FloorVoteScheduled
        );
        assert_eq!(
            classify_action("Cloture motion on the motion to proceed filed.", None, None),
            FloorVoteScheduled
        );
        assert_eq!(
            classify_action("Amendment SA 123 proposed by Senator X.", None, None),
            AmendmentOffered
        );
        assert_eq!(
            classify_action(
                "S.Amdt.123 Amendment SA 123 agreed to in Senate by Voice Vote.",
                None,
                None
            ),
            AmendmentAdopted
        );
        assert_eq!(
            classify_action(
                "H.Amdt.5 On agreeing to the Smith amendment Failed by recorded vote.",
                None,
                None
            ),
            AmendmentRejected
        );
        assert_eq!(
            classify_action(
                "On passage Passed by the Yeas and Nays: 215 - 214.",
                Some("8000"),
                None
            ),
            PassedChamber
        );
        assert_eq!(
            classify_action(
                "Passed Senate with an amendment by Yea-Nay Vote. 51 - 50.",
                Some("17000"),
                None
            ),
            PassedChamber
        );
        assert_eq!(
            classify_action(
                "On passage Failed by the Yeas and Nays: 200 - 230.",
                None,
                None
            ),
            FailedChamber
        );
        assert_eq!(
            classify_action("Presented to President.", Some("28000"), None),
            PresentedToPresident
        );
        assert_eq!(classify_action("Signed by President.", None, None), Signed);
        assert_eq!(classify_action("Vetoed by President.", None, None), Vetoed);
        assert_eq!(
            classify_action("Became Public Law No: 119-21.", Some("36000"), None),
            BecameLaw
        );
        assert_eq!(
            classify_action(
                "Motion to reconsider laid on the table Agreed to without objection.",
                Some("H41931"),
                None
            ),
            Other
        );
        assert_eq!(classify_action("On motion that the House agree to the Senate amendment Agreed to by recorded vote: 218 - 214 (Roll no. 190).", Some("H41610"), None), PassedChamber);
        assert_eq!(
            classify_action(
                "Senate agreed to conference report by Yea-Nay Vote. 60 - 40.",
                None,
                None
            ),
            PassedChamber
        );
    }

    #[test]
    fn committee_name_extraction() {
        assert_eq!(
            committee_from_text("Referred to the House Committee on Ways and Means."),
            Some("House Committee on Ways and Means".into())
        );
        assert_eq!(
            committee_from_text("Referred to the Committee on Finance; ordered to be printed."),
            Some("Committee on Finance".into())
        );
        assert_eq!(committee_from_text("Signed by President."), None);
    }

    #[test]
    fn version_code_parsing() {
        assert_eq!(
            version_code_from_url("https://www.congress.gov/119/bills/hr1/BILLS-119hr1enr.htm"),
            Some("enr".into())
        );
        assert_eq!(
            version_code_from_url("https://www.congress.gov/119/bills/hr1/BILLS-119hr1ih.pdf"),
            Some("ih".into())
        );
        assert_eq!(
            version_code_from_url(
                "https://www.congress.gov/119/bills/sjres7/BILLS-119sjres7es.xml"
            ),
            Some("es".into())
        );
        assert_eq!(
            version_code_from_url("https://www.congress.gov/119/plaws/publ21/PLAW-119publ21.htm"),
            Some("pl".into())
        );
        assert_eq!(
            version_code_from_url("https://example.invalid/foo.htm"),
            None
        );
    }

    #[test]
    fn html_to_text_strips_tags_and_entities() {
        let html = "<html><body><pre>SEC. 1. &quot;Short&quot; title &amp; more.\n  (a) IN GENERAL.&mdash;x</pre></body></html>";
        assert_eq!(
            html_to_text(html),
            "SEC. 1. \"Short\" title & more.\n  (a) IN GENERAL.x"
        );
    }

    #[test]
    fn amendments_parse_with_public_page_urls() {
        let j = include_str!("../tests/fixtures/congress_amendments_handmade.json");
        let a = parse_amendments(j).unwrap();
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].number, "2359", "oldest latest-action first");
        assert_eq!(a[1].citation(), "S.Amdt. 2360");
        assert_eq!(
            a[1].source_url,
            "https://www.congress.gov/amendment/119th-congress/senate-amendment/2360"
        );
        assert_eq!(
            a[0].latest_action_date,
            Some(NaiveDate::from_ymd_opt(2025, 6, 30).unwrap())
        );
    }

    #[test]
    fn bill_list_parses_and_orders_by_latest_action() {
        let j = include_str!("../tests/fixtures/congress_bill_list_handmade.json");
        let mut items = parse_bill_list(j).unwrap();
        assert_eq!(items.len(), 3);
        newest_by_latest_action(&mut items);
        let order: Vec<String> = items.iter().map(|i| i.id.api_path()).collect();
        assert_eq!(order, ["119/s/5", "119/hr/1", "119/hres/9"]);
        assert_eq!(
            items[0].latest_action_text.as_deref(),
            Some("Read twice and referred to the Committee on Finance.")
        );
        assert_eq!(
            recent_bills_url(Some(119), 999, 0),
            format!("{API_BASE}/bill/119?format=json&sort=updateDate+desc&limit=250&offset=0")
        );
    }

    #[test]
    fn detail_parses_minimal_payload() {
        let j = r#"{"bill":{"congress":119,"type":"HR","number":"1","title":"One Big Beautiful Bill Act",
          "introducedDate":"2025-05-20","policyArea":{"name":"Economics and Public Finance"},
          "sponsors":[{"bioguideId":"A000375","fullName":"Rep. Arrington, Jodey C. [R-TX-19]","party":"R","state":"TX","district":19}],
          "latestAction":{"actionDate":"2025-07-04","text":"Became Public Law No: 119-21."}}}"#;
        let r = parse_bill_detail(j, 0).unwrap();
        assert_eq!(r.id, BillId::new(119, BillType::Hr, 1).into());
        assert_eq!(r.sponsor.as_ref().unwrap().bioguide_id(), Some("A000375"));
        assert_eq!(
            r.sponsor
                .as_ref()
                .unwrap()
                .seat
                .as_ref()
                .map(|d| d.as_str()),
            Some("ocd-division/country:us/state:tx/cd:19")
        );
        assert_eq!(
            r.policy_area.as_deref(),
            Some("Economics and Public Finance")
        );
        assert_eq!(
            r.introduced_on,
            Some(NaiveDate::from_ymd_opt(2025, 5, 20).unwrap())
        );
        assert_eq!(
            r.source_url,
            "https://www.congress.gov/bill/119th-congress/house-bill/1"
        );
    }
}
