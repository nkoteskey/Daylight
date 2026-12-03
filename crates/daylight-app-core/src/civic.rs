//! Civic layer views (ADR-0020): one bill rendered as receipts.
//!
//! [`AppCore::bill`] builds a [`daylight_civic::BillRecord`] for the
//! sample bill from public-record facts, stores its text versions
//! through `daylight-storage`, signs them and one district stance with
//! the local identity when one exists, runs the early-warning detector,
//! counts verified constituents, and computes the bill Daylight Score
//! over the five locked pillars (ADR-0021). The view says what is real
//! and what is placeholder; nothing in it is a verdict.
//!
//! Bills this device fetched from govinfo.gov are served first
//! ([`crate::civic_feed`], ADR-0025): their texts are checked against
//! their hashes on every load, and they carry no sample counts or
//! ledger. The sample bill (`119-hr-1`) is
//! still served on its own route.

use chrono::NaiveDate;
use daylight_civic::alerts::detect_alerts;
use daylight_civic::bill::{
    ActionKind, BillAction, BillId, BillRecord, BillType, BillVersion, Chamber, PrimarySource,
    PrimarySourceKind, Sponsor,
};
use daylight_civic::congress::bill_page_url;
use daylight_civic::constituent::{
    count_district, AttestationMethod, CountPolicy, DistrictAttestation, DistrictId, Position,
    Stance,
};
use daylight_civic::diff::diff_versions;
use daylight_civic::measure::MeasureId;
use daylight_civic::response::{ledger_rows, Commitment, PublicFigure, VotePosition, VoteRecord};
use daylight_civic::score::{compute_bill_score, pillar_facts, BillScoreInputs};
use daylight_civic::{date_of, millis_of_date};
use daylight_protocol::{SignedRecord, UnixMillis};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::error::{CoreError, Result};
use crate::wire::{PillarFact, Score};
use crate::AppCore;

/// The sample bill's old route id, still accepted (ADR-0023 §6).
pub const SAMPLE_BILL_ID: &str = "119-hr-1";

/// The sample bill's route (`MeasureId::route`), served beside any
/// fetched measures (S-51).
pub const SAMPLE_MEASURE_ROUTE: &str = "ocd-division%2Fcountry%3Aus/us-congress/119/HR%201";

/// Sponsor line facts.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SponsorView {
    /// Name as the record states it.
    pub name: String,
    /// Party as the record states it.
    pub party: String,
    /// The place they represent (`TX-19` for a US House seat, else the
    /// division id), when the record states one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<String>,
    /// The source's own ids, by scheme (`bioguide` → `A000375`).
    pub person_ids: BTreeMap<String, String>,
}

/// One text version.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionView {
    /// Label as the record states it.
    pub label: String,
    /// Version code, when derivable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// `YYYY-MM-DD`, when the record gives one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// Content hash, hex.
    pub text_hash: String,
    /// Official URL.
    pub source_url: String,
    /// Stored through daylight-storage.
    pub stored: bool,
    /// Carries a valid publisher signature.
    pub signed: bool,
    /// Lines added vs the previous version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines_added: Option<usize>,
    /// Lines removed vs the previous version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines_removed: Option<usize>,
    /// Hunks vs the previous version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hunks: Option<usize>,
    /// Who signed the government's own copy, verbatim from its
    /// certificate (`U.S. Government Publishing Office`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub official_signer: Option<String>,
    /// The date the government signed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub official_signed_on: Option<String>,
    /// The signed PDF's official URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub official_pdf_url: Option<String>,
}

/// One change region between a version and the version before it,
/// verbatim.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HunkView {
    /// 1-based line in the earlier version where the region starts.
    pub old_start: usize,
    /// 1-based line in this version where the region starts.
    pub new_start: usize,
    /// Lines of the earlier version that this version drops, verbatim.
    pub removed: Vec<String>,
    /// Lines this version adds, verbatim.
    pub added: Vec<String>,
    /// The section heading this change falls under in this version
    /// (the nearest `SEC.` or `TITLE` line at or above it), verbatim, so
    /// a reader can see where in a long bill a change sits. `None` when
    /// the text has no such heading above the change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
}

/// What changed between one text version and the version before it:
/// every removed and added line, verbatim, with both content hashes so
/// the diff can be checked against the stored texts. Loaded on demand by
/// [`AppCore::bill_version_diff`]; [`VersionView`] carries only the
/// counts, so a long bill does not weigh down every page load.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionDiffView {
    /// Label of the earlier version.
    pub from_label: String,
    /// Content hash of the earlier version's text, hex.
    pub from_hash: String,
    /// Label of this version.
    pub to_label: String,
    /// Content hash of this version's text, hex.
    pub to_hash: String,
    /// Lines added.
    pub lines_added: usize,
    /// Lines removed.
    pub lines_removed: usize,
    /// Change regions in text order.
    pub hunks: Vec<HunkView>,
}

/// One official action, verbatim.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionView {
    /// `YYYY-MM-DD`.
    pub date: String,
    /// Classification, snake_case.
    pub kind: String,
    /// Verbatim text.
    pub text: String,
    /// Committee, when named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub committee: Option<String>,
    /// Where to check.
    pub source_url: String,
}

/// One early-warning alert.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertView {
    /// Kind, snake_case.
    pub kind: String,
    /// What happened, as the page shows it: the official action text
    /// verbatim, without the bill citation and date the page already
    /// shows beside it (the full alert headline keeps both, for a
    /// notification read on its own).
    pub headline: String,
    /// `YYYY-MM-DD`.
    pub occurred_on: String,
    /// Where to check.
    pub source_url: String,
    /// Pressure still matters.
    pub early: bool,
}

/// One district count. Numbers only.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CountView {
    /// `TX-19`.
    pub district: String,
    /// Receipt headline.
    pub headline: String,
    /// Verified supporters.
    pub support: u32,
    /// Verified opponents.
    pub oppose: u32,
    /// Supporters pledged to vote on it.
    pub pledged_support: u32,
    /// Opponents pledged to vote on it.
    pub pledged_oppose: u32,
    /// Support plus oppose.
    pub verified_total: u32,
    /// Stances not counted.
    pub rejected_total: u32,
    /// `identity` when this install signed a stance, else `none`.
    pub signing_path: String,
}

/// A recorded vote beside a commitment.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoteView {
    /// `yea` | `nay` | `present` | `not_voting`.
    pub position: String,
    /// `YYYY-MM-DD`.
    pub voted_on: String,
    /// Verbatim question.
    pub question: String,
    /// Roll call URL.
    pub roll_call_url: String,
}

/// One row of the response ledger.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerRowView {
    /// Who said it.
    pub who: String,
    /// Verbatim.
    pub text: String,
    /// `YYYY-MM-DD`.
    pub made_on: String,
    /// Where it was said.
    pub source_url: String,
    /// The vote, when one exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vote: Option<VoteView>,
    /// Whether the vote matched the stated position; absent when
    /// there is nothing to compare.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matched: Option<bool>,
}

/// A linked primary source.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrimarySourceView {
    /// Kind, snake_case.
    pub kind: String,
    /// Title.
    pub title: String,
    /// URL.
    pub url: String,
}

/// A bill as receipts.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BillView {
    /// Route (`MeasureId::route`), e.g. [`SAMPLE_MEASURE_ROUTE`].
    pub id: String,
    /// The Open Civic Data division the measure belongs to.
    pub division: String,
    /// `H.R. 1 (119th)`.
    pub citation: String,
    /// Official title.
    pub title: String,
    /// Sponsor, when the record names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sponsor: Option<SponsorView>,
    /// Policy area.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_area: Option<String>,
    /// Official record URL.
    pub source_url: String,
    /// The five pillars.
    pub score: Score,
    /// Copy under each link.
    pub facts: Vec<PillarFact>,
    /// Text versions, oldest first.
    pub versions: Vec<VersionView>,
    /// Official actions, oldest first.
    pub actions: Vec<ActionView>,
    /// Early-warning alerts, oldest first.
    pub alerts: Vec<AlertView>,
    /// District counts.
    pub counts: Vec<CountView>,
    /// Said beside voted.
    pub ledger: Vec<LedgerRowView>,
    /// Linked primary sources.
    pub primary_sources: Vec<PrimarySourceView>,
    /// What is real and what is placeholder.
    pub notes: Vec<String>,
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).expect("valid date")
}

fn action(
    date: NaiveDate,
    kind: ActionKind,
    text: &str,
    committee: Option<&str>,
    chamber: Chamber,
    source_url: String,
) -> BillAction {
    BillAction {
        date,
        kind,
        text: text.into(),
        committee: committee.map(Into::into),
        chamber: Some(chamber.label().to_string()),
        action_code: None,
        source_url,
    }
}

/// Parse a reader route: a [`MeasureId::route`] tail, or the old US
/// route id (`119-hr-1`).
pub fn parse_measure_route(id: &str) -> Option<MeasureId> {
    MeasureId::from_route(id)
        .ok()
        .or_else(|| parse_bill_route(id).map(MeasureId::from))
}

/// Parse an old US route id (`119-hr-1`).
pub fn parse_bill_route(id: &str) -> Option<BillId> {
    let mut parts = id.split('-');
    let congress = parts.next()?.parse().ok()?;
    let bill_type = BillType::parse(parts.next()?)?;
    let number = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(BillId::new(congress, bill_type, number))
}

/// H.R. 1 (119th) from public-record facts; version texts are
/// placeholders until the congress.gov text is fetched.
fn sample_record(now: UnixMillis) -> BillRecord {
    let id = BillId::new(119, BillType::Hr, 1);
    let page = bill_page_url(&id);
    let all_actions = format!("{page}/all-actions");
    let placeholder = "[placeholder text — run `daylight bill fetch 119 hr 1 --with-text` to pin the congress.gov text]\n";
    BillRecord {
        id: id.into(),
        title: "One Big Beautiful Bill Act".into(),
        sponsor: Some(Sponsor::us_congress("A000375", "Rep. Arrington, Jodey C. [R-TX-19]", "R", "TX", Some(19))),
        cosponsors: vec![],
        policy_area: Some("Economics and Public Finance".into()),
        introduced_on: Some(d(2025, 5, 20)),
        actions: vec![
            action(d(2025, 5, 20), ActionKind::Introduced, "Introduced in House", None, Chamber::House, all_actions.clone()),
            action(d(2025, 5, 20), ActionKind::ReportedByCommittee, "Reported by the Committee on Budget. H. Rept. 119-106.", Some("House Committee on the Budget"), Chamber::House, all_actions.clone()),
            action(d(2025, 5, 22), ActionKind::PassedChamber, "On passage Passed by the Yeas and Nays: 215 - 214, 1 Present (Roll no. 145).", None, Chamber::House, "https://clerk.house.gov/evs/2025/roll145.xml".into()),
            action(d(2025, 7, 1), ActionKind::PassedChamber, "Passed Senate with an amendment by Yea-Nay Vote. 51 - 50. Record Vote Number: 376.", None, Chamber::Senate, "https://www.senate.gov/legislative/LIS/roll_call_votes/vote1191/vote_119_1_00376.htm".into()),
            action(d(2025, 7, 3), ActionKind::PassedChamber, "On motion that the House agree to the Senate amendment Agreed to by recorded vote: 218 - 214 (Roll no. 190).", None, Chamber::House, "https://clerk.house.gov/evs/2025/roll190.xml".into()),
            action(d(2025, 7, 3), ActionKind::PresentedToPresident, "Presented to President.", None, Chamber::House, all_actions.clone()),
            action(d(2025, 7, 4), ActionKind::Signed, "Signed by President.", None, Chamber::House, all_actions.clone()),
            action(d(2025, 7, 4), ActionKind::BecameLaw, "Became Public Law No: 119-21.", None, Chamber::House, all_actions),
        ],
        versions: vec![
            BillVersion::new(
                "Reported in House",
                Some("rh".into()),
                Some(millis_of_date(d(2025, 5, 20))),
                format!("{placeholder}SEC. 1. SHORT TITLE.\n"),
                "https://www.congress.gov/119/bills/hr1/BILLS-119hr1rh.htm",
                now,
            ),
            BillVersion::new(
                "Engrossed in House",
                Some("eh".into()),
                Some(millis_of_date(d(2025, 5, 22))),
                format!("{placeholder}SEC. 1. SHORT TITLE.\nSEC. 2. TABLE OF CONTENTS.\n"),
                "https://www.congress.gov/119/bills/hr1/BILLS-119hr1eh.htm",
                now,
            ),
        ],
        amendments: vec![],
        primary_sources: vec![
            PrimarySource { kind: PrimarySourceKind::CommitteeReport, title: "H. Rept. 119-106".into(), url: "https://www.congress.gov/congressional-report/119th-congress/house-report/106".into(), document_hash: None },
            PrimarySource { kind: PrimarySourceKind::RollCallVote, title: "House Roll Call 145 (On Passage)".into(), url: "https://clerk.house.gov/evs/2025/roll145.xml".into(), document_hash: None },
            PrimarySource { kind: PrimarySourceKind::RollCallVote, title: "House Roll Call 190 (Agree to Senate Amendment)".into(), url: "https://clerk.house.gov/evs/2025/roll190.xml".into(), document_hash: None },
        ],
        breakdowns: vec![],
        source_url: page,
        fetched_at: now,
    }
}

/// Fictional member for the ledger demo: no real person is shown saying
/// words they did not say.
fn sample_ledger(bill: MeasureId, now: UnixMillis) -> Vec<LedgerRowView> {
    let who = PublicFigure {
        bioguide_id: Some("Z000000".into()),
        name: "Rep. Sample Member [SAMPLE-ZZ-00]".into(),
        office: Some("sample record".into()),
    };
    let commitment = Commitment::new(
        who,
        "I will vote no on H.R. 1 in its current form.",
        d(2025, 5, 1),
        "https://example.invalid/sample-transcript",
        Some(bill.clone()),
        Some(Position::Oppose),
        now,
    );
    let votes = vec![VoteRecord {
        bill,
        bioguide_id: "Z000000".into(),
        position: VotePosition::Yea,
        voted_on: d(2025, 7, 3),
        question: "On Motion to Concur in the Senate Amendment".into(),
        roll_call_url: "https://example.invalid/sample-roll-call".into(),
    }];
    ledger_rows(&[commitment], &votes)
        .into_iter()
        .map(|r| LedgerRowView {
            who: r.commitment.who.name,
            text: r.commitment.text,
            made_on: r.commitment.made_on.to_string(),
            source_url: r.commitment.source_url,
            vote: r.vote.map(|v| VoteView {
                position: match v.position {
                    VotePosition::Yea => "yea",
                    VotePosition::Nay => "nay",
                    VotePosition::Present => "present",
                    VotePosition::NotVoting => "not_voting",
                }
                .into(),
                voted_on: v.voted_on.to_string(),
                question: v.question,
                roll_call_url: v.roll_call_url,
            }),
            matched: r.matched,
        })
        .collect()
}

pub(crate) fn snake(debug: &str) -> String {
    let mut out = String::with_capacity(debug.len() + 4);
    for (i, c) in debug.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

impl AppCore {
    /// A bill this device fetched (ADR-0025), by route or old bill id.
    async fn fetched_measure(
        &self,
        id: &str,
    ) -> Result<Option<(BillRecord, crate::civic_feed::HeldMeasure)>> {
        let Some(measure) = parse_measure_route(id) else {
            return Ok(None);
        };
        self.held_measure(&measure.route()).await
    }

    /// A bill as receipts (civic layer): one fetched from govinfo.gov,
    /// else the sample on [`SAMPLE_MEASURE_ROUTE`].
    pub async fn bill(&self, id: String) -> Result<BillView> {
        let now = self.now();
        if let Some((record, held)) = self.fetched_measure(&id).await? {
            let signed = record.versions.iter().all(|v| v.signature_valid());
            let notes = vec![
                format!(
                    "Copied from govinfo.gov by this device on {}. Each text was checked against its hash.",
                    date_of(held.fetched_at)
                ),
                if signed {
                    "Each text is signed by this install's identity as fetched from its URL.".to_string()
                } else {
                    "No identity on this install: texts are stored but unsigned.".to_string()
                },
                "No verified constituent counts or public-figure ledger are held for this bill yet.".to_string(),
            ];
            return Ok(build_view(&record, vec![], vec![], notes));
        }
        let mut record = held_record(&id, now)?;
        let mut notes = vec![
            "Bill metadata, actions and links are public record (congress.gov, clerk.house.gov, senate.gov).".to_string(),
            "Version texts are placeholders until the congress.gov text is fetched; hashes are over the placeholder.".to_string(),
            "The ledger row uses a fictional member so no real person is shown saying words they did not say.".to_string(),
        ];

        // Store every version's text through daylight-storage (ADR-0005)
        // and sign it with the local identity when one exists.
        let store = self.store();
        for v in &mut record.versions {
            v.content = Some(store.put(v.text.as_bytes()).await?);
        }
        let identity = self.identity_id().await;
        if let Some(me) = identity {
            for v in &mut record.versions {
                let rec = v.record(me);
                let signed = self
                    .with_identity(|i| Ok(i.sign(&BillVersion::context(), rec)?))
                    .await?;
                v.attach_signature(signed)?;
            }
        } else {
            notes.push("No identity on this install: versions are stored but unsigned.".into());
        }

        // One verified stance: this install's identity, self-attested for
        // the sponsor's district, counted through the same verifier as
        // any other. Without an identity the count is 0 and says so.
        let district = DistrictId::new("TX", Some(19));
        let (stances, attestations, trusted, signing_path): (
            Vec<SignedRecord<Stance>>,
            Vec<SignedRecord<DistrictAttestation>>,
            Vec<_>,
            &str,
        ) = match identity {
            Some(me) => {
                let district_c = district.clone();
                let bill_c = record.id.clone();
                let (att, st) = self
                    .with_identity(|i| {
                        let att = i.sign(
                            &DistrictAttestation::context(),
                            DistrictAttestation {
                                subject: me,
                                district: district_c.clone(),
                                issuer: me,
                                method: AttestationMethod::Other {
                                    description: "self-attested sample (this install's identity)"
                                        .into(),
                                },
                                issued_at: now,
                                expires_at: now + 30 * 86_400_000,
                            },
                        )?;
                        let st = i.sign(
                            &Stance::context(),
                            Stance {
                                bill: bill_c,
                                subject: me,
                                district: district_c,
                                position: Position::Support,
                                pledged: true,
                                signed_at: now,
                            },
                        )?;
                        Ok((att, st))
                    })
                    .await?;
                (vec![st], vec![att], vec![me], "identity")
            }
            None => {
                notes.push("No identity on this install: no stance could be signed, so the verified count is 0.".into());
                (vec![], vec![], vec![], "none")
            }
        };
        let policy = CountPolicy {
            trusted_issuers: trusted,
            now,
        };
        let count = count_district(
            record.id.clone(),
            &district,
            &stances,
            &attestations,
            &policy,
        );
        let counts = vec![CountView {
            district: count.district.to_string(),
            headline: count.headline(),
            support: count.support,
            oppose: count.oppose,
            pledged_support: count.pledged_support,
            pledged_oppose: count.pledged_oppose,
            verified_total: count.verified_total(),
            rejected_total: count.rejected.total(),
            signing_path: signing_path.into(),
        }];

        let ledger = sample_ledger(record.id.clone(), now);
        Ok(build_view(&record, counts, ledger, notes))
    }

    /// What changed between text version `index` of a bill and the
    /// version before it, every line verbatim. `index` is the position
    /// in [`BillView::versions`]; version 0 has nothing before it. Both
    /// texts must still match their hashes, so the diff is of the texts
    /// the hashes name. Same limit as [`AppCore::bill`]: only the sample
    /// bill is held until fetched records are ingested (S-51).
    pub async fn bill_version_diff(&self, id: String, index: usize) -> Result<VersionDiffView> {
        let record = match self.fetched_measure(&id).await? {
            Some((record, _)) => record,
            None => held_record(&id, self.now())?,
        };
        let to = record.versions.get(index).ok_or_else(|| {
            CoreError::NotFound(format!(
                "{id} has {} text versions; there is no version {index}",
                record.versions.len()
            ))
        })?;
        let from = index
            .checked_sub(1)
            .and_then(|j| record.versions.get(j))
            .ok_or_else(|| {
                CoreError::Invalid(format!(
                    "version {index} of {id} is the first; there is no earlier text to compare"
                ))
            })?;
        if !from.hash_matches() || !to.hash_matches() {
            return Err(CoreError::Invalid(format!(
                "a text of {id} no longer matches its hash; no diff is shown"
            )));
        }
        let diff = diff_versions(from, to);
        Ok(VersionDiffView {
            from_label: from.label.clone(),
            from_hash: diff.from_hash,
            to_label: to.label.clone(),
            to_hash: diff.to_hash,
            lines_added: diff.lines_added,
            lines_removed: diff.lines_removed,
            hunks: diff
                .hunks
                .into_iter()
                .map(|h| HunkView {
                    section: section_at(&to.text, h.new_start)
                        .or_else(|| section_at(&from.text, h.old_start)),
                    old_start: h.old_start,
                    new_start: h.new_start,
                    removed: h.removed,
                    added: h.added,
                })
                .collect(),
        })
    }
}

/// The bill page for a record: Score, facts, versions with their diffs,
/// actions and the alerts the record's history holds. `counts`, `ledger`
/// and `notes` come from the caller (the sample has sample ones).
fn build_view(
    record: &BillRecord,
    counts: Vec<CountView>,
    ledger: Vec<LedgerRowView>,
    notes: Vec<String>,
) -> BillView {
    let inputs = BillScoreInputs {
        record,
        funding_links: &[],
    };
    let score = compute_bill_score(&inputs);
    let facts = pillar_facts(&inputs)
        .into_iter()
        .map(|f| PillarFact {
            pillar: f.pillar.to_string(),
            fact: f.fact,
            details: if f.details.is_empty() {
                None
            } else {
                Some(f.details)
            },
        })
        .collect();

    let versions = record
        .versions
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let diff = i
                .checked_sub(1)
                .map(|j| diff_versions(&record.versions[j], v));
            VersionView {
                label: v.label.clone(),
                code: v.code.clone(),
                date: v.date.map(date_of),
                text_hash: v.text_hash.clone(),
                source_url: v.source_url.clone(),
                stored: v.content.is_some(),
                signed: v.signature_valid(),
                lines_added: diff.as_ref().map(|d| d.lines_added),
                lines_removed: diff.as_ref().map(|d| d.lines_removed),
                hunks: diff.as_ref().map(|d| d.hunks.len()),
                official_signer: v.official.as_ref().map(|o| o.signature.signer.clone()),
                official_signed_on: v
                    .official
                    .as_ref()
                    .and_then(|o| o.signature.signed_at)
                    .map(date_of),
                official_pdf_url: v.official.as_ref().map(|o| o.pdf_url.clone()),
            }
        })
        .collect();

    let actions = record
        .actions
        .iter()
        .map(|a| ActionView {
            date: a.date.to_string(),
            kind: snake(&format!("{:?}", a.kind)),
            text: a.text.clone(),
            committee: a.committee.clone(),
            source_url: a.source_url.clone(),
        })
        .collect();

    let alerts = detect_alerts(None, record)
        .into_iter()
        .map(|a| AlertView {
            kind: snake(&format!("{:?}", a.kind)),
            headline: page_line(&a, record),
            occurred_on: a.occurred_on.to_string(),
            source_url: a.source_url,
            early: a.kind.is_early(),
        })
        .collect();

    BillView {
        id: record.id.route(),
        division: record.id.division.to_string(),
        citation: record.id.to_string(),
        title: record.title.clone(),
        sponsor: record.sponsor.as_ref().map(|s| SponsorView {
            name: s.full_name.clone(),
            party: s.party.clone(),
            seat: s.seat.clone().map(|d| DistrictId(d).to_string()),
            person_ids: s.person_ids.clone(),
        }),
        policy_area: record.policy_area.clone(),
        source_url: record.source_url.clone(),
        score: Score {
            capture: score.capture,
            storage: score.storage,
            identity: score.identity,
            edits: score.edits,
            citations: score.citations,
        },
        facts,
        versions,
        actions,
        alerts,
        counts,
        ledger,
        primary_sources: record
            .primary_sources
            .iter()
            .map(|p| PrimarySourceView {
                kind: snake(&format!("{:?}", p.kind)),
                title: p.title.clone(),
                url: p.url.clone(),
            })
            .collect(),
        notes,
    }
}

/// An alert as the bill page shows it: the record's own words, without
/// the citation prefix and bracketed date of the standalone headline,
/// which the page already shows beside the line. A new text version
/// reads as its label and the size of the change in words.
pub(crate) fn page_line(alert: &daylight_civic::alerts::Alert, record: &BillRecord) -> String {
    if let Some(d) = &alert.diff {
        let label = record
            .versions
            .iter()
            .find(|v| v.text_hash == d.to_hash)
            .map(|v| v.label.as_str())
            .unwrap_or("new text");
        let lines = |n: usize| if n == 1 { "line" } else { "lines" };
        return format!(
            "New text: \u{201c}{label}\u{201d}. {} {} added, {} removed.",
            d.lines_added,
            lines(d.lines_added),
            d.lines_removed
        );
    }
    if alert.kind == daylight_civic::alerts::AlertKind::TextChanged {
        if let Some(v) = record
            .versions
            .iter()
            .find(|v| v.source_url == alert.source_url)
        {
            return format!("First text: \u{201c}{}\u{201d}.", v.label);
        }
    }
    let h = alert.headline.as_str();
    let prefix = format!("{}: ", alert.bill);
    let h = h.strip_prefix(prefix.as_str()).unwrap_or(h);
    let date = format!(" [{}]", alert.occurred_on);
    h.strip_suffix(date.as_str()).unwrap_or(h).to_string()
}

/// The nearest section heading at or above 1-based `line` in `text`.
fn section_at(text: &str, line: usize) -> Option<String> {
    text.lines()
        .take(line.max(1))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(str::trim)
        .find(|l| l.starts_with("SEC. ") || l.starts_with("TITLE ") || l.starts_with("Subtitle "))
        .map(str::to_string)
}

/// The sample bill for a route id, when the route is the sample's.
/// Fetched measures are served from [`AppCore::held_measure`] first.
fn held_record(id: &str, now: UnixMillis) -> Result<BillRecord> {
    let measure = parse_measure_route(id).ok_or_else(|| {
        CoreError::Invalid(format!(
            "{id:?} is not a measure route like {SAMPLE_MEASURE_ROUTE} or a bill id like 119-hr-1"
        ))
    })?;
    let sample = sample_record(now);
    if measure != sample.id {
        return Err(CoreError::Invalid(format!(
            "{measure} is not held on this device"
        )));
    }
    Ok(sample)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_ids_parse() {
        assert_eq!(
            parse_bill_route("119-hr-1"),
            Some(BillId::new(119, BillType::Hr, 1))
        );
        assert_eq!(
            parse_bill_route("118-sjres-7"),
            Some(BillId::new(118, BillType::Sjres, 7))
        );
        assert!(parse_bill_route("hr-1").is_none());
        assert!(parse_bill_route("119-hr-1-extra").is_none());
    }

    #[test]
    fn measure_routes_parse_and_old_ids_map() {
        let sample = MeasureId::from(BillId::new(119, BillType::Hr, 1));
        assert_eq!(sample.route(), SAMPLE_MEASURE_ROUTE);
        assert_eq!(
            parse_measure_route(SAMPLE_MEASURE_ROUTE),
            Some(sample.clone())
        );
        assert_eq!(parse_measure_route(SAMPLE_BILL_ID), Some(sample));
        let council = "ocd-division%2Fcountry%3Aus%2Fstate%3Aca%2Fplace%3Aoakland/oakland-city-council/2026/26-0117";
        let m = parse_measure_route(council).unwrap();
        assert_eq!(m.local_id, "26-0117");
        assert!(held_record(council, 0).is_err(), "only the sample is held");
        assert!(parse_measure_route("not a route").is_none());
    }

    #[test]
    fn snake_case_kinds() {
        assert_eq!(snake("ReferredToCommittee"), "referred_to_committee");
        assert_eq!(snake("BecameLaw"), "became_law");
    }
}
