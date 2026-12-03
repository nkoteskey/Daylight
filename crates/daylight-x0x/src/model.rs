//! Wire shapes of the x0xd responses Daylight consumes. Every struct
//! tolerates extra fields and defaults optional ones, because the daemon's
//! surface moves faster than this crate (x0x 0.41 documents 175 routes).
//! Re-source against `docs/api-reference.md` in the pinned x0x crate on
//! every bump.

use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// Base64 helper for payload fields.
pub fn b64(bytes: &[u8]) -> String {
    B64.encode(bytes)
}

/// Decode a base64 payload field.
pub fn unb64(s: &str) -> Result<Vec<u8>> {
    B64.decode(s)
        .map_err(|e| Error::Protocol(format!("base64: {e}")))
}

/// `GET /health`.
#[derive(Debug, Clone, Deserialize)]
pub struct HealthInfo {
    /// Process alive.
    pub ok: bool,
    /// `healthy` or `degraded` (zero peers past the bootstrap grace).
    #[serde(default)]
    pub status: String,
    /// Daemon version.
    #[serde(default)]
    pub version: String,
    /// Connected peers.
    #[serde(default)]
    pub peers: usize,
    /// Peers ready to accept sends.
    #[serde(default)]
    pub send_ready_peers: usize,
    /// Seconds since start.
    #[serde(default)]
    pub uptime_secs: u64,
    /// Present when `status == "degraded"`.
    #[serde(default)]
    pub degraded_reason: Option<String>,
}

/// `GET /agent`.
#[derive(Debug, Clone, Deserialize)]
pub struct AgentInfo {
    /// Always true on 200.
    #[serde(default)]
    pub ok: bool,
    /// 64 lowercase hex.
    pub agent_id: String,
    /// 64 lowercase hex.
    #[serde(default)]
    pub machine_id: String,
    /// Set when an owner `user.key` is configured.
    #[serde(default)]
    pub user_id: Option<String>,
    /// ML-KEM-768 public key for sealed DMs, when published.
    #[serde(default)]
    pub kem_public_key_b64: Option<String>,
}

/// `GET /agent/card` — the daemon's signed identity card (x0x ADR-0017).
/// Only the fields Daylight reads are typed; the rest of the card
/// (addresses, groups, stores, DM capabilities) is ignored.
#[derive(Debug, Clone, Deserialize)]
pub struct AgentCard {
    /// 64 lowercase hex.
    pub agent_id: String,
    /// 64 lowercase hex.
    #[serde(default)]
    pub machine_id: String,
    /// **Hex** (not base64) ML-DSA-65 public key of the agent, 1952 bytes
    /// decoded. Present on every card a ≥ 0.24 daemon generates.
    #[serde(default)]
    pub agent_public_key: Option<String>,
    /// Hex signature over the card's canonical bytes; informational here.
    #[serde(default)]
    pub signature: Option<String>,
    /// Unix seconds.
    #[serde(default)]
    pub created_at: u64,
}

/// `POST /agent/sign`.
#[derive(Debug, Clone, Deserialize)]
pub struct AgentSignResponse {
    /// Always true on 200.
    #[serde(default)]
    pub ok: bool,
    /// Signing daemon's agent id.
    pub agent_id: String,
    /// Base64 ML-DSA-65 public key (1952 bytes).
    pub public_key_b64: String,
    /// Base64 detached signature (3309 bytes).
    pub signature_b64: String,
    /// Echoed context.
    #[serde(default)]
    pub context: String,
    /// `x0x.agent-sign.v2.ml-dsa-65`.
    #[serde(default)]
    pub algorithm: String,
}

/// `POST /agent/verify`.
#[derive(Debug, Clone, Deserialize)]
pub struct AgentVerifyResponse {
    /// Request well-formed.
    #[serde(default)]
    pub ok: bool,
    /// Signature valid. A false here is a result, not an error.
    #[serde(default)]
    pub valid: bool,
}

/// `POST /publish`.
#[derive(Debug, Clone, Deserialize)]
pub struct PublishResponse {
    /// Accepted.
    #[serde(default)]
    pub ok: bool,
}

/// `POST /subscribe`.
#[derive(Debug, Clone, Deserialize)]
pub struct SubscribeResponse {
    /// Accepted.
    #[serde(default)]
    pub ok: bool,
    /// Id to pass to `DELETE /subscribe/:id`.
    #[serde(default)]
    pub subscription_id: Option<String>,
}

/// `POST /direct/send` options beyond the defaults.
#[derive(Debug, Clone, Default, Serialize)]
pub struct DirectSendOptions {
    /// Idempotency key for durable sends (`[a-z0-9._:-]{1,128}`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logical_id: Option<String>,
    /// `false` opts out of durable application-ACK semantics (v1
    /// "accepted for delivery"). Default `true` since x0x 0.38.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub require_durable_app_ack: Option<bool>,
}

/// `POST /direct/send`.
#[derive(Debug, Clone, Deserialize)]
pub struct DirectSendResponse {
    /// Delivered per the chosen receipt semantics.
    #[serde(default)]
    pub ok: bool,
    /// Delivery path, diagnostic.
    #[serde(default)]
    pub path: Option<String>,
    /// Daemon-assigned request id, hex.
    #[serde(default)]
    pub request_id: Option<String>,
}

/// One entry of `GET /stores`, and the body of `POST /stores` /
/// `POST /stores/:id/join`. The create/join responses carry `id` (which
/// equals the topic — the daemon keys its store map by topic) but no
/// `topic` member; only the list route adds `topic` (found live against
/// 0.41.1, not in the api-reference).
#[derive(Debug, Clone, Deserialize)]
pub struct StoreSummary {
    /// Store id: the topic string as the API addresses it.
    pub id: String,
    /// Topic the store replicates on; empty on create/join responses
    /// (use `id`).
    #[serde(default)]
    pub topic: String,
    /// `signed` / `append_only` / `self_keyed`.
    #[serde(default)]
    pub policy: Option<String>,
    /// Owner agent id, when owner-anchored.
    #[serde(default)]
    pub owner: Option<String>,
}

/// `GET /stores/:id/:key`.
#[derive(Debug, Clone, Deserialize)]
pub struct StoredValue {
    /// Key.
    #[serde(default)]
    pub key: String,
    /// Base64 bytes.
    pub value: String,
    /// Daemon-computed content hash, hex.
    #[serde(default)]
    pub content_hash: Option<String>,
    /// MIME type if the writer set one.
    #[serde(default)]
    pub content_type: Option<String>,
    /// The daemon's writer mark (x0x 0.5x, #1094). Informational only:
    /// Daylight verifies the signed records in the value itself.
    #[serde(default)]
    pub writer: Option<StoreWriter>,
    /// Unix ms.
    #[serde(default)]
    pub updated_at: u64,
}

/// `writer` on `GET /stores/:id/:key`: `{"verified": true, "agent": <hex>,
/// "rider": <hex or null>}` for a verified mark, else `{"verified": false}`
/// ("writer unknown", not evidence of tampering).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct StoreWriter {
    /// Whether the daemon verified the writer mark.
    #[serde(default)]
    pub verified: bool,
    /// Writer agent id, hex, when verified.
    #[serde(default)]
    pub agent: Option<String>,
    /// Sub-agent ("rider") id, hex, when one signed.
    #[serde(default)]
    pub rider: Option<String>,
}

impl StoredValue {
    /// Decoded bytes.
    pub fn bytes(&self) -> Result<Vec<u8>> {
        unb64(&self.value)
    }
}

/// A gossip message from `GET /events` (the `data` member).
#[derive(Debug, Clone, Deserialize)]
pub struct GossipMessage {
    /// Subscription that matched.
    #[serde(default)]
    pub subscription_id: String,
    /// Topic.
    pub topic: String,
    /// Base64 payload.
    pub payload: String,
    /// Sender agent id, hex; absent for unauthenticated gossip.
    #[serde(default)]
    pub sender: Option<String>,
    /// Sender signature verified by the daemon.
    #[serde(default)]
    pub verified: bool,
    /// `unknown` / `known` / `trusted` per the daemon's contact store.
    #[serde(default)]
    pub trust_level: Option<String>,
}

impl GossipMessage {
    /// Decoded payload.
    pub fn bytes(&self) -> Result<Vec<u8>> {
        unb64(&self.payload)
    }
}

/// A direct message from `GET /direct/events`. Note: **no trust
/// annotation is authoritative here** — a DM event says who the daemon
/// decrypted it from, not whether you trust them. Resolve the sender
/// through your own contact policy before acting.
#[derive(Debug, Clone, Deserialize)]
pub struct DirectMessage {
    /// Sender agent id, hex.
    #[serde(alias = "from_agent_id")]
    pub sender: String,
    /// Sender machine id, when reported.
    #[serde(default)]
    pub machine_id: Option<String>,
    /// Base64 payload.
    pub payload: String,
    /// Unix seconds or ms per daemon version; informational.
    #[serde(default, alias = "created_at_unix_ms")]
    pub received_at: u64,
    /// Signature verified by the daemon.
    #[serde(default)]
    pub verified: bool,
}

impl DirectMessage {
    /// Decoded payload.
    pub fn bytes(&self) -> Result<Vec<u8>> {
        unb64(&self.payload)
    }
}

/// A frame from an event stream.
#[derive(Debug, Clone)]
pub enum Event {
    /// Gossip message.
    Gossip(GossipMessage),
    /// Direct message.
    Direct(DirectMessage),
    /// Anything else the daemon emits (`file:offer`, `live`, presence…),
    /// kept raw so a newer daemon never breaks the reader.
    Other {
        /// SSE event name, if any.
        event: Option<String>,
        /// The JSON.
        data: serde_json::Value,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_value_reads_the_writer_mark_object() {
        let verified: StoredValue = serde_json::from_str(
            r#"{"ok":true,"key":"k","value":"aGk=","writer":{"verified":true,"agent":"ab","rider":null},"updated_at":1}"#,
        )
        .unwrap();
        assert_eq!(
            verified.writer,
            Some(StoreWriter {
                verified: true,
                agent: Some("ab".into()),
                rider: None
            })
        );
        assert_eq!(verified.bytes().unwrap(), b"hi");

        let unknown: StoredValue =
            serde_json::from_str(r#"{"value":"aGk=","writer":{"verified":false}}"#).unwrap();
        assert_eq!(unknown.writer, Some(StoreWriter::default()));

        let absent: StoredValue = serde_json::from_str(r#"{"value":"aGk="}"#).unwrap();
        assert_eq!(absent.writer, None);
    }
}
