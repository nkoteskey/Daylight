//! Civic measures fetched straight from official government hosts
//! (ADR-0025).
//!
//! [`AppCore::civic_refresh`] reads govinfo's bill-status batch feed,
//! fetches the bills that changed (newest batch first, at most
//! [`MAX_PER_REFRESH`]), fetches every text version it does not already
//! hold, and keeps each record through `daylight-storage` (ADR-0005).
//! Each text is hashed, and signed by this install's identity when one
//! exists, as "fetched from this URL". Every URL must pass
//! [`daylight_civic::is_official_url`], redirects included.
//!
//! The batch is the same whatever the reader cares about: opening a bill
//! reads what is already on the device, so the host learns that a
//! Daylight install checked for new bills, not which bill was opened.
//!
//! Each new version's official PDF is fetched too, and kept only when the
//! government's own signature on it verifies to a pinned root
//! ([`daylight_civic::official_pdf`]); the bill page then names the
//! signer.
//!
//! Alerts are worked out here, by comparing the record this device held
//! with the new one, and never leave the device.

use std::sync::Arc;

use async_trait::async_trait;
use daylight_civic::alerts::detect_alerts;
use daylight_civic::bill::{BillRecord, BillVersion};
use daylight_civic::congress::html_to_text;
use daylight_civic::delivery::fill_text;
use daylight_civic::govinfo::{
    parse_batch_feed, parse_bill_status, recent_status_urls, BATCH_FEED_URL,
};
use daylight_civic::official_pdf::{verify_pdf_signature, OfficialCopy, GPO_ROOTS};
use daylight_civic::sync::IndexRow;
use daylight_civic::{date_of, is_official_url};
use daylight_protocol::{ContentRef, UnixMillis};
use daylight_storage::fetch_verified;
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};
use crate::AppCore;

/// Bills fetched in one refresh, at most.
pub const MAX_PER_REFRESH: usize = 40;

/// Bills kept on the device; the oldest by latest action go first.
pub const MAX_HELD: usize = 250;

/// Alerts kept on the device, newest first.
pub const MAX_HELD_ALERTS: usize = 200;

/// A refresh on resume runs at most this often.
pub const REFRESH_EVERY_MS: UnixMillis = 60 * 60 * 1000;

/// On a bill's first arrival there is no earlier record to compare with,
/// so only events this many days back count as news.
pub const FIRST_SIGHT_DAYS: u64 = 7;

/// Largest response accepted from an official host.
pub const MAX_RESPONSE_BYTES: usize = 25 * 1024 * 1024;

/// One HTTPS GET against an official host. A trait so tests use
/// fixtures.
#[async_trait]
pub trait CivicSource: Send + Sync {
    /// The body at `url`. Implementations refuse non-official URLs.
    async fn get(&self, url: &str) -> Result<Vec<u8>>;
}

/// The real source: `reqwest` over HTTPS, refusing any URL or redirect
/// off [`daylight_civic::OFFICIAL_HOSTS`].
pub struct HttpSource {
    client: reqwest::Client,
}

impl HttpSource {
    /// A client with a 30 s timeout and an official-hosts-only redirect
    /// policy.
    pub fn new() -> Result<Self> {
        let policy = reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 || !is_official_url(attempt.url().as_str()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        });
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .redirect(policy)
            .user_agent("Daylight reader")
            .build()
            .map_err(|e| CoreError::Unsupported(format!("http client: {e}")))?;
        Ok(Self { client })
    }
}

#[async_trait]
impl CivicSource for HttpSource {
    async fn get(&self, url: &str) -> Result<Vec<u8>> {
        if !is_official_url(url) {
            return Err(CoreError::Invalid(format!(
                "{url} is not an official host Daylight reads from"
            )));
        }
        let resp = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|e| CoreError::Unsupported(format!("{url}: {e}")))?;
        if !resp.status().is_success() || !is_official_url(resp.url().as_str()) {
            return Err(CoreError::NotFound(format!(
                "{url}: the host answered {}",
                resp.status()
            )));
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| CoreError::Unsupported(format!("{url}: {e}")))?;
        if bytes.len() > MAX_RESPONSE_BYTES {
            return Err(CoreError::Invalid(format!("{url}: response too large")));
        }
        Ok(bytes.to_vec())
    }
}

/// The source a core starts with.
pub(crate) fn default_source() -> Arc<dyn CivicSource> {
    match HttpSource::new() {
        Ok(s) => Arc::new(s),
        Err(e) => Arc::new(Unavailable(e.to_string())),
    }
}

struct Unavailable(String);

#[async_trait]
impl CivicSource for Unavailable {
    async fn get(&self, _url: &str) -> Result<Vec<u8>> {
        Err(CoreError::Unsupported(self.0.clone()))
    }
}

/// A bill this device holds (`state.json`; the record is in the store).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HeldMeasure {
    /// The stored record, version texts stored apart.
    pub record: ContentRef,
    /// When this device fetched it.
    pub fetched_at: UnixMillis,
    /// What the list shows.
    pub row: IndexRow,
}

/// An alert worked out on this device, ready to show.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HeldAlert {
    /// The measure's route.
    pub route: String,
    /// `H.R. 1 (119th)`.
    pub citation: String,
    /// `referred_to_committee`, `text_changed`, …
    pub kind: String,
    /// The record's own words.
    pub line: String,
    /// `2025-05-20`.
    pub occurred_on: String,
    /// Where it can be checked.
    pub source_url: String,
    /// An early-stage event (committee, amendments, scheduling, text).
    pub early: bool,
}

/// One row of the Civic list.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MeasureRowView {
    /// Route for `/measure/<route>`.
    pub route: String,
    /// Open Civic Data division, for the place picker.
    pub division: String,
    /// `H.R. 1 (119th)`.
    pub citation: String,
    /// Official title.
    pub title: String,
    /// Latest official action date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_action_date: Option<String>,
    /// Latest official action, verbatim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_action_text: Option<String>,
    /// Official record URL.
    pub source_url: String,
    /// The date this device fetched it.
    pub fetched_on: String,
}

/// The Civic tab.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CivicListView {
    /// Newest official action first.
    pub rows: Vec<MeasureRowView>,
    /// Alerts worked out on this device, newest first.
    pub alerts: Vec<HeldAlert>,
    /// When this device last checked, `2026-11-08`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_on: Option<String>,
    /// Where the bills come from.
    pub source: String,
    /// The sample bill's route, always available.
    pub sample_route: String,
}

/// What a refresh did.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CivicRefreshView {
    /// Bills new or changed on this device.
    pub measures: usize,
    /// Plain-language problems, one per line.
    pub problems: Vec<String>,
}

fn sort_rows(rows: &mut [MeasureRowView]) {
    rows.sort_by(|a, b| {
        b.latest_action_date
            .cmp(&a.latest_action_date)
            .then_with(|| a.route.cmp(&b.route))
    });
}

/// The record minus everything that changes on every fetch.
fn same_content(a: &BillRecord, b: &BillRecord) -> bool {
    let strip = |r: &BillRecord| {
        let mut r = r.clone();
        r.fetched_at = 0;
        for v in &mut r.versions {
            v.text.clear();
            v.fetched_at = 0;
            v.content = None;
            v.publisher = None;
            v.signature = None;
        }
        r
    };
    strip(a) == strip(b)
}

impl AppCore {
    /// Replace the source (tests use fixtures).
    pub async fn set_civic_source(&self, source: Arc<dyn CivicSource>) {
        *self.inner.civic_source.write().await = source;
    }

    async fn civic_get_text(&self, source: &dyn CivicSource, url: &str) -> Result<String> {
        let bytes = source.get(url).await?;
        String::from_utf8(bytes)
            .map_err(|_| CoreError::Invalid(format!("{url}: the response is not UTF-8")))
    }

    /// Fetch the bills that changed since the last check. Reports, never
    /// fails on one bill; a bill that failed is retried next time.
    pub async fn civic_refresh(&self) -> Result<CivicRefreshView> {
        let source = self.inner.civic_source.read().await.clone();
        let mut out = CivicRefreshView::default();
        let feed = self.civic_get_text(&*source, BATCH_FEED_URL).await?;
        let batches = parse_batch_feed(&feed)
            .map_err(|e| CoreError::Invalid(format!("govinfo feed: {e}")))?;
        let (since, mut urls) = {
            let st = self.inner.state.read().await;
            (st.civic_feed_seen, st.civic_retry.clone())
        };
        for u in recent_status_urls(&batches, since, MAX_PER_REFRESH) {
            if !urls.contains(&u) {
                urls.push(u);
            }
        }
        urls.truncate(MAX_PER_REFRESH);

        let mut retry = Vec::new();
        for url in urls {
            match self.civic_fetch_one(&*source, &url).await {
                Ok(true) => out.measures += 1,
                Ok(false) => {}
                Err(e) => {
                    out.problems.push(format!("{url}: {e}"));
                    retry.push(url);
                }
            }
        }

        {
            let now = self.now();
            let mut st = self.inner.state.write().await;
            if let Some(newest) = batches.first() {
                st.civic_feed_seen = Some(newest.published);
            }
            st.civic_retry = retry;
            st.civic_checked_at = Some(now);
            if st.civic_measures.len() > MAX_HELD {
                let mut by_age: Vec<(Option<chrono::NaiveDate>, String)> = st
                    .civic_measures
                    .iter()
                    .map(|(r, h)| (h.row.latest_action_date, r.clone()))
                    .collect();
                by_age.sort();
                let excess = st.civic_measures.len() - MAX_HELD;
                for (_, r) in by_age.into_iter().take(excess) {
                    st.civic_measures.remove(&r);
                    st.civic_alerts.retain(|a| a.route != r);
                }
            }
        }
        self.save_state().await?;
        Ok(out)
    }

    /// Refresh when the last check is older than [`REFRESH_EVERY_MS`].
    pub async fn civic_refresh_if_due(&self) -> Result<Option<CivicRefreshView>> {
        let last = self.inner.state.read().await.civic_checked_at;
        if last.is_some_and(|t| self.now().saturating_sub(t) < REFRESH_EVERY_MS) {
            return Ok(None);
        }
        self.civic_refresh().await.map(Some)
    }

    /// Fetch one bill-status file and every text it lacks. Returns
    /// whether anything changed.
    async fn civic_fetch_one(&self, source: &dyn CivicSource, url: &str) -> Result<bool> {
        let now = self.now();
        let xml = self.civic_get_text(source, url).await?;
        let (mut record, refs) =
            parse_bill_status(&xml, now).map_err(|e| CoreError::Invalid(e.to_string()))?;
        let route = record.id.route();
        let held = self
            .inner
            .state
            .read()
            .await
            .civic_measures
            .get(&route)
            .cloned();
        let prev = match &held {
            Some(h) => self.load_civic_record(&h.record).await.ok(),
            None => None,
        };

        let store = self.store();
        let me = self.identity_id().await;
        for r in refs {
            let Some(text_url) = r.formatted_text_url.filter(|u| is_official_url(u)) else {
                continue;
            };
            if let Some(kept) = prev.as_ref().and_then(|p| {
                p.versions
                    .iter()
                    .find(|v| v.source_url == text_url && v.hash_matches())
            }) {
                record.versions.push(kept.clone());
                continue;
            }
            let html = self.civic_get_text(source, &text_url).await?;
            let mut v =
                BillVersion::new(r.label, r.code, r.date, html_to_text(&html), text_url, now);
            v.content = Some(store.put(v.text.as_bytes()).await?);
            if let Some(pdf_url) = r.pdf_url.filter(|u| is_official_url(u)) {
                v.official = self.official_copy(source, &pdf_url).await;
            }
            if let Some(me) = me {
                let rec = v.record(me);
                let signed = self
                    .with_identity(|i| Ok(i.sign(&BillVersion::context(), rec)?))
                    .await?;
                v.attach_signature(signed)?;
            }
            record.versions.push(v);
        }
        if prev.as_ref().is_some_and(|p| same_content(p, &record)) {
            return Ok(false);
        }

        let since = prev.is_none().then(|| {
            chrono::DateTime::from_timestamp_millis(now as i64)
                .map(|d| d.date_naive())
                .unwrap_or_default()
                - chrono::Days::new(FIRST_SIGHT_DAYS)
        });
        let citation = record.id.to_string();
        let mut fresh: Vec<HeldAlert> = detect_alerts(prev.as_ref(), &record)
            .into_iter()
            .filter(|a| since.is_none_or(|d| a.occurred_on >= d))
            .map(|a| HeldAlert {
                route: route.clone(),
                citation: citation.clone(),
                kind: crate::civic::snake(&format!("{:?}", a.kind)),
                line: crate::civic::page_line(&a, &record),
                occurred_on: a.occurred_on.to_string(),
                source_url: a.source_url.clone(),
                early: a.kind.is_early(),
            })
            .collect();

        // Texts are stored apart; the stored record names them by ref.
        let mut stored = record.clone();
        for v in &mut stored.versions {
            v.text.clear();
        }
        let content = store.put(&serde_json::to_vec(&stored)?).await?;
        let row = daylight_civic::sync::index_rows([&record]).remove(0);
        {
            let mut st = self.inner.state.write().await;
            st.civic_measures.insert(
                route,
                HeldMeasure {
                    record: content,
                    fetched_at: now,
                    row,
                },
            );
            fresh.append(&mut st.civic_alerts);
            fresh.sort_by(|a, b| b.occurred_on.cmp(&a.occurred_on));
            fresh.truncate(MAX_HELD_ALERTS);
            st.civic_alerts = fresh;
        }
        Ok(true)
    }

    /// Fetch a version's official PDF and keep it when the government's
    /// signature on it verifies (rung 1, `docs/CIVIC_GLOBAL_PLAN.md`).
    /// A PDF that is missing or does not verify is simply not shown as
    /// signed; the text is kept either way.
    async fn official_copy(&self, source: &dyn CivicSource, url: &str) -> Option<OfficialCopy> {
        let bytes = match source.get(url).await {
            Ok(b) => b,
            Err(e) => {
                log::info!("[daylight-app-core] official PDF {url}: {e}");
                return None;
            }
        };
        let signature = match verify_pdf_signature(&bytes, GPO_ROOTS) {
            Ok(s) => s,
            Err(e) => {
                log::info!("[daylight-app-core] official PDF {url}: {e}");
                return None;
            }
        };
        let pdf = self.store().put(&bytes).await.ok()?;
        Some(OfficialCopy {
            pdf_url: url.to_string(),
            pdf,
            signature,
        })
    }

    /// Load a stored record and put back every text, each checked
    /// against its hash.
    async fn load_civic_record(&self, content: &ContentRef) -> Result<BillRecord> {
        let store = self.store();
        let bytes = fetch_verified(&*store, content).await?;
        let mut record: BillRecord = serde_json::from_slice(&bytes)?;
        for v in &mut record.versions {
            let c = v.content.clone().ok_or_else(|| {
                CoreError::Invalid(format!("\u{201c}{}\u{201d} has no stored text", v.label))
            })?;
            let text = String::from_utf8(fetch_verified(&*store, &c).await?).map_err(|_| {
                CoreError::Invalid(format!(
                    "the text of \u{201c}{}\u{201d} is not UTF-8",
                    v.label
                ))
            })?;
            fill_text(v, text).map_err(|e| CoreError::Invalid(e.to_string()))?;
        }
        Ok(record)
    }

    /// The held record for a route, when this device holds one.
    pub(crate) async fn held_measure(
        &self,
        route: &str,
    ) -> Result<Option<(BillRecord, HeldMeasure)>> {
        let held = self
            .inner
            .state
            .read()
            .await
            .civic_measures
            .get(route)
            .cloned();
        match held {
            Some(h) => Ok(Some((self.load_civic_record(&h.record).await?, h))),
            None => Ok(None),
        }
    }

    /// The Civic tab: every held bill, newest official action first, and
    /// the alerts worked out on this device.
    pub async fn civic_list(&self) -> Result<CivicListView> {
        let st = self.inner.state.read().await;
        let mut rows: Vec<MeasureRowView> = st
            .civic_measures
            .values()
            .map(|h| MeasureRowView {
                route: h.row.route.clone(),
                division: daylight_civic::measure::MeasureId::from_route(&h.row.route)
                    .map(|m| m.division.to_string())
                    .unwrap_or_default(),
                citation: h.row.citation.clone(),
                title: h.row.title.clone(),
                latest_action_date: h.row.latest_action_date.map(|d| d.to_string()),
                latest_action_text: h.row.latest_action_text.clone(),
                source_url: h.row.source_url.clone(),
                fetched_on: date_of(h.fetched_at),
            })
            .collect();
        sort_rows(&mut rows);
        Ok(CivicListView {
            rows,
            alerts: st.civic_alerts.clone(),
            checked_on: st.civic_checked_at.map(date_of),
            source: "govinfo.gov".into(),
            sample_route: crate::civic::SAMPLE_MEASURE_ROUTE.to_string(),
        })
    }
}
