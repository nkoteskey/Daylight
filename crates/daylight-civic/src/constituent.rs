//! Verified constituents, not anonymous signatures.
//!
//! "Prove you're a real human in a specific district without revealing
//! who you are. '4,200 verified voters in District 1' carries weight a
//! 2-million-name petition doesn't."
//!
//! Two signed records make that possible:
//!
//! - A [`DistrictAttestation`]: a trusted issuer (an outlet, a civic
//!   verifier, a county clerk running a Daylight identity) signs
//!   "this Daylight identity is a verified constituent of CA-12",
//!   with an expiry. The attestation says *where*, never *who*.
//! - A [`Stance`]: the constituent signs their own position on a bill
//!   (support / oppose) and optionally a voter-bloc pledge.
//!
//! [`count_district`] turns a pile of stances + attestations into a
//! [`DistrictCount`]: numbers only. One human, one voice: a signer's
//! latest stance supersedes earlier ones; anything unverifiable is
//! counted in `rejected` so the arithmetic is auditable.

use std::collections::HashMap;
use std::fmt;

use daylight_identity::{verify_record, ExpectedSigner};
use daylight_protocol::{contexts, IdentityId, SignedRecord, SigningContext, UnixMillis};
use serde::{Deserialize, Serialize};

use crate::measure::{DivisionId, MeasureId};

/// The place a constituent belongs to: any Open Civic Data division
/// (ADR-0023 §2), serialised as the plain division id. US congressional
/// districts keep their familiar `CA-12` / `CA` shorthand for parsing
/// and display.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(transparent)]
pub struct DistrictId(pub DivisionId);

impl DistrictId {
    /// A US congressional district, or a whole state when `district` is
    /// `None` (senators and at-large seats).
    pub fn new(state: &str, district: Option<u8>) -> Self {
        Self(DivisionId::us_congressional(state, district))
    }

    /// `CA-12` → district 12; `VT-AL` and `VT` → statewide; a full
    /// `ocd-division/…` id is accepted as is.
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        if s.to_ascii_lowercase()
            .starts_with(crate::measure::OCD_PREFIX)
        {
            return DivisionId::parse(s).ok().map(Self);
        }
        let (state, rest) = match s.split_once('-') {
            Some((a, b)) => (a, Some(b)),
            None => (s, None),
        };
        if state.len() != 2 || !state.chars().all(|c| c.is_ascii_alphabetic()) {
            return None;
        }
        let district = match rest {
            None => None,
            Some(r) if r.eq_ignore_ascii_case("AL") || r.eq_ignore_ascii_case("00") => None,
            Some(r) => Some(r.parse::<u8>().ok()?),
        };
        Some(Self::new(state, district))
    }

    /// The division.
    pub fn division(&self) -> &DivisionId {
        &self.0
    }
}

impl fmt::Display for DistrictId {
    /// `CA-12` / `CA` for US congressional seats, else the division id.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0.us_state_district() {
            Some((st, Some(d))) => write!(f, "{st}-{d}"),
            Some((st, None)) => write!(f, "{st}"),
            None => write!(f, "{}", self.0),
        }
    }
}

/// How the issuer established district membership. Recorded so
/// readers can weigh it; never includes the evidence itself.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum AttestationMethod {
    /// Matched against a voter roll by the issuer.
    VoterRollMatch,
    /// Address document checked by the issuer.
    AddressDocument,
    /// Checked in person (town hall, district office, newsroom).
    InPerson,
    /// Something else, described.
    Other {
        /// Plain description.
        description: String,
    },
}

/// "This identity is a verified constituent of this district." Signed
/// under [`contexts::CIVIC_DISTRICT_ATTESTATION`] by `issuer`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DistrictAttestation {
    /// The constituent.
    pub subject: IdentityId,
    /// Where they are a constituent.
    pub district: DistrictId,
    /// Who vouches.
    pub issuer: IdentityId,
    /// How the issuer checked.
    pub method: AttestationMethod,
    /// Valid from.
    pub issued_at: UnixMillis,
    /// Valid until (exclusive).
    pub expires_at: UnixMillis,
}

impl DistrictAttestation {
    /// Signing context for district attestations.
    pub fn context() -> SigningContext {
        SigningContext::new(contexts::CIVIC_DISTRICT_ATTESTATION).expect("constant context")
    }

    /// Within the validity window at `now`.
    pub fn is_current(&self, now: UnixMillis) -> bool {
        self.issued_at <= now && now < self.expires_at
    }
}

/// Verify an attestation's signature: by the key that derives to its
/// `issuer`, under the attestation context.
pub fn verify_district_attestation(signed: &SignedRecord<DistrictAttestation>) -> bool {
    verify_record(
        signed,
        &DistrictAttestation::context(),
        ExpectedSigner::Identity(&signed.record.issuer),
    )
    .is_ok()
}

/// Position on a bill.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Position {
    /// For.
    Support,
    /// Against.
    Oppose,
}

/// A constituent's signed position. Carries the district the signer
/// claims so the count can check it against their attestation. Signed
/// under [`contexts::CIVIC_STANCE`] by `subject`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Stance {
    /// The bill.
    pub bill: MeasureId,
    /// The constituent.
    pub subject: IdentityId,
    /// The district they claim.
    pub district: DistrictId,
    /// Their position.
    pub position: Position,
    /// Voter-bloc pledge: the signer commits to vote on this issue.
    #[serde(default)]
    pub pledged: bool,
    /// When signed.
    pub signed_at: UnixMillis,
}

impl Stance {
    /// Signing context for stances.
    pub fn context() -> SigningContext {
        SigningContext::new(contexts::CIVIC_STANCE).expect("constant context")
    }
}

/// Verify a stance's signature: by the key that derives to its
/// `subject`, under the stance context.
pub fn verify_stance(signed: &SignedRecord<Stance>) -> bool {
    verify_record(
        signed,
        &Stance::context(),
        ExpectedSigner::Identity(&signed.record.subject),
    )
    .is_ok()
}

/// Who may vouch for district membership, and when "now" is.
#[derive(Debug, Clone)]
pub struct CountPolicy {
    /// Issuers whose attestations count. Empty = none.
    pub trusted_issuers: Vec<IdentityId>,
    /// The moment the count is taken.
    pub now: UnixMillis,
}

/// Why a stance was not counted. Published alongside the count so the
/// arithmetic is auditable without exposing anyone.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct RejectedCounts {
    pub wrong_bill: u32,
    pub wrong_district: u32,
    /// Signature missing, malformed, by another key, or over other bytes.
    pub bad_stance_signature: u32,
    pub no_attestation: u32,
    pub expired_attestation: u32,
    pub untrusted_issuer: u32,
    pub bad_attestation_signature: u32,
    /// An earlier stance by a subject who later signed another.
    pub superseded: u32,
}

impl RejectedCounts {
    /// Sum of every reason.
    pub fn total(&self) -> u32 {
        self.wrong_bill
            + self.wrong_district
            + self.bad_stance_signature
            + self.no_attestation
            + self.expired_attestation
            + self.untrusted_issuer
            + self.bad_attestation_signature
            + self.superseded
    }
}

/// The public, identity-free result.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DistrictCount {
    /// The bill.
    pub bill: MeasureId,
    /// The district.
    pub district: DistrictId,
    /// Verified supporters.
    pub support: u32,
    /// Verified opponents.
    pub oppose: u32,
    /// Supporters who pledged to vote on the issue.
    pub pledged_support: u32,
    /// Opponents who pledged to vote on the issue.
    pub pledged_oppose: u32,
    /// Stances not counted, by reason.
    pub rejected: RejectedCounts,
    /// When the count was taken.
    pub counted_at: UnixMillis,
}

impl DistrictCount {
    /// Support plus oppose.
    pub fn verified_total(&self) -> u32 {
        self.support + self.oppose
    }

    /// `4,200 verified constituents in CA-12: 3,100 support, 1,100 oppose.`
    pub fn headline(&self) -> String {
        format!(
            "{} verified constituents in {}: {} support, {} oppose.",
            group(self.verified_total()),
            self.district,
            group(self.support),
            group(self.oppose)
        )
    }
}

fn group(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Count verified stances on `bill` from `district`.
///
/// A stance counts when, in order:
/// 1. it is for this bill and this district;
/// 2. it is the subject's latest stance (earlier ones are `superseded`);
/// 3. its signature verifies under the stance context by the key that
///    derives to its subject;
/// 4. the subject holds an attestation for this district whose issuer
///    is trusted, whose signature verifies, and which is current.
pub fn count_district(
    bill: MeasureId,
    district: &DistrictId,
    stances: &[SignedRecord<Stance>],
    attestations: &[SignedRecord<DistrictAttestation>],
    policy: &CountPolicy,
) -> DistrictCount {
    let mut rejected = RejectedCounts::default();

    // Latest attestation per subject for this district.
    let mut attested: HashMap<IdentityId, &SignedRecord<DistrictAttestation>> = HashMap::new();
    for att in attestations
        .iter()
        .filter(|a| &a.record.district == district)
    {
        let entry = attested.entry(att.record.subject).or_insert(att);
        if att.record.issued_at > entry.record.issued_at {
            *entry = att;
        }
    }

    // Latest stance per subject; everything else is superseded.
    let mut latest: HashMap<IdentityId, &SignedRecord<Stance>> = HashMap::new();
    for s in stances {
        if s.record.bill != bill {
            rejected.wrong_bill += 1;
            continue;
        }
        if &s.record.district != district {
            rejected.wrong_district += 1;
            continue;
        }
        match latest.get(&s.record.subject) {
            Some(cur) if cur.record.signed_at >= s.record.signed_at => rejected.superseded += 1,
            Some(_) => {
                rejected.superseded += 1;
                latest.insert(s.record.subject, s);
            }
            None => {
                latest.insert(s.record.subject, s);
            }
        }
    }

    let (mut support, mut oppose, mut pledged_support, mut pledged_oppose) = (0, 0, 0, 0);
    for (subject, s) in latest {
        if !verify_stance(s) {
            rejected.bad_stance_signature += 1;
            continue;
        }
        let Some(att) = attested.get(&subject) else {
            rejected.no_attestation += 1;
            continue;
        };
        if !policy.trusted_issuers.contains(&att.record.issuer) {
            rejected.untrusted_issuer += 1;
            continue;
        }
        if !verify_district_attestation(att) {
            rejected.bad_attestation_signature += 1;
            continue;
        }
        if !att.record.is_current(policy.now) {
            rejected.expired_attestation += 1;
            continue;
        }
        match s.record.position {
            Position::Support => {
                support += 1;
                if s.record.pledged {
                    pledged_support += 1;
                }
            }
            Position::Oppose => {
                oppose += 1;
                if s.record.pledged {
                    pledged_oppose += 1;
                }
            }
        }
    }

    DistrictCount {
        bill,
        district: district.clone(),
        support,
        oppose,
        pledged_support,
        pledged_oppose,
        rejected,
        counted_at: policy.now,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bill::BillType;
    use crate::testutil::Signer;

    const DAY: UnixMillis = 86_400_000;
    const NOW: UnixMillis = 1_761_048_000_000;

    fn bill() -> MeasureId {
        crate::bill::BillId::new(119, BillType::Hr, 1).into()
    }
    fn ca12() -> DistrictId {
        DistrictId::parse("CA-12").unwrap()
    }

    fn attest(
        subject: &Signer,
        issuer: &Signer,
        district: &DistrictId,
        issued: UnixMillis,
        expires: UnixMillis,
    ) -> SignedRecord<DistrictAttestation> {
        issuer.sign(
            contexts::CIVIC_DISTRICT_ATTESTATION,
            DistrictAttestation {
                subject: subject.id,
                district: district.clone(),
                issuer: issuer.id,
                method: AttestationMethod::VoterRollMatch,
                issued_at: issued,
                expires_at: expires,
            },
        )
    }

    fn stance(
        subject: &Signer,
        district: &DistrictId,
        position: Position,
        pledged: bool,
        at: UnixMillis,
    ) -> SignedRecord<Stance> {
        subject.sign(
            contexts::CIVIC_STANCE,
            Stance {
                bill: bill(),
                subject: subject.id,
                district: district.clone(),
                position,
                pledged,
                signed_at: at,
            },
        )
    }

    #[test]
    fn district_id_parse_display() {
        assert_eq!(DistrictId::parse("ca-12").unwrap().to_string(), "CA-12");
        assert_eq!(DistrictId::parse("VT-AL").unwrap().to_string(), "VT");
        assert_eq!(
            DistrictId::parse("WY").unwrap(),
            DistrictId::new("WY", None)
        );
        assert!(DistrictId::parse("California-12").is_none());
        assert!(DistrictId::parse("CA-x").is_none());
    }

    #[test]
    fn counts_only_verified_current_attested_latest_stances() {
        let clerk = Signer::new();
        let blog = Signer::new();
        let (a, b, c, d, e, f) = (
            Signer::new(),
            Signer::new(),
            Signer::new(),
            Signer::new(),
            Signer::new(),
            Signer::new(),
        );
        let policy = CountPolicy {
            trusted_issuers: vec![clerk.id],
            now: NOW,
        };
        let atts = vec![
            attest(&a, &clerk, &ca12(), NOW - 10 * DAY, NOW + 300 * DAY),
            attest(&b, &clerk, &ca12(), NOW - 10 * DAY, NOW + 300 * DAY),
            attest(&c, &clerk, &ca12(), NOW - 400 * DAY, NOW - 10 * DAY), // expired
            attest(&d, &blog, &ca12(), NOW - 10 * DAY, NOW + 300 * DAY),  // untrusted issuer
            attest(
                &f,
                &clerk,
                &DistrictId::parse("CA-11").unwrap(),
                NOW - 10 * DAY,
                NOW + 300 * DAY,
            ), // other district
        ];
        let stances = vec![
            stance(&a, &ca12(), Position::Support, true, NOW - 2 * DAY),
            stance(&a, &ca12(), Position::Oppose, false, NOW - 5 * DAY), // superseded
            stance(&b, &ca12(), Position::Oppose, false, NOW - DAY),
            stance(&c, &ca12(), Position::Support, false, NOW - DAY),
            stance(&d, &ca12(), Position::Support, false, NOW - DAY),
            stance(&e, &ca12(), Position::Support, false, NOW - DAY), // no attestation
            stance(&f, &ca12(), Position::Support, false, NOW - DAY), // attested for CA-11
        ];
        let count = count_district(bill(), &ca12(), &stances, &atts, &policy);
        assert_eq!((count.support, count.oppose), (1, 1));
        assert_eq!((count.pledged_support, count.pledged_oppose), (1, 0));
        assert_eq!(count.rejected.superseded, 1);
        assert_eq!(count.rejected.expired_attestation, 1);
        assert_eq!(count.rejected.untrusted_issuer, 1);
        assert_eq!(count.rejected.no_attestation, 2);
        assert_eq!(count.rejected.total(), 5);
        assert_eq!(
            count.headline(),
            "2 verified constituents in CA-12: 1 support, 1 oppose."
        );
    }

    #[test]
    fn tampered_stance_and_forged_attestation_are_rejected() {
        let clerk = Signer::new();
        let a = Signer::new();
        let mallory = Signer::new();
        let policy = CountPolicy {
            trusted_issuers: vec![clerk.id],
            now: NOW,
        };
        let atts = vec![attest(&a, &clerk, &ca12(), NOW - DAY, NOW + DAY)];

        let mut tampered = stance(&a, &ca12(), Position::Oppose, false, NOW - DAY);
        tampered.record.position = Position::Support; // flip after signing
        let c = count_district(bill(), &ca12(), &[tampered], &atts, &policy);
        assert_eq!(c.verified_total(), 0);
        assert_eq!(c.rejected.bad_stance_signature, 1);

        // Attestation whose issuer field claims clerk but was signed by mallory.
        let forged = mallory.sign(
            contexts::CIVIC_DISTRICT_ATTESTATION,
            DistrictAttestation {
                subject: a.id,
                district: ca12(),
                issuer: clerk.id,
                method: AttestationMethod::InPerson,
                issued_at: NOW - DAY,
                expires_at: NOW + DAY,
            },
        );
        let good = stance(&a, &ca12(), Position::Support, false, NOW - DAY);
        let c = count_district(
            bill(),
            &ca12(),
            std::slice::from_ref(&good),
            &[forged],
            &policy,
        );
        assert_eq!(c.rejected.bad_attestation_signature, 1);

        // A stance signed by mallory claiming to be a.
        let mut impersonated = good;
        impersonated.signature = mallory
            .sign(contexts::CIVIC_STANCE, impersonated.record.clone())
            .signature;
        let c = count_district(bill(), &ca12(), &[impersonated], &atts, &policy);
        assert_eq!(c.rejected.bad_stance_signature, 1);

        // A stance signed under the wrong context (cross-type replay).
        let replay = a.sign(
            contexts::CIVIC_CONTEXT_NOTE,
            Stance {
                bill: bill(),
                subject: a.id,
                district: ca12(),
                position: Position::Support,
                pledged: false,
                signed_at: NOW,
            },
        );
        let c = count_district(bill(), &ca12(), &[replay], &atts, &policy);
        assert_eq!(c.rejected.bad_stance_signature, 1);
    }

    #[test]
    fn other_bill_and_other_district_are_excluded() {
        let a = Signer::new();
        let mut other_bill = stance(&a, &ca12(), Position::Support, false, NOW);
        other_bill.record.bill = crate::bill::BillId::new(119, BillType::S, 9).into();
        let other_district = stance(
            &a,
            &DistrictId::parse("CA-11").unwrap(),
            Position::Support,
            false,
            NOW,
        );
        let c = count_district(
            bill(),
            &ca12(),
            &[other_bill, other_district],
            &[],
            &CountPolicy {
                trusted_issuers: vec![],
                now: NOW,
            },
        );
        assert_eq!(c.rejected.wrong_bill, 1);
        assert_eq!(c.rejected.wrong_district, 1);
    }

    #[test]
    fn count_carries_no_identities() {
        let c = count_district(
            bill(),
            &ca12(),
            &[],
            &[],
            &CountPolicy {
                trusted_issuers: vec![],
                now: NOW,
            },
        );
        let json = serde_json::to_string(&c).unwrap();
        assert!(!json.contains("\"subject\""));
        assert!(!json.contains("\"issuer\""));
        assert!(!json.contains("\"trusted_issuers\""));
    }

    #[test]
    fn grouping() {
        assert_eq!(group(0), "0");
        assert_eq!(group(999), "999");
        assert_eq!(group(4200), "4,200");
        assert_eq!(group(1_234_567), "1,234,567");
    }
}
