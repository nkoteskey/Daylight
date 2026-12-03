//! One error type for the whole core. Every command in the Tauri shell
//! maps it to a string; the variants exist so tests and the shell can
//! tell "no identity yet" from "storage failed".

use std::path::PathBuf;

use thiserror::Error;

/// Errors from the app core.
#[derive(Debug, Error)]
pub enum CoreError {
    /// A reporter-side command was called on a reader-only install.
    #[error("no identity on this install; create one first")]
    NoIdentity,
    /// The publishing pipeline.
    #[error(transparent)]
    Publish(#[from] daylight_publish::PublishError),
    /// Storage.
    #[error(transparent)]
    Storage(#[from] daylight_storage::StorageError),
    /// The keystore.
    #[error(transparent)]
    Keystore(#[from] daylight_identity::KeystoreError),
    /// Identity operations.
    #[error(transparent)]
    Identity(#[from] daylight_identity::IdentityError),
    /// Signing.
    #[error(transparent)]
    Sign(#[from] daylight_identity::SignError),
    /// Verification.
    #[error(transparent)]
    Verify(#[from] daylight_identity::VerifyError),
    /// Recovery kit.
    #[error(transparent)]
    Recovery(#[from] daylight_identity::RecoveryError),
    /// Source intake.
    #[error(transparent)]
    Intake(#[from] daylight_intake::IntakeError),
    /// Accountability records.
    #[error(transparent)]
    Accountability(#[from] daylight_accountability::RecordError),
    /// The mesh.
    #[error(transparent)]
    X0x(#[from] daylight_x0x::Error),
    /// Canonical JSON.
    #[error(transparent)]
    Canonical(#[from] daylight_protocol::CanonicalError),
    /// JSON.
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    /// Filesystem.
    #[error("io {path}: {source}")]
    Io {
        /// Path involved.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
    /// Input rejected.
    #[error("invalid input: {0}")]
    Invalid(String),
    /// Not found.
    #[error("not found: {0}")]
    NotFound(String),
    /// A feature this build did not enable or this seam does not do yet.
    #[error("unsupported: {0}")]
    Unsupported(String),
}

/// Result alias.
pub type Result<T> = std::result::Result<T, CoreError>;

pub(crate) fn io_err(path: &std::path::Path, source: std::io::Error) -> CoreError {
    CoreError::Io {
        path: path.to_path_buf(),
        source,
    }
}
