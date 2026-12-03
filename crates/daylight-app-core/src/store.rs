//! The storage seam as the core holds it: one `Arc<dyn Store>` that is
//! both a [`ContentStore`] and a [`PointerIndex`] (ADR-0005), plus the
//! in-memory overlay pre-flight runs the real verifier against.

use std::sync::Arc;

use async_trait::async_trait;
use daylight_protocol::{AutonomiAddress, ContentRef};
use daylight_storage::{ContentStore, MemoryStore, PointerIndex, Result as StorageResult};

/// A backend that is both halves of the seam. Blanket-implemented, so any
/// `ContentStore + PointerIndex` (`MemoryStore`, `DevFsStore`,
/// `AutonomiStore`) is a `Store`, and `dyn Store` is usable wherever
/// `daylight-publish` asks for `S: ContentStore + PointerIndex + ?Sized`.
pub trait Store: ContentStore + PointerIndex {}

impl<T: ContentStore + PointerIndex + ?Sized> Store for T {}

/// A sized handle over the shared backend, for APIs that take
/// `S: ContentStore + PointerIndex` without `?Sized`
/// (`daylight_intake::DropBox`).
#[derive(Clone)]
pub struct SharedStore(pub Arc<dyn Store>);

#[async_trait]
impl ContentStore for SharedStore {
    async fn put(&self, bytes: &[u8]) -> StorageResult<ContentRef> {
        self.0.put(bytes).await
    }
    async fn get(&self, address: &AutonomiAddress) -> StorageResult<Vec<u8>> {
        ContentStore::get(&*self.0, address).await
    }
}

#[async_trait]
impl PointerIndex for SharedStore {
    async fn set(&self, namespace: &str, key: &str, target: &ContentRef) -> StorageResult<()> {
        PointerIndex::set(&*self.0, namespace, key, target).await
    }
    async fn get(&self, namespace: &str, key: &str) -> StorageResult<Option<ContentRef>> {
        PointerIndex::get(&*self.0, namespace, key).await
    }
}

/// Reads fall through to the base store when the overlay lacks them;
/// writes stay in memory. Pre-flight publishes a draft into this so the
/// same `fetch` + `verify_with` path that scores a stored article scores
/// the draft, and nothing reaches the real backend.
pub struct Overlay {
    base: Arc<dyn Store>,
    mem: MemoryStore,
}

impl Overlay {
    /// An empty overlay over `base`.
    pub fn over(base: Arc<dyn Store>) -> Self {
        Self {
            base,
            mem: MemoryStore::new(),
        }
    }
}

#[async_trait]
impl ContentStore for Overlay {
    async fn put(&self, bytes: &[u8]) -> StorageResult<ContentRef> {
        self.mem.put(bytes).await
    }
    async fn get(&self, address: &AutonomiAddress) -> StorageResult<Vec<u8>> {
        match ContentStore::get(&self.mem, address).await {
            Ok(b) => Ok(b),
            Err(daylight_storage::StorageError::NotFound(_)) => {
                ContentStore::get(&*self.base, address).await
            }
            Err(e) => Err(e),
        }
    }
}

#[async_trait]
impl PointerIndex for Overlay {
    async fn set(&self, namespace: &str, key: &str, target: &ContentRef) -> StorageResult<()> {
        PointerIndex::set(&self.mem, namespace, key, target).await
    }
    async fn get(&self, namespace: &str, key: &str) -> StorageResult<Option<ContentRef>> {
        match PointerIndex::get(&self.mem, namespace, key).await? {
            Some(r) => Ok(Some(r)),
            None => PointerIndex::get(&*self.base, namespace, key).await,
        }
    }
}
