//! `daylight-mastodon-bot`: answers mentions with Daylight's open
//! provenance check (see `daylight_hooks::mastodon`).
//!
//! Environment:
//! - `DAYLIGHT_MASTODON_INSTANCE`: `https://your.instance`
//! - `DAYLIGHT_MASTODON_TOKEN`: access token (never logged)
//! - `DAYLIGHT_MASTODON_POLL_SECS`: seconds between polls (default 30,
//!   minimum 10)
//! - `DAYLIGHT_LOG`: `error`, `warn`, `info` (default) or `debug`

#![forbid(unsafe_code)]

use std::time::Duration;

use daylight_hooks::fetch::HttpFetcher;
use daylight_hooks::mastodon::{Bot, Config, RestMastodon};
use daylight_hooks::Inspector;

fn fail(e: impl std::fmt::Display) -> ! {
    eprintln!("daylight-mastodon-bot: {e}");
    std::process::exit(1);
}

#[tokio::main]
async fn main() {
    daylight_hooks::logging::init();
    let config = Config::from_env().unwrap_or_else(|e| fail(e));
    let api = RestMastodon::new(&config).unwrap_or_else(|e| fail(e));
    // At most one media download per second.
    let fetcher = HttpFetcher::new(Duration::from_secs(1)).unwrap_or_else(|e| fail(e));
    log::info!("answering mentions on {}", config.instance);
    let bot = Bot::new(api, fetcher, Inspector::default());
    tokio::select! {
        _ = bot.run(Duration::from_secs(config.poll_secs)) => {}
        _ = tokio::signal::ctrl_c() => log::info!("stopping"),
    }
}
