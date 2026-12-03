//! Challenges, responses, forecasts and resolutions: the valid chains
//! verify, the wrong signers are refused.

mod common;

use common::*;
use daylight_protocol::{
    contexts, CitationKind, ContentRef, Disposition, EditReason, ForecastResolution, Outcome,
    ResolutionSource, Response, SignedRecord, SigningContext, FORECAST_RESOLUTION_VERSION,
    RESPONSE_VERSION,
};
use daylight_publish::discourse::*;
use daylight_publish::{verify_with, NoC2paVerifier, PublishError, StaticIdentityResolver};
use daylight_score::IdentityEvidence;
use daylight_storage::{ContentStore, MemoryStore};

fn challenge_input(publication: &ContentRef) -> ChallengeInput {
    ChallengeInput {
        publication: publication.clone(),
        claim_index: None,
        quote: "opened in 1932".into(),
        basis: "the council minutes say 1934".into(),
        citations: vec![],
        filed_at: 15,
    }
}

#[tokio::test]
async fn challenge_accepted_response_correction_chain_verifies() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let ben = reporter("Ben");
    let v1 = article(&store, &anika, "the bridge opened in 1932", 10).await;

    let ch = file_challenge(&store, &ben, challenge_input(&v1.content))
        .await
        .unwrap();
    assert_eq!(ch.record.signature.context.as_str(), contexts::CHALLENGE);
    let back = verify_challenge(&store, &ch.content).await.unwrap();
    assert_eq!(back.record, ch.record);

    // Acknowledge first.
    let ack = respond(
        &store,
        &anika,
        ResponseInput {
            challenge: ch.content.clone(),
            disposition: Disposition::Acknowledged,
            responded_at: 16,
        },
    )
    .await
    .unwrap();
    verify_response(&store, &ack.content).await.unwrap();

    // Accepting must name a real correction of the challenged version.
    let style_only = edit(
        &store,
        &anika,
        &v1.content,
        EditReason::Style,
        "The bridge opened in 1932.",
        17,
    )
    .await;
    let err = respond(
        &store,
        &anika,
        ResponseInput {
            challenge: ch.content.clone(),
            disposition: Disposition::Accepted {
                correction: style_only.content.clone(),
            },
            responded_at: 18,
        },
    )
    .await
    .unwrap_err();
    assert!(matches!(err, PublishError::Rejected(_)), "{err}");

    let unrelated = article(&store, &anika, "another story", 18).await;
    assert!(matches!(
        respond(
            &store,
            &anika,
            ResponseInput {
                challenge: ch.content.clone(),
                disposition: Disposition::Accepted {
                    correction: unrelated.content.clone(),
                },
                responded_at: 18,
            },
        )
        .await,
        Err(PublishError::Rejected(_))
    ));

    // The real correction, on top of the style edit, is accepted: the
    // chain from it contains the challenged version and a correction.
    let fix = edit(
        &store,
        &anika,
        &style_only.content,
        EditReason::Correction,
        "The bridge opened in 1934.",
        20,
    )
    .await;
    let acc = respond(
        &store,
        &anika,
        ResponseInput {
            challenge: ch.content.clone(),
            disposition: Disposition::Accepted {
                correction: fix.content.clone(),
            },
            responded_at: 21,
        },
    )
    .await
    .unwrap();
    let back = verify_response(&store, &acc.content).await.unwrap();
    assert_eq!(back.record.record.publication, v1.content);
    assert!(matches!(
        back.record.record.disposition,
        Disposition::Accepted { .. }
    ));

    // A dispute with citations also verifies.
    let dis = respond(
        &store,
        &anika,
        ResponseInput {
            challenge: ch.content.clone(),
            disposition: Disposition::Disputed {
                basis: "the minutes refer to a different bridge".into(),
                citations: vec![],
            },
            responded_at: 22,
        },
    )
    .await
    .unwrap();
    verify_response(&store, &dis.content).await.unwrap();
}

#[tokio::test]
async fn a_response_by_a_non_byline_identity_is_rejected() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let mallory = reporter("Mallory");
    let v1 = article(&store, &anika, "the bridge opened in 1932", 10).await;
    let ch = file_challenge(&store, &mallory, challenge_input(&v1.content))
        .await
        .unwrap();

    // The API refuses.
    assert!(matches!(
        respond(
            &store,
            &mallory,
            ResponseInput {
                challenge: ch.content.clone(),
                disposition: Disposition::Acknowledged,
                responded_at: 11,
            },
        )
        .await,
        Err(PublishError::Invalid(_))
    ));

    // A hand-built, validly signed response by Mallory is stored, and the
    // verifier still refuses it: the signature is fine, the binding is not.
    let forged = mallory
        .sign(
            &SigningContext::new(contexts::RESPONSE).unwrap(),
            Response {
                v: RESPONSE_VERSION,
                author: mallory.id(),
                challenge: ch.content.clone(),
                publication: v1.content.clone(),
                disposition: Disposition::Acknowledged,
                responded_at: 11,
            },
        )
        .unwrap();
    let r = store.put(&forged.canonical_bytes().unwrap()).await.unwrap();
    let err = verify_response(&store, &r).await.unwrap_err();
    assert!(matches!(err, PublishError::Rejected(_)), "{err}");

    // A response claiming Anika as author but signed by Mallory fails at
    // the signature binding.
    let mut claimed = forged.record.clone();
    claimed.author = anika.id();
    let forged2: SignedRecord<Response> = mallory
        .sign(&SigningContext::new(contexts::RESPONSE).unwrap(), claimed)
        .unwrap();
    let r2 = store
        .put(&forged2.canonical_bytes().unwrap())
        .await
        .unwrap();
    assert!(matches!(
        verify_response(&store, &r2).await,
        Err(PublishError::Verify(_))
    ));
}

#[tokio::test]
async fn forecasts_resolve_only_by_the_named_resolver() {
    let store = MemoryStore::new();
    let anika = reporter("Anika");
    let court = institution("Court");
    let other = reporter("Other");

    let fc = make_forecast(
        &store,
        &anika,
        ForecastInput {
            publication: None,
            statement: "the appeal is dismissed before July".into(),
            resolves_at: 1000,
            resolution_source: ResolutionSource::Institution {
                identity: court.id(),
            },
            resolver: Some(court.id()),
            confidence_bps: Some(6500),
            made_at: 1,
        },
    )
    .await
    .unwrap();
    verify_forecast(&store, &fc.content).await.unwrap();

    // The author is not the resolver here; neither is a stranger.
    for wrong in [&anika, &other] {
        assert!(matches!(
            resolve_forecast(
                &store,
                wrong,
                ResolutionInput {
                    forecast: fc.content.clone(),
                    outcome: Outcome::True,
                    evidence: vec![],
                    resolved_at: 1001,
                },
            )
            .await,
            Err(PublishError::Invalid(_))
        ));
    }
    // A hand-built resolution signed by the wrong identity is refused by
    // the verifier even though its signature is valid.
    let forged = other
        .sign(
            &SigningContext::new(contexts::FORECAST_RESOLUTION).unwrap(),
            ForecastResolution {
                v: FORECAST_RESOLUTION_VERSION,
                resolver: other.id(),
                forecast: fc.content.clone(),
                outcome: Outcome::True,
                evidence: vec![],
                resolved_at: 1001,
            },
        )
        .unwrap();
    let r = store.put(&forged.canonical_bytes().unwrap()).await.unwrap();
    assert!(matches!(
        verify_resolution(&store, &r).await,
        Err(PublishError::Rejected(_))
    ));

    // The named resolver's resolution verifies.
    let res = resolve_forecast(
        &store,
        &court,
        ResolutionInput {
            forecast: fc.content.clone(),
            outcome: Outcome::False,
            evidence: vec![],
            resolved_at: 1001,
        },
    )
    .await
    .unwrap();
    let back = verify_resolution(&store, &res.content).await.unwrap();
    assert_eq!(back.record.record.outcome, Outcome::False);

    // With no resolver named, the author resolves.
    let fc2 = make_forecast(
        &store,
        &anika,
        ForecastInput {
            publication: None,
            statement: "turnout exceeds 60%".into(),
            resolves_at: 1000,
            resolution_source: ResolutionSource::Described {
                description: "the commission's published tally".into(),
            },
            resolver: None,
            confidence_bps: None,
            made_at: 1,
        },
    )
    .await
    .unwrap();
    resolve_forecast(
        &store,
        &anika,
        ResolutionInput {
            forecast: fc2.content.clone(),
            outcome: Outcome::Ambiguous,
            evidence: vec![],
            resolved_at: 1001,
        },
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn institution_primary_sources_are_reported_at_direct_primary_strength() {
    let store = MemoryStore::new();
    let court = institution("Court");
    let anika = reporter("Anika");
    let ruling = primary_source(&store, &court, 1).await;
    // Anika declares the citation as merely secondary.
    let mut r = req("Report", &"word ".repeat(250));
    r.citations.push(cite_publication(
        "the court ruled",
        &ruling.content,
        CitationKind::Secondary,
    ));
    let p = daylight_publish::publish(&store, &anika, r, 2)
        .await
        .unwrap();
    let f = daylight_publish::fetch(&store, &p.content).await.unwrap();

    // Without a resolver the declared kind stands.
    let plain = daylight_publish::verify(&store, &f, &NoC2paVerifier, IdentityEvidence::default())
        .await
        .unwrap();
    assert_eq!(plain.citations[0].kind, CitationKind::Secondary);

    // With a resolver that knows the court is an institution, upgraded.
    let resolver = StaticIdentityResolver::new([court.document().clone()]);
    let with = verify_with(
        &store,
        &f,
        &NoC2paVerifier,
        IdentityEvidence::default(),
        Some(&resolver),
    )
    .await
    .unwrap();
    assert_eq!(with.citations[0].kind, CitationKind::DirectPrimary);
    assert_eq!(with.citations[0].target_resolved, Some(true));

    // A reporter publishing a "primary source" is not upgraded.
    let self_styled = primary_source(&store, &anika, 3).await;
    let mut r = req("Report 2", &"word ".repeat(250));
    r.citations.push(cite_publication(
        "x",
        &self_styled.content,
        CitationKind::Secondary,
    ));
    let p2 = daylight_publish::publish(&store, &anika, r, 4)
        .await
        .unwrap();
    let f2 = daylight_publish::fetch(&store, &p2.content).await.unwrap();
    let resolver =
        StaticIdentityResolver::new([anika.document().clone(), court.document().clone()]);
    let rep = verify_with(
        &store,
        &f2,
        &NoC2paVerifier,
        IdentityEvidence::default(),
        Some(&resolver),
    )
    .await
    .unwrap();
    assert_eq!(rep.citations[0].kind, CitationKind::Secondary);
    assert!(rep.citations[0].self_citation);
}
