//! Diff between two bill text versions. Line-based, deterministic,
//! renderable as a scrubbable diff viewer (the same surface the article
//! edit history uses in phase D-4).

use serde::{Deserialize, Serialize};
use similar::{ChangeTag, TextDiff};

use crate::bill::BillVersion;

/// One contiguous change region.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Hunk {
    /// 1-based line number in the old text where the hunk starts.
    pub old_start: usize,
    /// 1-based line number in the new text where the hunk starts.
    pub new_start: usize,
    pub removed: Vec<String>,
    pub added: Vec<String>,
}

/// Summary of a version-to-version diff.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct DiffSummary {
    pub from_hash: String,
    pub to_hash: String,
    pub lines_added: usize,
    pub lines_removed: usize,
    pub hunks: Vec<Hunk>,
}

impl DiffSummary {
    /// No lines changed.
    pub fn is_empty(&self) -> bool {
        self.lines_added == 0 && self.lines_removed == 0
    }

    /// `+12 −3 lines across 4 hunks` — a receipt, not a characterisation.
    pub fn headline(&self) -> String {
        format!(
            "+{} \u{2212}{} lines across {} hunk{}",
            self.lines_added,
            self.lines_removed,
            self.hunks.len(),
            if self.hunks.len() == 1 { "" } else { "s" }
        )
    }
}

/// Diff two texts line by line.
pub fn diff_texts(from_hash: &str, to_hash: &str, old: &str, new: &str) -> DiffSummary {
    let diff = TextDiff::from_lines(old, new);
    let mut hunks = Vec::new();
    let mut lines_added = 0;
    let mut lines_removed = 0;

    let mut current: Option<Hunk> = None;
    let mut old_line = 1usize;
    let mut new_line = 1usize;

    for change in diff.iter_all_changes() {
        match change.tag() {
            ChangeTag::Equal => {
                if let Some(h) = current.take() {
                    hunks.push(h);
                }
                old_line += 1;
                new_line += 1;
            }
            ChangeTag::Delete => {
                let h = current.get_or_insert_with(|| Hunk {
                    old_start: old_line,
                    new_start: new_line,
                    removed: vec![],
                    added: vec![],
                });
                h.removed
                    .push(change.value().trim_end_matches('\n').to_string());
                lines_removed += 1;
                old_line += 1;
            }
            ChangeTag::Insert => {
                let h = current.get_or_insert_with(|| Hunk {
                    old_start: old_line,
                    new_start: new_line,
                    removed: vec![],
                    added: vec![],
                });
                h.added
                    .push(change.value().trim_end_matches('\n').to_string());
                lines_added += 1;
                new_line += 1;
            }
        }
    }
    if let Some(h) = current.take() {
        hunks.push(h);
    }

    DiffSummary {
        from_hash: from_hash.to_string(),
        to_hash: to_hash.to_string(),
        lines_added,
        lines_removed,
        hunks,
    }
}

/// Diff two bill versions.
pub fn diff_versions(from: &BillVersion, to: &BillVersion) -> DiffSummary {
    diff_texts(&from.text_hash, &to.text_hash, &from.text, &to.text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_texts_have_empty_diff() {
        let d = diff_texts("a", "a", "SEC. 1.\nSEC. 2.\n", "SEC. 1.\nSEC. 2.\n");
        assert!(d.is_empty());
        assert!(d.hunks.is_empty());
    }

    #[test]
    fn inserted_section_is_one_hunk() {
        let old = "SEC. 1. Short title.\nSEC. 2. Definitions.\nSEC. 3. Effective date.\n";
        let new = "SEC. 1. Short title.\nSEC. 2. Definitions.\nSEC. 2A. Exemption for covered entities.\nSEC. 3. Effective date.\n";
        let d = diff_texts("h1", "h2", old, new);
        assert_eq!(d.lines_added, 1);
        assert_eq!(d.lines_removed, 0);
        assert_eq!(d.hunks.len(), 1);
        let h = &d.hunks[0];
        assert_eq!(h.old_start, 3);
        assert_eq!(h.new_start, 3);
        assert_eq!(h.added, vec!["SEC. 2A. Exemption for covered entities."]);
        assert_eq!(d.headline(), "+1 \u{2212}0 lines across 1 hunk");
    }

    #[test]
    fn replacement_records_both_sides() {
        let old = "a\nb\nc\n";
        let new = "a\nB\nc\n";
        let d = diff_texts("h1", "h2", old, new);
        assert_eq!(d.lines_added, 1);
        assert_eq!(d.lines_removed, 1);
        assert_eq!(d.hunks.len(), 1);
        assert_eq!(d.hunks[0].removed, vec!["b"]);
        assert_eq!(d.hunks[0].added, vec!["B"]);
    }

    #[test]
    fn two_separate_edits_are_two_hunks() {
        let old = "1\n2\n3\n4\n5\n6\n";
        let new = "1\nx\n3\n4\n5\ny\n";
        let d = diff_texts("h1", "h2", old, new);
        assert_eq!(d.hunks.len(), 2);
        assert_eq!(d.hunks[1].old_start, 6);
    }
}
