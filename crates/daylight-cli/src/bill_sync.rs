//! `daylight bill sync`: the scheduled civic fetcher (S-53, ADR-0020 §5).
//!
//! Runs on the operator's machine on a timer (owner, 2026-11-07: the
//! owner's Mac). Each run lists the bills Congress.gov most recently
//! updated, orders them by latest official action, re-fetches only
//! those that are new or changed, hashes and stores every text version
//! through `daylight-storage`, signs each version with the dedicated
//! **Daylight Civic** identity, and writes:
//!
//! - `records/<route>.json`: the `BillRecord` with its signed versions;
//! - `index.json`: every held bill, newest official action first;
//! - `alerts.jsonl`: early-warning alerts, one JSON object per line;
//! - `state.json`: what was last seen per bill, so the next run skips
//!   what did not change.
//!
//! Then it signs what it holds (`daylight_civic::delivery`):
//! a signed [`MeasureSnapshot`] per new or changed bill and a signed
//! [`MeasureIndex`] of every held bill, both stored through
//! `daylight-storage`; the index pointer is set under
//! [`POINTER_NAMESPACE`]; `published.json` remembers which
//! snapshot each bill has. These are the **archive witness** (ADR-0025
//! decision 5): signed proof of what a government text said when this
//! machine first saw it. Readers do not need them to show a bill; they
//! fetch from govinfo.gov themselves.
//!
//! The API key is read from `$CONGRESS_GOV_API_KEY` or from an env file
//! (default `~/.daylight/congress.env`). It is appended to Congress.gov
//! API requests only, never printed, and never written to any record or
//! error message. `DEMO_KEY` is refused.

use std::future::Future;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use clap::Args;
use daylight_civic::alerts::detect_alerts;
use daylight_civic::bill::{BillRecord, BillVersion};
use daylight_civic::congress::{
    html_to_text, parse_actions, parse_amendments, parse_bill_detail, parse_bill_list,
    parse_cosponsors, parse_text_versions, recent_bills_url, Endpoints, API_BASE,
};
use daylight_civic::delivery::{
    index_pointer_key, IndexEntry, MeasureIndex, MeasureSnapshot, POINTER_NAMESPACE,
};
use daylight_civic::measure::MeasureId;
use daylight_civic::sync::{index_rows, plan, reusable_version, HeldBill, SyncState};
use daylight_identity::Identity;
use daylight_protocol::{ContentRef, UnixMillis};
use daylight_storage::{ContentStore, PointerIndex};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The display name the signing identity must carry, so the owner's own
/// key is never used by mistake (owner, 2026-11-07).
pub const CIVIC_SIGNER_NAME: &str = "Daylight Civic";

/// `daylight bill sync` arguments.
#[derive(Debug, Args)]
pub struct SyncArgs {
    /// Only this Congress (e.g. 119). Default: every Congress the list returns.
    #[arg(long)]
    congress: Option<u16>,
    /// Keep this many of the newest bills (by latest official action) fresh.
    #[arg(long, default_value_t = 25)]
    limit: usize,
    /// How many recently updated bills to scan for those newest ones
    /// (pages of 250).
    #[arg(long, default_value_t = 250)]
    window: u32,
    /// Env file holding `CONGRESS_GOV_API_KEY=…`, read when the variable
    /// is not set. Also taken from `DAYLIGHT_CONGRESS_ENV`. Default:
    /// `~/.daylight/congress.env`.
    #[arg(long, env = "DAYLIGHT_CONGRESS_ENV", value_name = "PATH")]
    env_file: Option<PathBuf>,
    /// Where records, the index, alerts and state go. Default:
    /// `<data-dir>/civic`.
    #[arg(long, value_name = "PATH")]
    out_dir: Option<PathBuf>,
}

/// One HTTP GET. A trait so tests run against fixtures.
pub trait Source {
    /// Fetch `url` and return the body.
    fn get(&self, url: &str) -> impl Future<Output = Result<String>>;
}

/// The live source: reqwest, with the key added to API requests only.
struct Http {
    client: reqwest::Client,
    key: String,
}

impl Source for Http {
    async fn get(&self, url: &str) -> Result<String> {
        let full = if url.starts_with(API_BASE) {
            format!("{url}&api_key={}", self.key)
        } else {
            url.to_string()
        };
        // Errors name `url`, never `full`: the key must not reach a log.
        let resp = self
            .client
            .get(&full)
            .send()
            .await
            .map_err(|e| anyhow!("GET {url}: {}", e.without_url()))?;
        let status = resp.status();
        let body = resp
            .text()
            .await
            .map_err(|e| anyhow!("GET {url}: read body: {}", e.without_url()))?;
        if !status.is_success() {
            bail!(
                "GET {url}: status {status}: {}",
                body.chars().take(300).collect::<String>()
            );
        }
        Ok(body)
    }
}

/// What one run did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SyncOutcome {
    /// Bills listed by Congress.gov this run.
    pub listed: usize,
    /// Bills fetched because they were new or changed.
    pub fetched: usize,
    /// Text versions fetched, hashed, stored and signed.
    pub texts_fetched: usize,
    /// Text versions kept from the last run (same URL, intact, signed).
    pub texts_kept: usize,
    /// Early-warning alerts written.
    pub alerts: usize,
    /// Bills that failed this run (they are retried next run).
    pub failed: Vec<String>,
}

/// Read the API key: the environment first, then `env_file`. Refuses an
/// empty key and `DEMO_KEY`. The value is never printed.
pub fn read_api_key(env_value: Option<String>, env_file: &Path) -> Result<String> {
    let from_file = || -> Result<Option<String>> {
        let text = match std::fs::read_to_string(env_file) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(anyhow!("read {}: {e}", env_file.display())),
        };
        Ok(text.lines().find_map(|l| {
            let l = l.trim().trim_start_matches("export ").trim();
            let v = l.strip_prefix("CONGRESS_GOV_API_KEY=")?;
            Some(v.trim().trim_matches(|c| c == '"' || c == '\'').to_string())
        }))
    };
    let key = match env_value.filter(|v| !v.trim().is_empty()) {
        Some(v) => v.trim().to_string(),
        None => from_file()?.unwrap_or_default(),
    };
    if key.is_empty() {
        bail!(
            "no Congress.gov API key: set CONGRESS_GOV_API_KEY or put CONGRESS_GOV_API_KEY=… in {}",
            env_file.display()
        );
    }
    if key == "DEMO_KEY" {
        bail!("DEMO_KEY is rate-limited and must not stand in for the operator key");
    }
    Ok(key)
}

/// Refuse to sign with anything but the dedicated civic identity.
pub fn check_signer(identity: &Identity) -> Result<()> {
    let name = &identity.document().record.display_name;
    if name != CIVIC_SIGNER_NAME {
        bail!(
            "the local identity is {name:?}, not {CIVIC_SIGNER_NAME:?}. Run the fetcher with its own data dir: \
             `daylight --data-dir ~/.daylight/civic identity init --name \"{CIVIC_SIGNER_NAME}\" --kind institution`, \
             then `daylight --data-dir ~/.daylight/civic bill sync`"
        );
    }
    Ok(())
}

/// File name for a measure's record: the route with every character
/// outside `[A-Za-z0-9._-]` replaced by `_`.
pub fn record_file_name(id: &MeasureId) -> String {
    let safe: String = id
        .route()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "._-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{safe}.json")
}

fn read_json_opt<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    match std::fs::read(path) {
        Ok(b) => Ok(Some(
            serde_json::from_slice(&b).with_context(|| format!("parse {}", path.display()))?,
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(anyhow!("read {}: {e}", path.display())),
    }
}

/// Write via a temporary file and rename, so a run cut off half-way
/// never leaves a truncated record for the next one.
fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<()> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(value)?)
        .with_context(|| format!("write {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("rename to {}", path.display()))
}

/// Fetch one bill in full, keeping intact signed versions from `prev`.
async fn fetch_bill<S: Source>(
    src: &S,
    store: &impl ContentStore,
    signer: &Identity,
    id: daylight_civic::bill::BillId,
    prev: Option<&BillRecord>,
    now: UnixMillis,
    out: &mut SyncOutcome,
) -> Result<BillRecord> {
    let ep = Endpoints::for_bill(&id);
    let mut record = parse_bill_detail(&src.get(&ep.detail).await?, now)?;
    record.cosponsors = parse_cosponsors(&src.get(&ep.cosponsors).await?)?;
    record.actions = parse_actions(&id, &src.get(&ep.actions).await?)?;
    record.amendments = parse_amendments(&src.get(&ep.amendments).await?)?;
    for r in parse_text_versions(&src.get(&ep.text).await?)? {
        let Some(url) = &r.formatted_text_url else {
            continue;
        };
        if let Some(kept) = reusable_version(prev, url, signer.id()) {
            record.versions.push(kept.clone());
            out.texts_kept += 1;
            continue;
        }
        let html = src.get(url).await?;
        let mut v = BillVersion::new(
            r.label.clone(),
            r.code.clone(),
            r.date,
            html_to_text(&html),
            url.clone(),
            now,
        );
        v.content = Some(store.put(v.text.as_bytes()).await?);
        let signed = signer.sign(&BillVersion::context(), v.record(signer.id()))?;
        v.attach_signature(signed)?;
        record.versions.push(v);
        out.texts_fetched += 1;
    }
    Ok(record)
}

/// One sync run against `src`, writing under `out_dir`.
#[allow(clippy::too_many_arguments)]
pub async fn sync_once<S: Source>(
    src: &S,
    store: &impl ContentStore,
    signer: &Identity,
    out_dir: &Path,
    congress: Option<u16>,
    limit: usize,
    window: u32,
    now: UnixMillis,
) -> Result<SyncOutcome> {
    check_signer(signer)?;
    let records_dir = out_dir.join("records");
    std::fs::create_dir_all(&records_dir)
        .with_context(|| format!("create {}", records_dir.display()))?;
    let state_path = out_dir.join("state.json");
    let mut state: SyncState = read_json_opt(&state_path)?.unwrap_or_default();

    let mut listed = Vec::new();
    let mut offset = 0;
    while offset < window.max(1) {
        let page = parse_bill_list(&src.get(&recent_bills_url(congress, 250, offset)).await?)?;
        let n = page.len();
        listed.extend(page);
        if n < 250 {
            break;
        }
        offset += 250;
    }
    let mut out = SyncOutcome {
        listed: listed.len(),
        ..SyncOutcome::default()
    };

    let mut alerts_text = String::new();
    for item in plan(&listed, &state, limit) {
        let measure = MeasureId::from(item.id);
        let path = records_dir.join(record_file_name(&measure));
        let prev: Option<BillRecord> = read_json_opt(&path)?;
        match fetch_bill(src, store, signer, item.id, prev.as_ref(), now, &mut out).await {
            Ok(record) => {
                for alert in detect_alerts(prev.as_ref(), &record) {
                    alerts_text.push_str(&serde_json::to_string(&alert)?);
                    alerts_text.push('\n');
                    out.alerts += 1;
                }
                write_json(&path, &record)?;
                state
                    .bills
                    .insert(measure.route(), HeldBill::from_item(&item, now));
                out.fetched += 1;
            }
            // One bad bill must not stop the run; it is retried next time
            // because its state entry is not updated.
            Err(e) => out.failed.push(format!("{measure}: {e:#}")),
        }
    }

    if !alerts_text.is_empty() {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(out_dir.join("alerts.jsonl"))?;
        f.write_all(alerts_text.as_bytes())?;
    }
    write_json(&state_path, &state)?;

    // The index covers every record held, not just this run's.
    let held = held_records(out_dir)?;
    write_json(&out_dir.join("index.json"), &index_rows(&held))?;
    Ok(out)
}

/// What the fetcher last published for one bill (`published.json`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Published {
    /// `fetched_at` of the record the snapshot was made from.
    pub fetched_at: UnixMillis,
    /// The stored, signed snapshot.
    pub snapshot: ContentRef,
}

/// The publisher's memory of what it signed (`published.json`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublishedState {
    /// By [`MeasureId::route`].
    #[serde(default)]
    pub snapshots: BTreeMap<String, Published>,
    /// The latest signed index and the routes and snapshots it listed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<ContentRef>,
    /// The snapshot hashes the latest index listed, by route, so an
    /// unchanged list is not signed and stored again.
    #[serde(default)]
    pub index_listed: BTreeMap<String, String>,
}

/// What one publish step did.
#[derive(Debug, Default)]
pub struct PublishOutcome {
    /// Snapshots signed and stored this run.
    pub snapshots: usize,
    /// Held records that could not be published (unstored or unsigned
    /// versions); they are retried next run.
    pub skipped: Vec<String>,
    /// The index was signed and stored again (the list changed).
    pub index_changed: bool,
    /// Each snapshot signed this run with the one it replaces, if any.
    pub signed: Vec<(ContentRef, Option<ContentRef>)>,
}

/// Sign and store a snapshot for every held record that has none or a
/// newer fetch, then the index when the list changed, and point
/// [`index_pointer_key`] at it.
pub async fn publish_held<S: ContentStore + PointerIndex>(
    store: &S,
    signer: &Identity,
    held: &[BillRecord],
    out_dir: &Path,
    now: UnixMillis,
) -> Result<PublishOutcome> {
    check_signer(signer)?;
    let path = out_dir.join("published.json");
    let mut state: PublishedState = read_json_opt(&path)?.unwrap_or_default();
    let mut out = PublishOutcome::default();
    let me = signer.id();

    for record in held {
        let route = record.id.route();
        let prev = state.snapshots.get(&route);
        if prev.is_some_and(|p| p.fetched_at == record.fetched_at) {
            continue;
        }
        let snap = match MeasureSnapshot::of(record, me, now) {
            Ok(s) => s,
            Err(e) => {
                out.skipped.push(format!("{}: {e}", record.id));
                continue;
            }
        };
        let signed = signer.sign(&MeasureSnapshot::context(), snap)?;
        let content = store.put(&signed.canonical_bytes()?).await?;
        out.signed
            .push((content.clone(), prev.map(|p| p.snapshot.clone())));
        state.snapshots.insert(
            route,
            Published {
                fetched_at: record.fetched_at,
                snapshot: content,
            },
        );
        out.snapshots += 1;
    }

    // The index lists every held record that has a snapshot, in the
    // newest-first order of `index_rows`.
    let entries: Vec<IndexEntry> = index_rows(held)
        .into_iter()
        .filter_map(|row| {
            let snapshot = state.snapshots.get(&row.route)?.snapshot.clone();
            Some(IndexEntry { row, snapshot })
        })
        .collect();
    let listed: BTreeMap<String, String> = entries
        .iter()
        .map(|e| (e.row.route.clone(), e.snapshot.hash.to_hex()))
        .collect();
    if state.index.is_none() || listed != state.index_listed {
        let signed = signer.sign(
            &MeasureIndex::context(),
            MeasureIndex {
                publisher: me,
                published_at: now,
                entries,
            },
        )?;
        let content = store.put(&signed.canonical_bytes()?).await?;
        store
            .set(POINTER_NAMESPACE, &index_pointer_key(&me), &content)
            .await?;
        state.index = Some(content);
        state.index_listed = listed;
        out.index_changed = true;
    }
    write_json(&path, &state)?;
    Ok(out)
}

/// Read every record under `records/`.
pub fn held_records(out_dir: &Path) -> Result<Vec<BillRecord>> {
    let mut held = Vec::new();
    let dir = out_dir.join("records");
    if !dir.exists() {
        return Ok(held);
    }
    for entry in std::fs::read_dir(&dir)? {
        let p = entry?.path();
        if p.extension().and_then(|e| e.to_str()) == Some("json") {
            if let Some(r) = read_json_opt::<BillRecord>(&p)? {
                held.push(r);
            }
        }
    }
    Ok(held)
}

/// Run `daylight bill sync`.
pub async fn run(a: SyncArgs, data_dir: &Path) -> Result<()> {
    let env_file = match a.env_file {
        Some(p) => p,
        None => dirs::home_dir()
            .ok_or_else(|| anyhow!("no home directory; pass --env-file"))?
            .join(".daylight/congress.env"),
    };
    let key = read_api_key(std::env::var("CONGRESS_GOV_API_KEY").ok(), &env_file)?;
    let signer = crate::load_identity(data_dir)?;
    check_signer(&signer)?;
    // SEAM: the archive lives in a DevFs folder on this machine until it
    // moves to Autonomi (ARCHITECTURE.md §7, S-56).
    let store = daylight_storage::DevFsStore::open(data_dir.join("store"))?;
    let out_dir = a.out_dir.unwrap_or_else(|| data_dir.join("civic"));
    let http = Http {
        client: reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .user_agent("daylight-cli (civic sync; https://github.com/nkoteskey/daylight)")
            .build()?,
        key,
    };
    let o = sync_once(
        &http,
        &store,
        &signer,
        &out_dir,
        a.congress,
        a.limit,
        a.window,
        daylight_identity::now_millis(),
    )
    .await?;
    eprintln!(
        "civic sync: {} listed, {} fetched, {} texts fetched, {} kept, {} alerts, {} failed → {}",
        o.listed,
        o.fetched,
        o.texts_fetched,
        o.texts_kept,
        o.alerts,
        o.failed.len(),
        out_dir.display()
    );
    for f in &o.failed {
        eprintln!("  failed: {f}");
    }

    let now = daylight_identity::now_millis();
    let p = publish_held(&store, &signer, &held_records(&out_dir)?, &out_dir, now).await?;
    eprintln!(
        "civic publish: {} snapshots signed, index {}, publisher {}",
        p.snapshots,
        if p.index_changed {
            "signed"
        } else {
            "unchanged"
        },
        signer.id().to_hex()
    );
    for s in &p.skipped {
        eprintln!("  not published: {s}");
    }
    if !o.failed.is_empty() && o.fetched == 0 {
        bail!("every planned bill failed");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use daylight_protocol::IdentityKind;
    use std::cell::RefCell;
    use std::collections::HashMap;

    const FX: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../daylight-civic/tests/fixtures/"
    );

    struct Fixtures {
        pages: HashMap<String, String>,
        hits: RefCell<Vec<String>>,
    }

    impl Source for Fixtures {
        async fn get(&self, url: &str) -> Result<String> {
            self.hits.borrow_mut().push(url.to_string());
            self.pages
                .get(url)
                .cloned()
                .ok_or_else(|| anyhow!("no fixture for {url}"))
        }
    }

    fn fx(name: &str) -> String {
        std::fs::read_to_string(format!("{FX}{name}")).unwrap()
    }

    /// H.R. 1 is fully served; S. 5 and H.Res. 9 are listed but not
    /// served, so they fail and are retried, without stopping the run.
    fn fixtures(text_html: &str) -> Fixtures {
        let hr1 = daylight_civic::bill::BillId::new(119, daylight_civic::bill::BillType::Hr, 1);
        let ep = Endpoints::for_bill(&hr1);
        let detail = r#"{"bill":{"congress":119,"type":"HR","number":"1","title":"One Big Beautiful Bill Act",
          "introducedDate":"2025-05-20","sponsors":[{"bioguideId":"A000375","fullName":"Rep. Arrington, Jodey C. [R-TX-19]","party":"R","state":"TX","district":19}]}}"#;
        let text = r#"{"textVersions":[{"date":"2025-05-20T04:00:00Z","type":"Introduced in House",
          "formats":[{"type":"Formatted Text","url":"https://www.congress.gov/119/bills/hr1/BILLS-119hr1ih.htm"}]}]}"#;
        let mut pages = HashMap::new();
        pages.insert(
            recent_bills_url(Some(119), 250, 0),
            fx("congress_bill_list_handmade.json"),
        );
        pages.insert(ep.detail, detail.into());
        pages.insert(ep.cosponsors, r#"{"cosponsors":[]}"#.into());
        pages.insert(ep.actions, fx("congress_actions_119_hr1.json"));
        pages.insert(ep.amendments, fx("congress_amendments_handmade.json"));
        pages.insert(ep.text, text.into());
        pages.insert(
            "https://www.congress.gov/119/bills/hr1/BILLS-119hr1ih.htm".into(),
            text_html.into(),
        );
        Fixtures {
            pages,
            hits: RefCell::new(vec![]),
        }
    }

    #[tokio::test]
    async fn sync_fetches_signs_indexes_then_skips_what_did_not_change() {
        let dir = tempfile::tempdir().unwrap();
        let store = daylight_storage::MemoryStore::default();
        let civic = Identity::create(CIVIC_SIGNER_NAME, IdentityKind::Institution, 1).unwrap();
        let src = fixtures("<pre>SEC. 1. SHORT TITLE.</pre>");

        let o = sync_once(&src, &store, &civic, dir.path(), Some(119), 3, 250, 10)
            .await
            .unwrap();
        assert_eq!(o.listed, 3);
        assert_eq!(o.fetched, 1, "{:?}", o.failed);
        assert_eq!(
            o.failed.len(),
            2,
            "unserved bills fail without stopping the run"
        );
        assert_eq!(o.texts_fetched, 1);
        assert!(o.alerts > 0, "first sighting raises the action alerts");

        let rec: BillRecord = read_json_opt(
            &dir.path()
                .join("records")
                .join("ocd-division_2Fcountry_3Aus_us-congress_119_HR_201.json"),
        )
        .unwrap()
        .unwrap();
        assert_eq!(rec.versions.len(), 1);
        assert!(rec.versions[0].signature_valid());
        assert_eq!(rec.versions[0].publisher, Some(civic.id()));
        assert!(rec.versions[0].content.is_some(), "text stored");
        let index: Vec<daylight_civic::sync::IndexRow> =
            read_json_opt(&dir.path().join("index.json"))
                .unwrap()
                .unwrap();
        assert_eq!(index.len(), 1);
        assert_eq!(index[0].citation, "H.R. 1 (119th)");
        assert!(
            src.hits.borrow().iter().all(|u| !u.contains("api_key")),
            "the fixture source never sees a key"
        );

        // Second run: H.R. 1 is unchanged, so only the list is fetched
        // plus the retries of the two that failed.
        src.hits.borrow_mut().clear();
        let o2 = sync_once(&src, &store, &civic, dir.path(), Some(119), 3, 250, 20)
            .await
            .unwrap();
        assert_eq!(o2.fetched, 0);
        assert_eq!(o2.texts_fetched, 0);
        assert!(
            !src.hits
                .borrow()
                .iter()
                .any(|u| u.contains("/bill/119/hr/1")),
            "an unchanged bill is not fetched again"
        );
    }

    #[tokio::test]
    async fn publish_signs_snapshots_and_index_then_only_what_changed() {
        use daylight_civic::delivery::{verify_index, verify_snapshot};
        use daylight_protocol::SignedRecord;
        let dir = tempfile::tempdir().unwrap();
        let store = daylight_storage::MemoryStore::default();
        let civic = Identity::create(CIVIC_SIGNER_NAME, IdentityKind::Institution, 1).unwrap();
        let src = fixtures("<pre>SEC. 1. SHORT TITLE.</pre>");
        sync_once(&src, &store, &civic, dir.path(), Some(119), 3, 250, 10)
            .await
            .unwrap();

        let held = held_records(dir.path()).unwrap();
        let p = publish_held(&store, &civic, &held, dir.path(), 11)
            .await
            .unwrap();
        assert_eq!(p.snapshots, 1);
        assert!(p.index_changed && p.skipped.is_empty());
        assert_eq!(p.signed.len(), 1);
        assert!(p.signed[0].1.is_none(), "nothing replaced yet");

        // The index pointer resolves; index and snapshot verify for
        // anyone checking this archive, and the snapshot carries no
        // text but names the stored text.
        let index_ref =
            PointerIndex::get(&store, POINTER_NAMESPACE, &index_pointer_key(&civic.id()))
                .await
                .unwrap()
                .unwrap();
        let bytes = daylight_storage::fetch_verified(&store, &index_ref)
            .await
            .unwrap();
        let index: SignedRecord<MeasureIndex> = serde_json::from_slice(&bytes).unwrap();
        verify_index(&index, &[civic.id()]).unwrap();
        assert_eq!(index.record.entries.len(), 1);
        let bytes = daylight_storage::fetch_verified(&store, &index.record.entries[0].snapshot)
            .await
            .unwrap();
        let snap: SignedRecord<MeasureSnapshot> = serde_json::from_slice(&bytes).unwrap();
        verify_snapshot(&snap, &[civic.id()]).unwrap();
        let v = &snap.record.record.versions[0];
        assert!(v.text.is_empty());
        let text = daylight_storage::fetch_verified(&store, v.content.as_ref().unwrap())
            .await
            .unwrap();
        assert!(String::from_utf8(text).unwrap().contains("SHORT TITLE"));

        // Nothing changed: no new snapshot, the index unchanged.
        let p2 = publish_held(&store, &civic, &held, dir.path(), 12)
            .await
            .unwrap();
        assert_eq!(p2.snapshots, 0);
        assert!(!p2.index_changed);
        assert!(p2.signed.is_empty());

        // A re-fetched bill gets a new snapshot that supersedes the old.
        let mut newer = held.clone();
        newer[0].fetched_at = 30;
        let p3 = publish_held(&store, &civic, &newer, dir.path(), 31)
            .await
            .unwrap();
        assert_eq!(p3.snapshots, 1);
        assert!(p3.index_changed);
        assert_eq!(
            p3.signed[0].1.as_ref(),
            Some(&index.record.entries[0].snapshot)
        );
    }

    #[tokio::test]
    async fn changed_bill_keeps_intact_signed_text() {
        let dir = tempfile::tempdir().unwrap();
        let store = daylight_storage::MemoryStore::default();
        let civic = Identity::create(CIVIC_SIGNER_NAME, IdentityKind::Institution, 1).unwrap();
        let src = fixtures("<pre>SEC. 1.</pre>");
        sync_once(&src, &store, &civic, dir.path(), Some(119), 3, 250, 10)
            .await
            .unwrap();
        // Forget the state so the bill counts as changed.
        std::fs::remove_file(dir.path().join("state.json")).unwrap();
        let o = sync_once(&src, &store, &civic, dir.path(), Some(119), 3, 250, 20)
            .await
            .unwrap();
        assert_eq!(o.fetched, 1);
        assert_eq!(o.texts_fetched, 0);
        assert_eq!(o.texts_kept, 1, "same URL, intact, signed by the fetcher");
    }

    #[tokio::test]
    async fn refuses_any_signer_but_daylight_civic() {
        let dir = tempfile::tempdir().unwrap();
        let store = daylight_storage::MemoryStore::default();
        let owner = Identity::create("Owner", IdentityKind::Reporter, 1).unwrap();
        let err = sync_once(
            &fixtures(""),
            &store,
            &owner,
            dir.path(),
            Some(119),
            1,
            250,
            0,
        )
        .await
        .unwrap_err();
        assert!(err.to_string().contains("Daylight Civic"), "{err}");
    }

    #[test]
    fn api_key_rules() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("congress.env");
        assert!(read_api_key(None, &f).is_err(), "missing everywhere");
        std::fs::write(&f, "# key\nexport CONGRESS_GOV_API_KEY=\"abc123\"\n").unwrap();
        assert_eq!(read_api_key(None, &f).unwrap(), "abc123");
        assert_eq!(read_api_key(Some("fromenv".into()), &f).unwrap(), "fromenv");
        assert!(read_api_key(Some("DEMO_KEY".into()), &f).is_err());
        let err = read_api_key(Some(" ".into()), &dir.path().join("none")).unwrap_err();
        assert!(!err.to_string().contains("abc123"));
    }
}
