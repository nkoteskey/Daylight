//! The "Check this" share inbox (NORTH_STAR amendment §A11 item 4).
//!
//! A reader in Photos, Messages or any other app shares an image to
//! Daylight. The native side (the iOS Share Extension `DaylightShare`, or
//! the Android `ACTION_SEND` handler) copies the **original file bytes** —
//! never a re-encoded copy, which would strip C2PA — into a share inbox
//! and opens the app with `daylight://check?id=<uuid>`. This module is the
//! Rust end of that inbox: it finds pending items and hands one over,
//! deleting it as it goes, so nothing shared lingers on disk.
//!
//! **Inbox layout** (written by the native side, one item per share):
//!
//! ```text
//! <inbox>/<uuid>.<ext>    the original bytes, exactly as the sender held them
//! <inbox>/<uuid>.json     {"mime": "image/heic", "name": "IMG_0001.HEIC", "ext": "heic"}
//! ```
//!
//! The JSON is written last, so its presence marks a complete item.
//!
//! **Where the inbox is.** The iOS App Group container path comes from
//! `FileManager.containerURL(forSecurityApplicationGroupIdentifier:)`,
//! which Rust cannot call without `unsafe` FFI (forbidden here) or a
//! plugin. Instead the native entry point resolves it before Rust starts
//! and exports it as the `DAYLIGHT_SHARE_INBOX` environment variable:
//! `gen/apple/Sources/daylight-app/main.mm` on iOS, `MainActivity.onCreate`
//! (`mobile/android/`) on Android. Without the variable (desktop, or an
//! iOS build whose App Group entitlement is missing) the inbox is
//! `<app data dir>/share-inbox`, which nothing writes to on desktop.
//!
//! SEAM: the whole share path is untested on a device
//! (docs/ARCHITECTURE.md §7 row S-44).

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

pub use daylight_app_core::check::MAX_CHECK_BYTES;

/// Environment variable the native entry point sets to the inbox directory.
pub const INBOX_ENV: &str = "DAYLIGHT_SHARE_INBOX";

/// Inbox items older than this are deleted unread by [`pending`]: a share
/// the reader never opened should not sit on the device.
pub const STALE_AFTER: Duration = Duration::from_secs(60 * 60);

/// The item metadata the native side writes beside the bytes.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareMeta {
    /// MIME type of the original file (from its UTType / content resolver).
    #[serde(default)]
    pub mime: String,
    /// The original file name, when the sender supplied one.
    #[serde(default)]
    pub name: String,
    /// File extension of the bytes file, without the dot.
    pub ext: String,
}

/// One shared item, taken out of the inbox.
#[derive(Debug)]
pub struct SharedItem {
    /// The metadata.
    pub meta: ShareMeta,
    /// The original bytes.
    pub bytes: Vec<u8>,
}

/// The inbox directory: `$DAYLIGHT_SHARE_INBOX`, else `<data_dir>/share-inbox`.
pub fn inbox_dir(data_dir: &Path) -> PathBuf {
    match std::env::var_os(INBOX_ENV) {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => data_dir.join("share-inbox"),
    }
}

/// Whether `id` is a UUID in the canonical 8-4-4-4-12 hex form. This is the
/// only thing that stands between the id and a file path, so it admits
/// nothing else: no dots, no slashes, no other length.
pub fn valid_id(id: &str) -> bool {
    let b = id.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => *c == b'-',
            _ => c.is_ascii_hexdigit(),
        })
}

/// Whether `ext` is a plain file extension (1-10 ASCII alphanumerics).
fn valid_ext(ext: &str) -> bool {
    (1..=10).contains(&ext.len()) && ext.bytes().all(|c| c.is_ascii_alphanumeric())
}

/// Parse `daylight://check?id=<uuid>` into the id. Anything else — another
/// scheme, another host, a malformed id — is `None`.
pub fn id_from_url(url: &tauri::Url) -> Option<String> {
    if url.scheme() != "daylight" || url.host_str() != Some("check") {
        return None;
    }
    url.query_pairs()
        .find(|(k, _)| k == "id")
        .map(|(_, v)| v.into_owned())
        .filter(|id| valid_id(id))
}

/// Delete one item's files, ignoring ones already gone.
fn remove_item(dir: &Path, id: &str, ext: Option<&str>) {
    let _ = std::fs::remove_file(dir.join(format!("{id}.json")));
    if let Some(ext) = ext.filter(|e| valid_ext(e)) {
        let _ = std::fs::remove_file(dir.join(format!("{id}.{ext}")));
    }
}

fn read_meta(dir: &Path, id: &str) -> Result<ShareMeta, String> {
    let raw = std::fs::read(dir.join(format!("{id}.json")))
        .map_err(|_| "that shared image is no longer here; share it again".to_string())?;
    serde_json::from_slice(&raw).map_err(|e| format!("unreadable share metadata: {e}"))
}

/// Take the item `id` out of the inbox: read its original bytes and delete
/// both files, whatever the outcome — a file too large to check is deleted
/// too, since nothing else will ever read it.
pub fn take(dir: &Path, id: &str) -> Result<SharedItem, String> {
    if !valid_id(id) {
        return Err("not a share id".into());
    }
    let meta = match read_meta(dir, id) {
        Ok(m) => m,
        Err(e) => {
            remove_item(dir, id, None);
            return Err(e);
        }
    };
    let result = (|| {
        if !valid_ext(&meta.ext) {
            return Err("unexpected file extension in the share inbox".to_string());
        }
        let path = dir.join(format!("{id}.{}", meta.ext));
        let len = std::fs::metadata(&path)
            .map_err(|_| "that shared image is no longer here; share it again".to_string())?
            .len();
        if len > MAX_CHECK_BYTES as u64 {
            return Err("the file is larger than 50 MB".to_string());
        }
        std::fs::read(&path).map_err(|e| format!("could not read the shared image: {e}"))
    })();
    remove_item(dir, id, Some(&meta.ext));
    Ok(SharedItem {
        meta,
        bytes: result?,
    })
}

/// The oldest complete item waiting in the inbox, if any. Items older than
/// [`STALE_AFTER`] are deleted instead of returned. Covers every way the
/// `daylight://check` URL can be missed: a cold start that fires the
/// URL before the webview listens, an extension that could not open the
/// app, and Android, where no URL is involved.
pub fn pending(dir: &Path) -> Option<String> {
    let now = SystemTime::now();
    let mut found: Vec<(SystemTime, String)> = Vec::new();
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let name = entry.file_name();
        let Some(id) = name.to_str().and_then(|n| n.strip_suffix(".json")) else {
            continue;
        };
        if !valid_id(id) {
            continue;
        }
        let modified = entry.metadata().and_then(|m| m.modified()).unwrap_or(now);
        if now.duration_since(modified).unwrap_or_default() > STALE_AFTER {
            let ext = read_meta(dir, id).ok().map(|m| m.ext);
            remove_item(dir, id, ext.as_deref());
            continue;
        }
        found.push((modified, id.to_string()));
    }
    found.sort();
    found.into_iter().next().map(|(_, id)| id)
}

/// Frame an item for the raw IPC response: a 4-byte big-endian length, the
/// metadata as JSON, then the original bytes untouched. One round trip, and
/// a 50 MB photo never becomes a JSON number array.
pub fn frame(item: SharedItem) -> Result<Vec<u8>, String> {
    let meta = serde_json::to_vec(&item.meta).map_err(|e| e.to_string())?;
    let len = u32::try_from(meta.len()).map_err(|_| "metadata too large".to_string())?;
    let mut out = Vec::with_capacity(4 + meta.len() + item.bytes.len());
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(&meta);
    out.extend_from_slice(&item.bytes);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "3f2a1b4c-5d6e-4f70-8a9b-0c1d2e3f4a5b";

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "daylight-share-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(dir: &Path, id: &str, ext: &str, bytes: &[u8]) {
        std::fs::write(dir.join(format!("{id}.{ext}")), bytes).unwrap();
        let meta = ShareMeta {
            mime: "image/heic".into(),
            name: "IMG_0001.HEIC".into(),
            ext: ext.into(),
        };
        std::fs::write(
            dir.join(format!("{id}.json")),
            serde_json::to_vec(&meta).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn ids_are_canonical_uuids_only() {
        assert!(valid_id(ID));
        assert!(valid_id(&ID.to_uppercase()));
        for bad in [
            "",
            "../../etc/passwd",
            "3f2a1b4c-5d6e-4f70-8a9b-0c1d2e3f4a5",
            "3f2a1b4c-5d6e-4f70-8a9b-0c1d2e3f4a5bb",
            "3f2a1b4c/5d6e-4f70-8a9b-0c1d2e3f4a5b",
            "3f2a1b4c-5d6e-4f70-8a9b-0c1d2e3f4a.b",
            "zf2a1b4c-5d6e-4f70-8a9b-0c1d2e3f4a5b",
        ] {
            assert!(!valid_id(bad), "{bad}");
        }
    }

    #[test]
    fn url_parsing_accepts_only_the_check_link() {
        let ok: tauri::Url = format!("daylight://check?id={ID}").parse().unwrap();
        assert_eq!(id_from_url(&ok).as_deref(), Some(ID));
        for bad in [
            format!("https://check?id={ID}"),
            format!("daylight://feed?id={ID}"),
            "daylight://check?id=..%2F..%2Fx".to_string(),
            "daylight://check".to_string(),
        ] {
            let u: tauri::Url = bad.parse().unwrap();
            assert_eq!(id_from_url(&u), None, "{bad}");
        }
    }

    #[test]
    fn take_returns_the_original_bytes_and_deletes_the_item() {
        let dir = scratch("take");
        let bytes = b"\xff\xd8original bytes, never re-encoded".to_vec();
        put(&dir, ID, "heic", &bytes);
        assert_eq!(pending(&dir).as_deref(), Some(ID));
        let item = take(&dir, ID).unwrap();
        assert_eq!(item.bytes, bytes);
        assert_eq!(item.meta.mime, "image/heic");
        assert!(!dir.join(format!("{ID}.heic")).exists());
        assert!(!dir.join(format!("{ID}.json")).exists());
        assert_eq!(pending(&dir), None);
        assert!(take(&dir, ID).is_err(), "a second take finds nothing");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn take_refuses_path_traversal_and_bad_extensions() {
        let dir = scratch("bad");
        assert!(take(&dir, "../secret").is_err());
        put(&dir, ID, "..", b"x");
        assert!(take(&dir, ID).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn frame_prefixes_the_metadata() {
        let item = SharedItem {
            meta: ShareMeta {
                mime: "image/jpeg".into(),
                name: "a.jpg".into(),
                ext: "jpg".into(),
            },
            bytes: vec![1, 2, 3],
        };
        let out = frame(item).unwrap();
        let len = u32::from_be_bytes(out[..4].try_into().unwrap()) as usize;
        let meta: ShareMeta = serde_json::from_slice(&out[4..4 + len]).unwrap();
        assert_eq!(meta.mime, "image/jpeg");
        assert_eq!(&out[4 + len..], &[1, 2, 3]);
    }
}
