//! Daemon discovery: where is x0xd, and what is its bearer token?
//!
//! x0xd writes two files into its instance data directory when its API is
//! up (x0x ADR-0057):
//!
//! - `api.port` — a full `host:port`, e.g. `127.0.0.1:64955`
//! - `api-token` — the durable bearer token, mode 0600
//!
//! The directory is `<base>/x0x-<instance>/`. For an external daemon
//! `base` is the platform data dir (`~/Library/Application Support` on
//! macOS, `~/.local/share` on Linux, `%APPDATA%` on Windows) — the same
//! place x0xd itself uses. For an embedded daemon the app sets `base` to
//! its own app-data directory once at boot with [`set_discovery_base`],
//! and every later discovery in the process finds the in-process daemon.
//!
//! [`Config`] remembers where it came from so a live [`crate::Client`]
//! can re-read the files after the daemon restarts on a new ephemeral
//! port — see `client.rs`.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::error::{Error, Result};

/// The instance name Daylight uses. Daylight always runs its own named
/// x0xd instance rather than sharing the user's personal `x0x` daemon:
/// a reporter's mesh identity must not be the same agent as whatever else
/// the user runs (ADR-0003).
pub const DEFAULT_INSTANCE: &str = "daylight";

/// Discovered daemon endpoint.
#[derive(Debug, Clone)]
pub struct Config {
    /// Instance name.
    pub instance: String,
    /// `host:port` from `api.port`.
    pub api_address: String,
    /// Bearer token from `api-token`.
    pub bearer_token: String,
    /// Where it was read from, when known. `None` disables self-healing
    /// (hand-built configs in tests).
    pub source: Option<ConfigSource>,
}

/// Discovery origin: `<base>/x0x-<instance>/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigSource {
    /// Instance name.
    pub instance: String,
    /// Base directory.
    pub base: PathBuf,
}

impl Config {
    /// Discover the default Daylight instance under the process's
    /// discovery base.
    pub async fn discover() -> Result<Self> {
        Self::with_instance(DEFAULT_INSTANCE).await
    }

    /// Discover a named instance under the process's discovery base.
    pub async fn with_instance(instance: &str) -> Result<Self> {
        Self::with_instance_in(instance, &discovery_base()).await
    }

    /// Discover a named instance under an explicit base directory.
    pub async fn with_instance_in(instance: &str, base: &Path) -> Result<Self> {
        let dir = instance_dir(base, instance);
        if !dir.exists() {
            return Err(Error::ConfigNotFound {
                path: dir.display().to_string(),
                detail: "instance directory does not exist; is x0xd running?".into(),
            });
        }
        let token_path = dir.join("api-token");
        let port_path = dir.join("api.port");
        let bearer_token = read_trimmed(&token_path, "api-token").await?;
        let api_address = read_trimmed(&port_path, "api.port").await?;
        Ok(Config {
            instance: instance.to_string(),
            api_address,
            bearer_token,
            source: Some(ConfigSource {
                instance: instance.to_string(),
                base: base.to_path_buf(),
            }),
        })
    }

    /// `http://host:port`.
    pub fn http_base(&self) -> String {
        format!("http://{}", self.api_address)
    }

    /// Re-read the files this config came from. `None` when there is no
    /// source or the re-read fails; callers treat that as "nothing new".
    pub async fn reresolve(&self) -> Option<Config> {
        let s = self.source.as_ref()?;
        Config::with_instance_in(&s.instance, &s.base).await.ok()
    }
}

async fn read_trimmed(path: &Path, what: &str) -> Result<String> {
    let s = tokio::fs::read_to_string(path)
        .await
        .map_err(|e| Error::ConfigNotFound {
            path: path.display().to_string(),
            detail: format!("read {what}: {e}"),
        })?;
    let s = s.trim().to_string();
    if s.is_empty() {
        return Err(Error::ConfigNotFound {
            path: path.display().to_string(),
            detail: format!("{what} is empty"),
        });
    }
    Ok(s)
}

/// `<base>/x0x-<instance>`.
pub fn instance_dir(base: &Path, instance: &str) -> PathBuf {
    base.join(format!("x0x-{instance}"))
}

static DISCOVERY_BASE: OnceLock<PathBuf> = OnceLock::new();

/// Set the process-wide discovery base. First caller wins; a later call
/// with a different path returns `false` and changes nothing. App shells
/// call this once at boot before anything discovers a daemon.
pub fn set_discovery_base(base: PathBuf) -> bool {
    DISCOVERY_BASE.set(base).is_ok()
}

/// The current discovery base: the override if set, else the platform
/// data directory x0xd itself uses, else `.`.
pub fn discovery_base() -> PathBuf {
    if let Some(b) = DISCOVERY_BASE.get() {
        return b.clone();
    }
    dirs::data_dir().unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn discovers_from_files_and_records_source() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = instance_dir(tmp.path(), "t");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("api-token"), "tok\n").unwrap();
        std::fs::write(dir.join("api.port"), "127.0.0.1:1234\n").unwrap();
        let c = Config::with_instance_in("t", tmp.path()).await.unwrap();
        assert_eq!(c.bearer_token, "tok");
        assert_eq!(c.api_address, "127.0.0.1:1234");
        assert_eq!(c.http_base(), "http://127.0.0.1:1234");
        assert_eq!(c.source.as_ref().unwrap().base, tmp.path());
        // Re-resolve sees a moved daemon.
        std::fs::write(dir.join("api.port"), "127.0.0.1:9\n").unwrap();
        assert_eq!(c.reresolve().await.unwrap().api_address, "127.0.0.1:9");
    }

    #[tokio::test]
    async fn missing_or_empty_files_are_config_not_found() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(matches!(
            Config::with_instance_in("x", tmp.path()).await,
            Err(Error::ConfigNotFound { .. })
        ));
        let dir = instance_dir(tmp.path(), "x");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("api-token"), "").unwrap();
        std::fs::write(dir.join("api.port"), "127.0.0.1:1").unwrap();
        assert!(matches!(
            Config::with_instance_in("x", tmp.path()).await,
            Err(Error::ConfigNotFound { .. })
        ));
    }
}
