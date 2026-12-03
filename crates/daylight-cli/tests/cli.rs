//! End-to-end: three identities in three data dirs exchange records
//! through `get` / `ingest`, and every subcommand runs.

use std::path::Path;
use std::process::Command;

struct Dl {
    dir: std::path::PathBuf,
}

impl Dl {
    fn new(root: &Path, name: &str) -> Self {
        Self {
            dir: root.join(name),
        }
    }
    fn run(&self, args: &[&str]) -> (bool, String, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_daylight"))
            .arg("--data-dir")
            .arg(&self.dir)
            .args(args)
            .output()
            .expect("run daylight");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }
    fn ok(&self, args: &[&str]) -> String {
        let (ok, out, err) = self.run(args);
        assert!(ok, "daylight {args:?} failed:\n{out}\n{err}");
        out
    }
    fn fails(&self, args: &[&str]) -> String {
        let (ok, out, err) = self.run(args);
        assert!(!ok, "daylight {args:?} unexpectedly succeeded:\n{out}");
        err
    }
    fn id(&self) -> String {
        let out = self.ok(&["identity", "show"]);
        field(&out, "id")
    }
    /// Save a record's JSON so another data dir can ingest it.
    fn export(&self, hash: &str, to: &Path) {
        let json = self.ok(&["get", hash]);
        std::fs::write(to, json).unwrap();
    }
}

fn field(out: &str, key: &str) -> String {
    out.lines()
        .find_map(|l| l.strip_prefix(key).map(|r| r.trim().to_string()))
        .unwrap_or_else(|| panic!("no {key} in {out}"))
}

fn write(path: &Path, text: &str) -> String {
    std::fs::write(path, text).unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn full_flow() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let court = Dl::new(root, "court");
    let anika = Dl::new(root, "anika");
    let ben = Dl::new(root, "ben");

    // -- identities --------------------------------------------------------
    court.ok(&[
        "identity",
        "init",
        "--name",
        "District Court",
        "--kind",
        "institution",
    ]);
    anika.ok(&["identity", "init", "--name", "Anika"]);
    ben.ok(&["identity", "init", "--name", "Ben"]);
    let anika_id = anika.id();
    assert_eq!(anika_id.len(), 64);
    anika.fails(&["identity", "init", "--name", "again"]);
    let court_doc = root.join("court.json");
    std::fs::write(&court_doc, court.ok(&["identity", "export"])).unwrap();

    // -- a primary source -------------------------------------------------
    let ruling_md = write(
        &root.join("ruling.md"),
        "# Ruling 12/2026\n\nThe court's summary.\n",
    );
    let ruling_pdf = write(&root.join("ruling.pdf"), "%PDF-1.7 the ruling");
    // Without the document it is refused.
    let err = court.fails(&[
        "publish",
        "--no-generated-content",
        &ruling_md,
        "--kind",
        "primary-source",
        "--document-type",
        "ruling",
    ]);
    assert!(err.contains("--document"), "{err}");
    let out = court.ok(&[
        "publish",
        "--no-generated-content",
        &ruling_md,
        "--kind",
        "primary-source",
        "--document",
        &ruling_pdf,
        "--document-type",
        "ruling",
        "--official-ref",
        "12/2026",
    ]);
    let ruling = field(&out, "published");
    let ruling_json = root.join("ruling.json");
    court.export(&ruling, &ruling_json);
    let got = court.ok(&["get", &ruling]);
    assert!(got.contains("\"primary_source\""), "{got}");
    // The --document flags need --kind primary-source.
    court.fails(&[
        "publish",
        "--no-generated-content",
        &ruling_md,
        "--document",
        &ruling_pdf,
    ]);

    // -- Anika reports, citing the ruling as merely secondary --------------
    anika.ok(&["ingest", court_doc.to_str().unwrap()]);
    anika.ok(&["ingest", ruling_json.to_str().unwrap()]);
    let a_md = write(
        &root.join("a.md"),
        &format!("# The river\n\n{}", "word ".repeat(300)),
    );
    let out = anika.ok(&[
        "publish",
        "--no-generated-content",
        &a_md,
        "--cite",
        &format!("the court ruled={ruling}=secondary"),
    ]);
    let a1 = field(&out, "published");
    assert_eq!(field(&out, "thread"), a1);
    // verify: the index knows the court is an institution, so the
    // citation is reported at direct-primary strength.
    let report = anika.ok(&["verify", &a1]);
    let v: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(v["citations"][0]["kind"], "direct_primary");
    assert_eq!(v["citations"][0]["target_resolved"], true);
    let score = anika.ok(&["score", &a1]);
    assert!(score.contains("/ 100"), "{score}");

    // A correction; versions from the ORIGINAL hash shows both.
    let a_fix = write(&root.join("a2.md"), "# The river\n\nCorrected body.\n");
    let out = anika.ok(&[
        "publish",
        "--no-generated-content",
        &a_fix,
        "--edits",
        &a1,
        "--reason",
        "correction",
        "--note",
        "fixed",
    ]);
    let a2 = field(&out, "published");
    assert_eq!(field(&out, "supersedes"), a1);
    let versions = anika.ok(&["versions", &a1]);
    let lines: Vec<&str> = versions.lines().collect();
    assert_eq!(lines.len(), 2, "{versions}");
    assert!(
        lines[0].starts_with(&a1) && lines[1].starts_with(&a2),
        "{versions}"
    );
    let hist = anika.ok(&["history", &a2]);
    assert_eq!(hist.lines().count(), 2);
    let a1_json = root.join("a1.json");
    let a2_json = root.join("a2.json");
    anika.export(&a1, &a1_json);
    anika.export(&a2, &a2_json);

    // -- Ben covers the same ruling and challenges Anika -------------------
    ben.ok(&["ingest", ruling_json.to_str().unwrap()]);
    ben.ok(&["ingest", a1_json.to_str().unwrap()]);
    ben.ok(&["ingest", a2_json.to_str().unwrap()]);
    let b_md = write(&root.join("b.md"), "# Another take\n\nBen's body.\n");
    let out = ben.ok(&[
        "publish",
        "--no-generated-content",
        &b_md,
        "--cite",
        &format!("ruled={ruling}"),
        "--cite",
        "see=https://example.org/x",
    ]);
    let b1 = field(&out, "published");
    let coverage = ben.ok(&["coverage", &ruling]);
    assert_eq!(coverage.lines().count(), 2, "{coverage}");
    assert!(
        coverage.contains(&a1) && coverage.contains(&b1),
        "{coverage}"
    );
    let out = ben.ok(&[
        "challenge",
        &a1,
        "--quote",
        "word word",
        "--basis",
        "no such words",
    ]);
    let ch = field(&out, "challenge");
    let ch_json = root.join("ch.json");
    ben.export(&ch, &ch_json);
    // Ben is not on the byline: he cannot respond.
    ben.fails(&["respond", &ch, "--acknowledge"]);

    // -- Anika responds, accepting with the correction ---------------------
    anika.ok(&["ingest", ch_json.to_str().unwrap()]);
    anika.fails(&["respond", &ch]); // needs a disposition
    let out = anika.ok(&["respond", &ch, "--accept", &a2]);
    let resp = field(&out, "response");
    let record = anika.ok(&["record", &anika_id]);
    let tr: serde_json::Value = serde_json::from_str(&record).unwrap();
    assert_eq!(tr["publications"], 1);
    assert_eq!(tr["corrections"], 1);
    assert_eq!(tr["challenges_received"], 1);
    assert_eq!(tr["challenges_accepted"], 1);
    assert_eq!(tr["challenges_unanswered"], 0);
    assert!(tr["median_hours_to_correction"].is_number());
    assert!(tr.get("score").is_none());

    // -- forecasts ----------------------------------------------------------
    let out = anika.ok(&[
        "forecast",
        "--statement",
        "the appeal is dismissed",
        "--resolves-at",
        "9999999999999",
        "--source-description",
        "the court's published order",
        "--confidence-bps",
        "7000",
    ]);
    let fc = field(&out, "forecast");
    anika.fails(&[
        "forecast",
        "--statement",
        "x",
        "--resolves-at",
        "9999999999999",
    ]);
    let out = anika.ok(&["resolve", &fc, "--outcome", "true"]);
    assert!(out.starts_with("resolution "));
    let tr: serde_json::Value = serde_json::from_str(&anika.ok(&["record", &anika_id])).unwrap();
    assert_eq!(tr["forecasts_made"], 1);
    assert_eq!(tr["forecasts_resolved_true"], 1);

    // -- bundle: export, verify offline, tamper ----------------------------
    let bundle = root.join("a.bundle.json");
    let out = anika.ok(&[
        "bundle",
        "export",
        &a1,
        "-o",
        bundle.to_str().unwrap(),
        "--with",
        &ch,
        "--with",
        &resp,
    ]);
    assert!(out.contains("records"), "{out}");
    let (ok, out, err) = ben.run(&["bundle", "verify", bundle.to_str().unwrap()]);
    assert!(ok, "{out}\n{err}");
    let rep: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(rep["ok"], true);
    assert_eq!(rep["root"], a1);
    // a1, a2, the ruling, the challenge, the response.
    assert_eq!(rep["records"].as_array().unwrap().len(), 5);
    assert!(err.starts_with("ok:"), "{err}");

    // Tamper with a record inside the bundle: verify fails, exit 1.
    let mut b: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&bundle).unwrap()).unwrap();
    b["records"][0]["record"]["title"] = serde_json::json!("tampered");
    std::fs::write(&bundle, serde_json::to_vec(&b).unwrap()).unwrap();
    let (ok, out, err) = ben.run(&["bundle", "verify", bundle.to_str().unwrap()]);
    assert!(!ok);
    let rep: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(rep["ok"], false);
    assert!(err.starts_with("FAILED:"), "{err}");

    // Unknown hashes and bad input are errors, not panics.
    anika.fails(&["get", "not-a-hash"]);
    anika.fails(&["get", &"0".repeat(64)]);
    anika.fails(&["publish", "--no-generated-content", &a_md, "--edits", &a1]); // --reason missing
    anika.fails(&[
        "publish",
        "--no-generated-content",
        &a_md,
        "--cite",
        "claim=nowhere",
    ]);
    // Without the no-generated-content declaration, nothing publishes.
    let err = anika.fails(&["publish", &a_md]);
    assert!(err.contains("--no-generated-content"), "{err}");
}
