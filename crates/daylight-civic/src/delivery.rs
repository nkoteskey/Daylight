//! What the civic fetcher sends to readers' devices (S-50, S-51).
//!
//! Two signed records, both stored through `daylight-storage` and
//! announced on the mesh as pointers only (`daylight-x0x::notices`):
//!
//! - [`MeasureSnapshot`]: one measure as the fetcher holds it, under
//!   [`contexts::CIVIC_MEASURE_SNAPSHOT`]. Version texts are not inside;
//!   each version names its stored text by [`ContentRef`] and keeps its
//!   own [`contexts::CIVIC_BILL_VERSION`] signature. A device fetches the
//!   texts by ref and checks each against its hash ([`fill_text`]).
//! - [`MeasureIndex`]: the fetcher's newest-first list, one row and one
//!   snapshot ref per measure, under [`contexts::CIVIC_MEASURE_INDEX`].
//!   A device that missed notices (gossip has no replay) catches up from
//!   the latest index.
//!
//! Alerts do not travel. A device compares the snapshot it held with
//! the one that arrived ([`crate::alerts::detect_alerts`]) and matches
//! them against its own subscriptions, so what a reader follows never
//! leaves the device.
//!
//! A device accepts these records only from publishers it trusts
//! (`trusted`); which ones is the reader's setting, not a field in the
//! record. Verification checks the bytes as received and the signer
//! binding (ADR-0004), never only the math.

use std::collections::BTreeSet;

use daylight_identity::{verify_record, ExpectedSigner, VerifyError};
use daylight_protocol::{
    contexts, ContentRef, IdentityId, SignedRecord, SigningContext, UnixMillis,
};
use serde::{Deserialize, Serialize};

use crate::bill::{BillRecord, BillVersion};
use crate::content_hash_hex;
use crate::sync::IndexRow;

/// `PointerIndex` namespace under which a publisher points at its latest
/// [`MeasureIndex`]; the key is [`index_pointer_key`]. A device that
/// missed the notices reads this to catch up.
pub const POINTER_NAMESPACE: &str = "daylight.civic";

/// `<publisher hex>/index`.
pub fn index_pointer_key(publisher: &IdentityId) -> String {
    format!("{}/index", publisher.to_hex())
}

/// Why a snapshot or index was refused.
#[derive(Debug, thiserror::Error)]
pub enum DeliveryError {
    /// The signature or the signer binding failed.
    #[error("signature: {0}")]
    Verify(#[from] VerifyError),
    /// Signed by an identity this device does not take civic records from.
    #[error("{0} is not a civic publisher this device trusts")]
    NotTrusted(IdentityId),
    /// The record is signed but its contents break a rule below.
    #[error("{0}")]
    Malformed(String),
}

/// One measure as its fetcher holds it. Signed under
/// [`contexts::CIVIC_MEASURE_SNAPSHOT`] by `publisher`.
///
/// Every version in `record` has an empty `text`, a `content` ref whose
/// hash is its `text_hash`, and a valid version signature by
/// `publisher`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MeasureSnapshot {
    /// The record, version texts left out.
    pub record: BillRecord,
    /// The identity that fetched the record and signs it.
    pub publisher: IdentityId,
    /// When the publisher signed this snapshot.
    pub published_at: UnixMillis,
}

impl MeasureSnapshot {
    /// Signing context for snapshots.
    pub fn context() -> SigningContext {
        SigningContext::new(contexts::CIVIC_MEASURE_SNAPSHOT).expect("constant context")
    }

    /// The snapshot of `record` for `publisher`. Every version must be
    /// stored, intact and signed by `publisher`; the texts are dropped.
    pub fn of(
        record: &BillRecord,
        publisher: IdentityId,
        published_at: UnixMillis,
    ) -> Result<Self, DeliveryError> {
        let mut record = record.clone();
        for v in &mut record.versions {
            if v.content.is_none() {
                return Err(DeliveryError::Malformed(format!(
                    "{}: version \u{201c}{}\u{201d} is not stored",
                    record.id, v.label
                )));
            }
            if !v.hash_matches() {
                return Err(DeliveryError::Malformed(format!(
                    "{}: version \u{201c}{}\u{201d} no longer matches its hash",
                    record.id, v.label
                )));
            }
            if v.publisher != Some(publisher) || !v.signature_valid() {
                return Err(DeliveryError::Malformed(format!(
                    "{}: version \u{201c}{}\u{201d} is not signed by the publisher",
                    record.id, v.label
                )));
            }
            v.text.clear();
        }
        Ok(Self {
            record,
            publisher,
            published_at,
        })
    }
}

/// Verify a signed snapshot as received: the publisher is trusted, the
/// signature binds to it, and every version is a stored, signed pointer
/// with no text inline.
pub fn verify_snapshot(
    signed: &SignedRecord<MeasureSnapshot>,
    trusted: &[IdentityId],
) -> Result<(), DeliveryError> {
    let s = &signed.record;
    if !trusted.contains(&s.publisher) {
        return Err(DeliveryError::NotTrusted(s.publisher));
    }
    verify_record(
        signed,
        &MeasureSnapshot::context(),
        ExpectedSigner::Identity(&s.publisher),
    )?;
    for v in &s.record.versions {
        if !v.text.is_empty() {
            return Err(DeliveryError::Malformed(format!(
                "{}: version \u{201c}{}\u{201d} carries its text inline",
                s.record.id, v.label
            )));
        }
        let Some(content) = &v.content else {
            return Err(DeliveryError::Malformed(format!(
                "{}: version \u{201c}{}\u{201d} has no stored text",
                s.record.id, v.label
            )));
        };
        if content.hash.to_hex() != v.text_hash {
            return Err(DeliveryError::Malformed(format!(
                "{}: version \u{201c}{}\u{201d} points at bytes that are not its text",
                s.record.id, v.label
            )));
        }
        if v.publisher != Some(s.publisher) || !v.signature_valid() {
            return Err(DeliveryError::Malformed(format!(
                "{}: version \u{201c}{}\u{201d} is not signed by the publisher",
                s.record.id, v.label
            )));
        }
    }
    Ok(())
}

/// Put a version's fetched text back, refusing bytes that are not the
/// text its hash names.
pub fn fill_text(version: &mut BillVersion, text: String) -> Result<(), DeliveryError> {
    if content_hash_hex(text.as_bytes()) != version.text_hash {
        return Err(DeliveryError::Malformed(format!(
            "the stored text of \u{201c}{}\u{201d} does not match its hash",
            version.label
        )));
    }
    version.text = text;
    Ok(())
}

/// One row of a [`MeasureIndex`].
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IndexEntry {
    /// What the list shows.
    pub row: IndexRow,
    /// The signed snapshot behind the row.
    pub snapshot: ContentRef,
}

/// A fetcher's newest-first list. Signed under
/// [`contexts::CIVIC_MEASURE_INDEX`] by `publisher`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MeasureIndex {
    /// The identity that signs the list (and every snapshot in it).
    pub publisher: IdentityId,
    /// When the list was signed.
    pub published_at: UnixMillis,
    /// Newest official action first.
    pub entries: Vec<IndexEntry>,
}

impl MeasureIndex {
    /// Signing context for indexes.
    pub fn context() -> SigningContext {
        SigningContext::new(contexts::CIVIC_MEASURE_INDEX).expect("constant context")
    }
}

/// Verify a signed index as received: trusted publisher, signature bound
/// to it, one entry per measure.
pub fn verify_index(
    signed: &SignedRecord<MeasureIndex>,
    trusted: &[IdentityId],
) -> Result<(), DeliveryError> {
    let i = &signed.record;
    if !trusted.contains(&i.publisher) {
        return Err(DeliveryError::NotTrusted(i.publisher));
    }
    verify_record(
        signed,
        &MeasureIndex::context(),
        ExpectedSigner::Identity(&i.publisher),
    )?;
    let mut seen = BTreeSet::new();
    for e in &i.entries {
        if !seen.insert(e.row.route.as_str()) {
            return Err(DeliveryError::Malformed(format!(
                "the index lists {} twice",
                e.row.route
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bill::{BillId, BillType};
    use crate::measure::MeasureId;
    use crate::testutil::Signer;
    use daylight_protocol::ContentHash;

    fn record_signed_by(s: &Signer) -> BillRecord {
        let mut v = BillVersion::new(
            "Introduced in House",
            Some("ih".into()),
            None,
            "SEC. 1. Short title.\n",
            "https://www.congress.gov/119/bills/hr1/BILLS-119hr1ih.htm",
            1_750_000_000_000,
        );
        v.content = Some(ContentRef {
            hash: ContentHash::of(v.text.as_bytes()),
            address: None,
        });
        v.sign_with(&s.kp, s.id).unwrap();
        BillRecord {
            id: MeasureId::from(BillId::new(119, BillType::Hr, 1)),
            title: "A bill".into(),
            sponsor: None,
            cosponsors: vec![],
            policy_area: None,
            introduced_on: None,
            actions: vec![],
            versions: vec![v],
            amendments: vec![],
            primary_sources: vec![],
            breakdowns: vec![],
            source_url: "https://www.congress.gov/bill/119th-congress/house-bill/1".into(),
            fetched_at: 1_750_000_000_000,
        }
    }

    #[test]
    fn snapshot_drops_texts_and_verifies_for_trusted_publisher() {
        let civic = Signer::new();
        let record = record_signed_by(&civic);
        let snap = MeasureSnapshot::of(&record, civic.id, 1).unwrap();
        assert!(snap.record.versions[0].text.is_empty());
        let json = serde_json::to_value(&snap).unwrap();
        assert!(json["record"]["versions"][0].get("text").is_none());
        let signed = civic.sign(contexts::CIVIC_MEASURE_SNAPSHOT, snap);
        verify_snapshot(&signed, &[civic.id]).unwrap();

        // Not trusted.
        assert!(matches!(
            verify_snapshot(&signed, &[]),
            Err(DeliveryError::NotTrusted(_))
        ));

        // Text comes back only if it is the hashed text.
        let mut v = signed.record.record.versions[0].clone();
        assert!(fill_text(&mut v, "SEC. 1. Other title.\n".into()).is_err());
        fill_text(&mut v, "SEC. 1. Short title.\n".into()).unwrap();
        assert!(v.hash_matches() && v.signature_valid());
    }

    #[test]
    fn snapshot_refuses_unsigned_or_foreign_versions_and_inline_text() {
        let civic = Signer::new();
        let other = Signer::new();
        let record = record_signed_by(&other);
        assert!(MeasureSnapshot::of(&record, civic.id, 1).is_err());

        let mut unstored = record_signed_by(&civic);
        unstored.versions[0].content = None;
        assert!(MeasureSnapshot::of(&unstored, civic.id, 1).is_err());

        // A publisher that signs a snapshot with text inline, or with a
        // version someone else signed, is refused on receive.
        let mut snap = MeasureSnapshot::of(&record_signed_by(&civic), civic.id, 1).unwrap();
        snap.record.versions[0].text = "SEC. 1. Short title.\n".into();
        let signed = civic.sign(contexts::CIVIC_MEASURE_SNAPSHOT, snap);
        assert!(matches!(
            verify_snapshot(&signed, &[civic.id]),
            Err(DeliveryError::Malformed(_))
        ));
        let mut snap = MeasureSnapshot::of(&record_signed_by(&civic), civic.id, 1).unwrap();
        snap.record.versions = MeasureSnapshot::of(&record_signed_by(&other), other.id, 1)
            .unwrap()
            .record
            .versions;
        let signed = civic.sign(contexts::CIVIC_MEASURE_SNAPSHOT, snap);
        assert!(verify_snapshot(&signed, &[civic.id]).is_err());

        // Signed by someone other than the named publisher.
        let snap = MeasureSnapshot::of(&record_signed_by(&civic), civic.id, 1).unwrap();
        let forged = other.sign(contexts::CIVIC_MEASURE_SNAPSHOT, snap);
        assert!(matches!(
            verify_snapshot(&forged, &[civic.id, other.id]),
            Err(DeliveryError::Verify(_))
        ));
    }

    #[test]
    fn index_verifies_and_refuses_duplicates() {
        let civic = Signer::new();
        let record = record_signed_by(&civic);
        let row = crate::sync::index_rows([&record]).remove(0);
        let entry = IndexEntry {
            row,
            snapshot: ContentRef {
                hash: ContentHash::of(b"snapshot"),
                address: None,
            },
        };
        let index = MeasureIndex {
            publisher: civic.id,
            published_at: 1,
            entries: vec![entry.clone()],
        };
        let signed = civic.sign(contexts::CIVIC_MEASURE_INDEX, index.clone());
        verify_index(&signed, &[civic.id]).unwrap();
        assert!(verify_index(&signed, &[]).is_err());

        let mut twice = index;
        twice.entries.push(entry);
        let signed = civic.sign(contexts::CIVIC_MEASURE_INDEX, twice);
        assert!(verify_index(&signed, &[civic.id]).is_err());
    }
}
