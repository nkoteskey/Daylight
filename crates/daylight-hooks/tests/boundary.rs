//! ADR-0017's key boundary, checked on every test run.
//!
//! 1. `daylight-hooks` (home of the labeler's classical key) must not
//!    depend on Daylight's identity, publishing, storage or mesh crates,
//!    or on the PQC library, so the key can never reach them.
//! 2. No other crate in the workspace may depend on `k256` (or another
//!    classical signature crate) directly.

use std::path::Path;

fn dependency_names(manifest: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut in_deps = false;
    for line in manifest.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_deps = t.contains("dependencies");
            continue;
        }
        if in_deps && !t.starts_with('#') {
            if let Some((name, _)) = t.split_once('=') {
                names.push(name.trim().trim_matches('"').to_string());
            }
        }
    }
    names
}

#[test]
fn hooks_never_depend_on_identity_or_records_crates() {
    let own = include_str!("../Cargo.toml");
    let deps = dependency_names(own);
    assert!(deps.iter().any(|d| d == "k256"), "parser sanity: {deps:?}");
    for banned in [
        "daylight-identity",
        "daylight-publish",
        "daylight-storage",
        "daylight-x0x",
        "daylight-app-core",
        "daylight-intake",
        "daylight-accountability",
        "saorsa-pqc",
    ] {
        assert!(
            !deps.iter().any(|d| d == banned),
            "daylight-hooks must not depend on {banned} (ADR-0017)"
        );
    }
}

#[test]
fn no_other_crate_uses_classical_signature_keys() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut checked = 0;
    for entry in std::fs::read_dir(&crates).unwrap() {
        let dir = entry.unwrap().path();
        if dir.file_name().is_some_and(|n| n == "daylight-hooks") {
            continue;
        }
        let Ok(manifest) = std::fs::read_to_string(dir.join("Cargo.toml")) else {
            continue;
        };
        checked += 1;
        for d in dependency_names(&manifest) {
            assert!(
                !matches!(
                    d.as_str(),
                    "k256" | "p256" | "ecdsa" | "ed25519-dalek" | "secp256k1"
                ),
                "{} depends on {d}; the only classical key lives in daylight-hooks (ADR-0017)",
                dir.display()
            );
        }
    }
    assert!(checked > 5, "found the sibling crates");
}
