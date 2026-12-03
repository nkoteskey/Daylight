//! Sample publications for a first run where no reporter has published
//! anything yet (owner decision, 2026-09-13: zero-setup
//! first run, evidence-ranked default feed). Without this, the Tauri
//! path's `DevFs` store is empty on first launch and the feed is blank.
//!
//! Every publication here is signed by a throwaway sample identity —
//! never the reader's own — and carries `source: "sample"` bylines that
//! are plainly fictional (no real people, outlets, or places-as-news).
//! **No score is hand-typed**: every article goes through the same
//! `publish` → verify → `daylight_score::compute` path as anything a
//! reporter publishes, so its score is whatever the evidence in it earns.
//! Capture Provenance reads 0 for all of them: their media carry no C2PA
//! manifests, so the c2pa-rs verifier (ADR-0014) has nothing to verify.
//! That is honest, not a limitation of the sample set.
//!
//! Seeding runs once, automatically, the first time [`AppCore::open_feed`]
//! finds the store empty. "Remove sample articles" in Settings sets a
//! tombstone in [`crate::state::LocalState`] (never in the browser) so
//! the set never comes back, even though the signed records themselves
//! stay in the content-addressed store (Autonomi content is permanent;
//! ADR-0005) — the tombstone only stops the feed admitting them.

use daylight_identity::Identity;
use daylight_protocol::{
    AttestationClaim, Citation, CitationKind, CitationTarget, IdentityKind, PublicationKind,
};
use daylight_publish::{publish, MediaInput, PublishRequest};

use crate::error::Result;
use crate::AppCore;

/// One sample byline: display name, kind, and how much attestation
/// evidence it carries (varies the Identity Verification pillar so the
/// sample set's scores actually spread, per the same evaluator every
/// real byline uses).
struct SampleAuthor {
    name: &'static str,
    kind: IdentityKind,
    /// Self-issued domain attestation.
    domain: Option<&'static str>,
    /// Outlet-endorsement issuer index into the authors list, and role.
    endorsed_by: Option<(usize, &'static str)>,
}

/// One sample publication. `citation_urls.len()` is the main score lever
/// available honestly today (capture and storage are seam-limited, see
/// the module doc): 0 citations reads low, 1 reads mid, 2+ saturates the
/// Citation Density pillar.
struct SampleArticle {
    author: usize,
    kicker: &'static str,
    title: &'static str,
    summary: &'static str,
    body: &'static str,
    citation_urls: &'static [&'static str],
    /// Days before "now" this was published; spreads the feed over ~3 weeks.
    days_ago: u64,
    primary_source: bool,
}

const AUTHORS: &[SampleAuthor] = &[
    // 0: fully attested — a self-verified domain plus an outlet endorsement.
    SampleAuthor {
        name: "Priya Nandy",
        kind: IdentityKind::Reporter,
        domain: Some("nandy.example"),
        endorsed_by: Some((3, "Staff reporter")),
    },
    // 1: no attestation evidence at all.
    SampleAuthor {
        name: "Callum Okafor",
        kind: IdentityKind::Reporter,
        domain: None,
        endorsed_by: None,
    },
    // 2: one self-attested layer only.
    SampleAuthor {
        name: "Yuki Tanaka",
        kind: IdentityKind::Reporter,
        domain: Some("tanaka.example"),
        endorsed_by: None,
    },
    // 3: the outlet that endorses Priya.
    SampleAuthor {
        name: "Northgate Dispatch",
        kind: IdentityKind::Outlet,
        domain: Some("northgate.example"),
        endorsed_by: None,
    },
    // 4: the institution that publishes the sample primary source.
    SampleAuthor {
        name: "Coastal Records Bureau",
        kind: IdentityKind::Institution,
        domain: Some("coastalrecords.example"),
        endorsed_by: None,
    },
];

const ARTICLES: &[SampleArticle] = &[
    SampleArticle {
        author: 0,
        kicker: "Rivers",
        title: "Sample: the channel that moved without a survey",
        summary: "A fictional tributary shifts course over three seasons while the official survey sheet stays unrevised.",
        body: "Fishing crews on the fictional Meridian reach say the channel has drifted north for three years running. The regional survey sheet, last revised four years ago, shows no change. Two independent satellite passes obtained for this piece place the shift at just over a kilometre. The agency responsible for the survey did not respond to three written requests for comment before publication.",
        citation_urls: &["https://example.org/records/meridian-survey-2021", "https://example.org/records/meridian-satellite-pass"],
        days_ago: 1,
        primary_source: false,
    },
    SampleArticle {
        author: 1,
        kicker: "Rivers",
        title: "Sample: boatmen say the crossing is not where the map says",
        summary: "A second outlet's reporting on the same fictional river, from the crossing itself.",
        body: "Three boat operators on the fictional Meridian reach describe a crossing that has moved twice in living memory. None of them have seen a surveyor in that time. The regional commission's interim order gives the agency 120 days to file a revised sheet; the deadline falls in the middle of the crossing season.",
        citation_urls: &["https://example.org/records/meridian-commission-order"],
        days_ago: 4,
        primary_source: false,
    },
    SampleArticle {
        author: 4,
        kicker: "Rivers · Primary source",
        title: "Sample: interim order on the Meridian reach survey petition",
        summary: "The fictional Coastal Records Bureau's own order, published as a primary source.",
        body: "The Bureau has considered the petition of the Meridian Boatmen's Association and directs the regional survey agency to file a revised channel sheet within 120 days. The Bureau makes no finding on the magnitude of any channel shift at this stage; that is a matter for the survey.",
        citation_urls: &[],
        days_ago: 6,
        primary_source: true,
    },
    SampleArticle {
        author: 2,
        kicker: "Infrastructure",
        title: "Sample: the inspection report nobody can produce",
        summary: "A fictional footbridge was inspected four years ago. No agency can find the file.",
        body: "The footbridge at a fictional crossing called Lower Fenn was last inspected four years ago, by every agency's own account. None of them can produce the report. Two agencies say a third holds it; the third says it never received it.",
        citation_urls: &[],
        days_ago: 8,
        primary_source: false,
    },
    SampleArticle {
        author: 1,
        kicker: "Infrastructure",
        title: "Sample: the tunnel that reopened without its ventilation report",
        summary: "A fictional transit tunnel reopened on schedule; its ventilation recertification did not.",
        body: "A fictional transit authority reopened the Harrow Street tunnel on schedule this month. The ventilation recertification the authority's own manual requires before reopening was filed nine days later, according to the timestamped filing obtained for this piece and a maintenance log corroborating the gap.",
        citation_urls: &["https://example.org/records/harrow-tunnel-filing", "https://example.org/records/harrow-tunnel-maintenance-log"],
        days_ago: 10,
        primary_source: false,
    },
    SampleArticle {
        author: 0,
        kicker: "Housing",
        title: "Sample: rent registry gaps in a fictional district",
        summary: "A borough's public rent registry is missing a third of the buildings a companion dataset lists as occupied.",
        body: "A fictional borough's rent registry lists roughly two thousand buildings. A companion occupancy dataset, obtained for this piece, lists closer to three thousand at the same addresses. The borough's housing office attributes the gap to a backlog it says predates the current registry software.",
        citation_urls: &["https://example.org/records/fictional-borough-registry"],
        days_ago: 12,
        primary_source: false,
    },
    SampleArticle {
        author: 1,
        kicker: "Housing",
        title: "Sample: the waiting list that does not shrink",
        summary: "A fictional housing authority's public waiting list has not shortened in three years of reported placements.",
        body: "A fictional regional housing authority reports placing applicants every quarter for three years. Its public waiting list total has not shortened over the same period. The authority says its reporting counts placements differently from how the list itself is tallied, and that a reconciliation is planned.",
        citation_urls: &[],
        days_ago: 14,
        primary_source: false,
    },
    SampleArticle {
        author: 2,
        kicker: "Technology",
        title: "Sample: the outage log a vendor stopped publishing",
        summary: "A fictional municipal software vendor quietly stopped publishing its public outage log this year.",
        body: "A fictional vendor supplying permit software to dozens of municipal governments stopped updating its public outage log early this year, according to an archived copy and the vendor's own status-page history obtained for this piece. The vendor says outages are now reported directly to customers.",
        citation_urls: &["https://example.org/records/permit-vendor-status-archive", "https://example.org/records/permit-vendor-status-history"],
        days_ago: 16,
        primary_source: false,
    },
    SampleArticle {
        author: 0,
        kicker: "Technology",
        title: "Sample: a facial-recognition pilot with no public evaluation",
        summary: "A fictional transit agency ran a facial-recognition pilot for a year with no public accuracy evaluation on file.",
        body: "A fictional transit agency confirms it ran a facial-recognition pilot at two stations for a year. No public accuracy evaluation is on file with the agency's own oversight board, which says it was never asked to review the pilot before it began.",
        citation_urls: &[],
        days_ago: 18,
        primary_source: false,
    },
    SampleArticle {
        author: 1,
        kicker: "Health",
        title: "Sample: a clinic closure list that is three months stale",
        summary: "A fictional health department's public clinic directory still lists two clinics that closed in the spring.",
        body: "A fictional regional health department's public clinic directory still lists two clinics that closed in the spring, according to the closures' own landlords and a change-of-address filing obtained for this piece. The department says the directory is updated quarterly.",
        citation_urls: &["https://example.org/records/clinic-directory-change-filing"],
        days_ago: 19,
        primary_source: false,
    },
    SampleArticle {
        author: 2,
        kicker: "Health",
        title: "Sample: the water-testing gap in a fictional county",
        summary: "A fictional county tested well water for one contaminant class and not another for six years running.",
        body: "A fictional county's annual well-water testing program has covered one contaminant class for six years running while a second, required by the county's own ordinance, went untested, per the ordinance text and six years of the program's own published results obtained for this piece.",
        citation_urls: &["https://example.org/records/county-ordinance-text", "https://example.org/records/county-testing-results-archive"],
        days_ago: 20,
        primary_source: false,
    },
    SampleArticle {
        author: 0,
        kicker: "Climate",
        title: "Sample: the flood map that predates the last three floods",
        summary: "A fictional town's official flood map predates three floods its own emergency logs recorded since.",
        body: "A fictional town's official flood-risk map was last revised seven years ago. The town's own emergency-response logs record three floods reaching addresses the map marks as outside the risk zone, per the logs and a follow-up survey obtained for this piece.",
        citation_urls: &["https://example.org/records/fictional-town-emergency-logs", "https://example.org/records/fictional-town-followup-survey"],
        days_ago: 21,
        primary_source: false,
    },
    SampleArticle {
        author: 1,
        kicker: "Climate",
        title: "Sample: a heat-shelter list with three closed addresses",
        summary: "A fictional city's public heat-shelter list names three addresses that closed last year.",
        body: "A fictional city's public heat-shelter list, published ahead of this year's warm season, names three addresses that closed last year. The city's own facilities office confirms the closures and says an update is pending.",
        citation_urls: &[],
        days_ago: 22,
        primary_source: false,
    },
    SampleArticle {
        author: 2,
        kicker: "Revelations",
        title: "Sample: the budget line item redacted for six years, unredacted by mistake",
        summary: "A records request for a fictional agency's budget returned one year's copy with the redaction layer stripped, showing a line item withheld from every other year on file.",
        body: "A routine records request for six years of a fictional transit agency's line-item budget returned five files with one recurring category blacked out and a sixth, filed the same week, with the redaction layer still editable. The unredacted copy shows the withheld category is a standing contract with a vendor never named in the agency's public procurement log, obtained for this piece alongside the five redacted files it was compared against. The agency says the release was an error and declined to say why the category is withheld from the other five years.",
        citation_urls: &["https://example.org/records/fictional-transit-budget-unredacted", "https://example.org/records/fictional-transit-procurement-log"],
        days_ago: 23,
        primary_source: false,
    },
    SampleArticle {
        author: 0,
        kicker: "Revelations",
        title: "Sample: what a leaked inspection log shows about the ferry contract",
        summary: "An internal inspection log obtained for this piece shows a fictional ferry operator failed four of six safety checks the year before its contract was renewed without competition.",
        body: "An internal inspection log for a fictional regional ferry operator, obtained for this piece and cross-checked against the operator's own maintenance filings, shows four of six annual safety checks were marked failed the year before the operator's contract was renewed without a competing bid. The renewal notice, filed the same quarter, cites the operator's 'strong safety record.' The regulator that produced the log declined to say whether the renewal panel saw it.",
        citation_urls: &["https://example.org/records/fictional-ferry-inspection-log", "https://example.org/records/fictional-ferry-renewal-notice"],
        days_ago: 24,
        primary_source: false,
    },
    SampleArticle {
        author: 1,
        kicker: "Politics",
        title: "Sample: a campaign finance report that lists a defunct company as a donor",
        summary: "A fictional council candidate's finance report lists a maximum donation from a company dissolved two years before the filing date.",
        body: "A fictional city-council candidate's quarterly campaign finance report lists a maximum individual-limit donation from a company that state dissolution records, obtained for this piece, show was dissolved two years before the filing date. The candidate's treasurer says the donor's name was carried over from a prior cycle's template and the funds themselves came from an individual; an amended filing has not been made as of publication.",
        citation_urls: &["https://example.org/records/fictional-dissolution-registry", "https://example.org/records/fictional-candidate-finance-report"],
        days_ago: 25,
        primary_source: false,
    },
    SampleArticle {
        author: 2,
        kicker: "Politics",
        title: "Sample: a council member's voting record contradicts their own newsletter",
        summary: "A fictional council member's constituent newsletter describes opposing a zoning measure the chamber's own roll-call record shows they voted for.",
        body: "A fictional city council member's constituent newsletter, sent the week after a contested zoning vote, describes having 'stood against' the measure. The chamber's own published roll-call record, obtained for this piece, lists the member's vote as in favor. The member's office says the newsletter described an earlier committee position rather than the floor vote, though the newsletter itself does not draw that distinction.",
        citation_urls: &["https://example.org/records/fictional-council-roll-call"],
        days_ago: 26,
        primary_source: false,
    },
];

impl AppCore {
    /// Seed the sample set when the store holds zero publications and
    /// the tombstone from a prior removal is not set. Idempotent: safe
    /// to call on every `open_feed`. Returns whether it seeded.
    pub async fn seed_sample_publications(&self) -> Result<bool> {
        {
            let st = self.inner.state.read().await;
            if st.sample_removed {
                return Ok(false);
            }
        }
        {
            let records = self.inner.records.read().await;
            if !records
                .of_kind(daylight_publish::signed::RecordKind::Publication)
                .is_empty()
            {
                return Ok(false);
            }
        }

        let now = self.now();
        let mut identities: Vec<Identity> = Vec::with_capacity(AUTHORS.len());
        for a in AUTHORS {
            let identity = Identity::create(a.name, a.kind, now)?;
            self.publish_identity_document(identity.document()).await?;
            identities.push(identity);
        }
        for (i, a) in AUTHORS.iter().enumerate() {
            if let Some(domain) = a.domain {
                let att = identities[i].attest(
                    identities[i].id(),
                    AttestationClaim::DomainVerified {
                        domain: domain.to_string(),
                    },
                    now,
                    None,
                )?;
                let content = self.store_record(&att).await?;
                // Domain and cross-platform claims need an off-network
                // proof check before the trust evaluator counts them
                // (`daylight-trust`); a sample identity's fictional
                // domain is "checked" here, once, at seed time — never
                // for a real byline (seam S-21).
                self.record_external_proof(&content.hash.to_hex(), now)
                    .await?;
            }
            if let Some((issuer, role)) = a.endorsed_by {
                let att = identities[issuer].attest(
                    identities[i].id(),
                    AttestationClaim::OutletEndorsement {
                        role: role.to_string(),
                    },
                    now,
                    None,
                )?;
                self.store_record(&att).await?;
            }
        }

        let mut seeded = Vec::with_capacity(ARTICLES.len());
        for art in ARTICLES {
            let author = &identities[art.author];
            let citations: Vec<Citation> = art
                .citation_urls
                .iter()
                .map(|url| Citation {
                    claim: art.summary.to_string(),
                    target: CitationTarget::Url {
                        url: url.to_string(),
                        archived: None,
                    },
                    kind: CitationKind::Secondary,
                })
                .collect();
            let mut media = Vec::new();
            let kind = if art.primary_source {
                media.push(MediaInput {
                    apple_credential: None,
                    attest: None,
                    reference: None,
                    bytes: format!("sample document: {}", art.title).into_bytes(),
                    mime: "application/pdf".into(),
                    role: daylight_protocol::MediaRole::Primary,
                    caption: Some("The signed original, as a sample document.".into()),
                    c2pa_manifest: None,
                });
                PublicationKind::PrimarySource {
                    document_type: "ruling".into(),
                    official_reference: None,
                }
            } else {
                PublicationKind::Article
            };
            let req = PublishRequest {
                authorship: Some(daylight_protocol::AuthorshipDeclaration::v1()),
                title: art.title.to_string(),
                summary: Some(art.summary.to_string()),
                body_markdown: format!("*{}*\n\n{}", art.kicker, art.body),
                language: "en".into(),
                media,
                citations,
                co_bylines: Vec::new(),
                edit: None,
                tip_split: None,
                kind,
            };
            let published_at = now.saturating_sub(art.days_ago.saturating_mul(86_400_000));
            let published = publish(&*self.inner.store, author, req, published_at).await?;
            let bytes = published.record.canonical_bytes()?;
            self.ingest(
                &bytes,
                published.content.address.as_ref().map(|a| a.0.as_str()),
            )
            .await?;
            for m in &published.record.record.media {
                if let Some(a) = &m.content.address {
                    self.remember_locator(&m.content.hash, &a.0).await;
                }
            }
            seeded.push(published.content.hash.to_hex());
        }

        {
            let mut st = self.inner.state.write().await;
            st.sample_publications.extend(seeded);
        }
        self.save_state().await?;
        Ok(true)
    }

    /// "Remove sample articles" (Settings): tombstone the sample set so
    /// the feed stops admitting it and it is never re-seeded. The signed
    /// records themselves are not deleted from the content-addressed
    /// store (ADR-0005: storage is permanent) — only the feed's
    /// admission step excludes them from here on.
    pub async fn remove_sample_publications(&self) -> Result<()> {
        {
            let mut st = self.inner.state.write().await;
            st.sample_removed = true;
        }
        self.save_state().await
    }
}
