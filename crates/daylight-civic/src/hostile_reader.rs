//! The hostile reader standard, as code.
//!
//! "A deeply biased, partisan reader from either side lands on
//! Daylight, fully understands what they see, and can't argue with it.
//! Biased people argue with interpretations. They struggle to argue
//! with a receipt."
//!
//! These checks run over **Daylight-authored copy** (breakdown
//! statements, alert headlines, ledger labels) — never over verbatim
//! quotes from the record, which are reproduced as-is.
//!
//! - **Show, don't characterise.** No adjectives like "shady" or
//!   "generous".
//! - **One number, one source.** Every statement is one tap from the
//!   original document.
//! - **No conclusions.** The gap between claim and record speaks for
//!   itself.
//!
//! Grade-school language and symmetry on display are review-time
//! rules; they are not machine-checked here.

use serde::{Deserialize, Serialize};

/// Characterising words that are never allowed in Daylight-authored
/// copy. Lower-case; matched on word boundaries.
pub const CHARACTERISING_WORDS: &[&str] = &[
    "shady",
    "generous",
    "corrupt",
    "honest",
    "dishonest",
    "brave",
    "cowardly",
    "radical",
    "extreme",
    "extremist",
    "shameful",
    "disgraceful",
    "heroic",
    "greedy",
    "reckless",
    "outrageous",
    "scandalous",
    "hypocritical",
    "lavish",
    "stingy",
    "sweetheart",
    "backroom",
    "sneaky",
    "common-sense",
    "commonsense",
];

/// Phrases that draw a conclusion for the reader.
pub const CONCLUSION_PHRASES: &[&str] = &[
    "clearly",
    "obviously",
    "undeniably",
    "proves that",
    "it is clear",
    "this shows that",
    "there is no doubt",
    "speaks volumes",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum Violation {
    /// A characterising adjective appears.
    CharacterisingWord { word: String },
    /// A concluding phrase appears.
    Conclusion { phrase: String },
    /// The statement has no source link at all.
    MissingSource,
}

/// Check one Daylight-authored statement.
pub fn check_statement(text: &str, has_source: bool) -> Vec<Violation> {
    let mut out = Vec::new();
    let lower = text.to_ascii_lowercase();

    for word in words(&lower) {
        if CHARACTERISING_WORDS.contains(&word) {
            out.push(Violation::CharacterisingWord {
                word: word.to_string(),
            });
        }
    }
    for phrase in CONCLUSION_PHRASES {
        if contains_phrase(&lower, phrase) {
            out.push(Violation::Conclusion {
                phrase: (*phrase).to_string(),
            });
        }
    }
    if !has_source {
        out.push(Violation::MissingSource);
    }
    out
}

/// Split on anything that is not a letter, digit, hyphen, or
/// apostrophe, so `"sweetheart"` and `common-sense` both match.
fn words(lower: &str) -> impl Iterator<Item = &str> {
    lower
        .split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '\''))
        .filter(|w| !w.is_empty())
}

fn contains_phrase(lower: &str, phrase: &str) -> bool {
    lower
        .match_indices(phrase)
        .any(|(i, _)| boundary_before(lower, i) && boundary_after(lower, i + phrase.len()))
}

fn boundary_before(s: &str, i: usize) -> bool {
    i == 0
        || !s[..i]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric)
}

fn boundary_after(s: &str, i: usize) -> bool {
    i >= s.len() || !s[i..].chars().next().is_some_and(char::is_alphanumeric)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receipt_language_passes() {
        let v = check_statement(
            "Pledged $500 million. Paid out $40 million. Here's the filing.",
            true,
        );
        assert!(v.is_empty(), "{v:?}");
    }

    #[test]
    fn adjectives_flag() {
        let v = check_statement("A generous gift from shady donors.", true);
        assert_eq!(
            v,
            vec![
                Violation::CharacterisingWord {
                    word: "generous".into()
                },
                Violation::CharacterisingWord {
                    word: "shady".into()
                },
            ]
        );
    }

    #[test]
    fn conclusions_flag_on_phrase_boundaries() {
        let v = check_statement("This clearly proves that the pledge failed.", true);
        assert!(v.contains(&Violation::Conclusion {
            phrase: "clearly".into()
        }));
        assert!(v.contains(&Violation::Conclusion {
            phrase: "proves that".into()
        }));
        // "unclearly" is not "clearly".
        assert!(check_statement("The filing is labelled unclearly.", true).is_empty());
    }

    #[test]
    fn missing_source_flags() {
        assert_eq!(
            check_statement("Section 3 applies from 2027.", false),
            vec![Violation::MissingSource]
        );
    }

    #[test]
    fn hyphenated_words_match() {
        let v = check_statement("A common-sense reform.", true);
        assert_eq!(
            v,
            vec![Violation::CharacterisingWord {
                word: "common-sense".into()
            }]
        );
    }
}
