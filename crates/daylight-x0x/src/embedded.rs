//! In-process x0xd.
//!
//! `x0x::server::serve(config)` runs the whole daemon — REST + SSE + WS
//! API, QUIC mesh, identity, gossip, KV — as a library (x0x ADR-0057).
//! Daylight embeds it in **every** app shell, desktop included
//! (ADR-0003): a reader or reporter should never have to install and
//! supervise a separate daemon, and a phone cannot.
//!
//! ## Contract honored here
//!
//! - The app supplies `data_dir` and `identity_dir` under its own
//!   app-data directory; nothing lands in `~/.x0x`.
//! - API binds `127.0.0.1:0`; the real port is read from the handle. QUIC
//!   binds `[::]:0` — a random port every launch, deliberately: a phone
//!   relaunches constantly and must never collide with its own
//!   not-yet-released socket. NAT mappings never survive app death on
//!   mobile, so a stable port buys nothing.
//! - Self-update stays off (the library default).
//! - The daemon writes `api.port` and `api-token` into `data_dir`, and
//!   `data_dir` is `<base>/x0x-<instance>/` — the exact layout
//!   [`crate::Config::with_instance_in`] reads. Every consumer therefore
//!   works unchanged against an embedded or an external daemon.
//!
//! ## Lifecycle lessons (from earlier mobile work on the same stack)
//!
//! - **Relaunch races.** `shutdown_and_wait` can return before the QUIC
//!   socket is released and before the durable-history SQLite lock is
//!   dropped ("database is locked"). [`EmbeddedDaemon::start_in`] retries
//!   both, bounded at 20 × 300 ms.
//! - **iOS suspend kills sockets.** A once-only cell then serves a dead
//!   daemon for the rest of the process. [`ensure_embedded_daemon`] is a
//!   *health-checked* ensure: it probes the held daemon and restarts it in
//!   place when it stops answering. Call it from the app's `Resumed` hook.
//! - **Battery.** A backgrounded app that keeps a mesh daemon churning
//!   gossip on poor cellular burns the battery (47 min on-screen vs 5 h
//!   background, field incident 2026-08-19). [`quiesce_embedded_daemon`]
//!   stops it on background; the next ensure boots a fresh one.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::config::{instance_dir, set_discovery_base, Config, ConfigSource};
use crate::error::{Error, Result};

/// Options for [`EmbeddedDaemon::start_in_with`].
#[derive(Debug, Clone, Default)]
pub struct EmbeddedOptions {
    /// Start with an empty bootstrap set so the daemon never dials the
    /// global seeds. Hermetic tests and airplane-mode starts.
    pub offline: bool,
    /// Gossip-plane id. `None` joins the production plane (`x0x.prod`);
    /// tests and staging can isolate on their own plane.
    pub network_id: Option<String>,
}

/// A running in-process daemon.
pub struct EmbeddedDaemon {
    handle: x0x::server::ServerHandle,
    config: Config,
}

impl std::fmt::Debug for EmbeddedDaemon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EmbeddedDaemon")
            .field("instance", &self.config.instance)
            .field("api", &self.config.api_address)
            .finish()
    }
}

impl EmbeddedDaemon {
    /// Boot with all state under `<base>/x0x-<instance>/`.
    pub async fn start_in(instance: &str, base: &Path) -> Result<Self> {
        Self::start_in_with(instance, base, EmbeddedOptions::default()).await
    }

    /// [`EmbeddedDaemon::start_in`] with options.
    pub async fn start_in_with(
        instance: &str,
        base: &Path,
        options: EmbeddedOptions,
    ) -> Result<Self> {
        let dir: PathBuf = instance_dir(base, instance);
        tokio::fs::create_dir_all(&dir).await?;

        let mut cfg = x0x::server::DaemonConfig::default();
        cfg.api_address = "127.0.0.1:0"
            .parse()
            .map_err(|e| Error::Embedded(format!("api_address: {e}")))?;
        cfg.bind_address = "[::]:0"
            .parse()
            .map_err(|e| Error::Embedded(format!("bind_address: {e}")))?;
        cfg.data_dir = dir.clone();
        cfg.identity_dir = Some(dir.join("identity"));
        cfg.instance_name = Some(instance.to_string());
        cfg.network_id = options.network_id.clone();
        if options.offline {
            // `Some(vec![])` = no seed peers at all; `None` = global bootstrap.
            cfg.bootstrap_peers = Some(Vec::new());
        }

        let handle = {
            let mut attempt = 0u32;
            loop {
                match x0x::server::serve(cfg.clone()).await {
                    Ok(h) => break h,
                    Err(e) => {
                        let msg = format!("{e:#}");
                        attempt += 1;
                        // Two relaunch races, both upstream: the QUIC socket
                        // is released after `shutdown_and_wait` returns, and
                        // the durable-history SQLite file is still locked by
                        // the previous daemon's last tasks for a moment.
                        // Both clear within a few hundred ms; bound the wait.
                        let transient = msg.contains("Address already in use")
                            || msg.contains("database is locked");
                        if attempt < 20 && transient {
                            tokio::time::sleep(Duration::from_millis(300)).await;
                            continue;
                        }
                        return Err(Error::Embedded(format!("start: {msg}")));
                    }
                }
            }
        };

        let token_path = dir.join("api-token");
        let bearer_token = match tokio::fs::read_to_string(&token_path).await {
            Ok(t) if !t.trim().is_empty() => t.trim().to_string(),
            Ok(_) => {
                handle.shutdown_and_wait().await.ok();
                return Err(Error::Embedded("daemon wrote an empty api-token".into()));
            }
            Err(e) => {
                handle.shutdown_and_wait().await.ok();
                return Err(Error::Embedded(format!("read api-token: {e}")));
            }
        };

        let config = Config {
            instance: instance.to_string(),
            api_address: handle.local_addr().to_string(),
            bearer_token,
            source: Some(ConfigSource {
                instance: instance.to_string(),
                base: base.to_path_buf(),
            }),
        };
        Ok(Self { handle, config })
    }

    /// The config to hand to [`crate::Client::new`].
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Stop and wait for full termination.
    pub async fn shutdown(self) -> Result<()> {
        self.handle
            .shutdown_and_wait()
            .await
            .map_err(|e| Error::Embedded(format!("shutdown: {e:#}")))
    }
}

static SHARED: tokio::sync::Mutex<Option<EmbeddedDaemon>> = tokio::sync::Mutex::const_new(None);

/// Boot (once) the process-wide embedded daemon and return its config,
/// restarting it in place if the held one no longer answers `/health`.
///
/// Registers `base` as the discovery base so every `Config::discover()`
/// in the process resolves to this daemon. The daemon lives until process
/// exit or [`quiesce_embedded_daemon`].
pub async fn ensure_embedded_daemon(
    instance: &str,
    base: &Path,
    options: EmbeddedOptions,
) -> Result<Config> {
    set_discovery_base(base.to_path_buf());
    let mut guard = SHARED.lock().await;
    if let Some(d) = guard.as_ref() {
        let cfg = d.config().clone();
        let healthy = match crate::Client::new(cfg.clone()) {
            Ok(c) => {
                matches!(tokio::time::timeout(Duration::from_secs(2), c.health()).await, Ok(Ok(h)) if h.ok)
            }
            Err(_) => false,
        };
        if healthy {
            return Ok(cfg);
        }
        if let Some(dead) = guard.take() {
            let _ = dead.shutdown().await;
        }
    }
    let d = EmbeddedDaemon::start_in_with(instance, base, options).await?;
    let cfg = d.config().clone();
    *guard = Some(d);
    Ok(cfg)
}

/// Stop the process-wide daemon (background / battery lane). Returns
/// whether one was running.
pub async fn quiesce_embedded_daemon() -> bool {
    let mut guard = SHARED.lock().await;
    match guard.take() {
        Some(d) => {
            if let Err(e) = d.shutdown().await {
                log::error!("[daylight-x0x] quiesce: {e}");
            }
            true
        }
        None => false,
    }
}
