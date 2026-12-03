//! HTTP surface of the labeler.
//!
//! Public (serve behind TLS at the labeler's service endpoint):
//! - `GET /xrpc/com.atproto.label.queryLabels?uriPatterns=..&sources=..&limit=..&cursor=..`
//! - `GET /xrpc/com.atproto.label.subscribeLabels?cursor=..` (WebSocket;
//!   each message is a DAG-CBOR header `{op: 1, t: "#labels"}` followed
//!   by a DAG-CBOR body `{seq, labels}`, or an error frame
//!   `{op: -1}` + `{error, message}`)
//! - `GET /xrpc/_health`
//!
//! Admin (loopback only, enforced by the binary): `POST /check` with
//! `{"uri": "at://..."}` checks one post and returns the labels it
//! appended. There is no public endpoint that triggers a check.

use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{RawQuery, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use tokio::sync::broadcast::error::RecvError;

use super::cbor::Cbor;
use super::label::Label;
use super::store::LabelStore;
use super::Labeler;
use crate::fetch::MediaFetcher;

/// Default `queryLabels` page size.
pub const DEFAULT_LIMIT: usize = 50;

fn xrpc_error(status: StatusCode, error: &str, message: &str) -> Response {
    (status, Json(json!({ "error": error, "message": message }))).into_response()
}

fn params(raw: Option<String>) -> Vec<(String, String)> {
    raw.map(|q| {
        url::form_urlencoded::parse(q.as_bytes())
            .into_owned()
            .collect()
    })
    .unwrap_or_default()
}

/// The public XRPC router.
pub fn router(store: Arc<LabelStore>) -> Router {
    Router::new()
        .route("/xrpc/_health", get(health))
        .route("/xrpc/com.atproto.label.queryLabels", get(query_labels))
        .route(
            "/xrpc/com.atproto.label.subscribeLabels",
            get(subscribe_labels),
        )
        .with_state(store)
}

async fn health() -> Json<Value> {
    Json(json!({ "version": concat!("daylight-bsky-labeler/", env!("CARGO_PKG_VERSION")) }))
}

async fn query_labels(State(store): State<Arc<LabelStore>>, RawQuery(q): RawQuery) -> Response {
    let mut patterns = Vec::new();
    let mut sources = Vec::new();
    let mut limit = DEFAULT_LIMIT;
    let mut cursor = 0u64;
    for (k, v) in params(q) {
        match k.as_str() {
            "uriPatterns" | "uriPatterns[]" => patterns.push(v),
            "sources" | "sources[]" => sources.push(v),
            "limit" => match v.parse::<usize>() {
                Ok(n) if (1..=super::store::MAX_PAGE).contains(&n) => limit = n,
                _ => {
                    return xrpc_error(
                        StatusCode::BAD_REQUEST,
                        "InvalidRequest",
                        "limit must be 1..=250",
                    )
                }
            },
            "cursor" => match v.parse::<u64>() {
                Ok(n) => cursor = n,
                Err(_) => {
                    return xrpc_error(StatusCode::BAD_REQUEST, "InvalidRequest", "bad cursor")
                }
            },
            _ => {}
        }
    }
    if patterns.is_empty() {
        return xrpc_error(
            StatusCode::BAD_REQUEST,
            "InvalidRequest",
            "uriPatterns is required",
        );
    }
    let (labels, next) = store.query(&patterns, &sources, cursor, limit);
    Json(json!({
        "cursor": next.to_string(),
        "labels": labels.iter().map(Label::to_json).collect::<Vec<_>>(),
    }))
    .into_response()
}

/// One `#labels` stream frame.
pub fn labels_frame(seq: u64, labels: &[Label]) -> Vec<u8> {
    let mut out = Cbor::Map(vec![
        ("op".into(), Cbor::Int(1)),
        ("t".into(), Cbor::text("#labels")),
    ])
    .encode();
    out.extend(
        Cbor::Map(vec![
            ("seq".into(), Cbor::Int(seq as i64)),
            (
                "labels".into(),
                Cbor::Array(labels.iter().map(Label::to_cbor).collect()),
            ),
        ])
        .encode(),
    );
    out
}

/// One error frame.
pub fn error_frame(error: &str, message: &str) -> Vec<u8> {
    let mut out = Cbor::Map(vec![("op".into(), Cbor::Int(-1))]).encode();
    out.extend(
        Cbor::Map(vec![
            ("error".into(), Cbor::text(error)),
            ("message".into(), Cbor::text(message)),
        ])
        .encode(),
    );
    out
}

async fn subscribe_labels(
    State(store): State<Arc<LabelStore>>,
    RawQuery(q): RawQuery,
    ws: WebSocketUpgrade,
) -> Response {
    let mut cursor = None;
    for (k, v) in params(q) {
        if k == "cursor" {
            match v.parse::<u64>() {
                Ok(n) => cursor = Some(n),
                Err(_) => {
                    return xrpc_error(StatusCode::BAD_REQUEST, "InvalidRequest", "bad cursor")
                }
            }
        }
    }
    ws.on_upgrade(move |socket| stream(socket, store, cursor))
}

async fn stream(mut socket: WebSocket, store: Arc<LabelStore>, cursor: Option<u64>) {
    // Subscribe before backfilling so nothing falls between the two.
    let mut rx = store.subscribe();
    let mut last = store.head();
    if let Some(c) = cursor {
        if c > last {
            let _ = socket
                .send(Message::Binary(error_frame(
                    "FutureCursor",
                    "cursor is ahead of this labeler",
                )))
                .await;
            let _ = socket.send(Message::Close(None)).await;
            return;
        }
        last = c;
        for (seq, label) in store.since(c) {
            if socket
                .send(Message::Binary(labels_frame(seq, &[label])))
                .await
                .is_err()
            {
                return;
            }
            last = seq;
        }
    }
    loop {
        tokio::select! {
            next = rx.recv() => match next {
                Ok((seq, label)) if seq > last => {
                    if socket.send(Message::Binary(labels_frame(seq, &[label]))).await.is_err() {
                        return;
                    }
                    last = seq;
                }
                Ok(_) => {}
                Err(RecvError::Lagged(_)) => {
                    let _ = socket
                        .send(Message::Binary(error_frame(
                            "ConsumerTooSlow",
                            "reconnect with your last cursor",
                        )))
                        .await;
                    return;
                }
                Err(RecvError::Closed) => return,
            },
            incoming = socket.recv() => match incoming {
                None | Some(Err(_)) | Some(Ok(Message::Close(_))) => return,
                Some(Ok(_)) => {}
            },
        }
    }
}

/// The loopback-only admin router: `POST /check {"uri": "at://..."}`.
pub fn admin_router<F: MediaFetcher + 'static>(labeler: Arc<Labeler<F>>) -> Router {
    Router::new()
        .route("/check", post(check::<F>))
        .with_state(labeler)
}

async fn check<F: MediaFetcher + 'static>(
    State(labeler): State<Arc<Labeler<F>>>,
    Json(body): Json<Value>,
) -> Response {
    let Some(uri) = body.get("uri").and_then(Value::as_str) else {
        return xrpc_error(StatusCode::BAD_REQUEST, "InvalidRequest", "uri is required");
    };
    match labeler.label_post(uri).await {
        Ok(labels) => Json(json!({
            "labels": labels.iter().map(Label::to_json).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => xrpc_error(StatusCode::BAD_GATEWAY, "CheckFailed", &e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bluesky::LabelerKey;
    use futures_util::StreamExt;

    fn signed(uri: &str, val: &str) -> Label {
        let mut l = Label::new(
            "did:plc:daylightlabeler",
            uri,
            None,
            val,
            false,
            "2026-09-26T00:00:00.000Z",
        )
        .unwrap();
        LabelerKey::from_hex(&"44".repeat(32)).unwrap().sign(&mut l);
        l
    }

    async fn serve(store: Arc<LabelStore>) -> std::net::SocketAddr {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, router(store)).await.unwrap();
        });
        addr
    }

    #[test]
    fn frames_are_header_then_body() {
        let l = signed("at://did:plc:a/app.bsky.feed.post/1", "daylight-mixed");
        let f = labels_frame(7, std::slice::from_ref(&l));
        // {op: 1, t: "#labels"}: "t" (1 byte) sorts before "op" (2).
        let header = [
            0xa2, 0x61, b't', 0x67, b'#', b'l', b'a', b'b', b'e', b'l', b's', 0x62, b'o', b'p',
            0x01,
        ];
        assert_eq!(&f[..header.len()], header);
        // Body: {seq: 7, labels: [..]}: "seq" (3) before "labels" (6).
        assert_eq!(
            &f[header.len()..header.len() + 6],
            [0xa2, 0x63, b's', b'e', b'q', 0x07]
        );
        assert!(f.ends_with(&l.to_cbor().encode()));
        let e = error_frame("FutureCursor", "x");
        assert_eq!(&e[..4], [0xa1, 0x62, b'o', b'p']);
        assert_eq!(e[4], 0x20, "op: -1");
    }

    #[tokio::test]
    async fn query_labels_over_http() {
        let store = Arc::new(LabelStore::default());
        store.push(signed(
            "at://did:plc:a/app.bsky.feed.post/1",
            "daylight-declared-ai",
        ));
        store.push(signed(
            "at://did:plc:b/app.bsky.feed.post/1",
            "daylight-mixed",
        ));
        let addr = serve(store).await;
        let c = reqwest::Client::builder().no_proxy().build().unwrap();
        let v: Value = c
            .get(format!(
                "http://{addr}/xrpc/com.atproto.label.queryLabels?uriPatterns=at%3A%2F%2Fdid%3Aplc%3Aa%2F*"
            ))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(v["labels"].as_array().unwrap().len(), 1);
        assert_eq!(v["labels"][0]["val"], "daylight-declared-ai");
        assert!(v["labels"][0]["sig"]["$bytes"].is_string());
        assert_eq!(v["cursor"], "2");

        let r = c
            .get(format!("http://{addr}/xrpc/com.atproto.label.queryLabels"))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 400);
    }

    #[tokio::test]
    async fn subscribe_labels_backfills_then_streams() {
        let store = Arc::new(LabelStore::default());
        let first = signed(
            "at://did:plc:a/app.bsky.feed.post/1",
            "daylight-declared-ai",
        );
        store.push(first.clone());
        let addr = serve(Arc::clone(&store)).await;

        let (mut ws, _) = tokio_tungstenite::connect_async(format!(
            "ws://{addr}/xrpc/com.atproto.label.subscribeLabels?cursor=0"
        ))
        .await
        .unwrap();
        let msg = ws.next().await.unwrap().unwrap().into_data();
        assert_eq!(msg, labels_frame(1, &[first]));

        let second = signed("at://did:plc:a/app.bsky.feed.post/2", "daylight-mixed");
        store.push(second.clone());
        let msg = ws.next().await.unwrap().unwrap().into_data();
        assert_eq!(msg, labels_frame(2, &[second]));

        let (mut ws, _) = tokio_tungstenite::connect_async(format!(
            "ws://{addr}/xrpc/com.atproto.label.subscribeLabels?cursor=99"
        ))
        .await
        .unwrap();
        let msg = ws.next().await.unwrap().unwrap().into_data();
        assert_eq!(
            msg,
            error_frame("FutureCursor", "cursor is ahead of this labeler")
        );
    }
}
