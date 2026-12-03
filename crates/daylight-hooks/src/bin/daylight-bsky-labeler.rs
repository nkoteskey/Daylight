//! `daylight-bsky-labeler`: a bounded Bluesky labeler (ADR-0017).
//!
//! **Key boundary.** This is the only program that loads the labeler's
//! classical secp256k1 key, and the key signs public atproto labels
//! only. Never point it at a Daylight identity key or keystore; never
//! reuse its key anywhere else.
//!
//! Commands:
//! - `generate-key`: print a new secret (hex) and its `did:key`. Store
//!   the secret in a file readable only by the service account.
//! - `did-key`: print the configured key's `did:key` (for the labeler
//!   DID document's `#atproto_label` verification method).
//! - `service-record`: print the `app.bsky.labeler.service` record.
//! - `serve` (default): serve labels.
//!
//! Environment for `serve` / `did-key`:
//! - `DAYLIGHT_BSKY_LABELER_DID`: the labeler account's DID.
//! - `DAYLIGHT_BSKY_LABELER_KEY_FILE`: file holding the hex secret
//!   (preferred), or `DAYLIGHT_BSKY_LABELER_KEY`: the hex secret.
//! - `DAYLIGHT_BSKY_LISTEN`: public XRPC address (default
//!   `127.0.0.1:14831`; put TLS in front).
//! - `DAYLIGHT_BSKY_ADMIN_LISTEN`: admin address, loopback only (default
//!   `127.0.0.1:14832`).
//! - `DAYLIGHT_BSKY_PLC`: PLC directory (default `https://plc.directory`).

#![forbid(unsafe_code)]

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use daylight_hooks::bluesky::label::rfc3339_millis;
use daylight_hooks::bluesky::{server, service_record, LabelStore, Labeler, LabelerKey};
use daylight_hooks::fetch::HttpFetcher;
use daylight_hooks::Inspector;
use zeroize::Zeroizing;

fn fail(e: impl std::fmt::Display) -> ! {
    eprintln!("daylight-bsky-labeler: {e}");
    std::process::exit(1);
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

fn load_key() -> LabelerKey {
    let secret = if let Some(path) = env("DAYLIGHT_BSKY_LABELER_KEY_FILE") {
        Zeroizing::new(
            std::fs::read_to_string(&path)
                .unwrap_or_else(|e| fail(format!("reading the key file: {e}"))),
        )
    } else if let Some(s) = env("DAYLIGHT_BSKY_LABELER_KEY") {
        Zeroizing::new(s)
    } else {
        fail("set DAYLIGHT_BSKY_LABELER_KEY_FILE (or DAYLIGHT_BSKY_LABELER_KEY)")
    };
    LabelerKey::from_hex(&secret).unwrap_or_else(|e| fail(e))
}

fn addr(name: &str, default: &str) -> SocketAddr {
    env(name)
        .as_deref()
        .unwrap_or(default)
        .parse()
        .unwrap_or_else(|e| fail(format!("{name}: {e}")))
}

#[tokio::main]
async fn main() {
    daylight_hooks::logging::init();
    let cmd = std::env::args().nth(1).unwrap_or_else(|| "serve".into());
    match cmd.as_str() {
        "generate-key" => {
            let key = LabelerKey::generate().unwrap_or_else(|e| fail(e));
            println!("secret (hex, keep private): {}", key.secret_hex().as_str());
            println!("did:key (public):           {}", key.did_key());
        }
        "did-key" => println!("{}", load_key().did_key()),
        "service-record" => {
            let rec = service_record(&rfc3339_millis(std::time::SystemTime::now()));
            println!(
                "{}",
                serde_json::to_string_pretty(&rec).unwrap_or_else(|e| fail(e))
            );
        }
        "serve" => serve().await,
        other => fail(format!(
            "unknown command {other:?}; use serve, generate-key, did-key or service-record"
        )),
    }
}

async fn serve() {
    let did =
        env("DAYLIGHT_BSKY_LABELER_DID").unwrap_or_else(|| fail("set DAYLIGHT_BSKY_LABELER_DID"));
    if !(did.starts_with("did:plc:") || did.starts_with("did:web:")) {
        fail("DAYLIGHT_BSKY_LABELER_DID must be a did:plc or did:web");
    }
    let key = load_key();
    let public = addr("DAYLIGHT_BSKY_LISTEN", "127.0.0.1:14831");
    let admin = addr("DAYLIGHT_BSKY_ADMIN_LISTEN", "127.0.0.1:14832");
    if !admin.ip().is_loopback() {
        fail("DAYLIGHT_BSKY_ADMIN_LISTEN must be a loopback address");
    }

    let store = Arc::new(LabelStore::default());
    let fetcher = HttpFetcher::new(Duration::from_secs(1)).unwrap_or_else(|e| fail(e));
    log::info!("labeling as {did} with {}", key.did_key());
    let mut labeler = Labeler::new(fetcher, Inspector::default(), key, did, Arc::clone(&store));
    if let Some(plc) = env("DAYLIGHT_BSKY_PLC") {
        labeler = labeler.with_plc(plc);
    }

    let public_listener = tokio::net::TcpListener::bind(public)
        .await
        .unwrap_or_else(|e| fail(format!("{public}: {e}")));
    let admin_listener = tokio::net::TcpListener::bind(admin)
        .await
        .unwrap_or_else(|e| fail(format!("{admin}: {e}")));
    log::info!("XRPC on {public}; admin on {admin}");
    let public_app = server::router(store);
    let admin_app = server::admin_router(Arc::new(labeler));
    tokio::select! {
        r = axum::serve(public_listener, public_app) => if let Err(e) = r { fail(e) },
        r = axum::serve(admin_listener, admin_app) => if let Err(e) = r { fail(e) },
        _ = tokio::signal::ctrl_c() => log::info!("stopping"),
    }
}
