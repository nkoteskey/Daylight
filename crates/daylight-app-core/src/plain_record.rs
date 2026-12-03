//! The plain-text record of a story: what it says and what was checked,
//! in words a person or an agent can read without the app
//! (`docs/PLAIN_WORDS.md`, owner 2026-11-07).
//!
//! [`render`] is a pure function of an [`ArticleView`] and the time of the
//! check, so the same view always renders the same text. It never parses
//! the pillar fact sentences; it prints them as they are. Hashes, record
//! IDs and key fingerprints appear only under the closing "Technical
//! details" heading (rule 3), and every set of ID words is labelled and
//! explained (rule 4).

use daylight_protocol::UnixMillis;

use crate::provenance::{count, date};
use crate::wire::{ArticleView, CitationResolution, CitationView, VersionEntry};

/// Bumped when the layout of the record changes, so an agent can tell.
pub const FORMAT_VERSION: u32 = 1;

/// The heading every hash and record ID sits under.
pub const TECHNICAL_HEADING: &str = "Technical details";

/// `(key, name, what it checks)` in the locked order. The names are
/// `PILLAR_NAMES` and the sentences `PILLAR_EXPLAIN` in
/// `packages/embed/src/score.ts`; a test keeps them equal.
pub(crate) const PILLARS: [(&str, &str, &str); 5] = [
    (
        "capture",
        "Capture Provenance",
        "Checks whether photos and video carry a signed record of how they were made.",
    ),
    (
        "storage",
        "Storage Integrity",
        "Checks whether each file is kept at a permanent address tied to its exact contents.",
    ),
    (
        "identity",
        "Identity Verification",
        "Counts who has vouched for the people named in the byline.",
    ),
    (
        "edits",
        "Edit Integrity",
        "Checks whether every change since publishing is signed and listed in public.",
    ),
    (
        "citations",
        "Citation Density",
        "Counts the claims that link to the documents they rest on.",
    ),
];

/// What ID words are, said once in the record. Matches the `IdWords`
/// disclosure in `packages/ui/src/IdWords.tsx`.
const ID_WORDS_EXPLAIN: &str = "ID words are four words made from a signing key. The same key always makes the same words, so you can compare them with words the person or publisher gave you.";

/// The plain-text record of `view`, as checked at `checked_at`.
pub fn render(view: &ArticleView, checked_at: UnixMillis) -> String {
    let mut out = String::new();
    let p = &view.publication;

    line(&mut out, &format!("Daylight record: {}", p.title));
    blank(&mut out);
    line(
        &mut out,
        "This is a plain-text copy of a story and of what Daylight checked about it. Daylight shows how much of the story's record was checked. It never says whether a story is true. You decide.",
    );
    blank(&mut out);

    // -- The story at a glance ---------------------------------------------
    line(&mut out, &format!("Title: {}", p.title));
    if let Some(k) = p.kicker.as_deref().filter(|k| !k.is_empty()) {
        line(&mut out, &format!("Section: {k}"));
    }
    line(&mut out, &format!("By: {}", byline_names(view)));
    if let Some(first) = view.versions.last() {
        line(
            &mut out,
            &format!("First published: {}", date(first.published_at)),
        );
    }
    line(
        &mut out,
        &format!(
            "This copy: version {} of {}, from {}",
            p.version,
            view.versions.len().max(1),
            date(p.published_at)
        ),
    );
    line(
        &mut out,
        &format!(
            "Checked: {}{}",
            date(checked_at),
            if view.verified_offline {
                ", from the copy saved on this device, without the network"
            } else {
                ""
            }
        ),
    );
    if let Some(s) = p.summary.as_deref().filter(|s| !s.is_empty()) {
        blank(&mut out);
        line(&mut out, s);
    }

    // -- What was checked --------------------------------------------------
    heading(&mut out, "What was checked");
    line(
        &mut out,
        "The record has five parts. Each one counts up to 20 points.",
    );
    for (key, name, explain) in PILLARS {
        blank(&mut out);
        line(
            &mut out,
            &format!("{name}: {} of 20", pillar_value(view, key)),
        );
        line(&mut out, explain);
        for fact in view.pillar_facts.iter().filter(|f| f.pillar == key) {
            line(&mut out, &fact.fact);
            for d in fact.details.iter().flatten() {
                line(&mut out, &format!("  - {d}"));
            }
        }
    }

    // -- Who wrote it -------------------------------------------------------
    heading(&mut out, "Who wrote it");
    if view.byline_stack.is_empty() {
        line(&mut out, "No one is named on this byline.");
    }
    for b in &view.byline_stack {
        blank(&mut out);
        let kind = b.kind.replace('_', " ");
        match b.outlet.as_deref() {
            Some(o) => line(&mut out, &format!("{} ({kind}, {o})", b.display_name)),
            None => line(&mut out, &format!("{} ({kind})", b.display_name)),
        }
        line(&mut out, &format!("  ID words: {}", b.four_words));
        if b.chips.is_empty() {
            line(&mut out, "  Identity checks: none yet");
        } else {
            line(
                &mut out,
                &format!("  Identity checks: {}", chip_list(&b.chips)),
            );
        }
        if !b.machine_attestations.is_empty() {
            line(
                &mut out,
                &format!(
                    "  Machine checks (made by software, not a person): {}",
                    chip_list(&b.machine_attestations)
                ),
            );
        }
    }
    blank(&mut out);
    line(&mut out, ID_WORDS_EXPLAIN);

    // -- Edit history ------------------------------------------------------
    heading(&mut out, "Edit history, newest first");
    if view.versions.is_empty() {
        line(&mut out, "No versions are held on this device.");
    }
    for v in &view.versions {
        version_lines(&mut out, v);
    }

    // -- Sources -----------------------------------------------------------
    heading(&mut out, "Sources");
    if view.citations.is_empty() {
        line(&mut out, "This story cites no sources.");
    }
    for (i, c) in view.citations.iter().enumerate() {
        citation_lines(&mut out, i + 1, c);
    }

    // -- The story ---------------------------------------------------------
    heading(&mut out, "The story");
    for l in p.body.trim_end().lines() {
        line(&mut out, l);
    }

    // -- Technical details -------------------------------------------------
    heading(&mut out, TECHNICAL_HEADING);
    line(
        &mut out,
        &format!("Format: Daylight plain record, version {FORMAT_VERSION}"),
    );
    line(&mut out, &format!("Story record: {}", p.reference));
    line(&mut out, "Version records:");
    for v in &view.versions {
        line(&mut out, &format!("  v{}: {}", v.version, v.reference));
    }
    if !view.byline_stack.is_empty() {
        line(&mut out, "Byline keys:");
        for b in &view.byline_stack {
            line(
                &mut out,
                &format!(
                    "  {}: {} (key check {})",
                    b.display_name, b.identity_id, b.fingerprint
                ),
            );
        }
    }
    if !p.media.is_empty() {
        line(&mut out, "Photos and video:");
        for m in &p.media {
            line(
                &mut out,
                &format!("  {} ({}): {}", m.role, m.mime, m.reference),
            );
        }
    }
    if !view.citations.is_empty() {
        line(&mut out, "Citation records:");
        for (i, c) in view.citations.iter().enumerate() {
            line(
                &mut out,
                &format!("  {}: {}", i + 1, resolution_ref(&c.resolution)),
            );
        }
    }
    out
}

/// The file name for a story's record: the title in lower-case words joined
/// by dashes, then the first eight characters of the story record's hex
/// hash so two stories with one title stay apart. A title with no plain
/// letters or digits falls back to "story".
pub fn file_name(title: &str, root_hex: &str) -> String {
    let mut slug = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    if slug.len() > 60 {
        slug.truncate(60);
        if let Some(cut) = slug.rfind('-') {
            slug.truncate(cut);
        }
    }
    let slug = slug.trim_end_matches('-');
    let slug = if slug.is_empty() { "story" } else { slug };
    let short: String = root_hex.chars().take(8).collect();
    format!("{slug}-{short}.daylight.txt")
}

fn line(out: &mut String, s: &str) {
    out.push_str(s);
    out.push('\n');
}

fn blank(out: &mut String) {
    out.push('\n');
}

fn heading(out: &mut String, title: &str) {
    blank(out);
    line(out, title);
    line(out, &"-".repeat(title.chars().count()));
}

fn byline_names(view: &ArticleView) -> String {
    let names: Vec<&str> = view
        .byline_stack
        .iter()
        .map(|b| b.display_name.as_str())
        .collect();
    if names.is_empty() {
        return view
            .versions
            .first()
            .map(|v| v.author.clone())
            .unwrap_or_else(|| "no one named".into());
    }
    names.join(", ")
}

fn pillar_value(view: &ArticleView, key: &str) -> u8 {
    let s = &view.score;
    match key {
        "capture" => s.capture,
        "storage" => s.storage,
        "identity" => s.identity,
        "edits" => s.edits,
        _ => s.citations,
    }
}

fn chip_list(chips: &[crate::wire::AttestationChip]) -> String {
    chips
        .iter()
        .map(|c| match c.issuer.as_deref() {
            Some(i) => format!("{} (from {i})", c.label),
            None => c.label.clone(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The reason words the evidence panel shows (`reasonLabel` in
/// `packages/ui/src/EvidencePanel.tsx`).
fn reason_label(r: Option<&str>) -> &'static str {
    match r {
        Some("correction") => "Correction",
        Some("update") => "Update",
        Some("retraction") => "Retraction",
        Some("rollback") => "Rollback",
        Some("style") => "Style",
        Some(_) => "Edit",
        None => "First version",
    }
}

fn version_lines(out: &mut String, v: &VersionEntry) {
    blank(out);
    let mut head = format!(
        "{} {}, {}, by {}: {}.",
        if v.branch { "Side version" } else { "Version" },
        v.version,
        date(v.published_at),
        v.author,
        reason_label(v.reason.as_deref())
    );
    if let Some(n) = v.note.as_deref().filter(|n| !n.is_empty()) {
        head.push(' ');
        head.push_str(n);
    }
    line(out, &head);
    if v.version > 1 && !v.link_intact {
        line(
            out,
            "  This version's link to the one before it failed its check.",
        );
    }
    if v.branch {
        line(
            out,
            "  A side version is not on the line that leads to the newest version.",
        );
    }
    if v.forked {
        line(
            out,
            "  Split: the writers published two different edits of the same earlier version. Different readers may have seen different versions; both are listed here.",
        );
    }
    if v.time_conflict {
        line(
            out,
            "  Its date is earlier than the first time anyone outside the byline saw it.",
        );
    }
    if let Some(w) = v.witnessed_at {
        line(
            out,
            &format!(
                "  First seen by someone outside the byline on {} ({}).",
                date(w),
                count(v.witness_count, "signed receipt", "signed receipts")
            ),
        );
    }
    for e in &v.reference_events {
        match e.as_str() {
            "reference_withheld" => line(
                out,
                "  The original photo is held back to protect a source. Its fingerprint was published, so it can be matched if it is made public.",
            ),
            "reference_revealed" => line(
                out,
                "  The original photo was made public, and it matches the fingerprint published earlier.",
            ),
            _ => {}
        }
    }
}

/// The citation kind words the evidence panel shows (`citationKindLabel`).
fn kind_label(k: &str) -> &'static str {
    match k {
        "direct_primary" => "Original source",
        "archival" => "Archived copy",
        "secondary" => "Second-hand source",
        "quote_attribution" => "Quote",
        "data_source" => "Data",
        _ => "Source",
    }
}

fn citation_lines(out: &mut String, n: usize, c: &CitationView) {
    blank(out);
    line(out, &format!("{n}. \"{}\"", c.claim));
    let found = match c.resolved {
        Some(true) => "found and matched",
        Some(false) => "could not be found",
        None => "not checked yet",
    };
    let own = if c.self_citation {
        ", the writer's own work"
    } else {
        ""
    };
    line(out, &format!("   {}{own}, {found}.", kind_label(&c.kind)));
    let where_ = match &c.resolution {
        CitationResolution::SignedPrimary {
            publisher,
            publisher_four_words,
            title,
            ..
        } => format!(
            "Links to a signed original from {publisher} (ID words: {publisher_four_words}): {title}"
        ),
        CitationResolution::SignedPublication { title, byline, .. } => {
            format!("Links to a signed story by {byline}: {title}")
        }
        CitationResolution::ArchivedHash { url, .. } => {
            format!("A web page, with a saved copy of {url} from when this was published.")
        }
        CitationResolution::AssetHash { mime, .. } => match mime {
            Some(m) => format!("Links to a stored document ({m})."),
            None => "Links to a stored document.".to_string(),
        },
        CitationResolution::UrlOnly { url } => {
            format!("A web page with no saved copy: {url}.")
        }
    };
    line(out, &format!("   {where_}"));
}

fn resolution_ref(r: &CitationResolution) -> &str {
    match r {
        CitationResolution::SignedPrimary { reference, .. }
        | CitationResolution::SignedPublication { reference, .. }
        | CitationResolution::ArchivedHash { reference, .. }
        | CitationResolution::AssetHash { reference, .. } => reference,
        CitationResolution::UrlOnly { url } => url,
    }
}

/// Words that would turn the record into a verdict (`docs/PLAIN_WORDS.md`
/// rule 5). Stricter than the reader's copy guard in
/// `apps/daylight/src/test/copy.test.ts`: it also refuses "genuine" and
/// "real", which rule 5 says to avoid. Apply it to Daylight's own words,
/// never to the story's text, title or quoted claims.
pub const VERDICT_WORDS: [&str; 10] = [
    "trustworthy",
    "untrustworthy",
    "credible",
    "discredited",
    "fake news",
    "true story",
    "red flag",
    "green light",
    "genuine",
    "real",
];

/// The first of [`VERDICT_WORDS`] in `text`, matched on whole words so
/// "real" does not match "already".
pub fn verdict_word_in(text: &str) -> Option<&'static str> {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let joined = format!(" {} ", words.join(" "));
    VERDICT_WORDS
        .iter()
        .copied()
        .find(|v| joined.contains(&format!(" {v} ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCORE_TS: &str = include_str!("../../../packages/embed/src/score.ts");

    #[test]
    fn pillar_names_and_sentences_match_the_embed() {
        for (key, name, explain) in PILLARS {
            assert!(
                SCORE_TS.contains(&format!("{key}: \"{name}\",")),
                "PILLAR_NAMES.{key} differs from {name:?}"
            );
            assert!(
                SCORE_TS.contains(&format!("{key}: \"{explain}\",")),
                "PILLAR_EXPLAIN.{key} differs from {explain:?}"
            );
        }
    }

    #[test]
    fn file_names_read_as_the_title() {
        let hex = "1a2b3c4d5e6f";
        assert_eq!(
            file_name("The river that disappeared from the maps", hex),
            "the-river-that-disappeared-from-the-maps-1a2b3c4d.daylight.txt"
        );
        assert_eq!(
            file_name("  “Ruling”: RCI/2026/017!  ", hex),
            "ruling-rci-2026-017-1a2b3c4d.daylight.txt"
        );
        assert_eq!(file_name("ব্রহ্মপুত্র", hex), "story-1a2b3c4d.daylight.txt");
        let long = file_name(&"word ".repeat(30), hex);
        assert!(long.len() <= 60 + "-1a2b3c4d.daylight.txt".len(), "{long}");
        assert!(
            long.starts_with("word-word-") && !long.contains("--"),
            "{long}"
        );
    }

    #[test]
    fn fixed_text_uses_no_verdict_words() {
        let fixed = [
            ID_WORDS_EXPLAIN,
            "This is a plain-text copy of a story and of what Daylight checked about it. Daylight shows how much of the story's record was checked. It never says whether a story is true. You decide.",
        ];
        for text in fixed.iter().copied().chain(PILLARS.iter().map(|p| p.2)) {
            assert_eq!(verdict_word_in(text), None, "{text}");
        }
    }
}
