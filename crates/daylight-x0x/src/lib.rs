//! # daylight-x0x
//!
//! Daylight's connection to the x0x mesh daemon (`x0xd`).
//!
//! x0x supplies transport (QUIC with NAT traversal), device agent
//! identity (ML-DSA-65), gossip pub/sub, durable direct messages sealed
//! with ML-KEM-768, replicated KV stores, and encrypted groups. Daylight
//! never re-implements any of it; this crate is a client plus the
//! lifecycle glue an app shell needs.
//!
//! ## Two ways to reach a daemon
//!
//! - **Embedded** (feature `embedded`, the default for every Daylight app):
//!   [`ensure_embedded_daemon`] runs x0xd in-process under the app's data
//!   directory. Desktop and mobile alike.
//! - **External**: [`Config::discover`] finds a separately running
//!   `x0xd --name daylight` through its `api.port` / `api-token` files.
//!   For developers and for hosts that already run a fleet daemon.
//!
//! Either way the app ends up with a [`Config`] and builds one
//! [`Client`], shared as `Arc`, for its whole life.
//!
//! ## What Daylight uses x0x for
//!
//! | Need | x0x primitive |
//! |---|---|
//! | Device countersignatures | `POST /agent/sign` (context-bound DST, same layout as identity-key signatures) |
//! | Publish "new article / new attestation / new challenge" notices | gossip topics `daylight.<kind>.v1` ([`notices`]) |
//! | Reporter / outlet directory | `self_keyed` KV store: each agent writes only under its own id ([`directory`]) |
//! | Bind a device agent to an identity | [`enroll`]: `DeviceEnrollment` signed by the identity, countersignatures via `/agent/sign` |
//! | Throwaway mesh identity for a source (ADR-0009) | [`throwaway`]: a fresh embedded instance per channel, wiped after |
//! | Source → reporter intake and continuation channel | durable DMs (`logical_id` idempotency), later GSS groups |
//! | Same-machine IPC between Daylight processes | `local:` topics (never gossipped) |
//!
//! Article bytes themselves go to Autonomi (`daylight-storage`), never
//! over gossip.

#![forbid(unsafe_code)]
// x0x 0.59's embedded server has async blocks deep enough that an optimised
// (release) build overflows rustc's default query depth of 128 while computing
// their layout (`x0x::server::routes::named_groups`). Debug builds don't hit it,
// so CI passed; the iOS release build failed. 512 leaves headroom.
#![recursion_limit = "512"]

pub mod client;
pub mod config;
pub mod directory;
#[cfg(feature = "embedded")]
pub mod embedded;
pub mod enroll;
pub mod error;
pub mod events;
pub mod model;
pub mod notices;
#[cfg(feature = "embedded")]
pub mod throwaway;

pub use client::{Client, StorePolicy, AGENT_SIGN_MAX_BYTES};
pub use config::{
    discovery_base, instance_dir, set_discovery_base, Config, ConfigSource, DEFAULT_INSTANCE,
};
pub use directory::{Directory, DirectoryEntry, DirectoryListing};
#[cfg(feature = "embedded")]
pub use embedded::{
    ensure_embedded_daemon, quiesce_embedded_daemon, EmbeddedDaemon, EmbeddedOptions,
};
pub use enroll::{
    agent_id_for_public_key, agent_key, countersign, enroll_this_device, enroll_this_device_with,
    verify_countersign, verify_countersign_via_daemon, AgentKey,
};
pub use error::{Error, Result};
pub use events::{spawn_event_stream, AbortOnDrop, Stream};
pub use model::{
    AgentCard, AgentInfo, AgentSignResponse, DirectMessage, DirectSendOptions, DirectSendResponse,
    Event, GossipMessage, HealthInfo, PublishResponse, StoreSummary, StoreWriter, StoredValue,
    SubscribeResponse,
};
pub use notices::{
    announce, subscribe_notices, Notice, NoticeKind, NoticeStream, ReceivedNotice,
    MAX_NOTICE_BYTES, NOTICE_VERSION,
};
#[cfg(feature = "embedded")]
pub use throwaway::ThrowawayInstance;

/// Gossip topic names Daylight publishes on. Dot-separated per x0x
/// convention; `v1` is part of the contract.
pub mod topics {
    /// A new or edited publication landed on Autonomi: payload is the
    /// signed publication's content ref as JSON.
    pub const PUBLICATIONS: &str = "daylight.publications.v1";
    /// A new attestation or revocation was published.
    pub const ATTESTATIONS: &str = "daylight.attestations.v1";
    /// A new challenge or response landed (discourse records).
    pub const CHALLENGES: &str = "daylight.challenges.v1";
    /// An edit (correction, update, retraction, rollback, style) of an
    /// existing publication landed.
    pub const CORRECTIONS: &str = "daylight.corrections.v1";
    /// A new forecast or forecast resolution landed.
    pub const FORECASTS: &str = "daylight.forecasts.v1";
    /// A batch of signed content claims landed (ADR-0016).
    pub const CLAIMS: &str = "daylight.claims.v1";
    /// A witness receipt for a publication version landed (§A7.4).
    pub const WITNESSES: &str = "daylight.witnesses.v1";
    /// A relayed, issuer-signed revocation list landed (§A3). Readers
    /// download the whole list and check it locally.
    pub const REVOCATION_LISTS: &str = "daylight.revocation-lists.v1";
    /// Every mesh-wide notice topic, in a stable order.
    pub const ALL_NOTICES: [&str; 8] = [
        PUBLICATIONS,
        ATTESTATIONS,
        CHALLENGES,
        CORRECTIONS,
        FORECASTS,
        CLAIMS,
        WITNESSES,
        REVOCATION_LISTS,
    ];
    /// Same-machine IPC between Daylight processes on one daemon.
    pub const LOCAL_EVENTS: &str = "local:daylight/events";
}

/// KV store topics Daylight joins.
pub mod stores {
    /// Owner-free directory of identity documents and device enrollments.
    /// Key layout: `<agent_id>` → the enrolling identity's document;
    /// `<agent_id>/enrollment` → the signed enrollment.
    pub const DIRECTORY: &str = "daylight:directory/v1";
}
