//! # daylight-civic
//!
//! The civic transparency and witness layer (ADR-0020). Extends
//! Daylight's provenance primitives from articles to **public power**:
//! bills, votes, commitments, filings, and the verified constituents
//! who weigh in on them.
//!
//! Everything here is a *receipt*, never a verdict. Per the hostile
//! reader standard (`docs/DESIGN_CONTRACT_CIVIC.md`): a deeply biased
//! reader from either side must be able to fully understand each
//! record and be unable to argue with it. Show, don't characterise.
//! One number, one source. Symmetry on display. No conclusions.
//!
//! ## Build order (per the owner's brief)
//!
//! "Build first: early-warning alerts plus verified district counts."
//! That is the [`bill`], [`congress`], [`diff`], [`alerts`] and
//! [`constituent`] modules, with [`campaign`] guarding the counts.
//! Then the pressure layer: [`votes`] (how they voted), [`response`]
//! (what they said, beside it), [`funding`] (who funds them),
//! [`consensus`] (agreement across party lines), [`impact`] (what
//! changed), [`press_kit`] (the story packet for local reporters).
//! [`claims`] and [`context_notes`] model the further extensions.
//!
//! ## How records are signed
//!
//! Exactly like every other Daylight record (ADR-0004): a
//! [`daylight_protocol::SignedRecord`] whose signature covers the RFC
//! 8785 canonical bytes under a context from
//! [`daylight_protocol::contexts`] (`daylight.civic.*.v1`). Signing and
//! verification go through `daylight-identity`; this crate holds no key
//! material and implements no primitive.
//!
//! ## What this crate deliberately does not do
//!
//! - **No fetching.** Congress.gov, FEC, the House Clerk and the Senate
//!   are parsed here and fetched by `daylight bill …` in the CLI, the one
//!   open-web call site (ADR-0020).
//! - **No generated content.** A [`bill::Breakdown`] is written and
//!   signed by a person under ADR-0015; this crate checks its copy
//!   against the hostile reader standard and never produces one.
//! - **No identities in counts.** [`constituent::DistrictCount`] carries
//!   numbers only. "4,200 verified constituents in CA-12" is the product;
//!   who they are is not.

#![forbid(unsafe_code)]

pub mod alerts;
pub mod bill;
pub mod campaign;
pub mod claims;
pub mod congress;
pub mod consensus;
pub mod constituent;
pub mod context_notes;
pub mod delivery;
pub mod diff;
pub mod funding;
pub mod govinfo;
pub mod hostile_reader;
pub mod impact;
pub mod measure;
pub mod official_pdf;
pub mod press_kit;
pub mod response;
pub mod score;
pub mod sync;
pub mod votes;

pub use alerts::{
    detect_alerts, route_alerts, Alert, AlertKind, AlertSink, Delivery, InMemorySink, Subscription,
    SubscriptionScope,
};
pub use bill::{
    ActionKind, AmendmentRef, BillAction, BillId, BillRecord, BillType, BillVersion, Breakdown,
    Chamber, PrimarySource, PrimarySourceKind, Sponsor, Statement,
};
pub use constituent::{
    count_district, AttestationMethod, CountPolicy, DistrictAttestation, DistrictCount, DistrictId,
    Position, RejectedCounts, Stance,
};
pub use diff::{diff_versions, DiffSummary, Hunk};
pub use govinfo::{is_official_url, OFFICIAL_HOSTS};
pub use measure::{DivisionId, MeasureId, PersonIds, StageKind};
pub use score::{compute_bill_score, BillScoreInputs};

use daylight_protocol::{ContentHash, UnixMillis};
use serde::{Deserialize, Serialize};

/// Money in minor units with an explicit currency. Used wherever a
/// claim or filing carries an amount, so "Pledged $500 million. Paid
/// out $40 million." is two integers with two sources, never prose.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Money {
    /// Minor units (cents for USD). Signed so refunds and clawbacks can
    /// be recorded as negative figures without a separate type.
    pub minor_units: i64,
    /// ISO 4217 code, three ASCII letters. Not validated at the type level.
    pub currency: String,
}

impl Money {
    /// US dollars from cents.
    pub fn usd_cents(cents: i64) -> Self {
        Self {
            minor_units: cents,
            currency: "USD".to_string(),
        }
    }
}

/// Hex content hash of the bytes (`daylight_protocol::ContentHash`,
/// BLAKE3). Every receipt in this crate hashes with it.
pub fn content_hash_hex(bytes: &[u8]) -> String {
    ContentHash::of(bytes).to_hex()
}

/// `2025-07-03` for a millisecond timestamp (UTC). Display helper for
/// headlines and ledger lines.
pub fn date_of(ms: UnixMillis) -> String {
    chrono::DateTime::from_timestamp_millis(ms as i64)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| ms.to_string())
}

/// Milliseconds since the epoch for an RFC 3339 timestamp.
pub fn millis_of_rfc3339(s: &str) -> Option<UnixMillis> {
    chrono::DateTime::parse_from_rfc3339(s.trim())
        .ok()
        .map(|d| d.timestamp_millis().max(0) as UnixMillis)
}

/// Milliseconds since the epoch for a civil date (`2025-07-03`) at
/// midnight UTC.
pub fn millis_of_date(d: chrono::NaiveDate) -> UnixMillis {
    d.and_hms_opt(0, 0, 0)
        .map(|t| t.and_utc().timestamp_millis().max(0) as UnixMillis)
        .unwrap_or(0)
}

#[cfg(test)]
pub(crate) mod testutil {
    //! Real keys, real signatures: every test signs with a fresh ML-DSA-65
    //! keypair through `daylight-identity`, so a passing test means the
    //! wire shape verifies end to end.
    use daylight_identity::{identity_id_for, sign_record, SigningKeypair};
    use daylight_protocol::{IdentityId, SignedRecord, SigningContext};
    use serde::Serialize;

    /// A test signer: keypair plus the identity id its key derives to.
    pub struct Signer {
        /// The keypair.
        pub kp: SigningKeypair,
        /// `identity_id_for(public key)`.
        pub id: IdentityId,
    }

    impl Signer {
        /// Fresh keypair.
        pub fn new() -> Self {
            let kp = SigningKeypair::generate().expect("keygen");
            let id = identity_id_for(kp.public_key_bytes());
            Self { kp, id }
        }

        /// Sign `record` under `context`.
        pub fn sign<T: Serialize>(&self, context: &str, record: T) -> SignedRecord<T> {
            let ctx = SigningContext::new(context).expect("context");
            sign_record(&self.kp, &ctx, record).expect("sign")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_hash_is_hex() {
        let h = content_hash_hex(b"daylight");
        assert_eq!(h.len(), 64);
        assert!(h.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(h, content_hash_hex(b"Daylight"));
    }

    #[test]
    fn time_helpers() {
        let ms = millis_of_rfc3339("2025-07-03T18:31:38Z").unwrap();
        assert_eq!(date_of(ms), "2025-07-03");
        assert_eq!(
            millis_of_date(chrono::NaiveDate::from_ymd_opt(2025, 7, 3).unwrap()),
            1_751_500_800_000
        );
    }

    #[test]
    fn money_usd_helper() {
        let m = Money::usd_cents(50_000_000_000);
        assert_eq!(m.currency, "USD");
        assert_eq!(m.minor_units, 50_000_000_000);
    }
}
