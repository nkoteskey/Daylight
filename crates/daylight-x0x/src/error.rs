//! Error type for the x0x client.

use thiserror::Error;

/// Everything that can go wrong talking to x0xd.
#[derive(Debug, Error)]
pub enum Error {
    /// `api-token` / `api.port` are not where discovery looked. Usually:
    /// the daemon has not started yet, or a different instance name is in
    /// use.
    #[error("x0xd config not found at {path}: {detail}")]
    ConfigNotFound {
        /// Path examined.
        path: String,
        /// Why.
        detail: String,
    },

    /// Filesystem failure reading config (permissions, disk). Distinct
    /// from [`Error::ConfigNotFound`] because the fix is different.
    #[error("io: {0}")]
    Io(#[from] std::io::Error),

    /// Transport failure (connect refused, timeout). The daemon likely
    /// moved or died between discovery and the call; the client retries
    /// once after re-resolving.
    #[error("http transport: {0}")]
    Http(#[from] reqwest::Error),

    /// The daemon answered with a non-success status. Body verbatim.
    #[error("x0xd returned {status}: {body}")]
    Daemon {
        /// HTTP status.
        status: u16,
        /// Response body.
        body: String,
    },

    /// Response did not match the expected shape — daemon version drift.
    #[error("decode: {0}")]
    Decode(#[from] serde_json::Error),

    /// A value violated the protocol (bad base64, wrong length, missing
    /// field the daemon promised).
    #[error("protocol: {0}")]
    Protocol(String),

    /// Embedded daemon failed to start or stop.
    #[error("embedded x0xd: {0}")]
    Embedded(String),

    /// A record read from the mesh (directory entry, countersignature,
    /// notice) failed signature verification or a signer binding. Always
    /// means "reject"; never a transport condition.
    #[error("verification: {0}")]
    Verify(String),
}

impl From<daylight_identity::VerifyError> for Error {
    fn from(e: daylight_identity::VerifyError) -> Self {
        Error::Verify(e.to_string())
    }
}

impl From<daylight_identity::KeyError> for Error {
    fn from(e: daylight_identity::KeyError) -> Self {
        Error::Verify(e.to_string())
    }
}

/// Result alias.
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// True for failures where the daemon may simply have moved: connect
    /// refused or timed out. HTTP 4xx/5xx are **not** transport errors —
    /// re-resolving would just repeat them.
    pub fn is_transport(&self) -> bool {
        matches!(self, Error::Http(e) if e.is_connect() || e.is_timeout())
    }
}
