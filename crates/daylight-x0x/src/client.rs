//! The REST client.
//!
//! ## Self-healing
//!
//! A `Client` is handed out as `Arc<Client>` and lives as long as the
//! app. The daemon under it does not: on a phone iOS kills its sockets
//! on suspend and the embedded daemon relaunches on a fresh ephemeral
//! port; on desktop the daemon can restart. So every request goes
//! through [`Client::execute`], which on a **transport** error (connect
//! refused / timeout, never a 4xx/5xx) re-reads `api.port`/`api-token`
//! from the config's source and retries once; if the address has not
//! changed it waits briefly and retries once anyway, because "the daemon
//! is mid-restart on the same port" is a common transient on mobile.
//! Every `Arc<Client>` holder sees the healed endpoint.
//!
//! The pool keeps no idle connections: a pooled loopback connection the
//! daemon already closed makes a body-carrying request fail *and* makes
//! the retry fail (field incident 2026-08-15).

use std::sync::Arc;
use std::time::Duration;

use daylight_protocol::{Signature, SigningContext, SIGNATURE_SCHEME};
use reqwest::Method;
use serde::de::DeserializeOwned;
use serde::Serialize;
use tokio::sync::RwLock;

use crate::config::Config;
use crate::error::{Error, Result};
use crate::model::*;

/// Total per-request timeout. Loopback; anything slower is a stuck daemon.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// Pause before the same-address retry.
const UNCHANGED_RETRY_DELAY: Duration = Duration::from_millis(900);
/// x0xd's cap on `/agent/sign` payloads.
pub const AGENT_SIGN_MAX_BYTES: usize = 64 * 1024;

#[derive(Clone)]
struct Endpoint {
    api_address: String,
    bearer_token: String,
}

/// x0xd REST client. Cheap to clone the `Arc`; never build one per call.
pub struct Client {
    http: reqwest::Client,
    config: Config,
    endpoint: Arc<RwLock<Endpoint>>,
}

impl Client {
    /// Build from a discovered config.
    pub fn new(config: Config) -> Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .connect_timeout(Duration::from_secs(3))
            .pool_max_idle_per_host(0)
            .build()?;
        let endpoint = Endpoint {
            api_address: config.api_address.clone(),
            bearer_token: config.bearer_token.clone(),
        };
        Ok(Self {
            http,
            config,
            endpoint: Arc::new(RwLock::new(endpoint)),
        })
    }

    /// Discover the default instance and connect.
    pub async fn discover() -> Result<Self> {
        Self::new(Config::discover().await?)
    }

    /// The config this client was built from (address may be stale; see
    /// [`Client::current_api_address`]).
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// The live address after any heals.
    pub async fn current_api_address(&self) -> String {
        self.endpoint.read().await.api_address.clone()
    }

    /// Current bearer token and base URL, for the event streams.
    pub(crate) async fn stream_auth(&self) -> (String, String) {
        let e = self.endpoint.read().await;
        (format!("http://{}", e.api_address), e.bearer_token.clone())
    }

    /// A client for long-lived streaming bodies: connect deadline only.
    pub(crate) fn streaming_http(&self) -> Result<reqwest::Client> {
        Ok(reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .pool_max_idle_per_host(0)
            .build()?)
    }

    async fn send_once(
        &self,
        method: &Method,
        path: &str,
        body: Option<&serde_json::Value>,
        ep: &Endpoint,
    ) -> std::result::Result<reqwest::Response, reqwest::Error> {
        let url = format!("http://{}{}", ep.api_address, path);
        let mut req = self
            .http
            .request(method.clone(), url)
            .bearer_auth(&ep.bearer_token);
        if let Some(b) = body {
            req = req.json(b);
        }
        req.send().await
    }

    async fn try_reresolve(&self, current: &Endpoint) -> Option<Endpoint> {
        let fresh = self.config.reresolve().await?;
        if fresh.api_address == current.api_address && fresh.bearer_token == current.bearer_token {
            return None;
        }
        let new = Endpoint {
            api_address: fresh.api_address,
            bearer_token: fresh.bearer_token,
        };
        *self.endpoint.write().await = new.clone();
        Some(new)
    }

    /// Execute with the heal-and-retry policy described in the module docs.
    pub async fn execute(
        &self,
        method: Method,
        path: &str,
        body: Option<serde_json::Value>,
    ) -> Result<reqwest::Response> {
        let ep = self.endpoint.read().await.clone();
        match self.send_once(&method, path, body.as_ref(), &ep).await {
            Ok(r) => Ok(r),
            Err(e) if e.is_connect() || e.is_timeout() => {
                if let Some(new) = self.try_reresolve(&ep).await {
                    return Ok(self.send_once(&method, path, body.as_ref(), &new).await?);
                }
                tokio::time::sleep(UNCHANGED_RETRY_DELAY).await;
                let ep2 = self.try_reresolve(&ep).await.unwrap_or(ep);
                self.send_once(&method, path, body.as_ref(), &ep2)
                    .await
                    .map_err(|_| Error::Http(e))
            }
            Err(e) => Err(Error::Http(e)),
        }
    }

    async fn json<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<serde_json::Value>,
    ) -> Result<T> {
        let resp = self.execute(method, path, body).await?;
        let status = resp.status();
        let text = resp.text().await?;
        if !status.is_success() {
            return Err(Error::Daemon {
                status: status.as_u16(),
                body: text,
            });
        }
        Ok(serde_json::from_str(&text)?)
    }

    async fn post<B: Serialize, T: DeserializeOwned>(&self, path: &str, body: &B) -> Result<T> {
        self.json(Method::POST, path, Some(serde_json::to_value(body)?))
            .await
    }

    // ---- System / identity -------------------------------------------------

    /// `GET /health`. The only unauthenticated route; the liveness probe.
    pub async fn health(&self) -> Result<HealthInfo> {
        self.json(Method::GET, "/health", None).await
    }

    /// `GET /agent`.
    pub async fn agent(&self) -> Result<AgentInfo> {
        self.json(Method::GET, "/agent", None).await
    }

    /// `GET /agent/card` — the signed identity card. This is the only
    /// read-only route that carries the agent's ML-DSA-65 **public key**
    /// (`GET /agent` does not); `enroll::agent_key` uses it.
    ///
    /// Unlike `GET /agent`, the response is **not** flat: the card sits
    /// under a `card` member beside a `link` (the shareable `x0x://…`
    /// form). Undocumented in the 0.41.1 api-reference; found live.
    pub async fn agent_card(&self) -> Result<AgentCard> {
        #[derive(serde::Deserialize)]
        struct R {
            card: AgentCard,
        }
        let r: R = self.json(Method::GET, "/agent/card", None).await?;
        Ok(r.card)
    }

    /// `POST /agent/sign` — detached ML-DSA-65 signature by the device
    /// agent key over `DST(context, payload)`. Owner-token only.
    pub async fn agent_sign(
        &self,
        context: &SigningContext,
        payload: &[u8],
    ) -> Result<AgentSignResponse> {
        if payload.is_empty() || payload.len() > AGENT_SIGN_MAX_BYTES {
            return Err(Error::Protocol(format!(
                "agent_sign payload must be 1..={AGENT_SIGN_MAX_BYTES} bytes"
            )));
        }
        self.post(
            "/agent/sign",
            &serde_json::json!({ "context": context.as_str(), "payload_b64": b64(payload) }),
        )
        .await
    }

    /// Sign a record's canonical bytes with the device key and return a
    /// Daylight [`Signature`]. Because the DST layout is shared, this
    /// signature verifies with `daylight_identity::verify_record` exactly
    /// like an identity-key signature.
    pub async fn device_sign(
        &self,
        context: &SigningContext,
        canonical_payload: &[u8],
    ) -> Result<Signature> {
        let r = self.agent_sign(context, canonical_payload).await?;
        Ok(Signature {
            scheme: SIGNATURE_SCHEME.to_string(),
            context: context.clone(),
            public_key: r.public_key_b64,
            signature: r.signature_b64,
        })
    }

    /// `POST /agent/verify` — stateless verification by the daemon. Useful
    /// for non-Rust callers; Rust code verifies in-process.
    pub async fn agent_verify(
        &self,
        context: &SigningContext,
        payload: &[u8],
        public_key: &[u8],
        signature: &[u8],
    ) -> Result<bool> {
        let r: AgentVerifyResponse = self
            .post(
                "/agent/verify",
                &serde_json::json!({
                    "context": context.as_str(),
                    "payload_b64": b64(payload),
                    "public_key_b64": b64(public_key),
                    "signature_b64": b64(signature),
                }),
            )
            .await?;
        Ok(r.valid)
    }

    // ---- Gossip ------------------------------------------------------------

    /// `POST /publish`. Topics starting with `local:` never leave this daemon.
    pub async fn publish(&self, topic: &str, payload: &[u8]) -> Result<PublishResponse> {
        self.post(
            "/publish",
            &serde_json::json!({ "topic": topic, "payload": b64(payload) }),
        )
        .await
    }

    /// `POST /subscribe`. Events arrive on [`crate::events::spawn_event_stream`].
    pub async fn subscribe(&self, topic: &str) -> Result<SubscribeResponse> {
        self.post("/subscribe", &serde_json::json!({ "topic": topic }))
            .await
    }

    /// `DELETE /subscribe/:id`.
    pub async fn unsubscribe(&self, subscription_id: &str) -> Result<()> {
        let _: serde_json::Value = self
            .json(
                Method::DELETE,
                &format!("/subscribe/{subscription_id}"),
                None,
            )
            .await?;
        Ok(())
    }

    // ---- Direct messages ---------------------------------------------------

    /// `POST /direct/send`. Durable by default: a 200 means the recipient
    /// committed the message; a 409 `recipient_ack_semantics_unavailable`
    /// means the peer needs upgrading or you must opt out of durability.
    pub async fn direct_send(
        &self,
        agent_id: &str,
        payload: &[u8],
        opts: &DirectSendOptions,
    ) -> Result<DirectSendResponse> {
        let mut body = serde_json::to_value(opts)?;
        body["agent_id"] = serde_json::Value::String(agent_id.to_string());
        body["payload"] = serde_json::Value::String(b64(payload));
        self.post("/direct/send", &body).await
    }

    // ---- KV stores ---------------------------------------------------------

    /// `POST /stores` — create an owner-anchored store (`signed` or
    /// `append_only`). A 409 "already exists" is returned as `Ok(None)`:
    /// on every relaunch the store is already there.
    pub async fn create_store(
        &self,
        name: &str,
        topic: &str,
        policy: StorePolicy,
    ) -> Result<Option<StoreSummary>> {
        let body = serde_json::json!({ "name": name, "topic": topic, "policy": policy.as_str() });
        match self.post::<_, StoreSummary>("/stores", &body).await {
            Ok(s) => Ok(Some(s)),
            Err(Error::Daemon { status: 409, .. }) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// `POST /stores/:topic/join` with `policy: self_keyed` — the
    /// owner-free directory join (x0x #340). Every agent may write only
    /// keys prefixed with its own agent id; readers need no prior
    /// knowledge of any writer. This is Daylight's directory primitive.
    pub async fn join_self_keyed(&self, topic: &str) -> Result<Option<StoreSummary>> {
        let path = format!("/stores/{}/join", urlencode(topic));
        match self
            .post::<_, StoreSummary>(&path, &serde_json::json!({ "policy": "self_keyed" }))
            .await
        {
            Ok(s) => Ok(Some(s)),
            Err(Error::Daemon { status: 409, .. }) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// `GET /stores`.
    pub async fn list_stores(&self) -> Result<Vec<StoreSummary>> {
        #[derive(serde::Deserialize)]
        struct R {
            #[serde(default)]
            stores: Vec<StoreSummary>,
        }
        let r: R = self.json(Method::GET, "/stores", None).await?;
        Ok(r.stores)
    }

    /// `PUT /stores/:id/:key`.
    pub async fn put_value(
        &self,
        store: &str,
        key: &str,
        value: &[u8],
        content_type: Option<&str>,
    ) -> Result<()> {
        let path = format!("/stores/{}/{}", urlencode(store), urlencode(key));
        let mut body = serde_json::json!({ "value": b64(value) });
        if let Some(ct) = content_type {
            body["content_type"] = serde_json::Value::String(ct.to_string());
        }
        let _: serde_json::Value = self.json(Method::PUT, &path, Some(body)).await?;
        Ok(())
    }

    /// `GET /stores/:id/:key`. `Ok(None)` on 404.
    pub async fn get_value(&self, store: &str, key: &str) -> Result<Option<StoredValue>> {
        let path = format!("/stores/{}/{}", urlencode(store), urlencode(key));
        match self.json::<StoredValue>(Method::GET, &path, None).await {
            Ok(v) => Ok(Some(v)),
            Err(Error::Daemon { status: 404, .. }) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// `GET /stores/:id/keys`.
    pub async fn list_keys(&self, store: &str) -> Result<Vec<String>> {
        #[derive(serde::Deserialize)]
        struct R {
            #[serde(default)]
            keys: Vec<serde_json::Value>,
        }
        let r: R = self
            .json(
                Method::GET,
                &format!("/stores/{}/keys", urlencode(store)),
                None,
            )
            .await?;
        Ok(r.keys
            .into_iter()
            .filter_map(|k| match k {
                serde_json::Value::String(s) => Some(s),
                serde_json::Value::Object(o) => {
                    o.get("key").and_then(|v| v.as_str()).map(String::from)
                }
                _ => None,
            })
            .collect())
    }
}

/// Store policies Daylight creates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorePolicy {
    /// Owner-only writes, keys mutable.
    Signed,
    /// Owner-only writes, keys immutable once observed.
    AppendOnly,
}

impl StorePolicy {
    fn as_str(self) -> &'static str {
        match self {
            StorePolicy::Signed => "signed",
            StorePolicy::AppendOnly => "append_only",
        }
    }
}

fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urlencode_escapes_slashes_and_colons() {
        assert_eq!(urlencode("daylight:a/b"), "daylight%3Aa%2Fb");
        assert_eq!(urlencode("abc-_.~"), "abc-_.~");
    }
}
