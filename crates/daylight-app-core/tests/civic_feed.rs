//! Civic bills straight from govinfo.gov (ADR-0025): the core reads the
//! bill-status batch feed, fetches changed bills and their texts from
//! official hosts only, keeps them through storage, serves them as bill
//! pages and a newest-first list, and works alerts out on the device.
//! Fixtures are real govinfo files (H.R. 26, 119th).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use daylight_app_core::civic_feed::CivicSource;
use daylight_app_core::wire::CreateIdentityInput;
use daylight_app_core::{AppConfig, AppCore, CoreError, Storage};

const FX: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../daylight-civic/tests/fixtures/"
);
const FEED: &str = "https://www.govinfo.gov/rss/billstatus-batch.xml";
const HR26: &str = "https://www.govinfo.gov/bulkdata/BILLSTATUS/119/hr/BILLSTATUS-119hr26.xml";

fn fx(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FX}{name}")).unwrap()
}

fn text_url(code: &str) -> String {
    format!("https://www.govinfo.gov/content/pkg/BILLS-119hr26{code}/html/BILLS-119hr26{code}.htm")
}

/// Serves fixtures by URL and records every URL asked for.
#[derive(Default)]
struct Fixtures {
    pages: Mutex<HashMap<String, Vec<u8>>>,
    hits: Mutex<Vec<String>>,
}

impl Fixtures {
    fn govinfo() -> Arc<Self> {
        let f = Fixtures::default();
        {
            let mut p = f.pages.lock().unwrap();
            p.insert(FEED.into(), fx("govinfo_billstatus_batch_trimmed.xml"));
            p.insert(HR26.into(), fx("govinfo_billstatus_119_hr26.xml"));
            // Only the first version's signed PDF is served; the others
            // are missing and simply show no government signature.
            p.insert(
                "https://www.govinfo.gov/content/pkg/BILLS-119hr26ih/pdf/BILLS-119hr26ih.pdf"
                    .into(),
                fx("govinfo_BILLS-119hr26ih.pdf"),
            );
            for code in ["ih", "eh", "rfs"] {
                p.insert(
                    text_url(code),
                    fx(&format!("govinfo_BILLS-119hr26{code}.htm")),
                );
            }
        }
        Arc::new(f)
    }

    fn hits(&self) -> Vec<String> {
        self.hits.lock().unwrap().clone()
    }
}

#[async_trait]
impl CivicSource for Fixtures {
    async fn get(&self, url: &str) -> daylight_app_core::Result<Vec<u8>> {
        assert!(daylight_civic::is_official_url(url), "asked for {url}");
        self.hits.lock().unwrap().push(url.to_string());
        self.pages
            .lock()
            .unwrap()
            .get(url)
            .cloned()
            .ok_or_else(|| CoreError::NotFound(url.to_string()))
    }
}

async fn open(base: &std::path::Path) -> AppCore {
    let mut cfg = AppConfig::dev(base.join("reader"));
    cfg.storage = Storage::DevFsAt(base.join("store"));
    AppCore::open(cfg).await.expect("open core")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bills_arrive_from_govinfo_list_and_open() {
    let tmp = tempfile::tempdir().unwrap();
    let core = open(tmp.path()).await;
    core.create_identity(CreateIdentityInput {
        display_name: "Reader".into(),
        kind: "reporter".into(),
    })
    .await
    .unwrap();
    let src = Fixtures::govinfo();
    core.set_civic_source(src.clone()).await;

    let r = core.civic_refresh().await.unwrap();
    assert_eq!(r.measures, 1, "only H.R. 26 is served");
    // The other bills in the feed are not served, so they fail and are
    // kept for the next check.
    assert!(!r.problems.is_empty());
    assert!(src
        .hits()
        .iter()
        .all(|u| daylight_civic::is_official_url(u)));

    let list = core.civic_list().await.unwrap();
    assert_eq!(list.source, "govinfo.gov");
    assert!(list.checked_on.is_some());
    assert_eq!(list.rows.len(), 1);
    let row = &list.rows[0];
    assert_eq!(row.citation, "H.R. 26 (119th)");
    assert_eq!(row.division, "ocd-division/country:us");

    let page = core.bill(row.route.clone()).await.unwrap();
    assert_eq!(page.title, "Protecting American Energy Production Act");
    let codes: Vec<_> = page
        .versions
        .iter()
        .map(|v| v.code.clone().unwrap())
        .collect();
    assert_eq!(codes, ["ih", "eh", "rfs"]);
    assert!(page.versions.iter().all(|v| v.stored && v.signed));
    // The government's own signature, checked on this device.
    assert_eq!(
        page.versions[0].official_signer.as_deref(),
        Some("U.S. Government Publishing Office")
    );
    assert!(page.versions[0].official_signed_on.is_some());
    assert!(page.versions[1..]
        .iter()
        .all(|v| v.official_signer.is_none()));
    assert!(page.counts.is_empty() && page.ledger.is_empty());
    assert!(page.notes[0].contains("govinfo.gov"));
    let diff = core.bill_version_diff(row.route.clone(), 1).await.unwrap();
    assert_eq!(diff.from_label, page.versions[0].label);

    // Opening a bill fetches nothing: it reads what is on the device.
    let before = src.hits().len();
    core.bill(row.route.clone()).await.unwrap();
    assert_eq!(src.hits().len(), before);

    // A second check reads only the feed plus the failed retries; H.R. 26
    // is not fetched again because no newer batch names it.
    let r2 = core.civic_refresh().await.unwrap();
    assert_eq!(r2.measures, 0);
    let since = &src.hits()[before..];
    assert!(!since.contains(&HR26.to_string()));
    assert!(!since.iter().any(|u| u.contains("BILLS-119hr26")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_changed_bill_raises_alerts_and_keeps_texts() {
    let tmp = tempfile::tempdir().unwrap();
    let core = open(tmp.path()).await;
    let src = Fixtures::govinfo();
    core.set_civic_source(src.clone()).await;
    core.civic_refresh().await.unwrap();
    let first_alerts = core.civic_list().await.unwrap().alerts.len();

    // govinfo publishes a new batch naming H.R. 26 with one more action.
    let status = String::from_utf8(fx("govinfo_billstatus_119_hr26.xml")).unwrap();
    let added = status.replacen(
        "<actions>",
        "<actions>\n<item><actionDate>2026-11-01</actionDate><text>Committee consideration and Mark-up Session held.</text><type>Committee</type></item>",
        1,
    );
    let feed = r#"<rss><channel><item><guid isPermaLink="false">BILLSTATUS-2026-11-09T04:18:08Z</guid>
<description>&lt;a href=https://www.govinfo.gov/bulkdata/BILLSTATUS/119/hr/BILLSTATUS-119hr26.xml&gt;x&lt;/a&gt;</description></item></channel></rss>"#;
    {
        let mut p = src.pages.lock().unwrap();
        p.insert(HR26.into(), added.into_bytes());
        p.insert(FEED.into(), feed.as_bytes().to_vec());
    }
    let hits_before = src.hits().len();
    let r = core.civic_refresh().await.unwrap();
    assert_eq!(r.measures, 1, "{:?}", r.problems);
    // Unchanged texts were kept, not fetched again.
    assert!(!src.hits()[hits_before..]
        .iter()
        .any(|u| u.contains("BILLS-119hr26")));
    let list = core.civic_list().await.unwrap();
    assert!(list.alerts.len() > first_alerts);
    let top = &list.alerts[0];
    assert_eq!(top.occurred_on, "2026-11-01");
    assert!(top.early);
    assert_eq!(
        list.rows[0].latest_action_date.as_deref(),
        Some("2026-11-01")
    );
    // Kept versions keep their checked government signature.
    let page = core.bill(list.rows[0].route.clone()).await.unwrap();
    assert!(page.versions[0].official_signer.is_some());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pdf_that_does_not_verify_is_not_shown_as_signed() {
    let tmp = tempfile::tempdir().unwrap();
    let core = open(tmp.path()).await;
    let src = Fixtures::govinfo();
    {
        let mut p = src.pages.lock().unwrap();
        let url = "https://www.govinfo.gov/content/pkg/BILLS-119hr26ih/pdf/BILLS-119hr26ih.pdf";
        let mut pdf = p.get(url).unwrap().clone();
        let i = pdf.len() / 3;
        pdf[i] ^= 0x01;
        p.insert(url.into(), pdf);
    }
    core.set_civic_source(src).await;
    core.civic_refresh().await.unwrap();
    let route = core.civic_list().await.unwrap().rows[0].route.clone();
    let page = core.bill(route).await.unwrap();
    assert_eq!(page.versions.len(), 3, "the texts are kept");
    assert!(page.versions.iter().all(|v| v.official_signer.is_none()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_tampered_text_is_not_served_and_the_sample_stays() {
    let tmp = tempfile::tempdir().unwrap();
    let core = open(tmp.path()).await;
    core.set_civic_source(Fixtures::govinfo()).await;
    core.civic_refresh().await.unwrap();
    let list = core.civic_list().await.unwrap();
    assert!(core.bill(list.sample_route.clone()).await.is_ok());

    // Without an identity the texts are stored but unsigned, and the page
    // says so.
    let page = core.bill(list.rows[0].route.clone()).await.unwrap();
    assert!(page.versions.iter().all(|v| v.stored && !v.signed));
    assert!(page.notes.iter().any(|n| n.contains("unsigned")));

    // Overwrite one stored text in the DevFs folder: the page refuses.
    let text_hash = page.versions[0].text_hash.clone();
    let path = tmp
        .path()
        .join("store")
        .join("blobs")
        .join(format!("{text_hash}.bin"));
    assert!(path.exists(), "stored text file");
    std::fs::write(&path, b"SEC. 1. Something else.").unwrap();
    assert!(core.bill(list.rows[0].route.clone()).await.is_err());
}
