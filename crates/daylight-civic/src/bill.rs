//! Bill records: identity, sponsors, actions, hashed text versions,
//! amendments, and the signed plain-language breakdown.
//!
//! Every version of a bill is content-hashed at fetch time and, when
//! published, stored through `daylight-storage` (a [`ContentRef`]) and
//! signed by the publishing identity under
//! [`contexts::CIVIC_BILL_VERSION`]. Any change between drafts is
//! therefore a visible diff against an immutable predecessor — never a
//! silent replacement.

use chrono::NaiveDate;
use daylight_identity::{sign_record, verify_record, ExpectedSigner, SignError, VerifyError};
use daylight_protocol::{
    contexts, AuthorshipDeclaration, ContentRef, IdentityId, Signature, SignedRecord,
    SigningContext, UnixMillis,
};
use serde::{Deserialize, Serialize};
use std::fmt;

use crate::content_hash_hex;
use crate::measure::{DivisionId, MeasureId, PersonIds, StageKind, PERSON_SCHEME_BIOGUIDE};

/// Which chamber of the US Congress a record belongs to. A US Congress
/// adapter detail (ADR-0023 §6): records hold the chamber as a verbatim
/// label ([`Chamber::label`]).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Chamber {
    /// U.S. House of Representatives.
    House,
    /// U.S. Senate.
    Senate,
}

impl Chamber {
    /// The label records hold: `House` or `Senate`.
    pub fn label(&self) -> &'static str {
        match self {
            Self::House => "House",
            Self::Senate => "Senate",
        }
    }
}

/// Congress.gov bill types (`hr`, `s`, `hjres`, …). Lower-case in the
/// API path, upper-case in detail payloads; both parse.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum BillType {
    /// House bill.
    Hr,
    /// Senate bill.
    S,
    /// House joint resolution.
    Hjres,
    /// Senate joint resolution.
    Sjres,
    /// House concurrent resolution.
    Hconres,
    /// Senate concurrent resolution.
    Sconres,
    /// House simple resolution.
    Hres,
    /// Senate simple resolution.
    Sres,
}

impl BillType {
    /// Parse the Congress.gov type string, case-insensitively.
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.to_ascii_lowercase().as_str() {
            "hr" => Self::Hr,
            "s" => Self::S,
            "hjres" => Self::Hjres,
            "sjres" => Self::Sjres,
            "hconres" => Self::Hconres,
            "sconres" => Self::Sconres,
            "hres" => Self::Hres,
            "sres" => Self::Sres,
            _ => return None,
        })
    }

    /// Lower-case path segment used by the API.
    pub fn as_path(&self) -> &'static str {
        match self {
            Self::Hr => "hr",
            Self::S => "s",
            Self::Hjres => "hjres",
            Self::Sjres => "sjres",
            Self::Hconres => "hconres",
            Self::Sconres => "sconres",
            Self::Hres => "hres",
            Self::Sres => "sres",
        }
    }

    /// Conventional citation prefix (`H.R.`, `S.`, `H.J.Res.`, …).
    pub fn citation_prefix(&self) -> &'static str {
        match self {
            Self::Hr => "H.R.",
            Self::S => "S.",
            Self::Hjres => "H.J.Res.",
            Self::Sjres => "S.J.Res.",
            Self::Hconres => "H.Con.Res.",
            Self::Sconres => "S.Con.Res.",
            Self::Hres => "H.Res.",
            Self::Sres => "S.Res.",
        }
    }

    /// The chamber the measure originates in.
    pub fn origin_chamber(&self) -> Chamber {
        match self {
            Self::Hr | Self::Hjres | Self::Hconres | Self::Hres => Chamber::House,
            Self::S | Self::Sjres | Self::Sconres | Self::Sres => Chamber::Senate,
        }
    }
}

/// A US Congress bill: congress number + type + number. The US Congress
/// adapter's own id; records hold the jurisdiction-neutral
/// [`MeasureId`] (`MeasureId::from(bill_id)`, ADR-0023 §6).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct BillId {
    /// Congress number (119 for 2025–2026).
    pub congress: u16,
    /// Measure type.
    pub bill_type: BillType,
    /// Measure number within the congress and type.
    pub number: u32,
}

impl BillId {
    /// Construct.
    pub const fn new(congress: u16, bill_type: BillType, number: u32) -> Self {
        Self {
            congress,
            bill_type,
            number,
        }
    }

    /// `119/hr/1` — the API path tail.
    pub fn api_path(&self) -> String {
        format!(
            "{}/{}/{}",
            self.congress,
            self.bill_type.as_path(),
            self.number
        )
    }
}

impl fmt::Display for BillId {
    /// `H.R. 1 (119th)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} ({})",
            self.bill_type.citation_prefix(),
            self.number,
            ordinal(self.congress)
        )
    }
}

fn ordinal(n: u16) -> String {
    let suffix = match (n % 10, n % 100) {
        (1, 11) | (2, 12) | (3, 13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// A sponsor or cosponsor, as the official record lists them. Facts
/// only: ids, name, party, the place they represent. No
/// characterisation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Sponsor {
    /// The source's own ids for this person, by scheme (`bioguide` →
    /// `P000197`). Never a Daylight-invented id (ADR-0023 §4).
    pub person_ids: PersonIds,
    /// Name as the record states it.
    pub full_name: String,
    /// Party as the record states it (`D`, `R`, `Labour`, …).
    pub party: String,
    /// The division they represent (a US state for senators, a
    /// congressional district for representatives), when the record
    /// states one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<DivisionId>,
}

impl Sponsor {
    /// A US member of Congress: bioguide id, name, party, state and
    /// district (`None` for senators and at-large seats).
    pub fn us_congress(
        bioguide_id: &str,
        full_name: &str,
        party: &str,
        state: &str,
        district: Option<u8>,
    ) -> Self {
        Self {
            person_ids: PersonIds::from([(
                PERSON_SCHEME_BIOGUIDE.to_string(),
                bioguide_id.to_string(),
            )]),
            full_name: full_name.to_string(),
            party: party.to_string(),
            seat: (!state.trim().is_empty()).then(|| DivisionId::us_congressional(state, district)),
        }
    }

    /// The bioguide id, when the record carries one.
    pub fn bioguide_id(&self) -> Option<&str> {
        self.person_ids
            .get(PERSON_SCHEME_BIOGUIDE)
            .map(String::as_str)
    }
}

/// Classification of an official action. Derived from the action
/// text / code by [`crate::congress::classify_action`]; the verbatim
/// text is always kept alongside.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum ActionKind {
    Introduced,
    ReferredToCommittee,
    CommitteeHearing,
    CommitteeMarkup,
    ReportedByCommittee,
    AmendmentOffered,
    AmendmentAdopted,
    AmendmentRejected,
    PlacedOnCalendar,
    FloorVoteScheduled,
    PassedChamber,
    FailedChamber,
    PresentedToPresident,
    Signed,
    Vetoed,
    BecameLaw,
    /// Procedural or unclassified; never raises an alert.
    Other,
}

impl ActionKind {
    /// The jurisdiction-neutral stage kind (ADR-0023 §3).
    pub fn stage(&self) -> StageKind {
        match self {
            Self::Introduced => StageKind::Introduced,
            Self::ReferredToCommittee
            | Self::CommitteeHearing
            | Self::CommitteeMarkup
            | Self::ReportedByCommittee => StageKind::Committee,
            Self::AmendmentOffered | Self::AmendmentAdopted | Self::AmendmentRejected => {
                StageKind::Amended
            }
            Self::PassedChamber => StageKind::PassedBody,
            Self::FailedChamber => StageKind::FailedBody,
            Self::Signed | Self::BecameLaw => StageKind::Enacted,
            Self::Vetoed => StageKind::Vetoed,
            Self::PlacedOnCalendar
            | Self::FloorVoteScheduled
            | Self::PresentedToPresident
            | Self::Other => StageKind::Other,
        }
    }
}

/// One entry in the official action history.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct BillAction {
    /// Date of the action.
    pub date: NaiveDate,
    /// Classification.
    pub kind: ActionKind,
    /// Verbatim action text from the record.
    pub text: String,
    /// Committee named by the record, when any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub committee: Option<String>,
    /// Chamber or body, verbatim as the record states it (`House`,
    /// `Senate`, `Commons`), when it states one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chamber: Option<String>,
    /// Official action code when present (`H11100`, `Intro-H`, …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_code: Option<String>,
    /// Where this action can be checked.
    pub source_url: String,
}

/// The signed part of a [`BillVersion`]: everything except the text
/// itself (which the hash pins), the store ref and the signature.
/// Signed under [`contexts::CIVIC_BILL_VERSION`] by `publisher`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BillVersionRecord {
    /// Version label as the record states it (`Introduced in House`).
    pub label: String,
    /// Short version code when derivable (`ih`, `rh`, `eh`, `enr`, `pl`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Date the record gives for this version, when any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<UnixMillis>,
    /// Content hash of the text bytes, hex.
    pub text_hash: String,
    /// Official URL the text was fetched from.
    pub source_url: String,
    /// When the text was fetched.
    pub fetched_at: UnixMillis,
    /// The identity vouching that it fetched this text from `source_url`.
    pub publisher: IdentityId,
}

/// A fetched bill text version with its content hash.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BillVersion {
    /// Version label as the record states it (`Introduced in House`,
    /// `Engrossed in Senate`, `Enrolled Bill`).
    pub label: String,
    /// Short version code when derivable from the source URL
    /// (`ih`, `rh`, `eh`, `enr`, `pl`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Date the record gives for this version, when any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<UnixMillis>,
    /// Plain text of the version as fetched. Empty inside a
    /// [`crate::delivery::MeasureSnapshot`], where the text is stored
    /// apart and named by `content`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// Content hash of `text` bytes, hex. Computed at construction;
    /// verified by [`BillVersion::hash_matches`].
    pub text_hash: String,
    /// Official URL the text was fetched from.
    pub source_url: String,
    /// When the text was fetched.
    pub fetched_at: UnixMillis,
    /// Where the text bytes are stored (`daylight-storage`), once stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<ContentRef>,
    /// Identity that signed this version, once signed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher: Option<IdentityId>,
    /// Signature over [`BillVersion::record`] under
    /// [`contexts::CIVIC_BILL_VERSION`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<Signature>,
    /// The government's own signed PDF of this version, when the source
    /// signs one and it verified (`crate::official_pdf`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub official: Option<crate::official_pdf::OfficialCopy>,
}

impl BillVersion {
    /// Construct from fetched text; hashes the text.
    pub fn new(
        label: impl Into<String>,
        code: Option<String>,
        date: Option<UnixMillis>,
        text: impl Into<String>,
        source_url: impl Into<String>,
        fetched_at: UnixMillis,
    ) -> Self {
        let text = text.into();
        let text_hash = content_hash_hex(text.as_bytes());
        Self {
            label: label.into(),
            code,
            date,
            text,
            text_hash,
            source_url: source_url.into(),
            fetched_at,
            content: None,
            publisher: None,
            signature: None,
            official: None,
        }
    }

    /// Does the stored hash still match the stored text?
    pub fn hash_matches(&self) -> bool {
        self.text_hash == content_hash_hex(self.text.as_bytes())
    }

    /// The signable record for `publisher`.
    pub fn record(&self, publisher: IdentityId) -> BillVersionRecord {
        BillVersionRecord {
            label: self.label.clone(),
            code: self.code.clone(),
            date: self.date,
            text_hash: self.text_hash.clone(),
            source_url: self.source_url.clone(),
            fetched_at: self.fetched_at,
            publisher,
        }
    }

    /// Signing context for bill versions.
    pub fn context() -> SigningContext {
        SigningContext::new(contexts::CIVIC_BILL_VERSION).expect("constant context")
    }

    /// Sign this version with `keypair`, naming `publisher` (the identity
    /// the key derives to) as the signer.
    pub fn sign_with(
        &mut self,
        keypair: &daylight_identity::SigningKeypair,
        publisher: IdentityId,
    ) -> Result<(), SignError> {
        let signed = sign_record(keypair, &Self::context(), self.record(publisher))?;
        self.publisher = Some(publisher);
        self.signature = Some(signed.signature);
        Ok(())
    }

    /// Attach a signature produced elsewhere (for example by
    /// `daylight_identity::Identity::sign`) over exactly this version's
    /// record. Returns the verification error if it does not verify.
    pub fn attach_signature(
        &mut self,
        signed: SignedRecord<BillVersionRecord>,
    ) -> Result<(), VerifyError> {
        let publisher = signed.record.publisher;
        if signed.record != self.record(publisher) {
            return Err(VerifyError::Malformed(
                "signed record does not describe this version".into(),
            ));
        }
        verify_record(
            &signed,
            &Self::context(),
            ExpectedSigner::Identity(&publisher),
        )?;
        self.publisher = Some(publisher);
        self.signature = Some(signed.signature);
        Ok(())
    }

    /// Signature present *and* valid: the embedded key derives to
    /// `publisher` and verifies over the version record under the bill-
    /// version context.
    pub fn signature_valid(&self) -> bool {
        let (Some(publisher), Some(signature)) = (self.publisher, &self.signature) else {
            return false;
        };
        let signed = SignedRecord {
            record: self.record(publisher),
            signature: signature.clone(),
        };
        verify_record(
            &signed,
            &Self::context(),
            ExpectedSigner::Identity(&publisher),
        )
        .is_ok()
    }
}

/// An amendment as Congress.gov lists it for a bill.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct AmendmentRef {
    /// Congress number.
    pub congress: u16,
    /// `SAMDT` / `HAMDT`.
    pub amendment_type: String,
    /// Amendment number as the record states it.
    pub number: String,
    /// Stated purpose, when any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
    /// Description, when any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Date of the latest action on the amendment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_action_date: Option<NaiveDate>,
    /// Verbatim latest action text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_action_text: Option<String>,
    /// Public congress.gov page.
    pub source_url: String,
}

impl AmendmentRef {
    /// `S.Amdt. 2360` / `H.Amdt. 12`.
    pub fn citation(&self) -> String {
        let prefix = match self.amendment_type.to_ascii_uppercase().as_str() {
            "SAMDT" => "S.Amdt.",
            "HAMDT" => "H.Amdt.",
            other => return format!("{other} {}", self.number),
        };
        format!("{prefix} {}", self.number)
    }
}

/// Kinds of primary source a bill record links to.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum PrimarySourceKind {
    /// Congressional Research Service summary.
    CrsSummary,
    /// Congressional Budget Office cost estimate.
    CboEstimate,
    /// Committee report.
    CommitteeReport,
    /// Roll-call vote record.
    RollCallVote,
    /// Federal Election Commission filing.
    FecFiling,
    /// Lobbying Disclosure Act filing.
    LobbyingFiling,
    /// IRS Form 990 (used by the power-accountability ledger).
    Form990,
    /// Anything else, named in the title.
    Other,
}

/// A linked primary source. One URL, optionally one document hash.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct PrimarySource {
    /// What kind of document.
    pub kind: PrimarySourceKind,
    /// Title as the issuer names it.
    pub title: String,
    /// Where it lives.
    pub url: String,
    /// Content hash of the fetched document when it was captured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_hash: Option<String>,
}

/// One sentence of the plain-language breakdown. Every statement
/// carries exactly one source — the hostile reader can tap through.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Statement {
    /// The sentence.
    pub text: String,
    /// Where the statement can be checked. Required: a statement
    /// without a source is not a Daylight statement.
    pub source_url: String,
    /// Optional pin to the exact bill version / section the statement
    /// describes (`sec. 3(b)`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locator: Option<String>,
}

/// A signed, attributed plain-language breakdown of a bill version:
/// what it does, who benefits, what is buried in it. Signed under
/// [`contexts::CIVIC_BREAKDOWN`] by `author`.
///
/// This is an *impact analysis from a named perspective*, never a
/// verdict. Multiple breakdowns from different perspectives sit side
/// by side (symmetry on display). Under ADR-0015 the author is a
/// person and `authorship` is their signed no-generated-content
/// declaration; nothing in Daylight generates one (ADR-0021).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Breakdown {
    /// The measure.
    pub bill: MeasureId,
    /// Content hash (hex) of the [`BillVersion`] this breakdown describes.
    pub version_hash: String,
    /// The person who wrote and signed it.
    pub author: IdentityId,
    /// Named perspective (`"Budget hawks"`, `"Renters"`). Stated, not hidden.
    pub perspective: String,
    /// The breakdown, one sourced statement at a time.
    pub statements: Vec<Statement>,
    /// ADR-0015 declaration, signed into the record.
    pub authorship: AuthorshipDeclaration,
    /// When signed.
    pub signed_at: UnixMillis,
}

impl Breakdown {
    /// Signing context for breakdowns.
    pub fn context() -> SigningContext {
        SigningContext::new(contexts::CIVIC_BREAKDOWN).expect("constant context")
    }

    /// Hostile-reader check over every statement: characterising
    /// adjectives, conclusions, and statements without a source are
    /// returned as violations. An empty result is the publish bar.
    pub fn hostile_reader_violations(&self) -> Vec<crate::hostile_reader::Violation> {
        self.statements
            .iter()
            .flat_map(|s| crate::hostile_reader::check_statement(&s.text, !s.source_url.is_empty()))
            .collect()
    }
}

/// Verify a signed breakdown: signature under the breakdown context by
/// the key that derives to `author`, and an affirming ADR-0015
/// declaration.
pub fn verify_breakdown(signed: &SignedRecord<Breakdown>) -> Result<(), VerifyError> {
    verify_record(
        signed,
        &Breakdown::context(),
        ExpectedSigner::Identity(&signed.record.author),
    )?;
    if !signed.record.authorship.no_generated_content {
        return Err(VerifyError::Malformed(
            "breakdown does not affirm the no-generated-content policy".into(),
        ));
    }
    Ok(())
}

/// The full bill record as Daylight holds it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BillRecord {
    /// The measure, in any jurisdiction (ADR-0023).
    pub id: MeasureId,
    /// Official title.
    pub title: String,
    /// Sponsor, when the record names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sponsor: Option<Sponsor>,
    /// Cosponsors.
    #[serde(default)]
    pub cosponsors: Vec<Sponsor>,
    /// Policy area as the record states it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_area: Option<String>,
    /// Introduction date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub introduced_on: Option<NaiveDate>,
    /// Chronological, oldest first.
    #[serde(default)]
    pub actions: Vec<BillAction>,
    /// Chronological, oldest first.
    #[serde(default)]
    pub versions: Vec<BillVersion>,
    /// Amendments listed for the bill.
    #[serde(default)]
    pub amendments: Vec<AmendmentRef>,
    /// Linked primary sources.
    #[serde(default)]
    pub primary_sources: Vec<PrimarySource>,
    /// Signed breakdowns, any number of perspectives.
    #[serde(default)]
    pub breakdowns: Vec<SignedRecord<Breakdown>>,
    /// Official record URL.
    pub source_url: String,
    /// When the record was fetched.
    pub fetched_at: UnixMillis,
}

impl BillRecord {
    /// The newest version.
    pub fn latest_version(&self) -> Option<&BillVersion> {
        self.versions.last()
    }

    /// The newest action.
    pub fn latest_action(&self) -> Option<&BillAction> {
        self.actions.last()
    }

    /// Every sponsor and cosponsor, sponsor first.
    pub fn all_sponsors(&self) -> impl Iterator<Item = &Sponsor> {
        self.sponsor.iter().chain(self.cosponsors.iter())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::Signer;

    const TS: UnixMillis = 1_761_048_000_000;

    #[test]
    fn bill_id_display_and_path() {
        let id = BillId::new(119, BillType::Hr, 1);
        assert_eq!(id.to_string(), "H.R. 1 (119th)");
        assert_eq!(id.api_path(), "119/hr/1");
        assert_eq!(
            BillId::new(111, BillType::Sjres, 7).to_string(),
            "S.J.Res. 7 (111th)"
        );
        assert_eq!(BillId::new(122, BillType::S, 2).to_string(), "S. 2 (122nd)");
        assert_eq!(BillId::new(123, BillType::S, 2).to_string(), "S. 2 (123rd)");
    }

    #[test]
    fn bill_type_parses_either_case() {
        assert_eq!(BillType::parse("HR"), Some(BillType::Hr));
        assert_eq!(BillType::parse("hconres"), Some(BillType::Hconres));
        assert_eq!(BillType::parse("xyz"), None);
        assert_eq!(BillType::Sres.origin_chamber(), Chamber::Senate);
    }

    #[test]
    fn version_hash_tracks_text() {
        let mut v = BillVersion::new(
            "Introduced in House",
            Some("ih".into()),
            None,
            "SEC. 1.",
            "https://www.congress.gov/x",
            TS,
        );
        assert!(v.hash_matches());
        assert_eq!(v.text_hash.len(), 64);
        v.text.push_str(" (amended quietly)");
        assert!(
            !v.hash_matches(),
            "edited text must not match the recorded hash"
        );
    }

    #[test]
    fn version_signature_roundtrip_and_tamper() {
        let signer = Signer::new();
        let mut v = BillVersion::new(
            "Introduced in House",
            None,
            None,
            "text",
            "https://www.congress.gov/x",
            TS,
        );
        assert!(!v.signature_valid(), "unsigned version is not valid");
        v.sign_with(&signer.kp, signer.id).unwrap();
        assert!(v.signature_valid());
        v.source_url = "https://example.invalid/forged".into();
        assert!(!v.signature_valid(), "changing a signed field invalidates");
    }

    #[test]
    fn signature_by_another_key_is_rejected() {
        let a = Signer::new();
        let b = Signer::new();
        let mut v = BillVersion::new("x", None, None, "text", "https://www.congress.gov/x", TS);
        v.sign_with(&a.kp, a.id).unwrap();
        v.publisher = Some(b.id); // claim b signed it
        assert!(!v.signature_valid());

        let signed = b.sign(contexts::CIVIC_BILL_VERSION, v.record(a.id)); // b's key, a's id
        let mut w = BillVersion::new("x", None, None, "text", "https://www.congress.gov/x", TS);
        assert!(w.attach_signature(signed).is_err());
    }

    #[test]
    fn breakdown_verifies_and_hostile_reader_checks() {
        let author = Signer::new();
        let mut b = Breakdown {
            bill: BillId::new(119, BillType::Hr, 1).into(),
            version_hash: "abc".into(),
            author: author.id,
            perspective: "Renters".into(),
            statements: vec![Statement {
                text: "Section 3 raises the standard deduction to $15,750 for single filers."
                    .into(),
                source_url: "https://www.congress.gov/119/bills/hr1/BILLS-119hr1enr.htm".into(),
                locator: Some("sec. 3".into()),
            }],
            authorship: AuthorshipDeclaration::v1(),
            signed_at: TS,
        };
        let signed = author.sign(contexts::CIVIC_BREAKDOWN, b.clone());
        assert!(verify_breakdown(&signed).is_ok());
        assert!(b.hostile_reader_violations().is_empty());

        b.statements.push(Statement {
            text: "This is a generous handout to shady donors.".into(),
            source_url: String::new(),
            locator: None,
        });
        assert!(b.hostile_reader_violations().len() >= 2);

        let mut undeclared = signed.record.clone();
        undeclared.authorship.no_generated_content = false;
        let signed2 = author.sign(contexts::CIVIC_BREAKDOWN, undeclared);
        assert!(
            verify_breakdown(&signed2).is_err(),
            "ADR-0015 declaration is required"
        );

        let other = Signer::new();
        let forged = other.sign(contexts::CIVIC_BREAKDOWN, signed.record.clone());
        assert!(
            verify_breakdown(&forged).is_err(),
            "signer must be the author"
        );
    }
}
