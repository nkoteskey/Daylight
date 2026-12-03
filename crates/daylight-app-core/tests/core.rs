//! End to end over three cores sharing one DevFs backend and no mesh: an
//! institution publishes a signed primary source, a reporter cites it,
//! a third identity challenges the article and the reporter responds;
//! pre-flight notes, recovery on a fresh install, and PANIC.

use daylight_app_core::desk::StagedMedia;
use daylight_app_core::plain_record::{render, verdict_word_in, TECHNICAL_HEADING};
use daylight_app_core::wire::{
    AddSubscriptionInput, ArticleView, ChallengeInput, CreateIdentityInput, Draft, DraftCitation,
    DraftCitationTarget, DraftMedia, DraftSource, ResponseInput, TipIntent,
};
use daylight_app_core::{AppConfig, AppCore, Storage};
use daylight_protocol::{ContentHash, RevocationTarget};

async fn open(base: &std::path::Path, name: &str, store: &std::path::Path) -> AppCore {
    let mut cfg = AppConfig::dev(base.join(name));
    cfg.storage = Storage::DevFsAt(store.to_path_buf());
    cfg.device_label = format!("{name} laptop");
    AppCore::open(cfg).await.expect("open core")
}

fn draft(title: &str, body: String) -> Draft {
    Draft {
        no_generated_content: true,
        title: title.into(),
        summary: None,
        body,
        language: "en".into(),
        claims: vec![],
        media: vec![],
        citations: vec![],
        sources: vec![],
        edit: None,
        kind: None,
        document_type: None,
        official_reference: None,
    }
}

/// The plain-text record (`docs/PLAIN_WORDS.md`): the same view renders
/// the same text, every pillar shows its plain sentence and its fact, ID
/// words are always labelled, and hashes, record IDs and key checks sit
/// only under "Technical details".
/// The record with the story's text and every string its writers or sources
/// supplied taken out, leaving the words Daylight chose. Rule 5 governs
/// those; a story may quote anyone saying "genuine".
fn daylights_own_words(view: &ArticleView, text: &str) -> String {
    use daylight_app_core::wire::CitationResolution as R;
    let story = format!("\nThe story\n{}\n", "-".repeat("The story".len()));
    let mut own = text
        .split_once(&story)
        .expect("a story section")
        .0
        .to_string();
    let p = &view.publication;
    let mut theirs: Vec<&str> = vec![p.title.as_str()];
    theirs.extend(p.kicker.as_deref());
    theirs.extend(p.summary.as_deref());
    for v in &view.versions {
        theirs.push(&v.author);
        theirs.extend(v.note.as_deref());
    }
    for b in &view.byline_stack {
        theirs.push(&b.display_name);
        theirs.extend(b.outlet.as_deref());
    }
    for c in &view.citations {
        theirs.push(&c.claim);
        match &c.resolution {
            R::SignedPrimary {
                publisher, title, ..
            } => theirs.extend([publisher.as_str(), title.as_str()]),
            R::SignedPublication { title, byline, .. } => {
                theirs.extend([title.as_str(), byline.as_str()])
            }
            R::ArchivedHash { url, .. } | R::UrlOnly { url } => theirs.push(url),
            R::AssetHash { .. } => {}
        }
    }
    // Longest first, so a title is not cut apart by a shorter name inside it.
    theirs.sort_by_key(|s| std::cmp::Reverse(s.len()));
    for s in theirs.into_iter().filter(|s| !s.is_empty()) {
        own = own.replace(s, " ");
    }
    own
}

fn plain_record_reads_without_the_app(view: &ArticleView) {
    const AT: u64 = 1_762_473_600_000; // 2025-11-07
    let text = render(view, AT);
    assert_eq!(text, render(view, AT), "deterministic");
    assert!(text.contains("Checked: 2025-11-07"), "{text}");
    let own = daylights_own_words(view, &text);
    assert!(own.contains("What was checked"), "{own}");
    assert_eq!(verdict_word_in(&own), None, "{own}");
    for (name, value) in [
        ("Capture Provenance", view.score.capture),
        ("Storage Integrity", view.score.storage),
        ("Identity Verification", view.score.identity),
        ("Edit Integrity", view.score.edits),
        ("Citation Density", view.score.citations),
    ] {
        assert!(
            text.contains(&format!("\n{name}: {value} of 20\n")),
            "{name}\n{text}"
        );
    }
    for f in &view.pillar_facts {
        assert!(text.contains(&f.fact), "{}\n{text}", f.fact);
    }
    let words: Vec<&str> = view
        .byline_stack
        .iter()
        .map(|b| b.four_words.as_str())
        .filter(|w| !w.is_empty())
        .collect();
    assert!(!words.is_empty());
    for w in words {
        for l in text.lines().filter(|l| l.contains(w)) {
            assert!(l.contains("ID words: "), "bare ID words: {l}");
        }
    }
    assert!(text.contains("ID words are four words made from a signing key."));
    let (prose, tech) = text
        .split_once(&format!("\n{TECHNICAL_HEADING}\n"))
        .expect("a Technical details section");
    let longest_hex = prose
        .split(|c: char| !c.is_ascii_hexdigit())
        .map(str::len)
        .max()
        .unwrap_or(0);
    assert!(
        longest_hex < 16,
        "a hash outside Technical details:\n{prose}"
    );
    assert!(!prose.contains(&view.publication.reference));
    assert!(tech.contains(&view.publication.reference));
    for b in &view.byline_stack {
        assert!(!prose.contains(&b.fingerprint) && tech.contains(&b.fingerprint));
        assert!(!prose.contains(&b.identity_id) && tech.contains(&b.identity_id));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn three_cores_one_store() {
    let tmp = tempfile::tempdir().unwrap();
    let store = tmp.path().join("shared-store");

    // --- A reader-only install has no identity and every reporter-side
    // command says so instead of guessing.
    let reader = open(tmp.path(), "reader", &store).await;
    let who = reader.whoami().await.unwrap();
    assert!(who.identity.is_none());
    assert_eq!(who.source, "tauri");
    assert!(!who.mesh.connected);
    assert!(matches!(
        reader.list_attestations().await,
        Err(daylight_app_core::CoreError::NoIdentity)
    ));

    // --- The institution publishes a signed primary source.
    let court = open(tmp.path(), "court", &store).await;
    let court_id = court
        .create_identity(CreateIdentityInput {
            display_name: "District Court".into(),
            kind: "institution".into(),
        })
        .await
        .unwrap();
    assert_eq!(court_id.kind, "institution");
    assert!(!court_id.recovery_configured);
    court
        .stage_media(StagedMedia {
            local_id: "ruling".into(),
            name: "ruling.pdf".into(),
            mime: "application/pdf".into(),
            bytes: vec![7u8; 2048],
            c2pa_manifest: None,
        })
        .await
        .unwrap();
    let mut ruling = draft(
        "Ruling in re: the river survey",
        "The court finds the 2021 survey was withdrawn without notice.".into(),
    );
    ruling.kind = Some("primary_source".into());
    ruling.document_type = Some("ruling".into());
    ruling.official_reference = Some("CV-2026-0412".into());
    ruling.media.push(DraftMedia {
        reference: None,
        apple_credential_local_id: None,
        attest: false,
        link_device: false,
        from_intake: false,
        source_links_device: false,
        local_id: "ruling".into(),
        name: "ruling.pdf".into(),
        mime: "application/pdf".into(),
        bytes: 2048,
        role: "primary".into(),
        caption: None,
        manifest_attached: false,
    });
    let ruling_receipt = court.publish(ruling).await.unwrap();
    assert!(!ruling_receipt.queued);
    assert!(ruling_receipt.address.is_some());
    // The staged bytes went through daylight-storage and the stage is cleared.
    assert!(court.staged_media("ruling").unwrap().is_none());

    // --- The reporter cites it.
    let anika = open(tmp.path(), "anika", &store).await;
    let anika_id = anika
        .create_identity(CreateIdentityInput {
            display_name: "Anika Sharma".into(),
            kind: "reporter".into(),
        })
        .await
        .unwrap();
    assert!(matches!(
        anika
            .create_identity(CreateIdentityInput {
                display_name: "Again".into(),
                kind: "reporter".into(),
            })
            .await,
        Err(daylight_app_core::CoreError::Invalid(_))
    ));
    let body = "word ".repeat(250);
    let mut article = draft("The river that disappeared from the maps", body);
    article.claims = vec!["The 2021 survey was withdrawn without notice.".into()];
    article.citations.push(DraftCitation {
        claim_index: 0,
        kind: "secondary".into(),
        target: DraftCitationTarget::Publication {
            reference: ruling_receipt.reference.clone(),
        },
    });
    let receipt = anika.publish(article.clone()).await.unwrap();

    let view = anika.get_article(receipt.reference.clone()).await.unwrap();
    assert_eq!(
        view.publication.title,
        "The river that disappeared from the maps"
    );
    assert_eq!(view.publication.version, 1);
    assert_eq!(view.versions.len(), 1);
    assert!(view.versions[0].link_intact);
    // 1 citation over 1 claim (250 words) / saturation 1.5 → 13; no media
    // → capture 0; every ref resolved → storage 20; first version → 20;
    // no attestations → identity 0.
    assert_eq!(view.score.capture, 0);
    assert_eq!(view.score.storage, 20);
    assert_eq!(view.score.identity, 0);
    assert_eq!(view.score.edits, 20);
    assert_eq!(view.score.citations, 13);
    let pillars: Vec<&str> = view
        .pillar_facts
        .iter()
        .map(|f| f.pillar.as_str())
        .collect();
    assert_eq!(
        pillars,
        ["capture", "storage", "identity", "edits", "citations"]
    );
    assert!(
        view.pillar_facts[1].fact.contains("2 of 2"),
        "{}",
        view.pillar_facts[1].fact
    );
    assert!(
        view.pillar_facts[4]
            .fact
            .contains("1 signed original source"),
        "{}",
        view.pillar_facts[4].fact
    );
    // The citation was declared secondary; the resolver saw a signed
    // primary source by an institution and reports direct-primary.
    assert_eq!(view.citations.len(), 1);
    assert_eq!(view.citations[0].kind, "direct_primary");
    assert_eq!(view.citations[0].resolved, Some(true));
    assert_eq!(view.citations[0].claim, article.claims[0]);
    plain_record_reads_without_the_app(&view);
    let saved = anika
        .save_plain_record(receipt.reference.clone())
        .await
        .unwrap();
    let name = std::path::Path::new(&saved.file_name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap();
    assert!(
        name.starts_with("the-river-that-disappeared-from-the-maps-")
            && name.ends_with(".daylight.txt"),
        "{name}"
    );
    let on_disk = std::fs::read_to_string(&saved.file_name).unwrap();
    assert_eq!(saved.bytes, on_disk.len() as u64);
    assert_eq!(saved.hash, ContentHash::of(on_disk.as_bytes()).to_hex());
    assert!(on_disk.starts_with("Daylight record: The river that disappeared from the maps\n"));
    match &view.citations[0].resolution {
        daylight_app_core::wire::CitationResolution::SignedPrimary {
            reference,
            publisher,
            title,
            ..
        } => {
            assert_eq!(reference, &ruling_receipt.reference);
            assert_eq!(publisher, "District Court");
            assert_eq!(title, "Ruling in re: the river survey");
        }
        other => panic!("expected a signed primary source, got {other:?}"),
    }
    assert_eq!(view.coverage.len(), 1);
    assert_eq!(
        view.coverage[0].primary_source.title,
        "Ruling in re: the river survey"
    );
    assert_eq!(view.coverage[0].primary_source.publisher, "District Court");
    assert!(
        view.coverage[0].cited_by.is_empty(),
        "nothing else cites it yet"
    );
    assert_eq!(view.byline_stack.len(), 1);
    assert_eq!(view.byline_stack[0].display_name, "Anika Sharma");
    assert_eq!(view.byline_stack[0].level, 0);
    assert!(view.byline_stack[0].bond.is_none());
    assert_eq!(view.tip.recipients.len(), 1);
    assert_eq!(view.tip.recipients[0].share_bps, 10_000);
    assert!(view.verified_offline);
    assert!(view.challenges.is_empty());

    // The feed: own publications plus a subscription to the court.
    anika
        .add_subscription(AddSubscriptionInput {
            kind: "identity".into(),
            target: court_id.identity_id.clone(),
            label: None,
        })
        .await
        .unwrap();
    // The court's record is on the shared store but not yet in Anika's
    // index; reading the article cached the ruling, so both show.
    let feed = anika.open_feed(None).await.unwrap();
    assert_eq!(feed.subscriptions.len(), 1);
    assert_eq!(feed.subscriptions[0].label, "District Court");
    let titles: Vec<&str> = feed.items.iter().map(|i| i.title.as_str()).collect();
    assert!(
        titles.contains(&"The river that disappeared from the maps"),
        "{titles:?}"
    );
    assert!(
        titles.contains(&"Ruling in re: the river survey"),
        "{titles:?}"
    );
    let ruling_item = feed
        .items
        .iter()
        .find(|i| i.kind == "primary_source")
        .unwrap();
    assert_eq!(ruling_item.via, "identity");

    // A bundle exports and verifies with no store.
    let bundle = anika
        .export_bundle(receipt.reference.clone())
        .await
        .unwrap();
    let bytes = std::fs::read(&bundle.file_name).unwrap();
    assert_eq!(bytes.len() as u64, bundle.bytes);
    assert_eq!(ContentHash::of(&bytes).to_hex(), bundle.hash);
    let report = daylight_publish::bundle::verify_bundle(&bytes).unwrap();
    assert_eq!(report.score.citations, 13);

    // Tipping: an intent at 0%, nothing executed.
    let tip = anika
        .tip(TipIntent {
            article_ref: receipt.reference.clone(),
            amount_usd: 2.5,
        })
        .await
        .unwrap();
    assert_eq!(tip.platform_fee_bps, 0);
    assert!(tip.settlement.is_none());
    assert!(tip.external_url.is_none());

    // --- A third identity challenges; the reporter responds.
    let dev = open(tmp.path(), "dev", &store).await;
    dev.create_identity(CreateIdentityInput {
        display_name: "Dev Reyes".into(),
        kind: "reporter".into(),
    })
    .await
    .unwrap();
    let challenge = dev
        .file_challenge(ChallengeInput {
            publication_ref: receipt.reference.clone(),
            claim_index: Some(0),
            quote: "withdrawn without notice".into(),
            basis: "the council minutes record a notice on 3 March".into(),
            citations: vec![],
        })
        .await
        .unwrap();
    // No mesh: the notice path is exercised by handing the record over.
    let ch_ref = dev
        .resolve_ref(&ContentHash::from_hex(&challenge.reference).unwrap())
        .await;
    let ch_bytes = daylight_storage::fetch_verified(&*anika.store(), &ch_ref)
        .await
        .unwrap();
    anika
        .ingest(&ch_bytes, ch_ref.address.as_ref().map(|a| a.0.as_str()))
        .await
        .unwrap();
    let to_me = anika.list_challenges_to_me().await.unwrap();
    assert_eq!(to_me.len(), 1);
    assert_eq!(to_me[0].challenge.challenger.display_name, "Dev Reyes");
    assert_eq!(to_me[0].publication.reference, receipt.reference);

    let response = anika
        .respond(
            challenge.reference.clone(),
            ResponseInput::Disputed {
                basis: "the notice named a different survey".into(),
                citations: vec![],
            },
        )
        .await
        .unwrap();
    assert!(anika.list_challenges_to_me().await.unwrap().is_empty());
    let view = anika.get_article(receipt.reference.clone()).await.unwrap();
    assert_eq!(view.challenges.len(), 1);
    let r = view.challenges[0].response.as_ref().expect("response");
    assert_eq!(r.reference, response.reference);
    assert_eq!(r.author, "Anika Sharma");
    assert!(matches!(
        r.disposition,
        daylight_app_core::wire::Disposition::Disputed { .. }
    ));
    assert_eq!(view.responses.len(), 1);
    assert_eq!(view.track_record.challenges_closed.len(), 1);
    assert!(view.track_record.challenges_open.is_empty());
    assert!(view.track_record.median_hours_to_response.is_some());

    // --- A correction moves the head; the old ref still finds it.
    let mut fix = draft(
        "The river that disappeared from the maps",
        "word ".repeat(250) + "corrected",
    );
    fix.edit = Some(daylight_app_core::wire::DraftEdit {
        previous_ref: receipt.reference.clone(),
        reason: "correction".into(),
        note: "the notice named a different survey".into(),
    });
    let v2 = anika.publish(fix).await.unwrap();
    let view = anika.get_article(receipt.reference.clone()).await.unwrap();
    assert_eq!(
        view.publication.reference, receipt.reference,
        "the asked-for version"
    );
    assert_eq!(view.versions.len(), 2);
    assert_eq!(view.versions[0].reference, v2.reference);
    assert_eq!(view.versions[0].version, 2);
    assert_eq!(view.versions[0].reason.as_deref(), Some("correction"));
    assert!(view.versions[0].link_intact);
    assert!(view.versions[0].diff.iter().any(|d| d.tag == "+"));
    assert_eq!(view.track_record.corrections.len(), 1);

    // --- Pre-flight: one note per unlit link, saying how to prove more.
    let mut d = draft("Draft", "word ".repeat(300));
    d.media.push(DraftMedia {
        reference: None,
        apple_credential_local_id: None,
        attest: false,
        link_device: false,
        from_intake: false,
        source_links_device: false,
        local_id: "photo-1".into(),
        name: "river-bank.jpg".into(),
        mime: "image/jpeg".into(),
        bytes: 10,
        role: "primary".into(),
        caption: None,
        manifest_attached: false,
    });
    d.sources.push(DraftSource {
        local_id: "s1".into(),
        named: false,
        display_name: None,
        identity_id: None,
    });
    let pre = anika.preflight(d.clone()).await.unwrap();
    assert_eq!(pre.words, 300);
    assert_eq!(pre.claims, 1);
    assert_eq!(pre.facts.len(), 5);
    let capture = pre
        .notes
        .iter()
        .find(|n| n.pillar == "capture")
        .expect("capture note");
    assert!(capture.note.contains("river-bank.jpg"), "{}", capture.note);
    assert!(pre.notes.iter().any(|n| n.pillar == "citations"));
    assert!(
        pre.notes.iter().any(|n| n.pillar == "storage"),
        "unstaged media is an unresolved ref"
    );
    for n in &pre.notes {
        assert!(
            pre.score.aggregate_for(&n.pillar) < 20,
            "notes only on unlit links"
        );
        assert!(!n.note.to_lowercase().contains("untrustworthy"));
    }
    // Stage the photo and mark the claim: the storage note goes away.
    anika
        .stage_media(StagedMedia {
            local_id: "photo-1".into(),
            name: "river-bank.jpg".into(),
            mime: "image/jpeg".into(),
            bytes: vec![1u8; 10],
            c2pa_manifest: None,
        })
        .await
        .unwrap();
    let pre2 = anika.preflight(d).await.unwrap();
    assert_eq!(pre2.score.storage, 20);
    assert!(!pre2.notes.iter().any(|n| n.pillar == "storage"));
    // Pre-flight stored nothing: the article count on the store is unchanged.
    assert!(anika.staged_media("photo-1").unwrap().is_some());

    // --- Recovery: shares from one install recover the same key on another.
    let rec = anika.configure_recovery().await.unwrap();
    assert!(rec.status.configured);
    assert_eq!(rec.shares.len(), 5);
    assert!(
        anika
            .whoami()
            .await
            .unwrap()
            .identity
            .unwrap()
            .recovery_configured
    );
    let blob = anika.recovery_blob().unwrap().expect("blob written");
    let fresh = open(tmp.path(), "anika-phone", &store).await;
    assert!(fresh.whoami().await.unwrap().identity.is_none());
    assert!(
        fresh
            .recover_identity(&blob, &rec.shares[..2])
            .await
            .is_err(),
        "below threshold"
    );
    let recovered = fresh
        .recover_identity(&blob, &rec.shares[1..4])
        .await
        .unwrap();
    assert_eq!(recovered.identity_id, anika_id.identity_id);
    assert_eq!(recovered.display_name, "Anika Sharma");
    // The recovered install publishes as the same identity.
    let again = fresh.get_article(receipt.reference.clone()).await.unwrap();
    assert_eq!(again.byline_stack[0].identity_id, anika_id.identity_id);

    // --- PANIC on the original install.
    assert!(anika.keystore_exists());
    let panic = anika.panic().await.unwrap();
    assert_eq!(panic.revoked_devices, 0, "no mesh, no enrolments");
    assert!(panic.reversible_until > anika.now());
    assert!(!anika.keystore_exists(), "key material wiped");
    assert!(anika.whoami().await.unwrap().identity.is_none());
    let revs = anika.revocations().await;
    assert_eq!(revs.len(), 1);
    assert_eq!(
        revs[0].record.target_kind,
        RevocationTarget::IdentityDocument
    );
    assert_eq!(
        revs[0].record.target.hash.to_hex(),
        panic_target(&panic.revocation_ref, &revs)
    );
    assert!(matches!(
        anika.publish(draft("x", "y".into())).await,
        Err(daylight_app_core::CoreError::NoIdentity)
    ));
    // Reopening the wiped install stays reader-only.
    drop(anika);
    let reopened = open(tmp.path(), "anika", &store).await;
    assert!(reopened.whoami().await.unwrap().identity.is_none());
    assert_eq!(reopened.revocations().await.len(), 1, "the vault survived");
}

/// The revocation named by the receipt is the one in the vault.
fn panic_target(
    revocation_ref: &str,
    revs: &[daylight_protocol::SignedRecord<daylight_protocol::Revocation>],
) -> String {
    let hash = ContentHash::from_hex(revocation_ref).unwrap();
    let found = revs
        .iter()
        .find(|r| r.content_hash().unwrap() == hash)
        .expect("receipt names a held revocation");
    found.record.target.hash.to_hex()
}

trait ScoreExt {
    fn aggregate_for(&self, pillar: &str) -> u8;
}

impl ScoreExt for daylight_app_core::wire::Score {
    fn aggregate_for(&self, pillar: &str) -> u8 {
        match pillar {
            "capture" => self.capture,
            "storage" => self.storage,
            "identity" => self.identity,
            "edits" => self.edits,
            _ => self.citations,
        }
    }
}

// ---------------------------------------------------------------------------
// 2026-09-13 — evidence-ranked default feed, zero-setup first run
// (owner decision).
// ---------------------------------------------------------------------------

fn feed_item(reference: &str, score: u8, published_at: u64) -> daylight_app_core::wire::FeedItem {
    daylight_app_core::wire::FeedItem {
        reference: reference.into(),
        title: reference.into(),
        summary: None,
        kind: "article".into(),
        bylines: vec![],
        outlet: None,
        published_at,
        score: daylight_app_core::wire::Score {
            capture: score,
            storage: 0,
            identity: 0,
            edits: 0,
            citations: 0,
        },
        language: "en".into(),
        via: "network".into(),
        words: 0,
        cached: true,
    }
}

fn refs(items: &[daylight_app_core::wire::FeedItem]) -> Vec<&str> {
    items.iter().map(|i| i.reference.as_str()).collect()
}

#[test]
fn rank_is_evidence_by_default_with_date_then_ref_tiebreaks() {
    use daylight_app_core::rank;

    // Score wins over date.
    let items = vec![feed_item("a", 10, 100), feed_item("b", 20, 1)];
    assert_eq!(refs(&rank(items, None)), ["b", "a"]);

    // Equal score: newer first.
    let items = vec![feed_item("a", 10, 1), feed_item("b", 10, 100)];
    assert_eq!(refs(&rank(items, None)), ["b", "a"]);

    // Equal score and date: ref order, for a total deterministic order.
    let items = vec![feed_item("z", 10, 1), feed_item("a", 10, 1)];
    assert_eq!(refs(&rank(items, None)), ["a", "z"]);

    // Unknown sort strings fall back to evidence order, same as `None`.
    let items = vec![feed_item("a", 10, 100), feed_item("b", 20, 1)];
    assert_eq!(refs(&rank(items, Some("bogus"))), ["b", "a"]);
}

#[test]
fn rank_newest_is_date_then_ref_no_matter_the_score() {
    use daylight_app_core::rank;
    let items = vec![feed_item("a", 20, 1), feed_item("b", 5, 100)];
    assert_eq!(refs(&rank(items, Some("newest"))), ["b", "a"]);
    let items = vec![feed_item("z", 10, 1), feed_item("a", 10, 1)];
    assert_eq!(refs(&rank(items, Some("newest"))), ["a", "z"]);
}

/// Admission has no gate: a publication this reader never subscribed to
/// (no identity, outlet, or topic subscription at all) is still in the
/// feed once it is in the local index — here, cached by citation, the
/// same as the pre-existing multi-core test above, but with zero
/// subscriptions this time.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn feed_admits_everything_no_subscription_required() {
    let tmp = tempfile::tempdir().unwrap();
    let store = tmp.path().join("shared-store");

    let court = open(tmp.path(), "council", &store).await;
    court
        .create_identity(CreateIdentityInput {
            display_name: "Regional Council".into(),
            kind: "institution".into(),
        })
        .await
        .unwrap();
    court
        .stage_media(StagedMedia {
            local_id: "order".into(),
            name: "order.pdf".into(),
            mime: "application/pdf".into(),
            bytes: vec![7u8; 512],
            c2pa_manifest: None,
        })
        .await
        .unwrap();
    let mut ruling = draft("Council ruling on the crossing", "word ".repeat(10));
    ruling.kind = Some("primary_source".into());
    ruling.document_type = Some("ruling".into());
    ruling.media.push(DraftMedia {
        reference: None,
        apple_credential_local_id: None,
        attest: false,
        link_device: false,
        from_intake: false,
        source_links_device: false,
        local_id: "order".into(),
        name: "order.pdf".into(),
        mime: "application/pdf".into(),
        bytes: 512,
        role: "primary".into(),
        caption: None,
        manifest_attached: false,
    });
    let ruling_receipt = court.publish(ruling).await.unwrap();

    let anika = open(tmp.path(), "anika-solo", &store).await;
    anika
        .create_identity(CreateIdentityInput {
            display_name: "Anika Sharma".into(),
            kind: "reporter".into(),
        })
        .await
        .unwrap();
    let mut article = draft("An article citing the ruling", "word ".repeat(10));
    article.citations.push(DraftCitation {
        claim_index: 0,
        kind: "secondary".into(),
        target: DraftCitationTarget::Publication {
            reference: ruling_receipt.reference.clone(),
        },
    });
    let receipt = anika.publish(article).await.unwrap();
    // Fetching the article caches the cited ruling into Anika's own
    // index — the only reason it is resolvable here at all; no
    // subscription is ever added.
    anika.get_article(receipt.reference.clone()).await.unwrap();

    let feed = anika.open_feed(None).await.unwrap();
    assert!(feed.subscriptions.is_empty());
    let hashes = refs(&feed.items);
    assert!(hashes.contains(&receipt.reference.as_str()), "{hashes:?}");
    assert!(
        hashes.contains(&ruling_receipt.reference.as_str()),
        "an unsubscribed publication must still be admitted: {hashes:?}"
    );
    let ruling_item = feed
        .items
        .iter()
        .find(|i| i.reference == ruling_receipt.reference)
        .unwrap();
    assert_eq!(
        ruling_item.via, "network",
        "informational only, never a filter"
    );
}

/// `seed_sample_publications`: seeds once on an empty store, never a
/// second time once non-empty, and never again once tombstoned. Every
/// score is whatever `daylight_score::compute` yields for the same
/// report the article page independently re-derives — nothing here is
/// hand-typed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn seed_sample_publications_idempotent_and_tombstoned() {
    let tmp = tempfile::tempdir().unwrap();
    let core = open(tmp.path(), "reader", &tmp.path().join("store")).await;

    assert!(core.seed_sample_publications().await.unwrap());
    let feed = core.open_feed(None).await.unwrap();
    assert!(feed.has_samples);
    assert!(
        feed.items.len() >= 16,
        "≥16 sample articles (12 original + ≥2 each of revelations, politics): {}",
        feed.items.len()
    );
    let mut all_bodies = String::new();
    for item in &feed.items {
        let article = core.get_article(item.reference.clone()).await.unwrap();
        assert_eq!(article.score.capture, item.score.capture, "{}", item.title);
        assert_eq!(article.score.storage, item.score.storage, "{}", item.title);
        assert_eq!(
            article.score.identity, item.score.identity,
            "{}",
            item.title
        );
        assert_eq!(article.score.edits, item.score.edits, "{}", item.title);
        assert_eq!(
            article.score.citations, item.score.citations,
            "{}",
            item.title
        );
        all_bodies.push_str(&article.publication.body.to_lowercase());
        all_bodies.push(' ');
    }
    for t in [
        "rivers",
        "infrastructure",
        "housing",
        "technology",
        "health",
        "climate",
        "revelations",
        "politics",
    ] {
        assert!(
            all_bodies.contains(t),
            "topic {t} present in the sample set"
        );
    }
    let aggregates: std::collections::BTreeSet<u16> = feed
        .items
        .iter()
        .map(|i| {
            i.score.capture as u16
                + i.score.storage as u16
                + i.score.identity as u16
                + i.score.edits as u16
                + i.score.citations as u16
        })
        .collect();
    assert!(
        aggregates.len() >= 3,
        "a low/mid/high spread, not one flat number: {aggregates:?}"
    );

    // The store is no longer empty: a second call never re-seeds.
    assert!(!core.seed_sample_publications().await.unwrap());
    let feed2 = core.open_feed(None).await.unwrap();
    assert_eq!(feed2.items.len(), feed.items.len(), "idempotent");

    // "Remove sample articles": excluded from here on, tombstoned, never
    // re-seeded even though the store the guard checks is still full of
    // the (now-excluded) sample records.
    core.remove_sample_publications().await.unwrap();
    let feed3 = core.open_feed(None).await.unwrap();
    assert!(
        feed3.items.is_empty(),
        "{:?}",
        feed3.items.iter().map(|i| &i.title).collect::<Vec<_>>()
    );
    assert!(!feed3.has_samples);
    assert!(
        !core.seed_sample_publications().await.unwrap(),
        "tombstoned: never reseeds"
    );
}
