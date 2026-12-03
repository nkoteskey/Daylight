//! The x0x posture of one app process (ADR-0003; `.claude/skills/x0x`
//! §2–§5): one `Arc<Client>` for the process life, a health-checked
//! ensure of the embedded daemon on boot and resume, quiesce on
//! background, and subscribers that stop before the daemon does.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use daylight_x0x::{Client, Config, HealthInfo, DEFAULT_INSTANCE};
use tokio::sync::{Mutex, RwLock};

use crate::error::Result;

/// Settings for the in-process daemon.
#[derive(Debug, Clone)]
pub struct EmbeddedSettings {
    /// Instance name; the daemon lives at `<data_dir>/x0x-<instance>/`.
    pub instance: String,
    /// `true` = no bootstrap peers (tests, airplane mode).
    pub offline: bool,
    /// Network id; `None` = the production plane.
    pub network_id: Option<String>,
}

impl Default for EmbeddedSettings {
    fn default() -> Self {
        Self {
            instance: DEFAULT_INSTANCE.to_string(),
            offline: false,
            network_id: None,
        }
    }
}

/// How this process reaches x0xd.
#[derive(Debug, Clone)]
pub enum X0xMode {
    /// Run x0xd in-process (feature `embedded`; every app shell).
    Embedded(EmbeddedSettings),
    /// Find an `x0xd --name <instance>` someone else runs.
    External {
        /// Instance name.
        instance: String,
    },
    /// No mesh: local publishing and reading only.
    Disabled,
}

impl X0xMode {
    /// Embedded with the default instance, online.
    pub fn embedded() -> Self {
        X0xMode::Embedded(EmbeddedSettings::default())
    }
}

/// A subscriber task that is aborted when dropped, so its stream (and
/// the stream's own reconnect loop) dies with it.
pub(crate) struct TaskGuard(pub(crate) tokio::task::JoinHandle<()>);

impl Drop for TaskGuard {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Mesh state held by the core.
pub(crate) struct Mesh {
    mode: X0xMode,
    base: PathBuf,
    client: RwLock<Option<Arc<Client>>>,
    subscribers: Mutex<Vec<TaskGuard>>,
}

impl Mesh {
    pub(crate) fn new(mode: X0xMode, base: &Path) -> Self {
        Self {
            mode,
            base: base.to_path_buf(),
            client: RwLock::new(None),
            subscribers: Mutex::new(Vec::new()),
        }
    }

    /// True unless the mode is [`X0xMode::Disabled`].
    pub(crate) fn enabled(&self) -> bool {
        !matches!(self.mode, X0xMode::Disabled)
    }

    /// The shared client, if the mesh is on and was reached.
    pub(crate) async fn client(&self) -> Option<Arc<Client>> {
        self.client.read().await.clone()
    }

    /// Health-checked ensure: start or heal the embedded daemon, or
    /// discover the external one, and hold one client for it. Returns
    /// `Ok(None)` when the mesh is disabled.
    pub(crate) async fn connect(&self) -> Result<Option<Arc<Client>>> {
        let config = match &self.mode {
            X0xMode::Disabled => return Ok(None),
            X0xMode::External { instance } => {
                daylight_x0x::set_discovery_base(self.base.clone());
                Config::with_instance_in(instance, &self.base).await?
            }
            X0xMode::Embedded(settings) => self.ensure_embedded(settings).await?,
        };
        let mut guard = self.client.write().await;
        // The client heals through `Config::reresolve`, so the same one
        // serves across daemon restarts on the same instance; replace it
        // only when the discovery source itself changed.
        let reuse = guard
            .as_ref()
            .map(|c| c.config().source == config.source && c.config().instance == config.instance)
            .unwrap_or(false);
        if !reuse {
            *guard = Some(Arc::new(Client::new(config)?));
        }
        Ok(guard.clone())
    }

    #[cfg(feature = "embedded")]
    async fn ensure_embedded(&self, settings: &EmbeddedSettings) -> Result<Config> {
        let options = daylight_x0x::EmbeddedOptions {
            offline: settings.offline,
            network_id: settings.network_id.clone(),
        };
        Ok(daylight_x0x::ensure_embedded_daemon(&settings.instance, &self.base, options).await?)
    }

    #[cfg(not(feature = "embedded"))]
    async fn ensure_embedded(&self, settings: &EmbeddedSettings) -> Result<Config> {
        Err(crate::error::CoreError::Unsupported(format!(
            "x0x mode Embedded({}) needs the `embedded` feature of daylight-app-core",
            settings.instance
        )))
    }

    /// Daemon health, or `None` when unreachable / disabled.
    pub(crate) async fn health(&self) -> Option<HealthInfo> {
        let client = self.client().await?;
        tokio::time::timeout(std::time::Duration::from_secs(2), client.health())
            .await
            .ok()?
            .ok()
    }

    /// Keep a subscriber task alive until [`Self::stop_subscribers`].
    pub(crate) async fn hold(&self, guard: TaskGuard) {
        self.subscribers.lock().await.push(guard);
    }

    /// Drop every subscriber task. Always before the daemon stops.
    pub(crate) async fn stop_subscribers(&self) {
        self.subscribers.lock().await.clear();
    }

    /// Quiesce: subscribers first, then the embedded daemon (a no-op for
    /// the external and disabled postures; an external daemon is not ours
    /// to stop).
    pub(crate) async fn quiesce(&self) -> bool {
        self.stop_subscribers().await;
        match self.mode {
            #[cfg(feature = "embedded")]
            X0xMode::Embedded(_) => daylight_x0x::quiesce_embedded_daemon().await,
            _ => false,
        }
    }

    pub(crate) fn mode(&self) -> &X0xMode {
        &self.mode
    }
}
