//! Plain-language text for a verdict.
//!
//! Calm, factual, warm (`docs/DESIGN_BRIEF.md`): no traffic-light words,
//! no shields or checkmarks, never "fake", "real", "true" or "false".
//! No provenance means unknown, and the text says why that is common.

use crate::{MediaVerdict, State};

/// Longest signer name quoted in a reply.
const MAX_SIGNER_CHARS: usize = 60;

/// The short name of a state, as a reader sees it.
pub fn label(state: State) -> &'static str {
    match state {
        State::VerifiedOrigin => "Verified origin",
        State::DeclaredAi => "Declared AI",
        State::Mixed => "Mixed",
        State::SignedUnverified => "Signed, signer unverified",
        State::ProvenanceBroken => "Provenance broken",
        State::DeclaredArtwork => "Declared artwork",
        State::NoProvenance => "No provenance found",
    }
}

/// One sentence explaining a state.
pub fn explain(state: State) -> &'static str {
    match state {
        State::VerifiedOrigin => {
            "A capture signature from a trusted signer is intact, and nothing in the file declares AI."
        }
        State::DeclaredAi => "The file, or signed claims about it, say it was generated or edited with AI.",
        State::Mixed => {
            "A trusted capture signature is intact, and the file also declares an AI edit."
        }
        State::SignedUnverified => {
            "A signature is intact, but the signer is not on the trust list Daylight uses."
        }
        State::ProvenanceBroken => {
            "Provenance data is present but does not match this file; it may have changed after signing."
        }
        State::DeclaredArtwork => {
            "The file declares itself artwork made without generative AI. That is a declaration, not a signature."
        }
        State::NoProvenance => {
            "That means unknown, not fake: most platforms remove provenance data when media is uploaded."
        }
    }
}

/// A one-line status for one piece of media, e.g. for a reply.
pub fn line(v: &MediaVerdict) -> String {
    match v.state {
        State::VerifiedOrigin => match v.signer() {
            Some(s) => format!("Verified origin, signed by {}", clip(s)),
            None => "Verified origin".into(),
        },
        State::DeclaredAi if v.ai_only_from_claims() => {
            "Declared AI, by signed claims about this image".into()
        }
        State::DeclaredAi => "Declared AI, in the file's own provenance data".into(),
        State::Mixed => "Mixed: a verified capture with a declared AI edit".into(),
        State::SignedUnverified => "Signed, signer unverified".into(),
        State::ProvenanceBroken => {
            "Provenance broken: data present but it does not match the file".into()
        }
        State::DeclaredArtwork => "Declared artwork, not AI (a declaration, unsigned)".into(),
        State::NoProvenance => "No provenance found (unknown, not fake)".into(),
    }
}

/// A short paragraph for one piece of media: label plus explanation.
pub fn summary(v: &MediaVerdict) -> String {
    format!("{}. {}", line(v), explain(v.state))
}

fn clip(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() <= MAX_SIGNER_CHARS {
        return s.into();
    }
    let mut out: String = s.chars().take(MAX_SIGNER_CHARS - 1).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use daylight_verify::fingerprint::Fingerprint;
    use daylight_verify::Verdict;

    const STATES: [State; 7] = [
        State::VerifiedOrigin,
        State::DeclaredAi,
        State::Mixed,
        State::SignedUnverified,
        State::ProvenanceBroken,
        State::DeclaredArtwork,
        State::NoProvenance,
    ];

    fn verdict(state: State) -> MediaVerdict {
        MediaVerdict {
            verdict: Verdict::Unknown,
            state,
            findings: vec![],
            fingerprint: Fingerprint::of(b""),
        }
    }

    #[test]
    fn copy_never_uses_verdict_words() {
        let banned = [
            "fake",
            "true",
            "false",
            "real",
            "genuine",
            "authentic",
            "red",
            "green",
            "danger",
            "warning",
            "safe",
            "unsafe",
        ];
        for s in STATES {
            let all =
                format!("{} {} {}", label(s), explain(s), summary(&verdict(s))).to_lowercase();
            for sym in ['\u{2713}', '\u{2714}', '\u{2705}', '\u{1f6e1}', '\u{26a0}'] {
                assert!(!all.contains(sym), "{s:?} has a symbol: {all}");
            }
            let words: Vec<&str> = all
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .collect();
            for (i, w) in words.iter().enumerate() {
                // "not fake" is the one allowed use: it says unknown.
                let negated = *w == "fake" && i > 0 && words[i - 1] == "not";
                assert!(!banned.contains(w) || negated, "{s:?} uses {w:?}: {all}");
            }
        }
    }

    #[test]
    fn no_provenance_says_unknown_and_why() {
        let s = summary(&verdict(State::NoProvenance));
        assert!(s.contains("unknown, not fake"));
        assert!(s.contains("remove provenance data"));
    }

    #[test]
    fn long_signers_are_clipped() {
        assert_eq!(clip(&"x".repeat(200)).chars().count(), MAX_SIGNER_CHARS);
        assert_eq!(clip(" Canon "), "Canon");
    }
}
