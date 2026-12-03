//! At-rest custody of identity secrets.
//!
//! ## Envelope design
//!
//! OS credential stores are the right place for a secret, but they are
//! sized for passwords: Windows Credential Manager caps a blob at ~2.5 KB
//! and Linux keyutils payloads are small, while an ML-DSA-65 secret key
//! alone is 4032 bytes. So the identity's key material is sealed with
//! ChaCha20-Poly1305 under a random 32-byte **wrapping key**, and only the
//! wrapping key goes into the OS store. The sealed blob sits in the app's
//! data directory; without the wrapping key it is inert.
//!
//! ## Providers
//!
//! The AEAD is the same RustCrypto `chacha20poly1305` that `saorsa-pqc`
//! wraps for its symmetric surface; it is used directly here only because
//! `saorsa-pqc` does not re-export the key/nonce types.
//!
//! - [`OsWrappingKey`] (feature `os-keystore`): macOS/iOS Keychain,
//!   Windows Credential Manager, Linux kernel keyutils, via the `keyring`
//!   crate's pure-Rust backends. This is what shipped apps use.
//! - [`FileWrappingKey`]: the wrapping key in a mode-0600 file next to the
//!   blob. **Dev and CI only.** It exists so the identity code path is
//!   exercised on machines without a keychain, and it logs loudly. Never
//!   the default in an app build.
//! - [`MemoryWrappingKey`]: process-lifetime random key, for tests and for
//!   ephemeral source identities that must not persist.
//!
//! ## Honest limits
//!
//! A debugger attached to the running process sees the keys. Keychain
//! ACLs bind to the code-signing identity of the reader on Apple
//! platforms; keyutils and Credential Manager scope to the OS user, not
//! the binary. Secure-enclave wrapping is a later hardening step.

use std::path::{Path, PathBuf};

use base64::Engine;
use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use zeroize::Zeroizing;

use crate::identity::Identity;
use crate::keys::{b64_decode, b64_encode, KemKeypair, KeyError, SigningKeypair};

/// Keystore errors.
#[derive(Debug, Error)]
pub enum KeystoreError {
    /// Filesystem.
    #[error("io {path}: {source}")]
    Io {
        /// Path involved.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
    /// The OS credential store refused.
    #[error("os credential store: {0}")]
    Os(String),
    /// Blob JSON malformed or wrong version.
    #[error("sealed blob: {0}")]
    Blob(String),
    /// AEAD open failed: wrong wrapping key or tampered blob.
    #[error("sealed blob did not authenticate (wrong wrapping key or tampered)")]
    Unseal,
    /// Key bytes inside the blob malformed.
    #[error(transparent)]
    Key(#[from] KeyError),
    /// Identity document inside the blob malformed.
    #[error("identity document: {0}")]
    Document(String),
}

/// Source of the 32-byte wrapping key.
pub trait WrappingKeyProvider: Send + Sync {
    /// Load the wrapping key for `label`, creating it if absent. Creation
    /// vs. load must never be ambiguous: a provider that cannot tell
    /// whether a key exists returns `Err`, never a fresh key, so an
    /// identity is never silently forked.
    fn wrapping_key(&self, label: &str) -> Result<Zeroizing<[u8; 32]>, KeystoreError>;
    /// Remove the wrapping key for `label`, if any.
    fn forget(&self, label: &str) -> Result<(), KeystoreError>;
}

impl<P: WrappingKeyProvider + ?Sized> WrappingKeyProvider for Box<P> {
    fn wrapping_key(&self, label: &str) -> Result<Zeroizing<[u8; 32]>, KeystoreError> {
        (**self).wrapping_key(label)
    }
    fn forget(&self, label: &str) -> Result<(), KeystoreError> {
        (**self).forget(label)
    }
}

fn random_key() -> Result<Zeroizing<[u8; 32]>, KeystoreError> {
    let mut k = Zeroizing::new([0u8; 32]);
    getrandom::getrandom(&mut *k).map_err(|e| KeystoreError::Os(format!("csprng: {e}")))?;
    Ok(k)
}

/// Process-lifetime random wrapping key. Nothing survives the process.
pub struct MemoryWrappingKey {
    keys: std::sync::Mutex<std::collections::HashMap<String, Zeroizing<[u8; 32]>>>,
}

impl Default for MemoryWrappingKey {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryWrappingKey {
    /// New, empty.
    pub fn new() -> Self {
        Self {
            keys: std::sync::Mutex::new(Default::default()),
        }
    }
}

impl WrappingKeyProvider for MemoryWrappingKey {
    fn wrapping_key(&self, label: &str) -> Result<Zeroizing<[u8; 32]>, KeystoreError> {
        let mut g = self.keys.lock().expect("poisoned");
        if let Some(k) = g.get(label) {
            return Ok(k.clone());
        }
        let k = random_key()?;
        g.insert(label.to_string(), k.clone());
        Ok(k)
    }
    fn forget(&self, label: &str) -> Result<(), KeystoreError> {
        self.keys.lock().expect("poisoned").remove(label);
        Ok(())
    }
}

/// Wrapping key in a mode-0600 file. Dev/CI only; logs on every use.
pub struct FileWrappingKey {
    dir: PathBuf,
}

impl FileWrappingKey {
    /// Keys live at `<dir>/<label>.wrap`.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }
    fn path(&self, label: &str) -> PathBuf {
        self.dir.join(format!("{label}.wrap"))
    }
}

impl WrappingKeyProvider for FileWrappingKey {
    fn wrapping_key(&self, label: &str) -> Result<Zeroizing<[u8; 32]>, KeystoreError> {
        let path = self.path(label);
        match std::fs::read(&path) {
            Ok(bytes) => {
                let arr: [u8; 32] = bytes.try_into().map_err(|_| {
                    KeystoreError::Blob(format!("{} is not 32 bytes", path.display()))
                })?;
                Ok(Zeroizing::new(arr))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                eprintln!(
                    "[daylight-identity] WARNING: FileWrappingKey is a dev-only keystore; writing {}",
                    path.display()
                );
                let k = random_key()?;
                std::fs::create_dir_all(&self.dir).map_err(|source| KeystoreError::Io {
                    path: self.dir.clone(),
                    source,
                })?;
                write_private(&path, &*k)?;
                Ok(k)
            }
            Err(source) => Err(KeystoreError::Io { path, source }),
        }
    }
    fn forget(&self, label: &str) -> Result<(), KeystoreError> {
        let path = self.path(label);
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(source) => Err(KeystoreError::Io { path, source }),
        }
    }
}

/// Wrapping key in the OS credential store.
#[cfg(feature = "os-keystore")]
pub struct OsWrappingKey {
    service: String,
}

#[cfg(feature = "os-keystore")]
impl OsWrappingKey {
    /// Credential-store service name, e.g. `org.daylight.identity`.
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }
    fn entry(&self, label: &str) -> Result<keyring::Entry, KeystoreError> {
        keyring::Entry::new(&self.service, label).map_err(|e| KeystoreError::Os(e.to_string()))
    }
}

#[cfg(feature = "os-keystore")]
impl WrappingKeyProvider for OsWrappingKey {
    fn wrapping_key(&self, label: &str) -> Result<Zeroizing<[u8; 32]>, KeystoreError> {
        let entry = self.entry(label)?;
        match entry.get_secret() {
            Ok(bytes) => {
                let arr: [u8; 32] = bytes
                    .try_into()
                    .map_err(|_| KeystoreError::Os("stored wrapping key is not 32 bytes".into()))?;
                Ok(Zeroizing::new(arr))
            }
            Err(keyring::Error::NoEntry) => {
                let k = random_key()?;
                entry
                    .set_secret(&*k)
                    .map_err(|e| KeystoreError::Os(e.to_string()))?;
                Ok(k)
            }
            // Anything else (locked keychain, denied ACL, platform error)
            // is NOT "absent": creating a new key here would fork the
            // identity. Surface it.
            Err(e) => Err(KeystoreError::Os(e.to_string())),
        }
    }
    fn forget(&self, label: &str) -> Result<(), KeystoreError> {
        match self.entry(label)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(KeystoreError::Os(e.to_string())),
        }
    }
}

/// What gets sealed.
#[derive(Serialize, Deserialize)]
struct KeyMaterial {
    signing_public: String,
    signing_secret: String,
    kem_public: String,
    kem_secret: String,
    /// The signed identity document, so a load reconstructs the whole
    /// identity without a second file.
    document: serde_json::Value,
}

/// Sealed key material envelope (on disk for the keystore, or inside a
/// recovery kit).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SealedBlob {
    /// Envelope version.
    pub v: u16,
    /// AEAD name; `chacha20poly1305`.
    pub aead: String,
    /// Base64 12-byte nonce.
    pub nonce: String,
    /// Base64 ciphertext with tag.
    pub ciphertext: String,
}

const BLOB_VERSION: u16 = 1;
const AEAD: &str = "chacha20poly1305";

/// Seal an identity's key material under a 32-byte key. `aad` binds the
/// blob to its purpose (the keystore label, or the recovery kit id) so a
/// blob sealed for one cannot be presented as the other.
pub(crate) fn seal_identity(
    identity: &Identity,
    key: &[u8; 32],
    aad: &[u8],
) -> Result<SealedBlob, KeystoreError> {
    let material = KeyMaterial {
        signing_public: b64_encode(identity.signing.public_key_bytes()),
        signing_secret: b64_encode(&identity.signing.secret_key_bytes()),
        kem_public: b64_encode(identity.kem.public_key_bytes()),
        kem_secret: b64_encode(&identity.kem.secret_key_bytes()),
        document: serde_json::to_value(&identity.document)
            .map_err(|e| KeystoreError::Document(e.to_string()))?,
    };
    let plaintext = Zeroizing::new(
        serde_json::to_vec(&material).map_err(|e| KeystoreError::Blob(e.to_string()))?,
    );
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    let nonce = ChaCha20Poly1305::generate_nonce(&mut OsRng);
    let ciphertext = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: &plaintext,
                aad,
            },
        )
        .map_err(|e| KeystoreError::Blob(format!("seal: {e:?}")))?;
    Ok(SealedBlob {
        v: BLOB_VERSION,
        aead: AEAD.into(),
        nonce: base64::engine::general_purpose::STANDARD.encode(nonce),
        ciphertext: b64_encode(&ciphertext),
    })
}

/// Inverse of [`seal_identity`]; the document inside is re-verified
/// against the keys.
pub(crate) fn unseal_identity(
    blob: &SealedBlob,
    key: &[u8; 32],
    aad: &[u8],
) -> Result<Identity, KeystoreError> {
    if blob.v != BLOB_VERSION || blob.aead != AEAD {
        return Err(KeystoreError::Blob(format!(
            "unsupported blob v{} aead {}",
            blob.v, blob.aead
        )));
    }
    let nonce_bytes = b64_decode(&blob.nonce, "blob.nonce")?;
    if nonce_bytes.len() != 12 {
        return Err(KeystoreError::Blob("nonce must be 12 bytes".into()));
    }
    let ciphertext = b64_decode(&blob.ciphertext, "blob.ciphertext")?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    let nonce = Nonce::from_slice(&nonce_bytes);
    let plaintext = Zeroizing::new(
        cipher
            .decrypt(
                nonce,
                Payload {
                    msg: &ciphertext,
                    aad,
                },
            )
            .map_err(|_| KeystoreError::Unseal)?,
    );
    let material: KeyMaterial =
        serde_json::from_slice(&plaintext).map_err(|e| KeystoreError::Blob(e.to_string()))?;
    let signing = SigningKeypair::from_bytes(
        &b64_decode(&material.signing_public, "signing_public")?,
        &b64_decode(&material.signing_secret, "signing_secret")?,
    )?;
    let kem = KemKeypair::from_bytes(
        &b64_decode(&material.kem_public, "kem_public")?,
        &b64_decode(&material.kem_secret, "kem_secret")?,
    )?;
    let document = serde_json::from_value(material.document)
        .map_err(|e| KeystoreError::Document(e.to_string()))?;
    Identity::from_parts(document, signing, kem).map_err(|e| KeystoreError::Document(e.to_string()))
}

/// Persists one identity: sealed keys plus its public document.
pub struct IdentityStore<P: WrappingKeyProvider> {
    dir: PathBuf,
    label: String,
    provider: P,
}

impl<P: WrappingKeyProvider> IdentityStore<P> {
    /// `dir` receives `identity.sealed.json` and `identity.json`;
    /// `label` names the wrapping key in the provider (one per identity
    /// per app).
    pub fn new(dir: impl Into<PathBuf>, label: impl Into<String>, provider: P) -> Self {
        Self {
            dir: dir.into(),
            label: label.into(),
            provider,
        }
    }

    fn sealed_path(&self) -> PathBuf {
        self.dir.join("identity.sealed.json")
    }
    fn document_path(&self) -> PathBuf {
        self.dir.join("identity.json")
    }

    /// Whether a sealed identity exists on disk.
    pub fn exists(&self) -> bool {
        self.sealed_path().exists()
    }

    /// Seal and write. Atomic (tmp + rename) so a crash never leaves a
    /// torn blob.
    pub fn save(&self, identity: &Identity) -> Result<(), KeystoreError> {
        std::fs::create_dir_all(&self.dir).map_err(|source| KeystoreError::Io {
            path: self.dir.clone(),
            source,
        })?;
        let wk = self.provider.wrapping_key(&self.label)?;
        let blob = seal_identity(identity, &wk, self.label.as_bytes())?;
        let json =
            serde_json::to_vec_pretty(&blob).map_err(|e| KeystoreError::Blob(e.to_string()))?;
        write_private(&self.sealed_path(), &json)?;
        let doc = serde_json::to_vec_pretty(&identity.document)
            .map_err(|e| KeystoreError::Document(e.to_string()))?;
        write_private(&self.document_path(), &doc)?;
        Ok(())
    }

    /// Unseal and load. `Ok(None)` when nothing is stored.
    pub fn load(&self) -> Result<Option<Identity>, KeystoreError> {
        let path = self.sealed_path();
        let json = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(source) => return Err(KeystoreError::Io { path, source }),
        };
        let blob: SealedBlob =
            serde_json::from_slice(&json).map_err(|e| KeystoreError::Blob(e.to_string()))?;
        let wk = self.provider.wrapping_key(&self.label)?;
        Ok(Some(unseal_identity(&blob, &wk, self.label.as_bytes())?))
    }

    /// Remove the sealed blob, the public document, and the wrapping key.
    pub fn wipe(&self) -> Result<(), KeystoreError> {
        for p in [self.sealed_path(), self.document_path()] {
            match std::fs::remove_file(&p) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(source) => return Err(KeystoreError::Io { path: p, source }),
            }
        }
        self.provider.forget(&self.label)
    }
}

/// Write `bytes` to `path` atomically with owner-only permissions.
fn write_private(path: &Path, bytes: &[u8]) -> Result<(), KeystoreError> {
    let tmp = path.with_extension("tmp");
    {
        use std::io::Write;
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp).map_err(|source| KeystoreError::Io {
            path: tmp.clone(),
            source,
        })?;
        f.write_all(bytes).map_err(|source| KeystoreError::Io {
            path: tmp.clone(),
            source,
        })?;
        f.sync_all().map_err(|source| KeystoreError::Io {
            path: tmp.clone(),
            source,
        })?;
    }
    std::fs::rename(&tmp, path).map_err(|source| KeystoreError::Io {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use daylight_protocol::IdentityKind;

    #[test]
    fn save_load_wipe_round_trip_with_file_provider() {
        let dir = tempfile::tempdir().unwrap();
        let store = IdentityStore::new(
            dir.path(),
            "test-identity",
            FileWrappingKey::new(dir.path()),
        );
        assert!(!store.exists());
        assert!(store.load().unwrap().is_none());

        let id = Identity::create("Anika", IdentityKind::Reporter, 1_700_000_000_000).unwrap();
        store.save(&id).unwrap();
        assert!(store.exists());

        let back = store.load().unwrap().expect("stored");
        assert_eq!(back.id(), id.id());
        assert_eq!(back.document(), id.document());
        // The reloaded secret key signs; the original public key verifies.
        let sig = back.signing.sign_raw(b"x").unwrap();
        assert!(crate::keys::verify_raw(id.signing.public_key_bytes(), b"x", &sig).unwrap());

        // Wrong wrapping key cannot open the blob.
        let other = IdentityStore::new(dir.path(), "test-identity", MemoryWrappingKey::new());
        assert!(matches!(other.load(), Err(KeystoreError::Unseal)));

        store.wipe().unwrap();
        assert!(!store.exists());
        assert!(!dir.path().join("test-identity.wrap").exists());
    }

    #[cfg(unix)]
    #[test]
    fn files_are_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let store = IdentityStore::new(dir.path(), "perm", FileWrappingKey::new(dir.path()));
        let id = Identity::create("P", IdentityKind::Source, 1).unwrap();
        store.save(&id).unwrap();
        for f in ["identity.sealed.json", "identity.json", "perm.wrap"] {
            let mode = std::fs::metadata(dir.path().join(f))
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600, "{f} mode {mode:o}");
        }
    }
}
