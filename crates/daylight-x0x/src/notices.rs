//! Typed gossip notices: "a signed record landed on Autonomi, here is
//! the pointer".
//!
//! A [`Notice`] is the only thing Daylight ever puts on a mesh-wide
//! gossip topic. It carries a [`ContentRef`] (hash + Autonomi address)
//! and enough context to route it — kind, thread root, what it
//! supersedes, the claimed author — and **nothing else**. Article bytes,
//! record bodies, media: never. Two things enforce that:
//!
//! 1. The type has no field a body could ride in.
//! 2. [`MAX_NOTICE_BYTES`] caps the serialized payload on send and on
//!    receive, so even a future field cannot turn the topic into a
//!    content channel.
//!
//! Gossip is plaintext to every subscriber and unauthenticated at the
//! Daylight layer: the daemon verifies the *agent* signature on the frame,
//! not the identity's. So `author` is a claim. A consumer fetches the
//! record the notice points at and verifies it; only then does it know
//! who said what. [`ReceivedNotice`] carries the frame's sender agent id
//! and `verified` flag for triage, nothing more.
//!
//! ## Topics
//!
//! | Kind | Topic |
//! |---|---|
//! | `Publication` | [`crate::topics::PUBLICATIONS`] |
//! | `Edit` | [`crate::topics::CORRECTIONS`] |
//! | `Attestation`, `Revocation` | [`crate::topics::ATTESTATIONS`] |
//! | `Challenge`, `Response` | [`crate::topics::CHALLENGES`] |
//! | `Forecast`, `Resolution` | [`crate::topics::FORECASTS`] |
//! | `ClaimBatch` | [`crate::topics::CLAIMS`] |
//! | `WitnessReceipt` | [`crate::topics::WITNESSES`] |
//! | `RevocationList` | [`crate::topics::REVOCATION_LISTS`] |
//!
//! There is no replay: a notice published while nobody on this daemon
//! was attached to `/events` is gone. Readers reconcile from Autonomi
//! and the directory; notices are a hint, not a log.

use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll};

use daylight_protocol::{AgentId, ContentHash, ContentRef, IdentityId, UnixMillis};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use crate::client::Client;
use crate::error::{Error, Result};
use crate::events::{spawn_event_stream, AbortOnDrop, Stream};
use crate::model::{Event, PublishResponse};
use crate::topics;

/// Current notice version.
pub const NOTICE_VERSION: u16 = 1;

/// Hard cap on a serialized notice, send and receive. A v1 notice with
/// every optional field set is under 600 bytes; the headroom is for
/// additive fields, not for content.
pub const MAX_NOTICE_BYTES: usize = 2048;

/// What kind of record the notice points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeKind {
    /// A new publication (article, primary source, …).
    Publication,
    /// An edit of an existing publication; `supersedes` names the prior
    /// version.
    Edit,
    /// An attestation about an identity.
    Attestation,
    /// A revocation of a record.
    Revocation,
    /// A challenge against a publication; `thread_root` is the
    /// publication.
    Challenge,
    /// A response to a challenge; `thread_root` is the publication,
    /// `supersedes` may name the challenge.
    Response,
    /// A forecast.
    Forecast,
    /// A forecast resolution; `thread_root` is the forecast.
    Resolution,
    /// A claim batch (`daylight_publish::claims_registry`); `author` is
    /// the relaying identity, not the claimants.
    ClaimBatch,
    /// A witness receipt; `thread_root` is the witnessed version.
    WitnessReceipt,
    /// A relayed Apple revocation list; `author` is the relaying
    /// identity. The list carries Apple's own signature.
    RevocationList,
}

impl NoticeKind {
    /// Every kind, stable order.
    pub const ALL: [NoticeKind; 11] = [
        NoticeKind::Publication,
        NoticeKind::Edit,
        NoticeKind::Attestation,
        NoticeKind::Revocation,
        NoticeKind::Challenge,
        NoticeKind::Response,
        NoticeKind::Forecast,
        NoticeKind::Resolution,
        NoticeKind::ClaimBatch,
        NoticeKind::WitnessReceipt,
        NoticeKind::RevocationList,
    ];

    /// The gossip topic notices of this kind travel on.
    pub fn topic(self) -> &'static str {
        match self {
            NoticeKind::Publication => topics::PUBLICATIONS,
            NoticeKind::Edit => topics::CORRECTIONS,
            NoticeKind::Attestation | NoticeKind::Revocation => topics::ATTESTATIONS,
            NoticeKind::Challenge | NoticeKind::Response => topics::CHALLENGES,
            NoticeKind::Forecast | NoticeKind::Resolution => topics::FORECASTS,
            NoticeKind::ClaimBatch => topics::CLAIMS,
            NoticeKind::WitnessReceipt => topics::WITNESSES,
            NoticeKind::RevocationList => topics::REVOCATION_LISTS,
        }
    }
}

/// A pointer to a signed record that just landed. See the module docs
/// for what it is not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notice {
    /// [`NOTICE_VERSION`].
    pub v: u16,
    /// What the record is.
    pub kind: NoticeKind,
    /// Where the signed record is and what its bytes hash to.
    pub content: ContentRef,
    /// The record at the root of the thread this belongs to (the
    /// publication for a challenge or response; the forecast for a
    /// resolution). Absent for roots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_root: Option<ContentHash>,
    /// The record this one replaces or answers (the prior version for an
    /// edit; the challenge for a response).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supersedes: Option<ContentHash>,
    /// The identity that claims authorship. Unverified until the record
    /// is fetched and its signature checked.
    pub author: IdentityId,
    /// When the author says the record landed.
    pub at: UnixMillis,
}

impl Notice {
    /// A minimal notice: `kind` + `content` + `author` + `at`, no thread.
    pub fn new(kind: NoticeKind, content: ContentRef, author: IdentityId, at: UnixMillis) -> Self {
        Self {
            v: NOTICE_VERSION,
            kind,
            content,
            thread_root: None,
            supersedes: None,
            author,
            at,
        }
    }

    /// The topic this notice publishes on.
    pub fn topic(&self) -> &'static str {
        self.kind.topic()
    }

    /// Serialize for the wire, enforcing [`MAX_NOTICE_BYTES`] and the
    /// version.
    pub fn to_payload(&self) -> Result<Vec<u8>> {
        if self.v != NOTICE_VERSION {
            return Err(Error::Protocol(format!(
                "notice version {} is not {NOTICE_VERSION}",
                self.v
            )));
        }
        let bytes = serde_json::to_vec(self)?;
        if bytes.len() > MAX_NOTICE_BYTES {
            return Err(Error::Protocol(format!(
                "notice is {} bytes; the cap is {MAX_NOTICE_BYTES} — notices are pointers, never content",
                bytes.len()
            )));
        }
        Ok(bytes)
    }

    /// Parse a wire payload, enforcing the cap **before** parsing and the
    /// version after. Unknown fields are ignored (additive evolution).
    pub fn from_payload(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_NOTICE_BYTES {
            return Err(Error::Protocol(format!(
                "notice payload is {} bytes, over the {MAX_NOTICE_BYTES} cap",
                bytes.len()
            )));
        }
        let n: Notice = serde_json::from_slice(bytes)?;
        if n.v != NOTICE_VERSION {
            return Err(Error::Protocol(format!(
                "notice version {} is not {NOTICE_VERSION}",
                n.v
            )));
        }
        Ok(n)
    }
}

/// Publish a notice on its kind's topic.
pub async fn announce(client: &Client, notice: &Notice) -> Result<PublishResponse> {
    let payload = notice.to_payload()?;
    client.publish(notice.topic(), &payload).await
}

/// A notice as it arrived, with the frame's transport-level facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedNotice {
    /// The parsed notice.
    pub notice: Notice,
    /// Topic it arrived on (always `notice.kind.topic()` for accepted
    /// frames).
    pub topic: String,
    /// The mesh agent that published the frame, when the daemon reported
    /// one. A transport pseudonym (ADR-0009), not the author.
    pub sender: Option<AgentId>,
    /// The daemon verified the frame's agent signature.
    pub verified: bool,
}

/// A stream of [`ReceivedNotice`]s over the resilient SSE reader.
///
/// Frames that are not notices of a requested kind — malformed JSON,
/// oversized payloads, a kind on the wrong topic, an unsupported version,
/// other topics on the same subscription — are skipped and counted in
/// [`NoticeStream::skipped`]. The stream ends only when the underlying
/// reader is gone (never, in practice — it reconnects forever).
pub struct NoticeStream {
    rx: mpsc::Receiver<Event>,
    kinds: Vec<NoticeKind>,
    skipped: Arc<AtomicU64>,
    _guard: AbortOnDrop,
}

impl NoticeStream {
    /// Frames skipped so far (malformed, oversized, wrong kind/topic).
    pub fn skipped(&self) -> u64 {
        self.skipped.load(Ordering::Relaxed)
    }

    /// Await the next accepted notice. `None` once the reader is gone.
    pub async fn recv(&mut self) -> Option<ReceivedNotice> {
        loop {
            let ev = self.rx.recv().await?;
            if let Some(n) = self.accept(ev) {
                return Some(n);
            }
        }
    }

    fn accept(&self, ev: Event) -> Option<ReceivedNotice> {
        let Event::Gossip(m) = ev else {
            // `file:offer`, presence, `live` markers: not ours, not an error.
            return None;
        };
        match decode_frame(&m.topic, &m.payload, &self.kinds) {
            Some(notice) => Some(ReceivedNotice {
                notice,
                topic: m.topic,
                sender: m.sender.map(AgentId),
                verified: m.verified,
            }),
            None => {
                self.skipped.fetch_add(1, Ordering::Relaxed);
                None
            }
        }
    }
}

impl futures_util::Stream for NoticeStream {
    type Item = ReceivedNotice;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        loop {
            match self.rx.poll_recv(cx) {
                Poll::Ready(Some(ev)) => {
                    if let Some(n) = self.accept(ev) {
                        return Poll::Ready(Some(n));
                    }
                }
                Poll::Ready(None) => return Poll::Ready(None),
                Poll::Pending => return Poll::Pending,
            }
        }
    }
}

/// Decode one gossip frame into a notice of one of `kinds`, or `None`
/// if it is anything else. `payload_b64` is the frame's base64 payload.
pub fn decode_frame(topic: &str, payload_b64: &str, kinds: &[NoticeKind]) -> Option<Notice> {
    // Only Daylight notice topics; bound the base64 text before decoding
    // so a 10 MB frame is rejected without allocating for it.
    if !topics::ALL_NOTICES.contains(&topic) || payload_b64.len() > MAX_NOTICE_BYTES * 2 {
        return None;
    }
    let bytes = crate::model::unb64(payload_b64).ok()?;
    let notice = Notice::from_payload(&bytes).ok()?;
    // A kind must arrive on its own topic: a "publication" notice on the
    // attestations topic is a confused or hostile publisher either way.
    if notice.kind.topic() != topic || !kinds.contains(&notice.kind) {
        return None;
    }
    Some(notice)
}

/// Subscribe to notices of the given kinds. Subscribes to exactly the
/// topics those kinds use, re-subscribing on every reconnect (see
/// [`crate::events`]). An empty `kinds` means every kind.
///
/// Takes an `Arc<Client>` because the reader task outlives the call and
/// must re-discover the daemon through the same shared client.
pub fn subscribe_notices(client: Arc<Client>, kinds: &[NoticeKind]) -> NoticeStream {
    let kinds: Vec<NoticeKind> = if kinds.is_empty() {
        NoticeKind::ALL.to_vec()
    } else {
        kinds.to_vec()
    };
    let mut topics: Vec<String> = kinds.iter().map(|k| k.topic().to_string()).collect();
    topics.sort_unstable();
    topics.dedup();
    let (rx, guard) = spawn_event_stream(client, Stream::Gossip, topics);
    NoticeStream {
        rx,
        kinds,
        skipped: Arc::new(AtomicU64::new(0)),
        _guard: guard,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::b64;
    use daylight_protocol::AutonomiAddress;

    fn sample(kind: NoticeKind) -> Notice {
        let mut n = Notice::new(
            kind,
            ContentRef {
                hash: ContentHash::of(b"record"),
                address: Some(AutonomiAddress("ab".repeat(32))),
            },
            IdentityId::from_bytes([1; 32]),
            1_700_000_000_000,
        );
        n.thread_root = Some(ContentHash::of(b"root"));
        n.supersedes = Some(ContentHash::of(b"prev"));
        n
    }

    #[test]
    fn round_trip_and_size_budget() {
        for kind in NoticeKind::ALL {
            let n = sample(kind);
            let bytes = n.to_payload().unwrap();
            assert!(bytes.len() < 600, "{kind:?}: {}", bytes.len());
            assert_eq!(Notice::from_payload(&bytes).unwrap(), n);
            assert!(topics::ALL_NOTICES.contains(&n.topic()));
        }
        let json = serde_json::to_value(sample(NoticeKind::Edit)).unwrap();
        assert_eq!(json["kind"], "edit");
        assert_eq!(json["v"], 1);
    }

    #[test]
    fn every_topic_has_a_kind_and_vice_versa() {
        for t in topics::ALL_NOTICES {
            assert!(NoticeKind::ALL.iter().any(|k| k.topic() == t), "{t}");
        }
    }

    #[test]
    fn cap_is_enforced_both_ways() {
        // Oversized on receive: rejected before parse.
        let big = vec![b' '; MAX_NOTICE_BYTES + 1];
        assert!(matches!(
            Notice::from_payload(&big),
            Err(Error::Protocol(_))
        ));
        // A notice smuggling content in an unknown field is dropped on
        // receive by size, and could never be built on send.
        let mut v = serde_json::to_value(sample(NoticeKind::Publication)).unwrap();
        v["body"] = serde_json::json!("x".repeat(MAX_NOTICE_BYTES));
        let bytes = serde_json::to_vec(&v).unwrap();
        assert!(Notice::from_payload(&bytes).is_err());
        assert!(decode_frame(topics::PUBLICATIONS, &b64(&bytes), &NoticeKind::ALL).is_none());
        // Wrong version.
        let mut n = sample(NoticeKind::Publication);
        n.v = 2;
        assert!(n.to_payload().is_err());
    }

    #[test]
    fn decode_frame_filters_topic_kind_and_garbage() {
        let n = sample(NoticeKind::Challenge);
        let payload = b64(&n.to_payload().unwrap());
        assert_eq!(
            decode_frame(topics::CHALLENGES, &payload, &[NoticeKind::Challenge]),
            Some(n.clone())
        );
        // Not a requested kind.
        assert!(decode_frame(topics::CHALLENGES, &payload, &[NoticeKind::Response]).is_none());
        // Right kind, wrong topic.
        assert!(decode_frame(topics::PUBLICATIONS, &payload, &NoticeKind::ALL).is_none());
        // Not a Daylight topic at all.
        assert!(decode_frame("local:daylight/events", &payload, &NoticeKind::ALL).is_none());
        // Garbage: bad base64, non-JSON, JSON of the wrong shape, unknown
        // kind, and an unknown extra field (which is fine).
        assert!(decode_frame(topics::CHALLENGES, "!!!", &NoticeKind::ALL).is_none());
        assert!(decode_frame(topics::CHALLENGES, &b64(b"nope"), &NoticeKind::ALL).is_none());
        assert!(decode_frame(topics::CHALLENGES, &b64(b"{\"v\":1}"), &NoticeKind::ALL).is_none());
        let mut v = serde_json::to_value(&n).unwrap();
        v["kind"] = serde_json::json!("meme");
        assert!(decode_frame(
            topics::CHALLENGES,
            &b64(&serde_json::to_vec(&v).unwrap()),
            &NoticeKind::ALL
        )
        .is_none());
        let mut v = serde_json::to_value(&n).unwrap();
        v["future"] = serde_json::json!(true);
        assert!(decode_frame(
            topics::CHALLENGES,
            &b64(&serde_json::to_vec(&v).unwrap()),
            &NoticeKind::ALL
        )
        .is_some());
    }

    #[tokio::test]
    async fn stream_skips_and_counts_without_a_daemon() {
        // Drive the accept path directly with synthetic events.
        let (tx, rx) = mpsc::channel(8);
        let guard = AbortOnDrop(tokio::spawn(async {}));
        let stream = NoticeStream {
            rx,
            kinds: vec![NoticeKind::Publication],
            skipped: Arc::new(AtomicU64::new(0)),
            _guard: guard,
        };
        let good = sample(NoticeKind::Publication);
        let frame = |topic: &str, payload: &str| {
            Event::Gossip(crate::model::GossipMessage {
                subscription_id: "s".into(),
                topic: topic.into(),
                payload: payload.into(),
                sender: Some("ab".repeat(32)),
                verified: true,
                trust_level: None,
            })
        };
        drop(tx);
        assert!(stream
            .accept(frame(topics::PUBLICATIONS, "not-base64!"))
            .is_none());
        assert!(stream
            .accept(Event::Other {
                event: Some("live".into()),
                data: serde_json::json!({}),
            })
            .is_none());
        let got = stream
            .accept(frame(
                topics::PUBLICATIONS,
                &b64(&good.to_payload().unwrap()),
            ))
            .unwrap();
        assert_eq!(got.notice, good);
        assert_eq!(got.sender.as_ref().unwrap().0, "ab".repeat(32));
        assert!(got.verified);
        // Only the malformed gossip frame counts; `Other` frames are not
        // failures.
        assert_eq!(stream.skipped(), 1);
    }
}
