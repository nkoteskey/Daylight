//! Civic layer: a bill's text version opens to show what changed, every
//! line verbatim, over the same texts the version hashes name (S-51).

use daylight_app_core::civic::SAMPLE_BILL_ID;
use daylight_app_core::{AppConfig, AppCore, CoreError, Storage};

async fn open(base: &std::path::Path) -> AppCore {
    let mut cfg = AppConfig::dev(base.join("reader"));
    cfg.storage = Storage::DevFsAt(base.join("store"));
    AppCore::open(cfg).await.expect("open core")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_version_shows_every_line_it_changed() {
    let tmp = tempfile::tempdir().unwrap();
    let core = open(tmp.path()).await;

    let bill = core.bill(SAMPLE_BILL_ID.to_string()).await.unwrap();
    assert!(bill.versions.len() >= 2);
    let summary = &bill.versions[1];

    let diff = core
        .bill_version_diff(SAMPLE_BILL_ID.to_string(), 1)
        .await
        .unwrap();
    // The diff is between the texts the two listed hashes name.
    assert_eq!(diff.from_hash, bill.versions[0].text_hash);
    assert_eq!(diff.to_hash, summary.text_hash);
    assert_eq!(diff.from_label, bill.versions[0].label);
    assert_eq!(diff.to_label, summary.label);
    // Its counts agree with the summary on the version row.
    assert_eq!(Some(diff.lines_added), summary.lines_added);
    assert_eq!(Some(diff.lines_removed), summary.lines_removed);
    assert_eq!(diff.hunks.len(), 1);
    let hunk = &diff.hunks[0];
    assert_eq!(hunk.added, vec!["SEC. 2. TABLE OF CONTENTS.".to_string()]);
    assert!(hunk.removed.is_empty());
    assert_eq!((hunk.old_start, hunk.new_start), (3, 3));
    // Each change names the section heading it sits under, verbatim.
    assert_eq!(hunk.section.as_deref(), Some("SEC. 2. TABLE OF CONTENTS."));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_page_shows_each_action_in_the_records_own_words() {
    let tmp = tempfile::tempdir().unwrap();
    let core = open(tmp.path()).await;
    let bill = core.bill(SAMPLE_BILL_ID.to_string()).await.unwrap();
    for a in &bill.alerts {
        // The page shows the date beside the line; the line doesn't repeat
        // the citation or the bracketed date.
        assert!(!a.headline.starts_with("H.R. 1 (119th)"), "{}", a.headline);
        assert!(
            !a.headline.ends_with(&format!("[{}]", a.occurred_on)),
            "{}",
            a.headline
        );
    }
    let reported = bill
        .alerts
        .iter()
        .find(|a| a.kind == "reported_by_committee")
        .unwrap();
    assert_eq!(
        reported.headline,
        "Reported by the Committee on Budget. H. Rept. 119-106."
    );
    let texts: Vec<_> = bill
        .alerts
        .iter()
        .filter(|a| a.kind == "text_changed")
        .collect();
    assert_eq!(
        texts[0].headline,
        "First text: \u{201c}Reported in House\u{201d}."
    );
    let text = texts[1];
    assert_eq!(
        text.headline,
        "New text: \u{201c}Engrossed in House\u{201d}. 1 line added, 0 removed."
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_diff_is_refused_where_there_is_nothing_to_compare() {
    let tmp = tempfile::tempdir().unwrap();
    let core = open(tmp.path()).await;
    let id = || SAMPLE_BILL_ID.to_string();

    // The first version has no earlier text.
    assert!(matches!(
        core.bill_version_diff(id(), 0).await,
        Err(CoreError::Invalid(_))
    ));
    // Past the last version.
    assert!(matches!(
        core.bill_version_diff(id(), 99).await,
        Err(CoreError::NotFound(_))
    ));
    // A bill this device does not hold, and a route that is not a bill.
    assert!(matches!(
        core.bill_version_diff("119-s-5".to_string(), 1).await,
        Err(CoreError::Invalid(_))
    ));
    assert!(matches!(
        core.bill_version_diff("not-a-bill".to_string(), 1).await,
        Err(CoreError::Invalid(_))
    ));
}
