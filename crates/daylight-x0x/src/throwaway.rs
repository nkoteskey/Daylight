//! Throwaway mesh identities for the source app (ADR-0009).
//!
//! A source's *publishing* identity lives in memory and is never
//! announced. Its *mesh* identity — the x0xd agent that carries its
//! traffic — is a transport pseudonym: a fresh instance directory is a
//! fresh agent id, a fresh machine id and a fresh KEM key, with no link to
//! any previous channel. [`ThrowawayInstance`] is that pseudonym as a
//! value: create it, use its client for one channel, [`wipe`] it.
//!
//! What this does and does not hide (from the ADR and the skill's honest
//! limits): the throwaway agent still talks QUIC to first-hop peers that
//! see its IP, and the fact of contact plus timing is visible to peers
//! that forward a DM. Discarding the instance removes the durable
//! *linkage* between channels; it is not network-layer anonymity, which is
//! F-7's hiding-transport work.
//!
//! ## Isolation from the app's own daemon
//!
//! A throwaway never registers itself as the process discovery base and
//! never touches the process-wide daemon behind
//! [`crate::ensure_embedded_daemon`]. Its instance name is
//! `throwaway-<16 random hex>` under whatever base the caller gives it, so
//! several can coexist and none collides with the `daylight` instance.
//!
//! ## Wipe semantics
//!
//! [`ThrowawayInstance::wipe`] stops the daemon, overwrites every regular
//! file under the instance directory with zeros (the `identity/` key files
//! first), then removes the tree. Overwrite-before-unlink is best effort:
//! journaling and copy-on-write filesystems, SSD wear levelling and OS
//! snapshots can retain old blocks regardless. It denies the *easy*
//! recovery, not a forensic one; the design that makes the difference is
//! that the source's secrets never touch this directory at all — only the
//! agent's transport keys do. Pre-production seam, see
//! `docs/ARCHITECTURE.md` §7 (S-18;
//! "throwaway wipe is overwrite-then-unlink, not forensic"); F-7 decides
//! whether the source app needs an in-memory or encrypted instance dir.
//!
//! [`wipe`]: ThrowawayInstance::wipe

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::AsyncWriteExt;

use crate::client::Client;
use crate::config::instance_dir;
use crate::embedded::{EmbeddedDaemon, EmbeddedOptions};
use crate::error::{Error, Result};

/// Instance-name prefix; the suffix is 16 random hex characters.
pub const INSTANCE_PREFIX: &str = "throwaway-";

/// One disposable embedded daemon under its own random instance directory.
pub struct ThrowawayInstance {
    daemon: Option<EmbeddedDaemon>,
    client: Arc<Client>,
    instance: String,
    dir: PathBuf,
}

impl std::fmt::Debug for ThrowawayInstance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ThrowawayInstance")
            .field("instance", &self.instance)
            .field("dir", &self.dir)
            .finish()
    }
}

impl ThrowawayInstance {
    /// Boot a fresh instance under `base_dir`, joining the production
    /// mesh (the source app needs to reach the reporter's agent).
    pub async fn create(base_dir: &Path) -> Result<Self> {
        Self::create_with(base_dir, EmbeddedOptions::default()).await
    }

    /// [`ThrowawayInstance::create`] with explicit daemon options (tests
    /// boot offline on their own network id).
    pub async fn create_with(base_dir: &Path, options: EmbeddedOptions) -> Result<Self> {
        let instance = format!("{INSTANCE_PREFIX}{}", random_hex16()?);
        let dir = instance_dir(base_dir, &instance);
        if dir.exists() {
            // 64 bits of randomness colliding is not a thing; a pre-existing
            // directory means someone planted it. Refuse rather than reuse.
            return Err(Error::Embedded(format!(
                "throwaway instance dir already exists: {}",
                dir.display()
            )));
        }
        let daemon = EmbeddedDaemon::start_in_with(&instance, base_dir, options).await?;
        let client = match Client::new(daemon.config().clone()) {
            Ok(c) => Arc::new(c),
            Err(e) => {
                let _ = daemon.shutdown().await;
                let _ = scrub_dir(&dir).await;
                return Err(e);
            }
        };
        Ok(Self {
            daemon: Some(daemon),
            client,
            instance,
            dir,
        })
    }

    /// The client for this instance's daemon. Hold it only as long as the
    /// channel; it is dead after [`ThrowawayInstance::wipe`].
    pub fn client(&self) -> Arc<Client> {
        self.client.clone()
    }

    /// The random instance name.
    pub fn instance(&self) -> &str {
        &self.instance
    }

    /// The instance directory (exists until wiped).
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// This instance's agent id — the pseudonym.
    pub async fn agent_id(&self) -> Result<String> {
        Ok(self.client.agent().await?.agent_id)
    }

    /// Stop the daemon and destroy the instance directory. Subscribers
    /// holding this instance's client must be dropped first (skill:
    /// readers stop before the daemon).
    pub async fn wipe(mut self) -> Result<()> {
        if let Some(d) = self.daemon.take() {
            d.shutdown().await?;
        }
        scrub_dir(&self.dir).await
    }
}

impl Drop for ThrowawayInstance {
    fn drop(&mut self) {
        if self.daemon.is_some() {
            // Dropped without `wipe`: the daemon's own drop stops it, but
            // the directory is left behind. Say so; a caller who cares
            // calls `wipe`.
            log::error!(
                "[daylight-x0x] throwaway instance {} dropped without wipe; {} remains on disk",
                self.instance,
                self.dir.display()
            );
        }
    }
}

/// Overwrite every regular file under `dir` with zeros, key material
/// first, then remove the tree. Retries the final removal briefly: the
/// daemon can hold the durable-history SQLite file for a moment after
/// `shutdown_and_wait` returns.
async fn scrub_dir(dir: &Path) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    // Key material first, so an interruption after this point has
    // already destroyed the part that matters.
    let identity = dir.join("identity");
    if identity.exists() {
        zero_tree(&identity).await?;
    }
    zero_tree(dir).await?;
    let mut attempt = 0u32;
    loop {
        match tokio::fs::remove_dir_all(dir).await {
            Ok(()) => return Ok(()),
            Err(_) if attempt < 20 => {
                attempt += 1;
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
            Err(e) => return Err(Error::Embedded(format!("remove {}: {e}", dir.display()))),
        }
    }
}

/// Zero-fill every regular file below `root` (symlinks are not followed).
async fn zero_tree(root: &Path) -> Result<()> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let mut rd = match tokio::fs::read_dir(&d).await {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        while let Some(entry) = rd.next_entry().await? {
            let path = entry.path();
            let meta = tokio::fs::symlink_metadata(&path).await?;
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                zero_file(&path, meta.len()).await?;
            }
        }
    }
    Ok(())
}

async fn zero_file(path: &Path, len: u64) -> Result<()> {
    let mut f = tokio::fs::OpenOptions::new()
        .write(true)
        .truncate(false)
        .open(path)
        .await?;
    const CHUNK: usize = 64 * 1024;
    let zeros = vec![0u8; CHUNK];
    let mut left = len;
    while left > 0 {
        let n = left.min(CHUNK as u64) as usize;
        f.write_all(&zeros[..n]).await?;
        left -= n as u64;
    }
    f.flush().await?;
    f.sync_all().await?;
    Ok(())
}

fn random_hex16() -> Result<String> {
    let mut b = [0u8; 8];
    getrandom::getrandom(&mut b).map_err(|e| Error::Embedded(format!("getrandom: {e}")))?;
    Ok(hex::encode(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn scrub_zeroes_then_removes() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("x0x-throwaway-test");
        let id = dir.join("identity");
        std::fs::create_dir_all(&id).unwrap();
        std::fs::write(id.join("agent.key"), b"SECRET-SECRET").unwrap();
        std::fs::write(dir.join("api-token"), b"tok").unwrap();
        // Zeroing pass is observable on its own.
        zero_tree(&dir).await.unwrap();
        assert_eq!(std::fs::read(id.join("agent.key")).unwrap(), vec![0u8; 13]);
        assert_eq!(std::fs::read(dir.join("api-token")).unwrap(), vec![0u8; 3]);
        scrub_dir(&dir).await.unwrap();
        assert!(!dir.exists());
        // Idempotent on a missing dir.
        scrub_dir(&dir).await.unwrap();
    }

    #[test]
    fn instance_names_are_random() {
        let a = random_hex16().unwrap();
        let b = random_hex16().unwrap();
        assert_eq!(a.len(), 16);
        assert_ne!(a, b);
    }
}
