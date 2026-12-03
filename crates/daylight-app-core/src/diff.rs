//! A small line diff for the edit history: `=` / `-` / `+` lines from a
//! longest-common-subsequence over lines. Articles are short; the
//! quadratic table is fine and is capped so a pathological pair degrades
//! to "everything removed, everything added" instead of stalling.

use crate::wire::DiffLine;

/// Above this many lines on either side the diff degrades to a whole
/// replacement.
pub const MAX_LINES: usize = 4000;

/// Diff `old` against `new`, line by line.
pub fn diff_lines(old: &str, new: &str) -> Vec<DiffLine> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    if a.len() > MAX_LINES || b.len() > MAX_LINES {
        let mut out: Vec<DiffLine> = a.iter().map(|l| line("-", l)).collect();
        out.extend(b.iter().map(|l| line("+", l)));
        return out;
    }
    // lcs[i][j] = length of the LCS of a[i..] and b[j..].
    let mut lcs = vec![vec![0u32; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i][j] = if a[i] == b[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::with_capacity(a.len().max(b.len()));
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            out.push(line("=", a[i]));
            i += 1;
            j += 1;
        } else if lcs[i + 1][j] >= lcs[i][j + 1] {
            out.push(line("-", a[i]));
            i += 1;
        } else {
            out.push(line("+", b[j]));
            j += 1;
        }
    }
    out.extend(a[i..].iter().map(|l| line("-", l)));
    out.extend(b[j..].iter().map(|l| line("+", l)));
    out
}

fn line(tag: &str, text: &str) -> DiffLine {
    DiffLine {
        tag: tag.to_string(),
        text: text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_common_lines_and_marks_changes() {
        let d = diff_lines("a\nb\nc", "a\nx\nc\nd");
        let tags: Vec<String> = d.iter().map(|l| format!("{}{}", l.tag, l.text)).collect();
        assert_eq!(tags, ["=a", "-b", "+x", "=c", "+d"]);
        assert!(diff_lines("", "").is_empty());
        assert_eq!(diff_lines("same", "same").len(), 1);
    }
}
