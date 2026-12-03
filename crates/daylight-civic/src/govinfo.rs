//! The govinfo.gov adapter for US Congress bills (ADR-0025). Parsing
//! only; the reader's core does the fetching.
//!
//! Three keyless sources, all on `www.govinfo.gov`:
//!
//! - [`BATCH_FEED_URL`]: an RSS feed of bill-status batches, each naming
//!   the `BILLSTATUS-*.xml` files that changed ([`parse_batch_feed`]).
//! - `bulkdata/BILLSTATUS/…/BILLSTATUS-<id>.xml`: one bill in full
//!   (sponsors, actions, amendments, text versions), parsed by
//!   [`parse_bill_status`] into the same [`BillRecord`] the Congress.gov
//!   adapter makes.
//! - `content/pkg/BILLS-<id><code>/html/BILLS-<id><code>.htm`: the text of
//!   one version, the same `<pre>` text Congress.gov serves, reduced by
//!   [`crate::congress::html_to_text`].
//!
//! Every URL the reader fetches must pass [`is_official_url`]: HTTPS, an
//! exact host from [`OFFICIAL_HOSTS`], no credentials, no port.

use roxmltree::{Document, Node};

use crate::bill::{AmendmentRef, BillAction, BillId, BillRecord, BillType, Sponsor};
use crate::congress::{
    amendment_page_url, bill_page_url, chamber_from_action_code, chamber_from_str, classify_action,
    committee_from_text, parse_date, parse_datetime, stage_rank, version_code_from_url, ParseError,
    Result, TextVersionRef,
};
use crate::millis_of_rfc3339;
use daylight_protocol::UnixMillis;

/// The hosts the reader may fetch civic records from (ADR-0025). Exact
/// names; a new adapter adds its hosts through a new ADR.
pub const OFFICIAL_HOSTS: &[&str] = &["www.govinfo.gov", "clerk.house.gov"];

/// The bill-status batch feed.
pub const BATCH_FEED_URL: &str = "https://www.govinfo.gov/rss/billstatus-batch.xml";

const STATUS_PREFIX: &str = "https://www.govinfo.gov/bulkdata/BILLSTATUS/";

/// HTTPS on an exact [`OFFICIAL_HOSTS`] host, with no credentials or
/// port. Anything else is refused, redirects included.
pub fn is_official_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.contains('@') && !host.contains(':') && OFFICIAL_HOSTS.contains(&host)
}

/// One batch of changed bill-status files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusBatch {
    /// When govinfo says the batch was complete.
    pub published: UnixMillis,
    /// `BILLSTATUS-*.xml` URLs, in feed order.
    pub urls: Vec<String>,
}

/// Parse the batch feed, newest batch first. Only bill-status URLs on
/// govinfo are kept; empty links (the feed has some) are dropped.
pub fn parse_batch_feed(xml: &str) -> Result<Vec<StatusBatch>> {
    let doc = Document::parse(xml).map_err(|e| ParseError::Xml(e.to_string()))?;
    let mut out = Vec::new();
    for item in doc.descendants().filter(|n| n.has_tag_name("item")) {
        let guid = child_text(item, "guid").unwrap_or_default();
        let published = guid
            .strip_prefix("BILLSTATUS-")
            .and_then(millis_of_rfc3339)
            .ok_or_else(|| ParseError::BadDate(guid.clone()))?;
        let description = child_text(item, "description").unwrap_or_default();
        let mut urls: Vec<String> = Vec::new();
        for part in description.split(STATUS_PREFIX).skip(1) {
            let tail: String = part
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '.' | '_'))
                .collect();
            let Some(end) = tail.find(".xml") else {
                continue;
            };
            let url = format!("{STATUS_PREFIX}{}", &tail[..end + 4]);
            if !urls.contains(&url) {
                urls.push(url);
            }
        }
        out.push(StatusBatch { published, urls });
    }
    out.sort_by_key(|b| std::cmp::Reverse(b.published));
    Ok(out)
}

/// The bill-status URLs to fetch: from batches newer than `since`,
/// newest batch first, each URL once, at most `limit`.
pub fn recent_status_urls(
    batches: &[StatusBatch],
    since: Option<UnixMillis>,
    limit: usize,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for b in batches {
        if since.is_some_and(|s| b.published <= s) {
            continue;
        }
        for u in &b.urls {
            if out.len() >= limit {
                return out;
            }
            if is_official_url(u) && !out.contains(u) {
                out.push(u.clone());
            }
        }
    }
    out
}

/// `…/xml/BILLS-119hr26ih.xml` → `…/html/BILLS-119hr26ih.htm`, the
/// plain-text form. `None` for anything that is not a govinfo bill text.
pub fn text_url_from_xml(xml_url: &str) -> Option<String> {
    let rest = xml_url.strip_prefix("https://www.govinfo.gov/content/pkg/")?;
    let (pkg, file) = rest.split_once("/xml/")?;
    let stem = file.strip_suffix(".xml")?;
    if !pkg.starts_with("BILLS-") || stem != pkg {
        return None;
    }
    Some(format!(
        "https://www.govinfo.gov/content/pkg/{pkg}/html/{stem}.htm"
    ))
}

/// `…/xml/BILLS-119hr26ih.xml` → `…/pdf/BILLS-119hr26ih.pdf`, the
/// version GPO signs.
pub fn pdf_url_from_xml(xml_url: &str) -> Option<String> {
    text_url_from_xml(xml_url).map(|u| {
        u.replacen("/html/", "/pdf/", 1)
            .strip_suffix(".htm")
            .map(|s| format!("{s}.pdf"))
            .unwrap_or(u)
    })
}

fn child<'a, 'i>(n: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| c.has_tag_name(name))
}

fn child_text(n: Node, name: &str) -> Option<String> {
    child(n, name)
        .and_then(|c| c.text())
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
}

fn items<'a, 'i>(n: Node<'a, 'i>, list: &str) -> Vec<Node<'a, 'i>> {
    child(n, list)
        .map(|l| l.children().filter(|c| c.has_tag_name("item")).collect())
        .unwrap_or_default()
}

fn sponsor(n: Node) -> Option<Sponsor> {
    let bioguide = child_text(n, "bioguideId")?;
    let name = child_text(n, "fullName")?;
    let district = child_text(n, "district").and_then(|d| d.parse().ok());
    Some(Sponsor::us_congress(
        &bioguide,
        &name,
        &child_text(n, "party").unwrap_or_default(),
        &child_text(n, "state").unwrap_or_default(),
        district,
    ))
}

/// Parse one `BILLSTATUS-*.xml` into a record (no texts yet) and its
/// text versions, oldest stage first. The caller fetches each version's
/// text from [`TextVersionRef::formatted_text_url`].
pub fn parse_bill_status(
    xml: &str,
    fetched_at: UnixMillis,
) -> Result<(BillRecord, Vec<TextVersionRef>)> {
    let doc = Document::parse(xml).map_err(|e| ParseError::Xml(e.to_string()))?;
    let bill = doc
        .descendants()
        .find(|n| n.has_tag_name("bill"))
        .ok_or_else(|| ParseError::Xml("no <bill>".into()))?;
    let type_s = child_text(bill, "type").unwrap_or_default();
    let bill_type =
        BillType::parse(&type_s).ok_or_else(|| ParseError::UnknownBillType(type_s.clone()))?;
    let number_s = child_text(bill, "number").unwrap_or_default();
    let number: u32 = number_s
        .parse()
        .map_err(|_| ParseError::BadNumber(number_s.clone()))?;
    let congress_s = child_text(bill, "congress").unwrap_or_default();
    let congress: u16 = congress_s
        .parse()
        .map_err(|_| ParseError::BadNumber(congress_s.clone()))?;
    let id = BillId::new(congress, bill_type, number);
    let page = bill_page_url(&id);

    let introduced_on = match child_text(bill, "introducedDate") {
        Some(d) => Some(parse_date(&d)?),
        None => None,
    };
    let mut sponsors = items(bill, "sponsors").into_iter().filter_map(sponsor);
    let sponsor_first = sponsors.next();
    let mut cosponsors: Vec<Sponsor> = sponsors.collect();
    cosponsors.extend(items(bill, "cosponsors").into_iter().filter_map(sponsor));

    let mut actions: Vec<BillAction> = Vec::new();
    for a in items(bill, "actions") {
        let Some(text) = child_text(a, "text") else {
            continue;
        };
        let date = parse_date(&child_text(a, "actionDate").unwrap_or_default())?;
        let code = child_text(a, "actionCode");
        let kind = classify_action(&text, code.as_deref(), child_text(a, "type").as_deref());
        let committee = items(a, "committees")
            .first()
            .and_then(|c| child_text(*c, "name"))
            .or_else(|| committee_from_text(&text));
        let vote = child(a, "recordedVotes").and_then(|v| child(v, "recordedVote"));
        let chamber = vote
            .and_then(|v| child_text(v, "chamber"))
            .as_deref()
            .and_then(chamber_from_str)
            .or_else(|| {
                child(a, "sourceSystem")
                    .and_then(|s| child_text(s, "name"))
                    .as_deref()
                    .and_then(chamber_from_str)
            })
            .or_else(|| chamber_from_action_code(code.as_deref()));
        let source_url = vote
            .and_then(|v| child_text(v, "url"))
            .unwrap_or_else(|| format!("{page}/all-actions"));
        let action = BillAction {
            date,
            kind,
            text,
            committee,
            chamber: chamber.map(|c| c.label().to_string()),
            action_code: code,
            source_url,
        };
        if !actions
            .iter()
            .any(|x| x.date == action.date && x.text == action.text)
        {
            actions.push(action);
        }
    }
    // The file lists newest first; reverse, then a stable sort by date
    // keeps same-day events in the order they happened.
    actions.reverse();
    actions.sort_by_key(|a| a.date);

    let mut amendments = Vec::new();
    if let Some(list) = child(bill, "amendments") {
        for am in list.children().filter(|c| c.has_tag_name("amendment")) {
            let (Some(am_type), Some(am_number)) =
                (child_text(am, "type"), child_text(am, "number"))
            else {
                continue;
            };
            let am_congress = child_text(am, "congress")
                .and_then(|c| c.parse().ok())
                .unwrap_or(congress);
            let latest = child(am, "latestAction");
            amendments.push(AmendmentRef {
                source_url: amendment_page_url(am_congress, &am_type, &am_number),
                congress: am_congress,
                amendment_type: am_type,
                number: am_number,
                purpose: child_text(am, "purpose"),
                description: child_text(am, "description"),
                latest_action_date: match latest.and_then(|l| child_text(l, "actionDate")) {
                    Some(d) => Some(parse_date(&d)?),
                    None => None,
                },
                latest_action_text: latest.and_then(|l| child_text(l, "text")),
            });
        }
    }
    amendments.sort_by_key(|a| a.latest_action_date);

    let mut versions: Vec<(usize, TextVersionRef)> = Vec::new();
    for (i, v) in items(bill, "textVersions").into_iter().enumerate() {
        let Some(label) = child_text(v, "type") else {
            continue;
        };
        let date = match child_text(v, "date") {
            Some(d) => Some(parse_datetime(&d)?),
            None => None,
        };
        let xml_url = child(v, "formats")
            .into_iter()
            .flat_map(|f| f.descendants())
            .find(|n| n.has_tag_name("url"))
            .and_then(|n| n.text())
            .map(|t| t.trim().to_string());
        let formatted_text_url = xml_url.as_deref().and_then(text_url_from_xml);
        let pdf_url = xml_url.as_deref().and_then(pdf_url_from_xml);
        let code = xml_url.as_deref().and_then(version_code_from_url);
        versions.push((
            i,
            TextVersionRef {
                label,
                date,
                code,
                formatted_text_url,
                pdf_url,
                xml_url,
            },
        ));
    }
    // Newest first in the file; order by stage, then date, then reversed
    // file position, as the Congress.gov adapter does.
    versions.sort_by_key(|(i, r)| (stage_rank(r.code.as_deref()), r.date, usize::MAX - *i));

    let record = BillRecord {
        source_url: page,
        id: id.into(),
        title: child_text(bill, "title").unwrap_or_default(),
        sponsor: sponsor_first,
        cosponsors,
        policy_area: child(bill, "policyArea").and_then(|p| child_text(p, "name")),
        introduced_on,
        actions,
        versions: vec![],
        amendments,
        primary_sources: vec![],
        breakdowns: vec![],
        fetched_at,
    };
    Ok((record, versions.into_iter().map(|(_, r)| r).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bill::ActionKind;

    const FX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/");

    fn fx(name: &str) -> String {
        std::fs::read_to_string(format!("{FX}{name}")).unwrap()
    }

    #[test]
    fn official_urls_only() {
        assert!(is_official_url(BATCH_FEED_URL));
        assert!(is_official_url(
            "https://clerk.house.gov/evs/2025/roll035.xml"
        ));
        for bad in [
            "http://www.govinfo.gov/rss/billstatus-batch.xml",
            "https://govinfo.gov/x",
            "https://www.govinfo.gov.evil.example/x",
            "https://user@www.govinfo.gov/x",
            "https://www.govinfo.gov:8443/x",
            "https://api.congress.gov/v3/bill",
        ] {
            assert!(!is_official_url(bad), "{bad}");
        }
    }

    #[test]
    fn batch_feed_newest_first_and_limited() {
        let batches = parse_batch_feed(&fx("govinfo_billstatus_batch_trimmed.xml")).unwrap();
        assert_eq!(batches.len(), 4);
        assert!(batches.windows(2).all(|w| w[0].published >= w[1].published));
        let oldest = batches.last().unwrap();
        assert!(oldest
            .urls
            .contains(&format!("{STATUS_PREFIX}119/hr/BILLSTATUS-119hr26.xml")));
        assert!(batches
            .iter()
            .all(|b| b.urls.iter().all(|u| is_official_url(u))));

        let all = recent_status_urls(&batches, None, 1000);
        let mut dedup = all.clone();
        dedup.dedup();
        assert_eq!(all.len(), dedup.len());
        assert_eq!(recent_status_urls(&batches, None, 2).len(), 2);
        // Nothing newer than the newest batch.
        assert!(recent_status_urls(&batches, Some(batches[0].published), 1000).is_empty());
    }

    #[test]
    fn bill_status_parses_into_a_record() {
        let (r, versions) = parse_bill_status(&fx("govinfo_billstatus_119_hr26.xml"), 1).unwrap();
        assert_eq!(r.id.to_string(), "H.R. 26 (119th)");
        assert_eq!(r.title, "Protecting American Energy Production Act");
        assert_eq!(r.sponsor.as_ref().unwrap().bioguide_id(), Some("P000048"));
        assert!(!r.cosponsors.is_empty());
        assert!(r.actions.windows(2).all(|w| w[0].date <= w[1].date));
        let passed = r
            .actions
            .iter()
            .find(|a| a.kind == ActionKind::PassedChamber)
            .expect("passed the House");
        assert_eq!(
            passed.source_url,
            "https://clerk.house.gov/evs/2025/roll035.xml"
        );
        assert_eq!(passed.chamber.as_deref(), Some("House"));

        let codes: Vec<_> = versions
            .iter()
            .map(|v| v.code.as_deref().unwrap())
            .collect();
        assert_eq!(codes, ["ih", "eh", "rfs"], "stage order");
        assert_eq!(
            versions[0].formatted_text_url.as_deref(),
            Some("https://www.govinfo.gov/content/pkg/BILLS-119hr26ih/html/BILLS-119hr26ih.htm")
        );
        assert!(versions
            .iter()
            .all(|v| is_official_url(v.formatted_text_url.as_deref().unwrap())));
        assert_eq!(
            versions[0].pdf_url.as_deref(),
            Some("https://www.govinfo.gov/content/pkg/BILLS-119hr26ih/pdf/BILLS-119hr26ih.pdf")
        );

        // The text is the same `<pre>` form the Congress.gov adapter reads.
        let text = crate::congress::html_to_text(&fx("govinfo_BILLS-119hr26ih.htm"));
        assert!(text.contains("H. R. 26"));
    }

    #[test]
    fn garbage_is_an_error_not_a_panic() {
        assert!(parse_bill_status("not xml", 1).is_err());
        assert!(parse_bill_status("<billStatus/>", 1).is_err());
        assert!(parse_batch_feed("<rss><item><guid>nope</guid></item></rss>").is_err());
        assert_eq!(text_url_from_xml("https://example.com/x.xml"), None);
    }
}
