//! Reading preferences: every filter, the sort mode, the topic-view
//! lens, and the theme, persisted whole-object through [`crate::state`]
//! instead of the browser (ADR-0005; owner decision,
//! persist all settings). The reader's own preferences and
//! bookkeeping, never article data and never a signed record.

use crate::error::Result;
use crate::wire::ReadingPrefs;
use crate::AppCore;

impl AppCore {
    /// The reader's current reading preferences.
    pub async fn reading_prefs(&self) -> ReadingPrefs {
        self.inner.state.read().await.reading_prefs.clone()
    }

    /// Replace the reader's reading preferences (whole-object set) and
    /// persist immediately, the same write path as every other
    /// `LocalState` mutation.
    pub async fn set_reading_prefs(&self, prefs: ReadingPrefs) -> Result<()> {
        {
            let mut st = self.inner.state.write().await;
            st.reading_prefs = prefs;
        }
        self.save_state().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AppConfig, Storage};

    async fn open(dir: &std::path::Path) -> AppCore {
        let mut cfg = AppConfig::dev(dir.join("app"));
        cfg.storage = Storage::DevFsAt(dir.join("store"));
        cfg.device_label = "test laptop".into();
        AppCore::open(cfg).await.expect("open core")
    }

    /// `reading_prefs`/`set_reading_prefs` round-trip through the same
    /// `LocalState` save/load path `sample_removed` uses, and survive a
    /// reopen of the same data directory (a real process restart).
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn reading_prefs_persist_across_reopen() {
        let tmp = tempfile::tempdir().unwrap();
        let core = open(tmp.path()).await;

        assert_eq!(core.reading_prefs().await, ReadingPrefs::default());

        let mine = ReadingPrefs {
            min_score: 55,
            required_pillars: vec!["capture".to_string(), "citations".to_string()],
            required_layers: vec!["outlet_endorsement".to_string()],
            bonded_only: true,
            sort_mode: "newest".to_string(),
            topic_view: Some("everything".to_string()),
            theme: "light".to_string(),
            score_explainer_dismissed: true,
        };
        core.set_reading_prefs(mine.clone()).await.unwrap();
        assert_eq!(core.reading_prefs().await, mine);

        drop(core);
        let reopened = open(tmp.path()).await;
        assert_eq!(reopened.reading_prefs().await, mine);
    }
}
