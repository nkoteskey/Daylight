//! Server-Sent Event streams from the daemon.
//!
//! Two streams matter: `GET /events` (gossip messages for every
//! subscription this token holds) and `GET /direct/events` (decrypted
//! DMs). Both authenticate with the `Authorization` header — the `?token=`
//! query form is for browser `EventSource` only and x0xd ≥ 0.30 rejects
//! the durable token in a URL.
//!
//! ## Reconnect
//!
//! One-shot readers die permanently the first time they lose the race
//! against the daemon (a fresh phone boot, every time). So the reader
//! here is resilient by construction: [`spawn_event_stream`] loops
//! forever, **re-discovering the daemon's address on every attempt**, with
//! exponential backoff 2 s → 5 min. Subscriptions do not survive a daemon
//! restart, so the caller passes the topics to (re)subscribe on each
//! connect.

use std::time::Duration;

use bytes::Bytes;
use futures_util::StreamExt;
use tokio::sync::mpsc;

use crate::client::Client;
use crate::error::Result;
use crate::model::{DirectMessage, Event, GossipMessage};

/// Which stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    /// `GET /events`.
    Gossip,
    /// `GET /direct/events`.
    Direct,
}

impl Stream {
    fn path(self) -> &'static str {
        match self {
            Stream::Gossip => "/events",
            Stream::Direct => "/direct/events",
        }
    }
}

/// Channel depth for parsed events.
pub const EVENT_CHANNEL_DEPTH: usize = 256;

/// Spawn a resilient reader. Returns the receiver and a handle whose
/// drop aborts the reader. `topics` are subscribed after every connect
/// (gossip stream only).
pub fn spawn_event_stream(
    client: std::sync::Arc<Client>,
    stream: Stream,
    topics: Vec<String>,
) -> (mpsc::Receiver<Event>, AbortOnDrop) {
    let (tx, rx) = mpsc::channel(EVENT_CHANNEL_DEPTH);
    let task = tokio::spawn(async move {
        let mut backoff = Duration::from_secs(2);
        loop {
            if stream == Stream::Gossip {
                for t in &topics {
                    if let Err(e) = client.subscribe(t).await {
                        log::error!("[daylight-x0x] subscribe {t}: {e}");
                    }
                }
            }
            match read_stream(&client, stream, &tx).await {
                Ok(()) => backoff = Duration::from_secs(2),
                Err(e) => log::error!(
                    "[daylight-x0x] {} stream: {e}; reconnecting in {backoff:?}",
                    stream.path()
                ),
            }
            if tx.is_closed() {
                return;
            }
            tokio::time::sleep(backoff).await;
            backoff = (backoff * 2).min(Duration::from_secs(300));
        }
    });
    (rx, AbortOnDrop(task))
}

/// Aborts the reader when dropped.
pub struct AbortOnDrop(pub(crate) tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Read one connection to completion, forwarding parsed events. Returns
/// `Ok(())` when the body ends cleanly, `Err` on open or read failure.
async fn read_stream(client: &Client, stream: Stream, tx: &mpsc::Sender<Event>) -> Result<()> {
    let (base, token) = client.stream_auth().await;
    let http = client.streaming_http()?;
    let resp = http
        .get(format!("{base}{}", stream.path()))
        .bearer_auth(token)
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(crate::error::Error::Daemon {
            status: status.as_u16(),
            body,
        });
    }
    let mut body = resp.bytes_stream();
    let mut parser = SseParser::default();
    while let Some(chunk) = body.next().await {
        let chunk: Bytes = chunk?;
        for frame in parser.feed(&chunk) {
            if let Some(ev) = parse_frame(stream, frame) {
                if tx.send(ev).await.is_err() {
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

/// A parsed SSE frame.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Frame {
    /// `event:` field.
    pub event: Option<String>,
    /// Joined `data:` lines.
    pub data: String,
}

/// Incremental W3C SSE parser: `field: value` lines, blank line ends a
/// frame, `\r\n` and `\n` both accepted, comments (`:`) ignored.
#[derive(Default)]
pub struct SseParser {
    buf: Vec<u8>,
    current: Frame,
    data_lines: Vec<String>,
}

impl SseParser {
    /// Feed bytes; returns completed frames.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Frame> {
        self.buf.extend_from_slice(bytes);
        let mut frames = Vec::new();
        while let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
            let mut line = self.buf.drain(..=pos).collect::<Vec<u8>>();
            line.pop();
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            let line = String::from_utf8_lossy(&line).into_owned();
            if line.is_empty() {
                if !self.data_lines.is_empty() || self.current.event.is_some() {
                    let mut f = std::mem::take(&mut self.current);
                    f.data = self.data_lines.join("\n");
                    self.data_lines.clear();
                    frames.push(f);
                }
                continue;
            }
            if line.starts_with(':') {
                continue;
            }
            let (field, value) = match line.split_once(':') {
                Some((f, v)) => (f, v.strip_prefix(' ').unwrap_or(v)),
                None => (line.as_str(), ""),
            };
            match field {
                "event" => self.current.event = Some(value.to_string()),
                "data" => self.data_lines.push(value.to_string()),
                _ => {}
            }
        }
        frames
    }
}

fn parse_frame(stream: Stream, frame: Frame) -> Option<Event> {
    if frame.data.is_empty() {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(&frame.data).ok()?;
    match stream {
        Stream::Gossip => {
            // `/events` wraps: {"type":"message","data":{...}}
            let ty = value.get("type").and_then(|t| t.as_str()).unwrap_or("");
            if ty == "message" {
                if let Some(data) = value.get("data") {
                    if let Ok(m) = serde_json::from_value::<GossipMessage>(data.clone()) {
                        return Some(Event::Gossip(m));
                    }
                }
            }
            Some(Event::Other {
                event: frame.event,
                data: value,
            })
        }
        Stream::Direct => {
            // `/direct/events` is flat.
            if value.get("payload").is_some() && value.get("sender").is_some() {
                if let Ok(m) = serde_json::from_value::<DirectMessage>(value.clone()) {
                    return Some(Event::Direct(m));
                }
            }
            Some(Event::Other {
                event: frame.event,
                data: value,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_handles_split_chunks_crlf_and_comments() {
        let mut p = SseParser::default();
        let mut frames = p.feed(b": hello\r\nevent: message\r\ndata: {\"a\":");
        assert!(frames.is_empty());
        frames.extend(p.feed(b"1}\r\n\r\ndata: x\ndata: y\n\n"));
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].event.as_deref(), Some("message"));
        assert_eq!(frames[0].data, "{\"a\":1}");
        assert_eq!(frames[1].event, None);
        assert_eq!(frames[1].data, "x\ny");
    }

    #[test]
    fn gossip_and_direct_frames_parse() {
        let g = Frame {
            event: Some("message".into()),
            data: r#"{"type":"message","data":{"subscription_id":"s","topic":"t","payload":"aGk=","sender":"ab","verified":true,"trust_level":"known"}}"#.into(),
        };
        match parse_frame(Stream::Gossip, g).unwrap() {
            Event::Gossip(m) => {
                assert_eq!(m.topic, "t");
                assert_eq!(m.bytes().unwrap(), b"hi");
                assert!(m.verified);
            }
            other => panic!("{other:?}"),
        }
        let d = Frame {
            event: None,
            data: r#"{"sender":"ab","payload":"aGk=","received_at":5,"verified":true}"#.into(),
        };
        match parse_frame(Stream::Direct, d).unwrap() {
            Event::Direct(m) => assert_eq!(m.sender, "ab"),
            other => panic!("{other:?}"),
        }
        let o = Frame {
            event: Some("live".into()),
            data: r#"{"type":"live"}"#.into(),
        };
        assert!(matches!(
            parse_frame(Stream::Direct, o).unwrap(),
            Event::Other { .. }
        ));
    }
}
