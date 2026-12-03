//! # daylight-storage
//!
//! One seam for durable bytes. Articles, media, manifests, identity
//! documents and attestations are all **immutable blobs addressed by
//! content**; the only mutable state is a small set of **pointers** (an
//! identity's latest document, an article thread's head) that name the
//! current blob.
//!
//! This mirrors Autonomi exactly: immutable chunks / data maps are the
//! records, owner-signed Pointers are the heads. It also mirrors the
//! `BlobStore` + `PointerIndex` split of earlier work, whose lesson is
//! that the two halves may land on different substrates (immutable data
//! on Autonomi, mutable pointers on an owner-signed Autonomi Pointer or
//! on x0x KV) without callers noticing.
//!
//! ## Addresses are opaque
//!
//! [`ContentStore::put`] returns an [`AutonomiAddress`]. For the memory
//! and dev-fs backends it happens to be the BLAKE3 hash; for real
//! Autonomi it is the network's own XorName, which is **not**
//! `blake3(bytes)`. Callers must never assume `address == hash`. The
//! [`ContentHash`] in a [`ContentRef`] is what you verify offline; the
//! address is only where to fetch.
//!
//! ## Cost model
//!
//! Every put to real Autonomi is a paid mainnet store. `put` is for
//! deliberate publishes, never for high-frequency shadows. The in-memory
//! and dev-fs backends make this free, which is precisely why they must
//! not be mistaken for production — see the flip checklist row in
//! `docs/ARCHITECTURE.md`.
//!
//! ## Backends
//!
//! - [`MemoryStore`] — process-local, free, gone at exit.
//! - [`DevFsStore`] — one directory, free, survives restarts. Seam S-1.
//! - `AutonomiStore` (cargo feature `autonomi`) — the real network: paid,
//!   permanent, replicated. See [`autonomi_store`] for the guarantee
//!   comparison and the client call mapping.

#![forbid(unsafe_code)]

/// The Autonomi backend. Compiled only with the `autonomi` feature so the
/// default build stays free of the libp2p / EVM stack.
#[cfg(feature = "autonomi")]
pub mod autonomi_store;
#[cfg(feature = "autonomi")]
pub use autonomi_store::{
    AutonomiConfig, AutonomiNetwork, AutonomiStore, Payer, PointerOwnerKey, WalletPayer,
};

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use async_trait::async_trait;
use daylight_protocol::{AutonomiAddress, ContentHash, ContentRef};
use thiserror::Error;

/// Storage errors.
#[derive(Debug, Error)]
pub enum StorageError {
    /// Nothing at that address.
    #[error("not found: {0:?}")]
    NotFound(AutonomiAddress),
    /// The bytes fetched for an address do not hash to the expected
    /// [`ContentHash`]. Never silently returned — corruption or a
    /// substituted blob.
    #[error("integrity: fetched bytes hash to {actual}, expected {expected}")]
    Integrity {
        /// What we got.
        actual: ContentHash,
        /// What the ref promised.
        expected: ContentHash,
    },
    /// Backend failure (network, quota, payment, disk).
    #[error("backend: {0}")]
    Backend(String),
    /// Filesystem failure (dev-fs backend).
    #[error("io {path}: {source}")]
    Io {
        /// Path involved.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
}

/// Result alias.
pub type Result<T> = std::result::Result<T, StorageError>;

/// Immutable, content-addressed bytes.
#[async_trait]
pub trait ContentStore: Send + Sync {
    /// Store bytes; idempotent for identical content. Returns a ref with
    /// both the hash and the backend's address.
    async fn put(&self, bytes: &[u8]) -> Result<ContentRef>;

    /// Fetch bytes by address. Implementations return exactly the bytes
    /// stored; integrity against a hash is checked by [`fetch_verified`].
    async fn get(&self, address: &AutonomiAddress) -> Result<Vec<u8>>;
}

/// Mutable, owner-scoped pointers to content: `namespace/key → ref`.
#[async_trait]
pub trait PointerIndex: Send + Sync {
    /// Set or replace.
    async fn set(&self, namespace: &str, key: &str, target: &ContentRef) -> Result<()>;
    /// Read.
    async fn get(&self, namespace: &str, key: &str) -> Result<Option<ContentRef>>;
}

/// Fetch a ref and verify the bytes hash to what the ref promised. This
/// is the only fetch path record readers should use.
pub async fn fetch_verified<S: ContentStore + ?Sized>(
    store: &S,
    r: &ContentRef,
) -> Result<Vec<u8>> {
    let address = r
        .address
        .as_ref()
        .ok_or_else(|| StorageError::NotFound(AutonomiAddress(String::new())))?;
    let bytes = store.get(address).await?;
    let actual = ContentHash::of(&bytes);
    if actual != r.hash {
        return Err(StorageError::Integrity {
            actual,
            expected: r.hash,
        });
    }
    Ok(bytes)
}

// ---------------------------------------------------------------------------
// In-memory backend
// ---------------------------------------------------------------------------

/// Process-local store. Tests, previews, and the offline queue's staging
/// area before a blob is pushed to the network.
#[derive(Default)]
pub struct MemoryStore {
    blobs: Mutex<HashMap<String, Vec<u8>>>,
    pointers: Mutex<HashMap<String, ContentRef>>,
}

impl MemoryStore {
    /// Empty store.
    pub fn new() -> Self {
        Self::default()
    }
    /// Number of blobs held.
    pub fn len(&self) -> usize {
        self.blobs.lock().expect("poisoned").len()
    }
    /// True when no blobs are held.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

fn hash_address(bytes: &[u8]) -> (ContentHash, AutonomiAddress) {
    let h = ContentHash::of(bytes);
    (h, AutonomiAddress(h.to_hex()))
}

#[async_trait]
impl ContentStore for MemoryStore {
    async fn put(&self, bytes: &[u8]) -> Result<ContentRef> {
        let (hash, address) = hash_address(bytes);
        self.blobs
            .lock()
            .expect("poisoned")
            .entry(address.0.clone())
            .or_insert_with(|| bytes.to_vec());
        Ok(ContentRef {
            hash,
            address: Some(address),
        })
    }
    async fn get(&self, address: &AutonomiAddress) -> Result<Vec<u8>> {
        self.blobs
            .lock()
            .expect("poisoned")
            .get(&address.0)
            .cloned()
            .ok_or_else(|| StorageError::NotFound(address.clone()))
    }
}

#[async_trait]
impl PointerIndex for MemoryStore {
    async fn set(&self, namespace: &str, key: &str, target: &ContentRef) -> Result<()> {
        self.pointers
            .lock()
            .expect("poisoned")
            .insert(format!("{namespace}/{key}"), target.clone());
        Ok(())
    }
    async fn get(&self, namespace: &str, key: &str) -> Result<Option<ContentRef>> {
        Ok(self
            .pointers
            .lock()
            .expect("poisoned")
            .get(&format!("{namespace}/{key}"))
            .cloned())
    }
}

// ---------------------------------------------------------------------------
// Dev filesystem backend
// ---------------------------------------------------------------------------

/// Blobs as `<root>/blobs/<hex>.bin`, pointers as
/// `<root>/pointers/<blake3(ns/key)>.ptr`. Atomic writes (tmp + rename).
///
/// **Development seam.** This exists so the publish → fetch → verify path
/// runs on a laptop with no network and survives a restart. It is not
/// permanent, not replicated, and not content-addressed by the network.
/// Production is the Autonomi backend; see `docs/ARCHITECTURE.md` flip
/// checklist. The type name says so on purpose.
pub struct DevFsStore {
    root: PathBuf,
}

impl DevFsStore {
    /// Open (creating directories).
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        for sub in ["blobs", "pointers"] {
            let p = root.join(sub);
            std::fs::create_dir_all(&p).map_err(|source| StorageError::Io { path: p, source })?;
        }
        Ok(Self { root })
    }

    fn blob_path(&self, address: &AutonomiAddress) -> PathBuf {
        self.root.join("blobs").join(format!("{}.bin", address.0))
    }

    fn pointer_path(&self, namespace: &str, key: &str) -> PathBuf {
        let name = ContentHash::of(format!("{namespace}/{key}").as_bytes()).to_hex();
        self.root.join("pointers").join(format!("{name}.ptr"))
    }
}

async fn write_atomic(path: &PathBuf, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    tokio::fs::write(&tmp, bytes)
        .await
        .map_err(|source| StorageError::Io {
            path: tmp.clone(),
            source,
        })?;
    tokio::fs::rename(&tmp, path)
        .await
        .map_err(|source| StorageError::Io {
            path: path.clone(),
            source,
        })
}

#[async_trait]
impl ContentStore for DevFsStore {
    async fn put(&self, bytes: &[u8]) -> Result<ContentRef> {
        let (hash, address) = hash_address(bytes);
        let path = self.blob_path(&address);
        if !path.exists() {
            write_atomic(&path, bytes).await?;
        }
        Ok(ContentRef {
            hash,
            address: Some(address),
        })
    }
    async fn get(&self, address: &AutonomiAddress) -> Result<Vec<u8>> {
        let path = self.blob_path(address);
        match tokio::fs::read(&path).await {
            Ok(b) => Ok(b),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Err(StorageError::NotFound(address.clone()))
            }
            Err(source) => Err(StorageError::Io { path, source }),
        }
    }
}

#[async_trait]
impl PointerIndex for DevFsStore {
    async fn set(&self, namespace: &str, key: &str, target: &ContentRef) -> Result<()> {
        let path = self.pointer_path(namespace, key);
        let address = target.address.as_ref().map(|a| a.0.as_str()).unwrap_or("");
        write_atomic(
            &path,
            format!("{}\n{}\n", target.hash.to_hex(), address).as_bytes(),
        )
        .await
    }
    async fn get(&self, namespace: &str, key: &str) -> Result<Option<ContentRef>> {
        let path = self.pointer_path(namespace, key);
        let text = match tokio::fs::read_to_string(&path).await {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(source) => return Err(StorageError::Io { path, source }),
        };
        let mut lines = text.lines();
        let hash = lines
            .next()
            .and_then(|h| ContentHash::from_hex(h).ok())
            .ok_or_else(|| StorageError::Backend(format!("corrupt pointer {}", path.display())))?;
        let address = lines
            .next()
            .filter(|a| !a.is_empty())
            .map(|a| AutonomiAddress(a.to_string()));
        Ok(Some(ContentRef { hash, address }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn exercise<S: ContentStore + PointerIndex>(s: &S) {
        let r1 = s.put(b"one").await.unwrap();
        let r1b = s.put(b"one").await.unwrap();
        assert_eq!(r1, r1b, "idempotent");
        let r2 = s.put(b"two").await.unwrap();
        assert_ne!(r1.address, r2.address);
        assert_eq!(fetch_verified(s, &r1).await.unwrap(), b"one");

        // Integrity check catches a ref pointing at the wrong bytes.
        let lie = ContentRef {
            hash: r1.hash,
            address: r2.address.clone(),
        };
        assert!(matches!(
            fetch_verified(s, &lie).await,
            Err(StorageError::Integrity { .. })
        ));

        assert!(matches!(
            ContentStore::get(s, &AutonomiAddress("ff".repeat(32))).await,
            Err(StorageError::NotFound(_))
        ));

        assert!(PointerIndex::get(s, "identity", "abc")
            .await
            .unwrap()
            .is_none());
        PointerIndex::set(s, "identity", "abc", &r1).await.unwrap();
        assert_eq!(
            PointerIndex::get(s, "identity", "abc").await.unwrap(),
            Some(r1.clone())
        );
        PointerIndex::set(s, "identity", "abc", &r2).await.unwrap();
        assert_eq!(
            PointerIndex::get(s, "identity", "abc").await.unwrap(),
            Some(r2)
        );
    }

    #[tokio::test]
    async fn memory_store() {
        let s = MemoryStore::new();
        exercise(&s).await;
        assert_eq!(s.len(), 2);
    }

    #[tokio::test]
    async fn dev_fs_store_persists_across_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let s = DevFsStore::open(dir.path()).unwrap();
        exercise(&s).await;
        let r = s.put(b"persist").await.unwrap();
        drop(s);
        let s2 = DevFsStore::open(dir.path()).unwrap();
        assert_eq!(fetch_verified(&s2, &r).await.unwrap(), b"persist");
        assert!(PointerIndex::get(&s2, "identity", "abc")
            .await
            .unwrap()
            .is_some());
    }
}
