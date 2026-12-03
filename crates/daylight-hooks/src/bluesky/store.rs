//! The labeler's in-memory label log.
//!
//! Labels are append-only and numbered from 1 (`seq`), which is the
//! cursor for both `queryLabels` and `subscribeLabels`. Withdrawing a
//! label appends a negation; nothing is edited or deleted.
//!
//! Pre-production seam (`docs/ARCHITECTURE.md` §7 S-46): the log lives
//! only in memory. A restart forgets it and restarts `seq` at 1; relays
//! that already ingested labels keep them.

use std::collections::BTreeSet;
use std::sync::RwLock;

use tokio::sync::broadcast;

use super::label::Label;

/// Most labels one `queryLabels` page returns.
pub const MAX_PAGE: usize = 250;

/// An append-only label log with a live feed.
pub struct LabelStore {
    labels: RwLock<Vec<Label>>,
    tx: broadcast::Sender<(u64, Label)>,
}

impl Default for LabelStore {
    fn default() -> Self {
        let (tx, _) = broadcast::channel(1024);
        Self {
            labels: RwLock::new(Vec::new()),
            tx,
        }
    }
}

/// Whether `uri` matches a `uriPatterns` entry: exact, or a prefix
/// ending in `*`.
pub fn uri_matches(pattern: &str, uri: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => uri.starts_with(prefix),
        None => pattern == uri,
    }
}

impl LabelStore {
    /// Append a signed label; returns its `seq`.
    pub fn push(&self, label: Label) -> u64 {
        let mut labels = self.labels.write().unwrap_or_else(|e| e.into_inner());
        labels.push(label.clone());
        let seq = labels.len() as u64;
        // Sent while holding the lock, so live order equals seq order.
        let _ = self.tx.send((seq, label));
        seq
    }

    /// Highest `seq` so far (0 when empty).
    pub fn head(&self) -> u64 {
        self.labels.read().unwrap_or_else(|e| e.into_inner()).len() as u64
    }

    /// Labels after `cursor`, oldest first.
    pub fn since(&self, cursor: u64) -> Vec<(u64, Label)> {
        let labels = self.labels.read().unwrap_or_else(|e| e.into_inner());
        labels
            .iter()
            .enumerate()
            .skip(cursor as usize)
            .map(|(i, l)| (i as u64 + 1, l.clone()))
            .collect()
    }

    /// A `queryLabels` page: labels after `cursor` whose subject matches
    /// any pattern and, when `sources` is non-empty, whose `src` is
    /// listed. Returns the page and the cursor to continue from.
    pub fn query(
        &self,
        patterns: &[String],
        sources: &[String],
        cursor: u64,
        limit: usize,
    ) -> (Vec<Label>, u64) {
        let limit = limit.clamp(1, MAX_PAGE);
        let labels = self.labels.read().unwrap_or_else(|e| e.into_inner());
        let mut out = Vec::new();
        let mut last = cursor;
        for (i, l) in labels.iter().enumerate().skip(cursor as usize) {
            if out.len() == limit {
                break;
            }
            last = i as u64 + 1;
            let uri_ok = patterns.iter().any(|p| uri_matches(p, &l.uri));
            let src_ok = sources.is_empty() || sources.contains(&l.src);
            if uri_ok && src_ok {
                out.push(l.clone());
            }
        }
        (out, last)
    }

    /// Values currently in force on `uri` from `src` (positives not yet
    /// negated).
    pub fn active_values(&self, src: &str, uri: &str) -> BTreeSet<String> {
        let labels = self.labels.read().unwrap_or_else(|e| e.into_inner());
        let mut active = BTreeSet::new();
        for l in labels.iter().filter(|l| l.src == src && l.uri == uri) {
            if l.neg {
                active.remove(&l.val);
            } else {
                active.insert(l.val.clone());
            }
        }
        active
    }

    /// Live feed of new labels.
    pub fn subscribe(&self) -> broadcast::Receiver<(u64, Label)> {
        self.tx.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(uri: &str, val: &str, neg: bool) -> Label {
        Label::new(
            "did:plc:me",
            uri,
            None,
            val,
            neg,
            "2026-09-26T00:00:00.000Z",
        )
        .unwrap()
    }

    #[test]
    fn query_pages_and_filters() {
        let s = LabelStore::default();
        s.push(l("at://did:plc:a/app.bsky.feed.post/1", "x", false));
        s.push(l("at://did:plc:b/app.bsky.feed.post/1", "x", false));
        s.push(l("at://did:plc:a/app.bsky.feed.post/2", "y", false));
        let pat = vec!["at://did:plc:a/*".to_string()];
        let (page, next) = s.query(&pat, &[], 0, 50);
        assert_eq!(page.len(), 2);
        assert_eq!(next, 3);
        let (page, next) = s.query(&pat, &[], 0, 1);
        assert_eq!((page.len(), next), (1, 1));
        let (page, _) = s.query(&pat, &["did:plc:other".into()], 0, 50);
        assert!(page.is_empty());
        assert!(uri_matches("at://x", "at://x") && !uri_matches("at://x", "at://xy"));
    }

    #[test]
    fn negation_withdraws_a_value() {
        let s = LabelStore::default();
        let u = "at://did:plc:a/app.bsky.feed.post/1";
        s.push(l(u, "x", false));
        s.push(l(u, "y", false));
        s.push(l(u, "x", true));
        assert_eq!(
            s.active_values("did:plc:me", u)
                .into_iter()
                .collect::<Vec<_>>(),
            ["y"]
        );
        assert_eq!(s.since(2).len(), 1);
        assert_eq!(s.head(), 3);
    }
}
