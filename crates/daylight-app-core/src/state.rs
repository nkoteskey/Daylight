//! Local, non-record state persisted as JSON under the data directory:
//! subscriptions, block-lists, the ladder's "skipped" flags, composed and
//! received attestation requests (seam S-26), read/burned channels, the
//! hash→address locator map, and which agent id is this device.
//!
//! Nothing here is a signed record and nothing here is article data
//! (ADR-0005): it is the reader's own preferences and bookkeeping.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use daylight_protocol::{IdentityDocument, IdentityId, SignedRecord, UnixMillis};
use serde::{Deserialize, Serialize};

use crate::civic_feed::{HeldAlert, HeldMeasure};
use crate::error::{io_err, Result};
use crate::wire::{BlockList, ReadingPrefs, Subscription};

/// State file version.
pub const STATE_VERSION: u16 = 1;

/// Signing context for the app-level attestation request message.
///
/// // SEAM: there is no protocol record for an attestation *request*
/// (`docs/ARCHITECTURE.md` §7 row S-26). This is an app message signed by
/// the requester so a receiving app can verify who asked; it is never
/// stored on Autonomi and never appears in a byline. The `v0` marks it
/// pre-protocol; F-3 replaces it with a `Request` record + context.
pub const ATTESTATION_REQUEST_CONTEXT: &str = "daylight.app.attestation-request.v0";

/// An attestation request as composed by the requester and signed under
/// [`ATTESTATION_REQUEST_CONTEXT`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttestationRequest {
    /// Message version.
    pub v: u16,
    /// Who asks.
    pub requester: IdentityId,
    /// Layer in snake_case (`outlet_endorsement`, `peer_endorsement`, …).
    pub layer: String,
    /// Role asked for (outlet endorsement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Shared beat (peer endorsement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat: Option<String>,
    /// Everything else the UI collected for this layer (domain, profile
    /// URLs, credential reference), as given.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub payload: BTreeMap<String, String>,
    /// The requester's signed identity document, so the receiver can
    /// show the public stack without a directory lookup.
    pub requester_document: SignedRecord<IdentityDocument>,
    /// The requester's device agent id, when the mesh is on, so the
    /// receiver can send the signed attestation back as a DM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requester_agent: Option<String>,
    /// When.
    pub requested_at: UnixMillis,
}

/// A request this identity composed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingRequest {
    /// Id: the request's content hash, hex.
    pub id: String,
    /// Layer.
    pub layer: String,
    /// When composed.
    pub created_at: UnixMillis,
    /// Where the shareable JSON was written.
    pub path: PathBuf,
    /// Agent id it was sent to as a DM, when it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivered_to: Option<String>,
}

/// A request addressed to this identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboundRequest {
    /// Id: the request's content hash, hex.
    pub id: String,
    /// The signed request.
    pub request: SignedRecord<AttestationRequest>,
    /// When it arrived.
    pub received_at: UnixMillis,
    /// The sending agent, when it came as a DM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sender_agent: Option<String>,
}

/// The persisted state.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LocalState {
    /// State file version.
    #[serde(default)]
    pub v: u16,
    /// Feed subscriptions.
    #[serde(default)]
    pub subscriptions: Vec<Subscription>,
    /// Sign witness receipts for publications the mesh delivers (§A7.4).
    /// Off by default.
    #[serde(default)]
    pub witness_mode: bool,
    /// // SEAM: device-local only (row S-42).
    ///
    /// Commitment salts for references this reporter withheld, by
    /// derivative hash (hex) → salt (hex). Needed to reveal later; lost
    /// with the device unless exported.
    #[serde(default)]
    pub reference_salts: BTreeMap<String, String>,
    /// Block-lists.
    #[serde(default)]
    pub block_lists: Vec<BlockList>,
    /// Ladder layers the reporter chose to skip.
    #[serde(default)]
    pub skipped_layers: BTreeSet<String>,
    /// Requests composed here.
    #[serde(default)]
    pub pending_requests: Vec<PendingRequest>,
    /// Requests addressed here.
    #[serde(default)]
    pub inbound_requests: Vec<InboundRequest>,
    /// Content hash (hex) → backend address for records this device has
    /// seen land. See [`crate::AppCore::resolve_ref`].
    #[serde(default)]
    pub locators: BTreeMap<String, String>,
    /// This device's x0xd agent id, once enrolled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub this_device_agent: Option<String>,
    /// Channels opened at least once.
    #[serde(default)]
    pub read_channels: BTreeSet<String>,
    /// Channels burned individually.
    #[serde(default)]
    pub burned_channels: BTreeSet<String>,
    /// A recovery kit was created for the current identity.
    #[serde(default)]
    pub recovery_configured: bool,
    /// Monotonic counter for subscription ids.
    #[serde(default)]
    pub next_subscription: u64,
    /// Off-network proof results the shell recorded, by attestation
    /// content hash (hex) → when it was checked. See
    /// [`crate::AppCore::record_external_proof`] and seam S-21.
    #[serde(default)]
    pub external_proofs: BTreeMap<String, UnixMillis>,
    /// Content hashes (hex) of publications `seed_sample_publications`
    /// seeded. Used only to exclude them from the feed once
    /// [`Self::sample_removed`] is set — the signed records themselves
    /// stay in the content-addressed store (ADR-0005: storage is
    /// permanent).
    #[serde(default)]
    pub sample_publications: BTreeSet<String>,
    /// Tombstone set by "Remove sample articles" in Settings. Once true,
    /// the sample set is excluded from the feed and never re-seeded,
    /// even on an empty store.
    #[serde(default)]
    pub sample_removed: bool,
    /// Every reader setting (filters, sort, topic-view lens, theme),
    /// persisted through the core instead of the browser (ADR-0005). A
    /// `state.json` written before this field existed loads with
    /// [`ReadingPrefs::default`].
    #[serde(default)]
    pub reading_prefs: ReadingPrefs,
    /// Civic measures this device holds, by route (ADR-0025). The
    /// records and texts are in the store; this is the list's
    /// bookkeeping.
    #[serde(default)]
    pub civic_measures: BTreeMap<String, HeldMeasure>,
    /// Alerts worked out on this device, newest first.
    #[serde(default)]
    pub civic_alerts: Vec<HeldAlert>,
    /// The newest govinfo bill-status batch already read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub civic_feed_seen: Option<UnixMillis>,
    /// Bill-status URLs that failed last time, tried again first.
    #[serde(default)]
    pub civic_retry: Vec<String>,
    /// When this device last checked for new bills.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub civic_checked_at: Option<UnixMillis>,
}

impl LocalState {
    /// Path of the state file inside `dir`.
    pub fn path_in(dir: &Path) -> PathBuf {
        dir.join("state.json")
    }

    /// Field-wise recovery for a `state.json` that no longer parses as a
    /// whole: every top-level key that deserializes on its own is kept,
    /// the rest fall back to their defaults. Returns the recovered state
    /// and the names of the keys that were defaulted.
    fn recover_fields(bytes: &[u8]) -> (Self, Vec<String>) {
        let mut dropped = Vec::new();
        let Ok(serde_json::Value::Object(map)) = serde_json::from_slice::<serde_json::Value>(bytes)
        else {
            dropped.push("<whole file>".to_owned());
            return (Self::default(), dropped);
        };
        let mut kept = serde_json::Map::new();
        for (k, v) in map {
            let mut probe = serde_json::Map::new();
            probe.insert(k.clone(), v.clone());
            if serde_json::from_value::<LocalState>(serde_json::Value::Object(probe)).is_ok() {
                kept.insert(k, v);
            } else {
                dropped.push(k);
            }
        }
        let state = serde_json::from_value::<LocalState>(serde_json::Value::Object(kept))
            .unwrap_or_default();
        (state, dropped)
    }

    /// Load from `<dir>/state.json`, or the default when absent.
    pub fn load(dir: &Path) -> Result<Self> {
        let path = Self::path_in(dir);
        match std::fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice::<LocalState>(&bytes) {
                Ok(mut s) => {
                    s.v = STATE_VERSION;
                    Ok(s)
                }
                Err(e) => {
                    // An unreadable state file must never brick the app on
                    // every launch (sim review 2026-09-13, MAJOR-1) — but
                    // discarding the whole file silently degraded evidence
                    // (sample labels and locators vanished, N3). Recover
                    // field by field: keep every top-level key that still
                    // parses, default only the ones that do not, and keep
                    // the original bytes for forensics under a timestamped
                    // name so a second failure never overwrites the first.
                    let stamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    let bad = dir.join(format!("state.json.bad.{stamp}"));
                    let _ = std::fs::copy(&path, &bad);
                    let (mut s, dropped) = Self::recover_fields(&bytes);
                    log::warn!(
                        "state.json could not be parsed whole ({e}); recovered field-wise, \
                         defaulted keys {dropped:?}; original kept at {}",
                        bad.display()
                    );
                    s.v = STATE_VERSION;
                    Ok(s)
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self {
                v: STATE_VERSION,
                ..Self::default()
            }),
            Err(e) => Err(io_err(&path, e)),
        }
    }

    /// Persist atomically.
    pub fn save(&self, dir: &Path) -> Result<()> {
        std::fs::create_dir_all(dir).map_err(|e| io_err(dir, e))?;
        let path = Self::path_in(dir);
        let tmp = path.with_extension("tmp");
        let bytes = serde_json::to_vec_pretty(self)?;
        std::fs::write(&tmp, bytes).map_err(|e| io_err(&tmp, e))?;
        std::fs::rename(&tmp, &path).map_err(|e| io_err(&path, e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `state.json` written by a build before `reading_prefs` existed
    /// (A5: data-compat) must still load, with `ReadingPrefs::default()`.
    #[test]
    fn old_shape_state_loads_with_default_reading_prefs() {
        let tmp = tempfile::tempdir().unwrap();
        // Real on-disk keys are snake_case (no `rename_all` on LocalState);
        // `sample_removed: true` proves the fixture is actually read.
        let old_shape = serde_json::json!({
            "v": 1,
            "subscriptions": [],
            "block_lists": [],
            "sample_removed": true,
        });
        std::fs::write(
            LocalState::path_in(tmp.path()),
            serde_json::to_vec(&old_shape).unwrap(),
        )
        .unwrap();

        let loaded = LocalState::load(tmp.path()).unwrap();
        assert_eq!(loaded.reading_prefs, ReadingPrefs::default());
        assert!(loaded.sample_removed, "old-shape keys must round-trip");
    }

    /// A `state.json` with one unparseable field must keep every other
    /// field (sample tombstone, sample set, subscriptions) and default only
    /// the broken one — never reset the whole file (sim review N3).
    #[test]
    fn corrupt_field_is_defaulted_and_the_rest_survives() {
        let tmp = tempfile::tempdir().unwrap();
        let broken = serde_json::json!({
            "v": 1,
            "subscriptions": [],
            "block_lists": [],
            "sample_publications": ["abc123"],
            "sample_removed": true,
            "reading_prefs": { "minScore": "high" },
        });
        std::fs::write(
            LocalState::path_in(tmp.path()),
            serde_json::to_vec(&broken).unwrap(),
        )
        .unwrap();

        let loaded = LocalState::load(tmp.path()).unwrap();
        assert_eq!(loaded.reading_prefs, ReadingPrefs::default());
        assert!(loaded.sample_removed);
        assert!(loaded.sample_publications.contains("abc123"));
        let kept_copy = std::fs::read_dir(tmp.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("state.json.bad.")
            });
        assert!(kept_copy, "original bytes must be kept for forensics");
    }

    /// `reading_prefs` saved before `score_explainer_dismissed` existed
    /// keeps every stored field and loads the new one as `false` (shown).
    #[test]
    fn reading_prefs_without_explainer_flag_load_as_not_dismissed() {
        let tmp = tempfile::tempdir().unwrap();
        let before = serde_json::json!({
            "v": 1,
            "subscriptions": [],
            "block_lists": [],
            "reading_prefs": {
                "minScore": 30,
                "requiredPillars": [],
                "requiredLayers": [],
                "bondedOnly": false,
                "sortMode": "newest",
                "topicView": null,
                "theme": "light",
            },
        });
        std::fs::write(
            LocalState::path_in(tmp.path()),
            serde_json::to_vec(&before).unwrap(),
        )
        .unwrap();

        let loaded = LocalState::load(tmp.path()).unwrap();
        assert_eq!(loaded.reading_prefs.min_score, 30);
        assert_eq!(loaded.reading_prefs.sort_mode, "newest");
        assert_eq!(loaded.reading_prefs.theme, "light");
        assert!(!loaded.reading_prefs.score_explainer_dismissed);
    }

    /// `ReadingPrefs` round-trips through a save/load cycle unchanged.
    #[test]
    fn reading_prefs_round_trips_through_save_load() {
        let tmp = tempfile::tempdir().unwrap();
        let mut state = LocalState {
            v: STATE_VERSION,
            ..LocalState::default()
        };
        state.reading_prefs = ReadingPrefs {
            min_score: 40,
            required_pillars: vec!["citations".to_string()],
            required_layers: vec!["press_credential".to_string()],
            bonded_only: true,
            sort_mode: "newest".to_string(),
            topic_view: Some("following".to_string()),
            theme: "dark".to_string(),
            score_explainer_dismissed: true,
        };
        state.save(tmp.path()).unwrap();

        let loaded = LocalState::load(tmp.path()).unwrap();
        assert_eq!(loaded.reading_prefs, state.reading_prefs);
    }
}
