# Design Contract — Civic Transparency and Witness Layer

> Status: **Draft, code landed on the architecture line 2026-10-24.** Derives from `docs/northstar/NORTH_STAR.md` and the owner brief *Daylight: Civic Transparency and Witness Layer* (PDF, 2026-10-23). NORTH_STAR wins on conflict. Decisions: ADR-0020 (the layer), ADR-0021 (bill score on the five locked pillars; human-authored breakdowns). Code: `crates/daylight-civic`, `daylight_app_core::civic`, `daylight bill …` in the CLI, `apps/daylight/src/screens/Bill.tsx`.

## 1. What this layer is

Daylight proves where journalism came from. The civic layer applies the same chain to **public power**: a bill is captured from the official record, hashed, stored, signed and diffed draft by draft; the people who vote on it are shown beside what they said; the people who weigh in on it are counted only after a verified district attestation; and every figure on screen links to the document it came from.

It is a layer of **receipts, never verdicts** (ADR-0007, ADR-0012). Nothing here says a bill is good, a member is honest or a donor is suspect. It shows the record and stops.

## 2. The hostile reader standard

Every record, screen and sentence in this layer must survive a deeply biased reader from either side who is looking for the lie. Five rules, enforced in code by `daylight_civic::hostile_reader::check_statement` and in review by `CONTRIBUTING.md` and the PR template:

| Rule | Meaning | Check |
|---|---|---|
| Show, don't characterise | Quote the action, the vote, the filing. Never "shady", "generous", "corrupt", "clearly", "obviously". | banned-word list; verbatim action text |
| One number, one source | Each figure carries exactly one link to the primary document. No derived figure without the inputs shown. | `source_url` required on every statement, count, total |
| Symmetry on display | Whatever is shown for one party, member or side is shown for the other with the same fields, order and typography. | per-perspective breakdowns; same `LedgerRow` shape for every member |
| Grade-school language | Short sentences, common words, numbers spelled the way a reader says them. | copy review |
| No conclusions | The reader draws them. The page ends at the record. | no summary line, no "this means" |

Context notes (§7) are the one place a second voice appears. They are labelled **"context"**, never "disputed", "misleading" or "fact-check", and they sit outside the Score.

## 3. Phases

| # | Phase | State 2026-10-24 |
|---|---|---|
| C-1 | **Early-warning alerts + verified district counts** (owner: build first) | code landed: `bill`, `congress`, `diff`, `alerts`, `constituent`, `campaign`; CLI fetch/alerts/count; reader `/bill/:id`; Tauri `bill` command. Gossip delivery of alerts and Autonomi pinning wait on the mesh notice consumer (S-12) and the store backend (S-1). |
| C-2 | Bill Daylight Score + plain-language breakdown | `score` landed on the five locked pillars (ADR-0021); `Breakdown` is human-authored and signed (ADR-0015); constants provisional (S-5) |
| C-3 | Follow the beneficiaries | `funding` + `daylight bill fec` landed (FEC candidate crosswalk, cycle totals as one-number-one-source figures); lobbying (LDA) fetch not built |
| C-4 | Response tracker + promise ledger | `response` (said beside voted), `votes` (House Clerk + Senate roll-call XML), `impact`, `consensus`, `press_kit` landed; office-response intake not built |
| C-5 | Claim ledger | `claims` types landed |
| C-6 | Bridging context notes | `context_notes` types + bridging rule landed; rating transport not built |
| C-7 | Witness economy / citizen evidence vault | **not started**; gated on Conflict 17 (no sixth pillar) |

C-1 depends on signing (`daylight-identity`) and storage (`daylight-storage`), both real on this line. Nothing in C-* blocks F-*.

## 4. Records

All civic records are ordinary Daylight records (ADR-0004, spec §4): a `SignedRecord<T>` whose signature covers the RFC 8785 canonical bytes under one of six contexts added to `daylight_protocol::contexts` (spec §4.7, §5.22):

| Context | Record | Signer |
|---|---|---|
| `daylight.civic.bill-version.v1` | `BillVersionRecord` — label, code, date, `text_hash`, `source_url`, `fetched_at`, publisher | the identity that fetched and stored the text |
| `daylight.civic.breakdown.v1` | `Breakdown` — bill, `version_hash`, author, perspective, statements (each with `source_url`), `AuthorshipDeclaration`, `signed_at` | the human author |
| `daylight.civic.district-attestation.v1` | `DistrictAttestation` — subject, district, issuer, method, `issued_at`, `expires_at` | the attesting issuer |
| `daylight.civic.stance.v1` | `Stance` — bill, subject, district, position, pledged, `signed_at` | the constituent |
| `daylight.civic.context-note.v1` | `ContextNote` | the note's author |
| `daylight.civic.note-rating.v1` | `Rating` on a context note | the rater |

A `BillRecord` is a **container, not a record** (like a claim batch, spec §5.21): sponsor and cosponsors with bioguide ids, actions verbatim with their `source_url`, amendments, `versions: Vec<BillVersion>`, `primary_sources`, `breakdowns: Vec<SignedRecord<Breakdown>>`, `source_url`, `fetched_at`. Each `BillVersion` carries the text hash, optionally a `ContentRef` into `daylight-storage` and optionally the publisher's `Signature`; `signature_valid()` re-derives the `BillVersionRecord` and verifies it.

`DistrictCount` is derived, not signed, and carries **numbers only**: `support`, `oppose`, `pledged_support`, `pledged_oppose`, `verified_total`, `rejected: RejectedCounts` (wrong bill, wrong district, bad stance signature, no attestation, expired attestation, untrusted issuer, bad attestation signature, superseded). `count_district` accepts a stance only when (a) its signature verifies against the subject's identity, (b) a district attestation for that subject verifies, is from an issuer in `CountPolicy::trusted_issuers`, covers the stance's district and has not expired at `policy.now`, and (c) it is the subject's latest stance on that bill. One human, one voice.

## 5. Early-warning alerts

`alerts::detect_alerts(prev, next)` compares two fetched `BillRecord`s and emits one `Alert` per new official action that warrants one (`AlertKind`: introduced, referred to committee, committee hearing, committee markup, reported by committee, amendment offered / adopted / rejected, placed on calendar, floor vote scheduled, passed / failed chamber, presented to president, signed, vetoed, became law) plus `text_changed` for each new text version (with `+added −removed` lines and hunk count from `diff::diff_versions`). Procedural noise (`ActionKind::Other`) emits nothing. Every alert carries the verbatim action text, the date and the `source_url`. `early: true` marks the events where pressure still matters (introduction, referral, markup, a new text version); passage and enactment are `early: false`.

Routing (`alerts::route_alerts`) matches `Subscription`s by scope (`SubscriptionScope`: bill, sponsor, district, policy area) and yields `Delivery` rows for an `AlertSink` (`InMemorySink` today). Subscriptions are local; the subscriber's `IdentityId` never leaves the device. Delivery over x0x gossip is S-50.

## 6. The bill Daylight Score (ADR-0021)

Same five locked pillars, same `Score` type, same `ChainRule` rendering (ADR-0006). No sixth pillar. Each pillar 0..20:

| Pillar | Bill reading | Computation (provisional, S-5) |
|---|---|---|
| Capture Provenance | text captured from the official record, hash still matching | fraction of versions whose `source_url` is congress.gov / api.congress.gov / govinfo.gov and whose stored hash matches |
| Storage Integrity | versions stored through `daylight-storage` | fraction of versions with a `ContentRef` |
| Identity Verification | sponsor resolves in the official record; sponsors linked to FEC | `IDENTITY_SPONSOR_BASE` (10) if the sponsor has a bioguide id + `IDENTITY_FEC_MAX` (10) × fraction of sponsors with a `FundingLink` |
| Edit Integrity | every change between drafts is an attributable diff | fraction of versions with a valid publisher signature |
| Citation Density | every statement sourced | fraction of breakdown statements with a `source_url`; without breakdowns, `CITATIONS_PER_PRIMARY_SOURCE` (4) per linked primary source, capped |

`pillar_facts` supplies the one sentence under each link of the chain rule. Facts, never adjectives.

## 7. Breakdown and context notes

A **Breakdown** is a per-perspective, plain-language reading of one version of a bill. It is written and signed by a person (ADR-0015: Daylight publishes no generated content; the owner's brief asked for AI-written breakdowns, which conflicts with that Accepted ADR, Conflict 18). `verify_breakdown` requires the signature, an `AuthorshipDeclaration` with `no_generated_content`, a `source_url` on every statement and a clean `hostile_reader` pass. Perspectives are shown side by side with identical layout.

A **context note** is attached to a claim or record by any identity. It becomes "bridging" (`context_notes::bridging_status`) only when raters who disagree elsewhere both rate it helpful; the rule is the same shape as Community Notes but the label is always "context". Notes never change the Score.

## 8. Anti-astroturf (`campaign`)

`campaign::detect_anomalies` flags, never removes (`AnomalyPolicy`): bursts above `burst_multiplier × median` per `burst_window_ms`; one issuer vouching for more than `issuer_share` of attestations; `same_second_min` stances in one second; attestation-then-stance within `fast_follow_ms` for too large a share. Flags (`Anomaly`) appear beside the count with their inputs; `RateLimits` bound how many stances and attestations one subject or issuer may add per window (`stance_over_limit`, `attestation_over_limit`). Thresholds are provisional (Conflict 19).

## 9. Surfaces

- **Reader** `apps/daylight` route `/bill/:id` (`119-hr-1` = congress-type-number). Sections in order: Daylight Score (chain rule, hero scale) · What moved (alerts, early flag) · Verified constituents (numbers only, "no names") · Text versions (hash, stored, signed, congress.gov link, diff size; each version after the first opens on request to show what changed against the one before, every added and removed line verbatim with its line numbers, the `SEC.` / `TITLE` heading it sits under and both hashes, never a summary of the change) · On the record (said · voted · "vote matched the commitment: yes/no") · Primary sources · Official actions, verbatim (folded under one disclosure, since What moved already lists the steps that matter) · About this record. The Score's pillar sentences use the bill wording (`BILL_PILLAR_EXPLAIN`), and the page says the Score describes the paper trail, not the bill. Every external link opens in the system browser through the shell's opener and is named by where it goes ("Congress.gov", "House vote 145"); House roll calls open the Clerk's readable page for the vote whose XML the record holds; a sample link with no real target says so instead of underlining. The page ends at the record.
- **Core** `AppCore::bill(id)` serves the sample record (S-51) through the same `BillView` wire type the Tauri `bill` command and `FixtureBackend` share. `AppCore::bill_version_diff(id, index)` returns a `VersionDiffView` for one version, loaded only when the reader opens it, and refuses when either text no longer matches its hash.
- **CLI** `daylight bill {fetch, alerts, count, score, votes, fec, presskit}`. The CLI is the only open-web call site (Congress.gov, FEC, House Clerk, Senate LIS; S-53). Fetched bills are not yet ingested into the core (S-51).
- **Press kit** `press_kit(record, counts, ledger, alerts)` writes a Markdown story packet whose every sentence carries a citation and lists its own `violations` of the standard; it is a draft for a reporter to publish through `daylight publish --no-generated-content`, never published by Daylight.

## 10. NEVER

- Never a verdict, grade, label or adjective about a bill, member, donor or constituent.
- Never a name in a district count; never a subject id outside the signed stance itself.
- Never "disputed", "misleading", "false" or "fact-check" as a label. "Context" only.
- Never an AI-written breakdown, summary or note (ADR-0015).
- Never a sixth pillar; never a different chain rule for bills (ADR-0021, ADR-0006).
- Never a fetch to Congress.gov, FEC, the Clerk or the Senate from the app core or a reader surface.
- Never asymmetric display: if a field exists for one side it exists for all.

## 11. Open

Conflict 17 (sixth pillar / witness economy), Conflict 18 (AI breakdowns vs ADR-0015), Conflict 19 (trusted attestation issuers, anomaly thresholds, external hosts), Conflict 13 note (Apple Reference Image for citizen evidence) (open owner questions). Seams S-50..S-53 in `docs/ARCHITECTURE.md` §7.
