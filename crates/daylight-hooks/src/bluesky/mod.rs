//! The Bluesky labeler (§A11 item 5; owner's Conflict 16 item 2,
//! "option (b)"; ADR-0017, Proposed).
//!
//! # Key boundary: read this first
//!
//! atproto labelers must sign with a classical key (secp256k1 or P-256).
//! Daylight's rule is post-quantum only, so this labeler is a separate,
//! clearly bounded service:
//!
//! - Its secp256k1 key ([`LabelerKey`]) signs **only public atproto
//!   labels**. The type has no general-purpose signing method.
//! - The key is loaded **only** by the `daylight-bsky-labeler` binary,
//!   from its own environment variable or file. It is never derived
//!   from, stored with, or used alongside a Daylight identity key.
//! - It never signs a Daylight record, claim, article, bundle or
//!   anything that goes through `daylight-storage` or x0x.
//! - The evidence behind a label stays where it was: C2PA signatures in
//!   the media and PQC-signed claims in the registry. A label is a
//!   public pointer that anyone can re-check with the same open engine.
//!
//! `tests/boundary.rs` fails the build if this crate gains a dependency
//! on Daylight's identity, publishing, storage or mesh crates, or if any
//! other crate starts using `k256`.
//!
//! # What it labels
//!
//! A post's images and video, fetched as the original blobs from the
//! author's PDS (`com.atproto.sync.getBlob`), checked with the same
//! engine as every other Daylight surface. Values ([`LabelValue`]):
//! `daylight-verified-origin`, `daylight-declared-ai`, `daylight-mixed`,
//! `daylight-signature-unverified`, `daylight-provenance-broken`. Plain
//! "no provenance" gets **no label**: it means unknown, and a label
//! would read as an accusation. Detector hints never label. Every value
//! is `severity: inform`, `blurs: none`: nothing is hidden.
//!
//! # Serving
//!
//! [`server`] serves `com.atproto.label.queryLabels` and
//! `com.atproto.label.subscribeLabels` from the in-memory
//! [`store::LabelStore`] (S-46). Which posts get checked is up to the
//! operator: the binary exposes a loopback-only admin endpoint that
//! takes an `at://` URI. Receiving user reports
//! (`com.atproto.moderation.createReport`) needs service-auth JWT
//! verification and is not built (S-48).
//!
//! Tested against fakes and a local server only; no relay or Bluesky
//! client has consumed these labels yet (`docs/ARCHITECTURE.md` §7
//! S-45).

pub mod cbor;
pub mod label;
pub mod server;
pub mod store;

use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::{json, Value};
use tokio::sync::Mutex;

pub use label::{verify, Label, LabelError, LabelerKey};
pub use store::LabelStore;

use crate::fetch::{check_url, FetchError, MediaFetcher};
use crate::{Inspector, State, MAX_MEDIA_BYTES};

/// Most media blobs checked per post (four images, or one video).
pub const MAX_BLOBS: usize = 4;

/// Largest DID document or record read, in bytes.
pub const MAX_JSON_BYTES: usize = 1024 * 1024;

/// Default PLC directory.
pub const DEFAULT_PLC: &str = "https://plc.directory";

/// The label values this labeler emits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LabelValue {
    /// A trusted capture signature, nothing declaring AI.
    VerifiedOrigin,
    /// Declared generated or AI-edited.
    DeclaredAi,
    /// Verified capture plus a declared AI edit.
    Mixed,
    /// Signature intact; signer not on the trust list.
    SignatureUnverified,
    /// Provenance present but not matching the file.
    ProvenanceBroken,
}

impl LabelValue {
    /// Every value, in display order.
    pub const ALL: [LabelValue; 5] = [
        LabelValue::VerifiedOrigin,
        LabelValue::DeclaredAi,
        LabelValue::Mixed,
        LabelValue::SignatureUnverified,
        LabelValue::ProvenanceBroken,
    ];

    /// The atproto label value string.
    pub fn as_str(self) -> &'static str {
        match self {
            LabelValue::VerifiedOrigin => "daylight-verified-origin",
            LabelValue::DeclaredAi => "daylight-declared-ai",
            LabelValue::Mixed => "daylight-mixed",
            LabelValue::SignatureUnverified => "daylight-signature-unverified",
            LabelValue::ProvenanceBroken => "daylight-provenance-broken",
        }
    }

    /// The label for a checked state. `None` for no provenance and for
    /// declared artwork: unknown is not labelled.
    pub fn for_state(state: State) -> Option<Self> {
        match state {
            State::VerifiedOrigin => Some(LabelValue::VerifiedOrigin),
            State::DeclaredAi => Some(LabelValue::DeclaredAi),
            State::Mixed => Some(LabelValue::Mixed),
            State::SignedUnverified => Some(LabelValue::SignatureUnverified),
            State::ProvenanceBroken => Some(LabelValue::ProvenanceBroken),
            State::DeclaredArtwork | State::NoProvenance => None,
        }
    }

    fn state(self) -> State {
        match self {
            LabelValue::VerifiedOrigin => State::VerifiedOrigin,
            LabelValue::DeclaredAi => State::DeclaredAi,
            LabelValue::Mixed => State::Mixed,
            LabelValue::SignatureUnverified => State::SignedUnverified,
            LabelValue::ProvenanceBroken => State::ProvenanceBroken,
        }
    }

    /// The `labelValueDefinitions` entry for the labeler's service
    /// record. Informational only: nothing is blurred or hidden.
    pub fn definition(self) -> Value {
        json!({
            "identifier": self.as_str(),
            "severity": "inform",
            "blurs": "none",
            "defaultSetting": "warn",
            "adultOnly": false,
            "locales": [{
                "lang": "en",
                "name": crate::text::label(self.state()),
                "description": format!(
                    "{} Checked by Daylight's open verifier; anyone can re-check the same file.",
                    crate::text::explain(self.state())
                ),
            }],
        })
    }
}

/// The `app.bsky.labeler.service` record the operator publishes in the
/// labeler account's repo.
pub fn service_record(created_at: &str) -> Value {
    json!({
        "$type": "app.bsky.labeler.service",
        "policies": {
            "labelValues": LabelValue::ALL.iter().map(|v| v.as_str()).collect::<Vec<_>>(),
            "labelValueDefinitions": LabelValue::ALL.iter().map(|v| v.definition()).collect::<Vec<_>>(),
        },
        "createdAt": created_at,
    })
}

/// Errors from labeling a post.
#[derive(Debug, thiserror::Error)]
pub enum LabelerError {
    /// Fetching failed.
    #[error(transparent)]
    Fetch(#[from] FetchError),
    /// The input or a response was not usable.
    #[error("invalid: {0}")]
    Invalid(String),
    /// A label could not be built.
    #[error(transparent)]
    Label(#[from] LabelError),
}

/// A post, by author DID and record key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostRef {
    /// Author DID.
    pub did: String,
    /// Record key.
    pub rkey: String,
}

fn is_did(s: &str) -> bool {
    (s.starts_with("did:plc:") || s.starts_with("did:web:"))
        && s.len() <= 256
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".:-_%".contains(&b))
}

fn is_token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 512
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_:~".contains(&b))
}

/// Parse `at://<did>/app.bsky.feed.post/<rkey>`. Handles are not
/// resolved; the author must be given by DID.
pub fn parse_post_uri(uri: &str) -> Result<PostRef, LabelerError> {
    let bad = || LabelerError::Invalid("expected at://<did>/app.bsky.feed.post/<rkey>".into());
    let rest = uri.strip_prefix("at://").ok_or_else(bad)?;
    let mut parts = rest.split('/');
    let (Some(did), Some("app.bsky.feed.post"), Some(rkey), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(bad());
    };
    if !is_did(did) || !is_token(rkey) {
        return Err(bad());
    }
    Ok(PostRef {
        did: did.into(),
        rkey: rkey.into(),
    })
}

/// A media blob referenced by a post.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlobRef {
    /// Blob CID.
    pub cid: String,
    /// Declared MIME type.
    pub mime: Option<String>,
}

fn blob(v: &Value) -> Option<BlobRef> {
    let cid = v.pointer("/ref/$link")?.as_str()?;
    is_token(cid).then(|| BlobRef {
        cid: cid.into(),
        mime: v.get("mimeType").and_then(Value::as_str).map(Into::into),
    })
}

/// Media blobs in a post record: `app.bsky.embed.images`,
/// `app.bsky.embed.video`, and the media half of
/// `app.bsky.embed.recordWithMedia`.
pub fn media_blobs(record: &Value) -> Vec<BlobRef> {
    fn walk(embed: &Value, out: &mut Vec<BlobRef>) {
        match embed.get("$type").and_then(Value::as_str) {
            Some("app.bsky.embed.images") => {
                for img in embed
                    .get("images")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    out.extend(img.get("image").and_then(blob));
                }
            }
            Some("app.bsky.embed.video") => out.extend(embed.get("video").and_then(blob)),
            Some("app.bsky.embed.recordWithMedia") => {
                if let Some(media) = embed.get("media") {
                    walk(media, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    if let Some(embed) = record.get("embed") {
        walk(embed, &mut out);
    }
    out.truncate(MAX_BLOBS);
    out
}

/// Where to fetch a DID document.
pub fn did_doc_url(did: &str, plc: &str) -> Result<String, LabelerError> {
    if !is_did(did) {
        return Err(LabelerError::Invalid("unsupported DID".into()));
    }
    if let Some(host) = did.strip_prefix("did:web:") {
        if host.contains(':') || host.contains('%') {
            return Err(LabelerError::Invalid("did:web with a path or port".into()));
        }
        Ok(format!("https://{host}/.well-known/did.json"))
    } else {
        Ok(format!("{}/{did}", plc.trim_end_matches('/')))
    }
}

/// The PDS endpoint in a DID document (`#atproto_pds`).
pub fn pds_endpoint(doc: &Value) -> Option<String> {
    doc.get("service")?.as_array()?.iter().find_map(|s| {
        let id = s.get("id")?.as_str()?;
        (id == "#atproto_pds" || id.ends_with("#atproto_pds"))
            .then(|| {
                s.get("serviceEndpoint")?
                    .as_str()
                    .map(|e| e.trim_end_matches('/').to_string())
            })
            .flatten()
    })
}

/// The original blob, as the author uploaded it, from their PDS.
pub fn blob_url(pds: &str, did: &str, cid: &str) -> String {
    format!("{pds}/xrpc/com.atproto.sync.getBlob?did={did}&cid={cid}")
}

/// Checks posts and appends signed labels to the store.
pub struct Labeler<F> {
    fetcher: F,
    inspector: Arc<Inspector>,
    key: LabelerKey,
    src: String,
    plc: String,
    store: Arc<LabelStore>,
    serial: Mutex<()>,
}

impl<F: MediaFetcher> Labeler<F> {
    /// A labeler signing as `src` (the labeler account's DID).
    pub fn new(
        fetcher: F,
        inspector: Inspector,
        key: LabelerKey,
        src: impl Into<String>,
        store: Arc<LabelStore>,
    ) -> Self {
        Self {
            fetcher,
            inspector: Arc::new(inspector),
            key,
            src: src.into(),
            plc: DEFAULT_PLC.into(),
            store,
            serial: Mutex::new(()),
        }
    }

    /// Use another PLC directory.
    pub fn with_plc(mut self, plc: impl Into<String>) -> Self {
        self.plc = plc.into();
        self
    }

    /// The labeler DID.
    pub fn src(&self) -> &str {
        &self.src
    }

    async fn json(&self, url: &str) -> Result<Value, LabelerError> {
        let f = self.fetcher.fetch(url, MAX_JSON_BYTES).await?;
        serde_json::from_slice(&f.bytes).map_err(|e| LabelerError::Invalid(e.to_string()))
    }

    /// Check a post's media and publish label changes. Returns the
    /// labels appended (new values, and negations of values that no
    /// longer hold). If any blob could not be checked, nothing is
    /// negated.
    pub async fn label_post(&self, uri: &str) -> Result<Vec<Label>, LabelerError> {
        let post = parse_post_uri(uri)?;
        let doc = self.json(&did_doc_url(&post.did, &self.plc)?).await?;
        let pds = pds_endpoint(&doc).ok_or_else(|| LabelerError::Invalid("no PDS".into()))?;
        check_url(&pds)?;
        let record_url = format!(
            "{pds}/xrpc/com.atproto.repo.getRecord?repo={}&collection=app.bsky.feed.post&rkey={}",
            post.did, post.rkey
        );
        let record = self.json(&record_url).await?;
        let cid = record
            .get("cid")
            .and_then(Value::as_str)
            .filter(|c| is_token(c))
            .map(String::from);
        let value = record.get("value").cloned().unwrap_or(Value::Null);

        let mut wanted = BTreeSet::new();
        let mut complete = true;
        for b in media_blobs(&value) {
            let fetched = match self
                .fetcher
                .fetch(&blob_url(&pds, &post.did, &b.cid), MAX_MEDIA_BYTES)
                .await
            {
                Ok(f) => f,
                Err(e) => {
                    log::info!("blob not fetched: {e}");
                    complete = false;
                    continue;
                }
            };
            let inspector = Arc::clone(&self.inspector);
            let mime = b.mime.clone().or(fetched.content_type);
            let bytes = fetched.bytes;
            let state = tokio::task::spawn_blocking(move || {
                inspector.inspect(&bytes, mime.as_deref()).state
            })
            .await
            .map_err(|e| LabelerError::Invalid(e.to_string()))?;
            wanted.extend(LabelValue::for_state(state).map(LabelValue::as_str));
        }

        let _serial = self.serial.lock().await;
        let active = self.store.active_values(&self.src, uri);
        let cts = label::rfc3339_millis(std::time::SystemTime::now());
        let mut out = Vec::new();
        for val in &wanted {
            if !active.contains(*val) {
                out.push(Label::new(&self.src, uri, cid.clone(), *val, false, &cts)?);
            }
        }
        if complete {
            for val in active.iter().filter(|v| !wanted.contains(v.as_str())) {
                out.push(Label::new(&self.src, uri, cid.clone(), val, true, &cts)?);
            }
        }
        for l in &mut out {
            self.key.sign(l);
            self.store.push(l.clone());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::Fetched;
    use async_trait::async_trait;
    use std::collections::HashMap;
    use std::sync::Mutex as StdMutex;

    const AI_XMP: &[u8] = b"<x:xmpmeta>Iptc4xmpExt:DigitalSourceType=\"http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia\"</x:xmpmeta>";

    struct Fake(StdMutex<HashMap<String, Vec<u8>>>);

    #[async_trait]
    impl MediaFetcher for &Fake {
        async fn fetch(&self, url: &str, _max: usize) -> crate::fetch::Result<Fetched> {
            let b = self.0.lock().unwrap().get(url).cloned();
            b.map(|bytes| Fetched {
                bytes,
                content_type: None,
            })
            .ok_or(FetchError::Status(404))
        }
    }

    const PDS: &str = "https://pds.example.com";
    const DID: &str = "did:plc:alice123";
    const URI: &str = "at://did:plc:alice123/app.bsky.feed.post/3kabc";

    fn fixture(blobs: &[(&str, &[u8])]) -> Fake {
        let mut m = HashMap::new();
        m.insert(
            format!("{DEFAULT_PLC}/{DID}"),
            serde_json::to_vec(&json!({
                "id": DID,
                "service": [{"id": "#atproto_pds", "type": "AtprotoPersonalDataServer", "serviceEndpoint": PDS}]
            }))
            .unwrap(),
        );
        let images: Vec<Value> = blobs
            .iter()
            .map(|(cid, _)| json!({"alt": "", "image": {"$type": "blob", "ref": {"$link": cid}, "mimeType": "image/jpeg", "size": 10}}))
            .collect();
        m.insert(
            format!("{PDS}/xrpc/com.atproto.repo.getRecord?repo={DID}&collection=app.bsky.feed.post&rkey=3kabc"),
            serde_json::to_vec(&json!({
                "uri": URI, "cid": "bafyreipost",
                "value": {"$type": "app.bsky.feed.post", "text": "hi", "createdAt": "2026-09-26T00:00:00Z",
                          "embed": {"$type": "app.bsky.embed.images", "images": images}}
            }))
            .unwrap(),
        );
        for (cid, bytes) in blobs {
            m.insert(blob_url(PDS, DID, cid), bytes.to_vec());
        }
        Fake(StdMutex::new(m))
    }

    fn labeler(f: &Fake) -> Labeler<&Fake> {
        Labeler::new(
            f,
            Inspector::default(),
            LabelerKey::from_hex(&"33".repeat(32)).unwrap(),
            "did:plc:daylightlabeler",
            Arc::new(LabelStore::default()),
        )
    }

    #[tokio::test]
    async fn labels_declared_ai_and_leaves_unknown_unlabelled() {
        let f = fixture(&[("bafkai", AI_XMP), ("bafkplain", b"plain pixels")]);
        let l = labeler(&f);
        let out = l.label_post(URI).await.unwrap();
        assert_eq!(out.len(), 1, "no label for no provenance");
        assert_eq!(out[0].val, "daylight-declared-ai");
        assert_eq!(out[0].cid.as_deref(), Some("bafyreipost"));
        assert_eq!(out[0].src, "did:plc:daylightlabeler");
        assert!(verify(&out[0], &l.key.verifying_key()));

        // Re-checking the same post changes nothing.
        assert!(l.label_post(URI).await.unwrap().is_empty());

        // The image is replaced by one with no provenance: negate.
        f.0.lock()
            .unwrap()
            .insert(blob_url(PDS, DID, "bafkai"), b"plain".to_vec());
        let out = l.label_post(URI).await.unwrap();
        assert_eq!(out.len(), 1);
        assert!(out[0].neg && out[0].val == "daylight-declared-ai");
        assert!(l.store.active_values(l.src(), URI).is_empty());
    }

    #[tokio::test]
    async fn partial_fetch_never_negates() {
        let f = fixture(&[("bafkai", AI_XMP)]);
        let l = labeler(&f);
        assert_eq!(l.label_post(URI).await.unwrap().len(), 1);
        f.0.lock().unwrap().remove(&blob_url(PDS, DID, "bafkai"));
        assert!(l.label_post(URI).await.unwrap().is_empty());
        assert_eq!(l.store.active_values(l.src(), URI).len(), 1);
    }

    #[test]
    fn state_mapping_never_labels_unknown() {
        assert_eq!(LabelValue::for_state(State::NoProvenance), None);
        assert_eq!(LabelValue::for_state(State::DeclaredArtwork), None);
        for v in LabelValue::ALL {
            assert_eq!(LabelValue::for_state(v.state()), Some(v));
            let s = v.as_str();
            assert!(s.len() <= 100 && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'));
        }
        let rec = service_record("2026-09-26T00:00:00.000Z");
        assert_eq!(rec["policies"]["labelValues"].as_array().unwrap().len(), 5);
        assert_eq!(rec["policies"]["labelValueDefinitions"][0]["blurs"], "none");
    }

    #[test]
    fn parses_post_uris_and_records() {
        assert_eq!(parse_post_uri(URI).unwrap().rkey, "3kabc");
        for bad in [
            "at://alice.bsky.social/app.bsky.feed.post/3k",
            "at://did:plc:x/app.bsky.feed.like/3k",
            "at://did:plc:x/app.bsky.feed.post/3k/extra",
            "https://bsky.app/profile/x/post/3k",
            "at://did:plc:x/app.bsky.feed.post/a&b",
        ] {
            assert!(parse_post_uri(bad).is_err(), "{bad}");
        }
        let rec = json!({"embed": {"$type": "app.bsky.embed.recordWithMedia",
            "record": {}, "media": {"$type": "app.bsky.embed.video",
                "video": {"$type": "blob", "ref": {"$link": "bafkvid"}, "mimeType": "video/mp4"}}}});
        assert_eq!(
            media_blobs(&rec),
            [BlobRef {
                cid: "bafkvid".into(),
                mime: Some("video/mp4".into())
            }]
        );
        assert_eq!(
            did_doc_url("did:web:example.com", DEFAULT_PLC).unwrap(),
            "https://example.com/.well-known/did.json"
        );
        assert!(did_doc_url("did:web:localhost%3A8080", DEFAULT_PLC).is_err());
    }
}
