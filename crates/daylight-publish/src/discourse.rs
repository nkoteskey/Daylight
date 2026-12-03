//! Challenges, responses, forecasts, resolutions and content claims:
//! filed, stored, verified — never judged.
//!
//! Each `file_*` / `make_*` / `respond` / `resolve_*` function signs the
//! protocol record under its own context (ADR-0004), stores the
//! canonical bytes through the [`ContentStore`] (ADR-0005) and returns
//! the signed record with its [`ContentRef`]. Each `verify_*` function
//! fetches a record by ref and checks, in order:
//!
//! 1. the bytes hash to the ref;
//! 2. the signature over the JSON **as received**, bound to the record's
//!    named signer ([`crate::signed::parse_any`]);
//! 3. the signer binding the record type demands —
//!    a [`Response`] is by an identity on the challenged publication's
//!    byline; a [`ForecastResolution`] is by the forecast's named
//!    resolver, or its author when none was named;
//! 4. every referenced record resolves by hash and verifies in turn;
//! 5. for [`Disposition::Accepted`], the named correction is a
//!    publication whose edit chain contains the challenged version and
//!    carries a `correction` or `retraction` on the way (so "I accepted"
//!    cannot point at an unrelated or cosmetic edit).
//!
//! What a valid record means is left to the reader: a challenge is an
//! objection with citations, a response is what the author did about
//! it, and a resolution is an outcome recorded by the person the
//! forecaster named in advance, and a content claim (ADR-0016) is an
//! attributed statement about media anywhere on the web. Clients count
//! and link these (`PRODUCT_PLAN.md` §1.2); nothing here produces a
//! verdict, and nothing here touches the Score (ADR-0007).

use daylight_identity::Identity;
use daylight_protocol::{
    contexts, AgentId, AssetAttestation, Challenge, Citation, ClaimAssertion, ClaimEvidence,
    ContentClaim, ContentFingerprint, ContentRef, Disposition, EditReason, Forecast,
    ForecastResolution, IdentityId, IdentityKind, Outcome, ResolutionSource, Response,
    SignedRecord, SigningContext, UnixMillis, WitnessReceipt, ASSET_ATTESTATION_VERSION,
    CHALLENGE_VERSION, CONTENT_CLAIM_VERSION, FORECAST_RESOLUTION_VERSION, FORECAST_VERSION,
    RESPONSE_VERSION, WITNESS_RECEIPT_VERSION,
};
use daylight_storage::{fetch_verified, ContentStore};
use serde_json::Value;

use crate::signed::{canonical, parse_any, AnyRecord};
use crate::{fetch, history, Fetched, PublishError, Result};

/// A discourse record as stored: the signed record, the JSON it was
/// verified from, and where it is.
#[derive(Debug, Clone)]
pub struct Stored<T> {
    /// The signed record.
    pub record: SignedRecord<T>,
    /// The JSON as stored; verify against this, never a re-serialization.
    pub raw: Value,
    /// Hash and address.
    pub content: ContentRef,
}

fn ctx(s: &str) -> SigningContext {
    SigningContext::new(s).expect("built-in contexts are valid")
}

async fn sign_and_store<S, T>(
    store: &S,
    signer: &Identity,
    context: &str,
    record: T,
) -> Result<Stored<T>>
where
    S: ContentStore + ?Sized,
    T: serde::Serialize,
{
    let signed = signer.sign(&ctx(context), record)?;
    let (bytes, hash) = canonical(&signed)?;
    let content = store.put(&bytes).await?;
    debug_assert_eq!(content.hash, hash);
    let raw = serde_json::from_slice(&bytes).map_err(|e| PublishError::Malformed(e.to_string()))?;
    Ok(Stored {
        record: signed,
        raw,
        content,
    })
}

// ---------------------------------------------------------------------------
// Challenge
// ---------------------------------------------------------------------------

/// What a challenger objects to.
#[derive(Debug, Clone)]
pub struct ChallengeInput {
    /// The exact signed publication version challenged.
    pub publication: ContentRef,
    /// Index into that version's `citations`, when objecting to a cited
    /// claim.
    pub claim_index: Option<u32>,
    /// The passage objected to, quoted verbatim.
    pub quote: String,
    /// The objection.
    pub basis: String,
    /// Evidence. Valid when empty; displayed as uncited.
    pub citations: Vec<Citation>,
    /// When filed.
    pub filed_at: UnixMillis,
}

/// File a challenge. The challenged publication must resolve and verify;
/// `claim_index`, if given, must be in range; the challenger may be any
/// identity kind except `Source`.
pub async fn file_challenge<S: ContentStore + ?Sized>(
    store: &S,
    challenger: &Identity,
    input: ChallengeInput,
) -> Result<Stored<Challenge>> {
    if challenger.document().record.kind == IdentityKind::Source {
        return Err(PublishError::Invalid(
            "a source identity cannot file challenges".into(),
        ));
    }
    if input.quote.trim().is_empty() {
        return Err(PublishError::Invalid("quote is required".into()));
    }
    if input.basis.trim().is_empty() {
        return Err(PublishError::Invalid("basis is required".into()));
    }
    let target = fetch(store, &input.publication).await?;
    if let Some(i) = input.claim_index {
        if (i as usize) >= target.record.record.citations.len() {
            return Err(PublishError::Invalid(format!(
                "claim_index {i} is out of range for a publication with {} citations",
                target.record.record.citations.len()
            )));
        }
    }
    let record = Challenge {
        v: CHALLENGE_VERSION,
        challenger: challenger.id(),
        publication: input.publication,
        claim_index: input.claim_index,
        quote: input.quote,
        basis: input.basis,
        citations: input.citations,
        filed_at: input.filed_at,
    };
    sign_and_store(store, challenger, contexts::CHALLENGE, record).await
}

/// Fetch and verify a challenge (checks 1–4 in the module docs).
pub async fn verify_challenge<S: ContentStore + ?Sized>(
    store: &S,
    r: &ContentRef,
) -> Result<Stored<Challenge>> {
    let bytes = fetch_verified(store, r).await?;
    let parsed = parse_any(&bytes)?;
    let record = match parsed.record {
        AnyRecord::Challenge(c) => c,
        other => return Err(wrong_kind("challenge", other)),
    };
    let target = fetch(store, &record.record.publication).await?;
    if let Some(i) = record.record.claim_index {
        if (i as usize) >= target.record.record.citations.len() {
            return Err(PublishError::Rejected(
                "challenge claim_index is out of range".into(),
            ));
        }
    }
    Ok(Stored {
        record,
        raw: parsed.raw,
        content: r.clone(),
    })
}

// ---------------------------------------------------------------------------
// Response
// ---------------------------------------------------------------------------

/// An author's answer to a challenge.
#[derive(Debug, Clone)]
pub struct ResponseInput {
    /// The challenge answered.
    pub challenge: ContentRef,
    /// What the author did.
    pub disposition: Disposition,
    /// When.
    pub responded_at: UnixMillis,
}

/// Respond to a challenge. The responder must be on the challenged
/// publication's byline; an accepted disposition must name a correction
/// that continues the challenged version (see the module docs).
pub async fn respond<S: ContentStore + ?Sized>(
    store: &S,
    author: &Identity,
    input: ResponseInput,
) -> Result<Stored<Response>> {
    let challenge = verify_challenge(store, &input.challenge).await?;
    let publication = challenge.record.record.publication.clone();
    let target = fetch(store, &publication).await?;
    if !target.record.record.byline.contains(&author.id()) {
        return Err(PublishError::Invalid(
            "only an identity on the challenged publication's byline can respond".into(),
        ));
    }
    if let Disposition::Accepted { correction } = &input.disposition {
        check_correction(store, correction, &publication).await?;
    }
    if let Disposition::Disputed { basis, .. } = &input.disposition {
        if basis.trim().is_empty() {
            return Err(PublishError::Invalid(
                "a disputed response needs a basis".into(),
            ));
        }
    }
    let record = Response {
        v: RESPONSE_VERSION,
        author: author.id(),
        challenge: input.challenge,
        publication,
        disposition: input.disposition,
        responded_at: input.responded_at,
    };
    sign_and_store(store, author, contexts::RESPONSE, record).await
}

/// Fetch and verify a response (checks 1–5 in the module docs).
pub async fn verify_response<S: ContentStore + ?Sized>(
    store: &S,
    r: &ContentRef,
) -> Result<Stored<Response>> {
    let bytes = fetch_verified(store, r).await?;
    let parsed = parse_any(&bytes)?;
    let record = match parsed.record {
        AnyRecord::Response(x) => x,
        other => return Err(wrong_kind("response", other)),
    };
    let challenge = verify_challenge(store, &record.record.challenge).await?;
    if challenge.record.record.publication.hash != record.record.publication.hash {
        return Err(PublishError::Rejected(
            "response names a different publication than the challenge".into(),
        ));
    }
    let target = fetch(store, &record.record.publication).await?;
    if !target.record.record.byline.contains(&record.record.author) {
        return Err(PublishError::Rejected(
            "response author is not on the challenged publication's byline".into(),
        ));
    }
    if let Disposition::Accepted { correction } = &record.record.disposition {
        check_correction(store, correction, &record.record.publication).await?;
    }
    Ok(Stored {
        record,
        raw: parsed.raw,
        content: r.clone(),
    })
}

/// `correction` must be a publication whose edit chain contains
/// `challenged` as a strict ancestor, with at least one `correction` or
/// `retraction` edit between them (inclusive of the correction itself).
async fn check_correction<S: ContentStore + ?Sized>(
    store: &S,
    correction: &ContentRef,
    challenged: &ContentRef,
) -> Result<()> {
    let c = fetch(store, correction).await?;
    if c.content.hash == challenged.hash {
        return Err(PublishError::Rejected(
            "the correction is the challenged version itself".into(),
        ));
    }
    let chain = history(store, &c).await?;
    let mut corrective = false;
    for v in &chain {
        if v.content.hash == challenged.hash {
            if corrective {
                return Ok(());
            }
            return Err(PublishError::Rejected(
                "no correction or retraction between the challenged version and the named \
                 correction"
                    .into(),
            ));
        }
        if let Some(e) = &v.record.record.edit {
            if matches!(e.reason, EditReason::Correction | EditReason::Retraction) {
                corrective = true;
            }
        }
    }
    Err(PublishError::Rejected(
        "the named correction's edit chain does not contain the challenged version".into(),
    ))
}

// ---------------------------------------------------------------------------
// Forecast
// ---------------------------------------------------------------------------

/// A falsifiable statement with its test named in advance.
#[derive(Debug, Clone)]
pub struct ForecastInput {
    /// The publication it was made in, if any.
    pub publication: Option<ContentRef>,
    /// The statement.
    pub statement: String,
    /// When it can be checked.
    pub resolves_at: UnixMillis,
    /// Where the answer will come from.
    pub resolution_source: ResolutionSource,
    /// Who signs the resolution; absent means the author.
    pub resolver: Option<IdentityId>,
    /// Author-stated probability in basis points.
    pub confidence_bps: Option<u16>,
    /// When made.
    pub made_at: UnixMillis,
}

/// Make a forecast. If a publication is named it must resolve and verify.
pub async fn make_forecast<S: ContentStore + ?Sized>(
    store: &S,
    author: &Identity,
    input: ForecastInput,
) -> Result<Stored<Forecast>> {
    if input.statement.trim().is_empty() {
        return Err(PublishError::Invalid("statement is required".into()));
    }
    if input.resolves_at <= input.made_at {
        return Err(PublishError::Invalid(
            "resolves_at must be after made_at".into(),
        ));
    }
    if matches!(input.confidence_bps, Some(b) if b > 10_000) {
        return Err(PublishError::Invalid(
            "confidence_bps must be 0..=10000".into(),
        ));
    }
    if let Some(p) = &input.publication {
        fetch(store, p).await?;
    }
    let record = Forecast {
        v: FORECAST_VERSION,
        author: author.id(),
        publication: input.publication,
        statement: input.statement,
        resolves_at: input.resolves_at,
        resolution_source: input.resolution_source,
        resolver: input.resolver,
        confidence_bps: input.confidence_bps,
        made_at: input.made_at,
    };
    sign_and_store(store, author, contexts::FORECAST, record).await
}

/// Fetch and verify a forecast (checks 1, 2 and 4).
pub async fn verify_forecast<S: ContentStore + ?Sized>(
    store: &S,
    r: &ContentRef,
) -> Result<Stored<Forecast>> {
    let bytes = fetch_verified(store, r).await?;
    let parsed = parse_any(&bytes)?;
    let record = match parsed.record {
        AnyRecord::Forecast(x) => x,
        other => return Err(wrong_kind("forecast", other)),
    };
    if let Some(p) = &record.record.publication {
        fetch(store, p).await?;
    }
    Ok(Stored {
        record,
        raw: parsed.raw,
        content: r.clone(),
    })
}

/// Who may sign a forecast's resolution.
pub fn expected_resolver(f: &Forecast) -> IdentityId {
    f.resolver.unwrap_or(f.author)
}

// ---------------------------------------------------------------------------
// Forecast resolution
// ---------------------------------------------------------------------------

/// An outcome for a forecast.
#[derive(Debug, Clone)]
pub struct ResolutionInput {
    /// The forecast resolved.
    pub forecast: ContentRef,
    /// The outcome.
    pub outcome: Outcome,
    /// What shows it.
    pub evidence: Vec<Citation>,
    /// When.
    pub resolved_at: UnixMillis,
}

/// Resolve a forecast. The resolver must be the forecast's named
/// resolver, or its author when none was named.
pub async fn resolve_forecast<S: ContentStore + ?Sized>(
    store: &S,
    resolver: &Identity,
    input: ResolutionInput,
) -> Result<Stored<ForecastResolution>> {
    let forecast = verify_forecast(store, &input.forecast).await?;
    let expected = expected_resolver(&forecast.record.record);
    if expected != resolver.id() {
        return Err(PublishError::Invalid(format!(
            "only {expected} may resolve this forecast"
        )));
    }
    let record = ForecastResolution {
        v: FORECAST_RESOLUTION_VERSION,
        resolver: resolver.id(),
        forecast: input.forecast,
        outcome: input.outcome,
        evidence: input.evidence,
        resolved_at: input.resolved_at,
    };
    sign_and_store(store, resolver, contexts::FORECAST_RESOLUTION, record).await
}

/// Fetch and verify a resolution (checks 1–4).
pub async fn verify_resolution<S: ContentStore + ?Sized>(
    store: &S,
    r: &ContentRef,
) -> Result<Stored<ForecastResolution>> {
    let bytes = fetch_verified(store, r).await?;
    let parsed = parse_any(&bytes)?;
    let record = match parsed.record {
        AnyRecord::ForecastResolution(x) => x,
        other => return Err(wrong_kind("forecast resolution", other)),
    };
    let forecast = verify_forecast(store, &record.record.forecast).await?;
    let expected = expected_resolver(&forecast.record.record);
    if expected != record.record.resolver {
        return Err(PublishError::Rejected(format!(
            "resolution signed by {}, but the forecast names {expected} as resolver",
            record.record.resolver
        )));
    }
    Ok(Stored {
        record,
        raw: parsed.raw,
        content: r.clone(),
    })
}

// ---------------------------------------------------------------------------
// Content claim (ADR-0016)
// ---------------------------------------------------------------------------

/// What a claimant says about a piece of media anywhere on the web.
#[derive(Debug, Clone)]
pub struct ContentClaimInput {
    /// The media, by exact and (for images) perceptual hash.
    pub subject: ContentFingerprint,
    /// The assertion.
    pub assertion: ClaimAssertion,
    /// Why. Every item needs a description; at least one is required.
    pub evidence: Vec<ClaimEvidence>,
    /// When issued.
    pub issued_at: UnixMillis,
}

fn check_claim_shape(subject: &ContentFingerprint, evidence: &[ClaimEvidence]) -> Result<()> {
    let hex = |s: &str, len: usize| s.len() == len && s.bytes().all(|b| b.is_ascii_hexdigit());
    if !hex(&subject.blake3, 64) {
        return Err(PublishError::Invalid(
            "subject.blake3 must be 64 hex characters".into(),
        ));
    }
    if subject.pdq.as_deref().is_some_and(|p| !hex(p, 64)) {
        return Err(PublishError::Invalid(
            "subject.pdq must be 64 hex characters".into(),
        ));
    }
    if evidence.is_empty() || evidence.iter().any(|e| e.description.trim().is_empty()) {
        return Err(PublishError::Invalid(
            "a content claim needs evidence, each item described".into(),
        ));
    }
    Ok(())
}

/// Fetch a claim a dispute points at and check the dispute is about the
/// same media.
async fn check_dispute_target<S: ContentStore + ?Sized>(
    store: &S,
    assertion: &ClaimAssertion,
    subject: &ContentFingerprint,
) -> Result<()> {
    let ClaimAssertion::Dispute { claim } = assertion else {
        return Ok(());
    };
    let bytes = fetch_verified(store, claim).await?;
    let target = match parse_any(&bytes)?.record {
        AnyRecord::ContentClaim(c) => c,
        other => return Err(wrong_kind("content claim", other)),
    };
    if target.record.subject.blake3 != subject.blake3 {
        return Err(PublishError::Rejected(
            "a dispute must name the same subject as the claim it disputes".into(),
        ));
    }
    Ok(())
}

/// File a content claim. Any identity kind except `Source` may claim;
/// a dispute must point at an existing content claim about the same
/// subject.
pub async fn file_content_claim<S: ContentStore + ?Sized>(
    store: &S,
    claimant: &Identity,
    input: ContentClaimInput,
) -> Result<Stored<ContentClaim>> {
    if claimant.document().record.kind == IdentityKind::Source {
        return Err(PublishError::Invalid(
            "a source identity cannot file content claims".into(),
        ));
    }
    check_claim_shape(&input.subject, &input.evidence)?;
    check_dispute_target(store, &input.assertion, &input.subject).await?;
    let record = ContentClaim {
        v: CONTENT_CLAIM_VERSION,
        claimant: claimant.id(),
        subject: input.subject,
        assertion: input.assertion,
        evidence: input.evidence,
        issued_at: input.issued_at,
    };
    sign_and_store(store, claimant, contexts::CONTENT_CLAIM, record).await
}

/// Fetch and verify a content claim (checks 1, 2 and 4: a dispute's
/// target resolves, verifies, and names the same subject).
pub async fn verify_content_claim<S: ContentStore + ?Sized>(
    store: &S,
    r: &ContentRef,
) -> Result<Stored<ContentClaim>> {
    let bytes = fetch_verified(store, r).await?;
    let parsed = parse_any(&bytes)?;
    let record = match parsed.record {
        AnyRecord::ContentClaim(x) => x,
        other => return Err(wrong_kind("content claim", other)),
    };
    check_claim_shape(&record.record.subject, &record.record.evidence)
        .map_err(|e| PublishError::Rejected(e.to_string()))?;
    check_dispute_target(store, &record.record.assertion, &record.record.subject).await?;
    Ok(Stored {
        record,
        raw: parsed.raw,
        content: r.clone(),
    })
}

// ---------------------------------------------------------------------------
// Asset attestation (§A4) and witness receipt (§A7.4)
// ---------------------------------------------------------------------------

fn check_signer_kind(who: &Identity, what: &str) -> Result<()> {
    match who.document().record.kind {
        IdentityKind::Source | IdentityKind::Reader => Err(PublishError::Invalid(format!(
            "a source or reader identity cannot sign {what}"
        ))),
        _ => Ok(()),
    }
}

/// What a reporter attests about one asset.
#[derive(Debug, Clone)]
pub struct AssetAttestationInput {
    /// The asset bytes (the published derivative).
    pub asset: ContentRef,
    /// The reference image, when also vouched for.
    pub reference: Option<ContentRef>,
    /// The capturing device, when the attester links it.
    pub device: Option<AgentId>,
    /// When.
    pub attested_at: UnixMillis,
}

/// Sign and store a per-asset attestation. Optional by design and never
/// a Score input: it permanently links every asset the key signs, so
/// the publish flow leaves it off unless the reporter asks (§A4).
pub async fn attest_asset<S: ContentStore + ?Sized>(
    store: &S,
    attester: &Identity,
    input: AssetAttestationInput,
) -> Result<Stored<AssetAttestation>> {
    check_signer_kind(attester, "an asset attestation")?;
    fetch_verified(store, &input.asset).await?;
    if let Some(r) = &input.reference {
        fetch_verified(store, r).await?;
    }
    let record = AssetAttestation {
        v: ASSET_ATTESTATION_VERSION,
        attester: attester.id(),
        asset: input.asset,
        reference: input.reference,
        device: input.device,
        attested_at: input.attested_at,
    };
    sign_and_store(store, attester, contexts::ASSET_ATTESTATION, record).await
}

/// Fetch and verify an asset attestation (checks 1, 2 and 4: the asset
/// and reference resolve). A named device is shown as claimed; its
/// enrollment is checked against the directory by the caller.
pub async fn verify_asset_attestation<S: ContentStore + ?Sized>(
    store: &S,
    r: &ContentRef,
) -> Result<Stored<AssetAttestation>> {
    let bytes = fetch_verified(store, r).await?;
    let parsed = parse_any(&bytes)?;
    let record = match parsed.record {
        AnyRecord::AssetAttestation(x) => x,
        other => return Err(wrong_kind("asset attestation", other)),
    };
    fetch_verified(store, &record.record.asset).await?;
    if let Some(r) = &record.record.reference {
        fetch_verified(store, r).await?;
    }
    Ok(Stored {
        record,
        raw: parsed.raw,
        content: r.clone(),
    })
}

/// Sign and store a witness receipt: "my node first received this
/// version at `first_seen_at`". The witness may not be on the version's
/// byline, and may not be a source or reader (a reader's receipt would
/// record what they looked at).
pub async fn witness<S: ContentStore + ?Sized>(
    store: &S,
    witness: &Identity,
    subject: &ContentRef,
    first_seen_at: UnixMillis,
) -> Result<Stored<WitnessReceipt>> {
    check_signer_kind(witness, "a witness receipt")?;
    let p = fetch(store, subject).await?;
    if p.record.record.byline.contains(&witness.id()) {
        return Err(PublishError::Invalid(
            "nobody witnesses a version they are on the byline of".into(),
        ));
    }
    let record = WitnessReceipt {
        v: WITNESS_RECEIPT_VERSION,
        witness: witness.id(),
        subject: subject.clone(),
        first_seen_at,
    };
    sign_and_store(store, witness, contexts::WITNESS_RECEIPT, record).await
}

/// Fetch and verify a witness receipt (checks 1, 2 and 4: the subject
/// resolves and verifies as a publication; the witness is not on its
/// byline).
pub async fn verify_witness_receipt<S: ContentStore + ?Sized>(
    store: &S,
    r: &ContentRef,
) -> Result<Stored<WitnessReceipt>> {
    let bytes = fetch_verified(store, r).await?;
    let parsed = parse_any(&bytes)?;
    let record = match parsed.record {
        AnyRecord::WitnessReceipt(x) => x,
        other => return Err(wrong_kind("witness receipt", other)),
    };
    let p = fetch(store, &record.record.subject).await?;
    if p.record.record.byline.contains(&record.record.witness) {
        return Err(PublishError::Rejected(
            "a byline member cannot witness their own version".into(),
        ));
    }
    Ok(Stored {
        record,
        raw: parsed.raw,
        content: r.clone(),
    })
}

fn wrong_kind(expected: &str, got: AnyRecord) -> PublishError {
    PublishError::Rejected(format!(
        "expected a {expected} record, found {:?}",
        got.kind()
    ))
}

/// Convenience: the publication a challenge targets, fetched and
/// verified.
pub async fn challenged_publication<S: ContentStore + ?Sized>(
    store: &S,
    c: &Stored<Challenge>,
) -> Result<Fetched> {
    fetch(store, &c.record.record.publication).await
}
