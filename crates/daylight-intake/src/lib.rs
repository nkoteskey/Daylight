//! # daylight-intake
//!
//! The dead-drop transport for source submissions — ADR-0009's option (c),
//! built first because it is the one transport whose privacy claims the
//! code can enforce today (`docs/PRODUCT_PLAN.md` §2.6).
//!
//! ## The shape
//!
//! ```text
//! reporter                                   source
//! ────────                                   ──────
//! DropBox::create ─► N slots under            Sender::from_invite(invite)
//!   drop/<reporter>/<token>  (pre-allocated)    ├─ verifies the reporter's signature
//! Invite (signed) ──── QR / bundle ──────────►  ├─ mints an ephemeral Source identity
//!                                               │    (memory only, never written)
//!                                               └─ seal(submission) to the reporter's
//!                                                  identity KEM key, sign with the
//!                                                  ephemeral key
//!                          ContentStore::put ◄── sealed envelope (or OfflineQueue
//!                          PointerIndex::set ◄── slot → envelope   until online)
//! DropBox::poll ─► fetch_verified, open,
//!   mark slot used                           OfflineQueue::wipe, drop identity
//! DropBox::burn ─► overwrite + remove state
//! ```
//!
//! Nothing here talks to x0xd. Every byte goes through `daylight-storage`
//! (ADR-0005); every signature is `DST(context, JCS(record))` (ADR-0004);
//! the source's identity is the same type as a reporter's, kind `Source`,
//! held only in memory (ADR-0002, ADR-0009).
//!
//! ## What this transport hides, and what it does not
//!
//! Stated once, here, so the copy in `apps/daylight-source` can quote it
//! (`docs/DESIGN_CONTRACT_SOURCE_INTAKE.md`, "What the network does and
//! does not hide").
//!
//! **Hidden:**
//!
//! - **The fact of contact, from the mesh.** No x0x DM, no gossip, no
//!   inbox topic. No mesh peer learns that anyone wrote to this reporter.
//! - **The content, from everyone but the reporter.** The submission is
//!   sealed to the reporter's *identity* ML-KEM-768 key before it leaves
//!   the device. Storage nodes, the offline queue on disk, and any relay
//!   hold ciphertext only. The envelope header (`v`, `recipient`,
//!   `sent_at`) is bound into the AEAD as associated data, so it cannot be
//!   re-addressed or re-dated without detection.
//! - **The source's identity, from the reporter and from storage.** The
//!   source holds no durable identity and no wallet. The reporter learns
//!   only which slot was used and the ephemeral signing key that signed
//!   the envelope; that key is discarded after the send and is worthless
//!   to anyone afterwards.
//! - **Anything on the phone after `OfflineQueue::flush` + `wipe` and the
//!   `Sender` is dropped.** The queue never holds plaintext; the identity
//!   never touches disk; wipe overwrites before it removes.
//!
//! **Not hidden:**
//!
//! - **The source's IP address, from the storage nodes it writes to.**
//!   Autonomi storage nodes (or whatever backs `ContentStore`) see the
//!   writer's network address. Only a hiding transport (ADR-0009 option
//!   (a), F-7) removes this.
//! - **That a slot was filled, and roughly when.** The pointer under
//!   `drop/<reporter>/<slot>` is public storage state; an observer who
//!   already knows the reporter's slot tokens (only the reporter and the
//!   invited source do) can see a slot change. `sent_at` inside the
//!   envelope is the source's own clock and is visible only to the
//!   reporter; callers may coarsen it.
//! - **The ephemeral signing public key** inside the envelope's
//!   `signature.public_key`. It is in the clear by design: the signature
//!   is what lets the reporter tell one source's envelopes apart and lets
//!   a continuation channel bind to the same key if the source chooses
//!   one. It links nothing to a person, device, or network endpoint.
//!
//! ## Pre-production seams
//!
//! Each is marked at its site with a comment naming this list; the rows
//! belong in `docs/ARCHITECTURE.md` §7 (this crate must not edit that file).
//!
//! 1. **Metadata stripping is a no-op.** [`NoopStripper`] is the only
//!    [`MetadataStripper`]. Real EXIF/XMP/document-property stripping ships
//!    in F-4.
//! 2. **Slot write authority is the token's unguessability.** The
//!    `PointerIndex` seam has no per-key ownership, so the 256-bit random
//!    slot token is the only guard on a slot write. Production target: an
//!    owner-keyed Autonomi Pointer/Scratchpad per slot, pre-funded by the
//!    reporter, whose secret key travels in the invite (F-1 backend, F-4
//!    wiring).
//! 3. **Duress passcode hashes are BLAKE3 keyed hashes**, fast by
//!    construction. A short PIN can be brute-forced offline by anyone who
//!    holds the hash file. Production target: a memory-hard KDF or the OS
//!    secure element, hashes stored under the OS keystore (F-4).
//! 4. **Secure delete is overwrite-then-remove**, which does not reach the
//!    physical block on copy-on-write or wear-levelled media. Production
//!    target: per-app data directory under OS full-disk encryption plus
//!    key destruction (F-4 app shells).

#![forbid(unsafe_code)]

pub mod dropbox;
pub mod duress;
pub mod envelope;
pub mod source;

use std::path::PathBuf;

use daylight_identity::{KeyError, SignError, VerifyError};
use daylight_protocol::{CanonicalError, IdentityId};
use daylight_storage::StorageError;
use thiserror::Error;

pub use dropbox::{
    slot_namespace, verify_invite, DropBox, DropBoxSet, Invite, InvitePayload, Received, Slot,
    INVITE_CONTEXT, INVITE_VERSION, SLOT_NAMESPACE_PREFIX,
};
pub use duress::{DuressWipe, PasscodeHashes, Verdict, WipeReport};
pub use envelope::{
    open, open_bytes, seal, Attachment, IntakeEnvelope, MetadataStripper, NoopStripper, Opened,
    Submission, INTAKE_ENVELOPE_VERSION, KDF_CONTEXT,
};
pub use source::{FlushReport, OfflineQueue, QueueId, Receipt, Sender};

/// Errors from the intake crate.
#[derive(Debug, Error)]
pub enum IntakeError {
    /// Storage seam failure.
    #[error(transparent)]
    Storage(#[from] StorageError),
    /// Signing failed.
    #[error(transparent)]
    Sign(#[from] SignError),
    /// A signature did not verify or was bound to the wrong signer.
    #[error(transparent)]
    Verify(#[from] VerifyError),
    /// Key material malformed or a PQC operation refused.
    #[error(transparent)]
    Key(#[from] KeyError),
    /// A record could not be canonicalized.
    #[error(transparent)]
    Canonical(#[from] CanonicalError),
    /// The envelope is addressed to someone else.
    #[error("envelope is for {envelope_for}, not for {reporter}")]
    NotForRecipient {
        /// The `recipient` field of the envelope.
        envelope_for: IdentityId,
        /// The identity that tried to open it.
        reporter: IdentityId,
    },
    /// AEAD authentication failed: the ciphertext or the bound header was
    /// altered, or the shared secret is wrong.
    #[error("envelope does not decrypt")]
    Decrypt,
    /// The record version is not one this build understands.
    #[error("unsupported {what} version {v}")]
    UnsupportedVersion {
        /// Which record.
        what: &'static str,
        /// The version found.
        v: u16,
    },
    /// Bytes or JSON that do not parse as the expected record.
    #[error("malformed {0}")]
    Malformed(String),
    /// An input the caller supplied is invalid.
    #[error("invalid input: {0}")]
    Invalid(String),
    /// The slot has already been used by this sender.
    #[error("slot {0} already spent")]
    SlotSpent(String),
    /// Filesystem failure.
    #[error("io {path}: {source}")]
    Io {
        /// Path involved.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
    /// The OS random source failed.
    #[error("random: {0}")]
    Random(String),
}

/// Result alias.
pub type Result<T> = std::result::Result<T, IntakeError>;

/// Fill `buf` from the OS CSPRNG.
pub(crate) fn random_bytes(buf: &mut [u8]) -> Result<()> {
    getrandom::getrandom(buf).map_err(|e| IntakeError::Random(e.to_string()))
}

/// Filesystem helpers shared by the queue and the drop-box state.
pub(crate) mod fsutil {
    use std::io::{Seek, Write};
    use std::path::{Path, PathBuf};

    use super::{IntakeError, Result};

    fn io(path: &Path) -> impl FnOnce(std::io::Error) -> IntakeError + '_ {
        move |source| IntakeError::Io {
            path: path.to_path_buf(),
            source,
        }
    }

    /// Create `dir` (and parents) with owner-only permissions on Unix.
    pub(crate) fn create_private_dir(dir: &Path) -> Result<()> {
        std::fs::create_dir_all(dir).map_err(io(dir))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
                .map_err(io(dir))?;
        }
        Ok(())
    }

    /// Write `bytes` to `path` atomically (tmp + rename) with owner-only
    /// permissions.
    pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
        let tmp: PathBuf = path.with_extension("tmp");
        {
            let mut opts = std::fs::OpenOptions::new();
            opts.write(true).create(true).truncate(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            let mut f = opts.open(&tmp).map_err(io(&tmp))?;
            f.write_all(bytes).map_err(io(&tmp))?;
            f.sync_all().map_err(io(&tmp))?;
        }
        std::fs::rename(&tmp, path).map_err(io(path))
    }

    /// Overwrite a file's contents with zeros, sync, then remove it.
    ///
    /// Pre-production seam 4 (see the crate docs): on copy-on-write and
    /// wear-levelled media the overwrite may land on a fresh block and the
    /// old bytes survive until garbage collection. This is best-effort
    /// hygiene; the real protection is that nothing sensitive is written
    /// in the clear in the first place.
    pub(crate) fn shred(path: &Path) -> Result<()> {
        let meta = match std::fs::metadata(path) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(source) => {
                return Err(IntakeError::Io {
                    path: path.to_path_buf(),
                    source,
                })
            }
        };
        if meta.is_file() {
            let len = meta.len() as usize;
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .open(path)
                .map_err(io(path))?;
            f.seek(std::io::SeekFrom::Start(0)).map_err(io(path))?;
            let zeros = vec![0u8; 64 * 1024];
            let mut remaining = len;
            while remaining > 0 {
                let n = remaining.min(zeros.len());
                f.write_all(&zeros[..n]).map_err(io(path))?;
                remaining -= n;
            }
            f.sync_all().map_err(io(path))?;
        }
        std::fs::remove_file(path).map_err(io(path))
    }

    /// Shred every regular file under `dir` (one level; subdirectories
    /// are recursed) and remove the directory tree.
    pub(crate) fn shred_dir(dir: &Path) -> Result<()> {
        let entries = match std::fs::read_dir(dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(source) => {
                return Err(IntakeError::Io {
                    path: dir.to_path_buf(),
                    source,
                })
            }
        };
        for entry in entries {
            let entry = entry.map_err(io(dir))?;
            let path = entry.path();
            let ft = entry.file_type().map_err(io(&path))?;
            if ft.is_dir() {
                shred_dir(&path)?;
            } else {
                shred(&path)?;
            }
        }
        std::fs::remove_dir(dir).map_err(io(dir))
    }
}
