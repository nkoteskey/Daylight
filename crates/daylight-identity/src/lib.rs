//! # daylight-identity
//!
//! Who signs what, and how the keys are kept.
//!
//! ## The two kinds of key
//!
//! | Key | Held by | Lifetime | Signs |
//! |---|---|---|---|
//! | **Identity key** (this crate) | The app, sealed in the keystore | Years; rotatable; recoverable | Publications, attestations, identity documents, device enrollments, revocations |
//! | **Device agent key** | x0xd, never exported | Per install | Mesh transport, and device countersignatures via `POST /agent/sign` |
//!
//! A reporter is their identity key. Their phone and laptop are devices
//! enrolled under it. This matches x0x's own owner → agent → machine
//! layering without depending on x0x's still-experimental owner key-move
//! machinery, and it gives Daylight the properties the verification
//! contract needs and x0x agents lack: rotation with a public chain,
//! 3-of-5 recovery, and a PANIC revocation that survives the loss of every
//! device.
//!
//! ## No bespoke crypto
//!
//! ML-DSA-65, ML-KEM-768 and ChaCha20-Poly1305 all come from `saorsa-pqc`.
//! This crate composes them; it implements none of them.
//!
//! ## Recovery
//!
//! [`recovery::RecoveryKit`]: Shamir 3-of-5 (any threshold-of-total) over
//! a copy of the key material sealed under a fresh recovery key, in the
//! same envelope the keystore uses. Guardians hold shares; the blob is
//! inert without them.

#![forbid(unsafe_code)]

pub mod id;
pub mod identity;
pub mod keys;
pub mod keystore;
pub mod recovery;
pub mod sign;

pub use id::{four_word_address, identity_id_for, IdentityRef};
pub use identity::{
    verify_attestation, verify_device_enrollment, verify_identity_document, verify_key_rotation,
    verify_revocation, Identity, IdentityError,
};
pub use keys::{encapsulate_to, verify_raw, KemKeypair, KeyError, SigningKeypair};
#[cfg(feature = "os-keystore")]
pub use keystore::OsWrappingKey;
pub use keystore::{
    FileWrappingKey, IdentityStore, KeystoreError, MemoryWrappingKey, SealedBlob,
    WrappingKeyProvider,
};
pub use recovery::{RecoveryBlob, RecoveryError, RecoveryKit, RecoveryShare};
pub use sign::{
    sign_record, signer_of, verify_record, verify_signed_json, ExpectedSigner, SignError,
    VerifyError,
};

/// Milliseconds since the Unix epoch, now.
pub fn now_millis() -> daylight_protocol::UnixMillis {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
