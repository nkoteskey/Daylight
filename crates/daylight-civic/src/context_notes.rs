//! Bridging context notes — a layer **separate from** the Daylight
//! Score, so notes can never be used to undermine a provably accurate
//! story.
//!
//! - The Score measures provenance (authentic, unaltered,
//!   attributable). Cryptographic and evidence-based. Notes can't
//!   change it: there is no code path from this module into
//!   [`crate::score`].
//! - Notes add context only: missing background, related facts. They
//!   are labelled [`LABEL`] ("context"), never "disputed".
//! - Notes must cite hashed evidence and pass bridging: raters who
//!   normally disagree both rate them helpful.
//! - Note writers have stakes: their reputation rises or falls on
//!   whether their notes hold up over time.
//!
//! Notes are signed under [`contexts::CIVIC_CONTEXT_NOTE`], ratings
//! under [`contexts::CIVIC_NOTE_RATING`]; the note id is the content
//! hash of its signed record.

use std::collections::{BTreeMap, HashMap};

use daylight_identity::{verify_record, ExpectedSigner};
use daylight_protocol::{
    contexts, ContentRef, IdentityId, SignedRecord, SigningContext, UnixMillis,
};
use serde::{Deserialize, Serialize};

use crate::measure::MeasureId;

/// The only label a note ever carries.
pub const LABEL: &str = "context";

/// What a note is attached to.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NoteTarget {
    /// A Daylight publication, by content ref.
    Publication {
        /// The publication record.
        content: ContentRef,
    },
    /// A bill.
    Bill {
        /// The bill.
        bill: MeasureId,
    },
    /// A claim-ledger entry, by claim id.
    Claim {
        /// [`crate::claims::Claim::id`].
        claim_id: String,
    },
}

/// Evidence a note cites: a document with its content hash, stored
/// when possible.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EvidenceRef {
    /// Where the evidence lives.
    pub url: String,
    /// The stored bytes, when the author archived them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<ContentRef>,
    /// Content hash (hex) of the cited bytes. Required.
    pub document_hash: String,
}

/// A context note. Signed under [`contexts::CIVIC_CONTEXT_NOTE`] by `author`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContextNote {
    /// What it is about.
    pub target: NoteTarget,
    /// The note, in plain words.
    pub text: String,
    /// Evidence it rests on. At least one.
    pub cites: Vec<EvidenceRef>,
    /// Who wrote it.
    pub author: IdentityId,
    /// When signed.
    pub signed_at: UnixMillis,
}

impl ContextNote {
    /// Signing context for notes.
    pub fn context() -> SigningContext {
        SigningContext::new(contexts::CIVIC_CONTEXT_NOTE).expect("constant context")
    }
}

/// The note's id: content hash (hex) of the signed record's canonical
/// bytes, so the id pins both the text and who signed it.
pub fn note_id(signed: &SignedRecord<ContextNote>) -> String {
    match signed.canonical_bytes() {
        Ok(bytes) => crate::content_hash_hex(&bytes),
        Err(_) => String::new(),
    }
}

/// Author signature verifies under the note context, and every
/// citation carries a document hash (the evidence rule).
pub fn note_well_formed(signed: &SignedRecord<ContextNote>) -> bool {
    verify_record(
        signed,
        &ContextNote::context(),
        ExpectedSigner::Identity(&signed.record.author),
    )
    .is_ok()
        && !signed.record.cites.is_empty()
        && signed
            .record
            .cites
            .iter()
            .all(|c| !c.document_hash.is_empty())
}

/// A rating by a reader. `cluster` is an opaque label for the rater's
/// usual-agreement group (computed elsewhere from rating history, in
/// the style of Community Notes' matrix factorisation). It never
/// encodes party or identity. Signed under
/// [`contexts::CIVIC_NOTE_RATING`] by `rater`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Rating {
    /// [`note_id`] of the note rated.
    pub note_id: String,
    /// Who rated.
    pub rater: IdentityId,
    /// Opaque agreement cluster.
    pub cluster: String,
    /// Helpful or not.
    pub helpful: bool,
    /// When signed.
    pub rated_at: UnixMillis,
}

impl Rating {
    /// Signing context for ratings.
    pub fn context() -> SigningContext {
        SigningContext::new(contexts::CIVIC_NOTE_RATING).expect("constant context")
    }
}

/// Bridging rule parameters.
#[derive(Debug, Clone, Copy)]
pub struct BridgingPolicy {
    /// Helpful ratings required from each cluster.
    pub min_helpful_per_cluster: u32,
    /// Distinct clusters that must each reach the minimum.
    pub min_clusters: u32,
}

impl Default for BridgingPolicy {
    fn default() -> Self {
        Self {
            min_helpful_per_cluster: 3,
            min_clusters: 2,
        }
    }
}

/// Whether a note is shown.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum BridgingStatus {
    /// Shown, labelled "context".
    Visible {
        /// Clusters that each met the minimum.
        clusters_agreeing: Vec<String>,
    },
    /// Not shown. Lists per-cluster helpful counts so authors can see
    /// what is missing.
    Pending {
        /// Helpful ratings per cluster.
        helpful_by_cluster: Vec<(String, u32)>,
    },
}

/// Apply the bridging rule to the ratings of one note. Ratings whose
/// signature does not verify are ignored; one rating per rater (latest
/// wins).
pub fn bridging_status(
    id: &str,
    ratings: &[SignedRecord<Rating>],
    policy: BridgingPolicy,
) -> BridgingStatus {
    let mut latest: HashMap<IdentityId, &Rating> = HashMap::new();
    for r in ratings.iter().filter(|r| r.record.note_id == id) {
        if verify_record(
            r,
            &Rating::context(),
            ExpectedSigner::Identity(&r.record.rater),
        )
        .is_err()
        {
            continue;
        }
        let e = latest.entry(r.record.rater).or_insert(&r.record);
        if r.record.rated_at > e.rated_at {
            *e = &r.record;
        }
    }
    let mut by_cluster: BTreeMap<String, u32> = BTreeMap::new();
    for r in latest.values().filter(|r| r.helpful) {
        *by_cluster.entry(r.cluster.clone()).or_insert(0) += 1;
    }
    let agreeing: Vec<String> = by_cluster
        .iter()
        .filter(|(_, n)| **n >= policy.min_helpful_per_cluster)
        .map(|(c, _)| c.clone())
        .collect();
    if agreeing.len() as u32 >= policy.min_clusters {
        BridgingStatus::Visible {
            clusters_agreeing: agreeing,
        }
    } else {
        BridgingStatus::Pending {
            helpful_by_cluster: by_cluster.into_iter().collect(),
        }
    }
}

/// Author stakes: how many of an author's notes became visible vs
/// stayed pending. Counts only.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuthorRecord {
    /// Well-formed notes by the author.
    pub notes: u32,
    /// Of those, visible under the bridging rule.
    pub visible: u32,
}

/// Count an author's record over `notes` and `ratings`.
pub fn author_record(
    author: &IdentityId,
    notes: &[SignedRecord<ContextNote>],
    ratings: &[SignedRecord<Rating>],
    policy: BridgingPolicy,
) -> AuthorRecord {
    let mut rec = AuthorRecord::default();
    for n in notes
        .iter()
        .filter(|n| &n.record.author == author && note_well_formed(n))
    {
        rec.notes += 1;
        if matches!(
            bridging_status(&note_id(n), ratings, policy),
            BridgingStatus::Visible { .. }
        ) {
            rec.visible += 1;
        }
    }
    rec
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bill::BillType;
    use crate::testutil::Signer;

    const T: UnixMillis = 1_761_048_000_000;

    fn note(author: &Signer, text: &str) -> SignedRecord<ContextNote> {
        author.sign(
            contexts::CIVIC_CONTEXT_NOTE,
            ContextNote {
                target: NoteTarget::Bill {
                    bill: crate::bill::BillId::new(119, BillType::Hr, 1).into(),
                },
                text: text.into(),
                cites: vec![EvidenceRef {
                    url: "https://www.cbo.gov/x".into(),
                    content: None,
                    document_hash: "abc".into(),
                }],
                author: author.id,
                signed_at: T,
            },
        )
    }

    fn rating(
        id: &str,
        rater: &Signer,
        cluster: &str,
        helpful: bool,
        at: UnixMillis,
    ) -> SignedRecord<Rating> {
        rater.sign(
            contexts::CIVIC_NOTE_RATING,
            Rating {
                note_id: id.into(),
                rater: rater.id,
                cluster: cluster.into(),
                helpful,
                rated_at: at,
            },
        )
    }

    #[test]
    fn label_is_context_never_disputed() {
        assert_eq!(LABEL, "context");
    }

    #[test]
    fn well_formed_requires_signature_and_cited_evidence() {
        let w = Signer::new();
        let n = note(
            &w,
            "The CBO estimate for the reported version is dated 2025-05-20.",
        );
        assert!(note_well_formed(&n));
        assert_eq!(note_id(&n).len(), 64);

        let mut no_cites = n.record.clone();
        no_cites.cites.clear();
        assert!(!note_well_formed(
            &w.sign(contexts::CIVIC_CONTEXT_NOTE, no_cites)
        ));

        let mut tampered = n.clone();
        tampered.record.text.push_str(" Obviously.");
        assert!(!note_well_formed(&tampered));
    }

    #[test]
    fn bridging_needs_agreement_from_raters_who_usually_disagree() {
        let w = Signer::new();
        let n = note(&w, "x");
        let id = note_id(&n);
        let p = BridgingPolicy {
            min_helpful_per_cluster: 2,
            min_clusters: 2,
        };
        let raters: Vec<Signer> = (0..5).map(|_| Signer::new()).collect();
        let one_sided = vec![
            rating(&id, &raters[0], "A", true, T),
            rating(&id, &raters[1], "A", true, T),
            rating(&id, &raters[2], "A", true, T),
            rating(&id, &raters[3], "B", true, T),
        ];
        assert_eq!(
            bridging_status(&id, &one_sided, p),
            BridgingStatus::Pending {
                helpful_by_cluster: vec![("A".into(), 3), ("B".into(), 1)]
            }
        );

        let mut bridged = one_sided.clone();
        bridged.push(rating(&id, &raters[4], "B", true, T + 1));
        assert_eq!(
            bridging_status(&id, &bridged, p),
            BridgingStatus::Visible {
                clusters_agreeing: vec!["A".into(), "B".into()]
            }
        );

        // Rater 4 changes their mind later: latest rating wins.
        bridged.push(rating(&id, &raters[4], "B", false, T + 2));
        assert!(matches!(
            bridging_status(&id, &bridged, p),
            BridgingStatus::Pending { .. }
        ));

        // A forged rating (signed by someone else claiming rater 4) is ignored.
        let mut forged = rating(&id, &raters[4], "B", true, T + 3);
        forged.signature = raters[0]
            .sign(contexts::CIVIC_NOTE_RATING, forged.record.clone())
            .signature;
        bridged.push(forged);
        assert!(matches!(
            bridging_status(&id, &bridged, p),
            BridgingStatus::Pending { .. }
        ));
    }

    #[test]
    fn author_record_counts_visible_notes() {
        let w = Signer::new();
        let n1 = note(&w, "one");
        let n2 = note(&w, "two");
        let (r1, r2) = (Signer::new(), Signer::new());
        let p = BridgingPolicy {
            min_helpful_per_cluster: 1,
            min_clusters: 2,
        };
        let ratings = vec![
            rating(&note_id(&n1), &r1, "A", true, T),
            rating(&note_id(&n1), &r2, "B", true, T),
        ];
        assert_eq!(
            author_record(&w.id, &[n1, n2], &ratings, p),
            AuthorRecord {
                notes: 2,
                visible: 1
            }
        );
    }
}
