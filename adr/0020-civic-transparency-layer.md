# 0020. A civic transparency layer: bills, votes, commitments and verified constituents as Daylight records; receipts, never verdicts

- **Status:** Accepted. Decision 5 superseded by ADR-0025 (2026-11-08).
- **Acceptance:** Prospective. Accepted by the owner on 2026-11-08 ("accept them and continue"). The owner commissioned the layer (brief *Daylight: Civic Transparency and Witness Layer*, 2026-10-23) and set the build order ("early-warning alerts plus verified district counts" first). The record shapes, the hostile reader standard and the CLI-only fetch boundary below need the owner's confirmation.
- **Date:** 2026-10-24
- **Deciders:** owner (brief); this session (shape)
- **Sources:** `docs/DESIGN_CONTRACT_CIVIC.md`; `crates/daylight-civic`; `daylight_app_core::civic`; `crates/daylight-cli/src/bill.rs`; `docs/spec/DAYLIGHT_RECORDS_V1.md` §4.7, §5.22

> Redacted per ADR-0026: attribution only; the decision and its rationale are unchanged.

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

Daylight's chain (capture → store → sign → diff → cite) was built for journalism. The owner's brief extends it to legislation: the public should be able to see a bill's text change draft by draft, be warned while pressure still matters, see how many verified constituents of a district support or oppose it without anyone being named, and read what a member said beside how they voted.

The same brief asks for AI-written plain-language breakdowns, a "witness economy" with a possible sixth Score pillar, and bridging context notes. Two of those collide with Accepted decisions: ADR-0015 (no generated content) and the five locked pillars (CLAUDE.md "Hard rules", ADR-0006's single chain rule). Those collisions are not resolved here; they are open owner questions (Conflicts 17 and 18).

The layer also needs public data from Congress.gov, the FEC, the House Clerk and the Senate. Daylight's rule is no fetch to hosts outside the decentralized stack from readers or cores (the verifier contract's `no_fetch_to_non_fwn_hosts` invariant).

## Decision

1. **Civic records are ordinary Daylight records.** Six new signing contexts (`daylight.civic.{bill-version,breakdown,district-attestation,stance,context-note,note-rating}.v1`), each a `SignedRecord<T>` over RFC 8785 canonical bytes (ADR-0004). No new primitive, no key material in the crate. A `BillRecord` is a container like a claim batch, not a signed record.
2. **Receipts, never verdicts** (ADR-0007, ADR-0012). The layer's output is the official action verbatim with its link, the hash and diff of each text version, the count of verified stances, the quote beside the vote, the filing total beside its FEC URL. No adjective, grade or label about a bill, member, donor or constituent. The **hostile reader standard** (`docs/DESIGN_CONTRACT_CIVIC.md` §2) is enforced in code (`hostile_reader::check_statement`) and in review (`CONTRIBUTING.md`, PR template).
3. **One human, one voice, no names.** A stance counts only when its signature verifies, a district attestation for the same subject verifies and comes from an issuer in the counter's trusted set, and it is that subject's latest stance. `DistrictCount` carries numbers and rejection counts only. Anomaly detection flags beside the count; it never removes.
4. **Early-warning first.** `detect_alerts(prev, next)` over two fetched records; `early: true` marks events where pressure still matters. Delivery over x0x gossip is a seam (S-50); subscriptions stay on the device.
5. **External fetch lives only in the CLI.** `daylight bill fetch|votes|fec` are the only call sites for Congress.gov, FEC, clerk.house.gov and senate.gov. The crate parses; the app core serves records it already holds (today the sample, S-51); no reader surface fetches.
6. **Context notes are "context".** They sit outside the Score, become bridging only when raters who disagree elsewhere both rate them helpful, and are never labelled "disputed", "misleading" or "fact-check".
7. **Build order** per the owner: C-1 (alerts + counts) first, then the pressure layer (votes, response ledger, funding, consensus, impact, press kits), then claims and context notes. The witness economy (C-7) is not started.

## Alternatives considered

- **A separate service or product.** Rejected: the brief's value is that a bill version verifies with the same tools, keys and chain rule as an article. Nothing new to trust.
- **Fetching from the app core or the reader.** Rejected by the verifier invariant and by the reader-profiling guardrail: a reader opening a bill must not touch congress.gov.
- **Identity-bearing district counts** (who supports what). Rejected: the product is the number; naming constituents would make the layer a targeting list.

## Consequences

### Positive
- Every civic figure is auditable with the existing verifier: canonical bytes, context, key.
- The reader surface, the Tauri command, the fixture backend and the CLI share one wire type (`BillView`) and one record type.

### Negative
- Until S-51 closes, the app shows only the sample bill; real bills exist only through the CLI's JSON output.
- The owner's AI-breakdown ask cannot be built under ADR-0015; breakdowns are human-authored and signed (Conflict 18).
- Trusted attestation issuers are a policy input with no default (Conflict 19). Without one, every count is zero.

### Neutral
- Six more contexts in `contexts::ALL` (twenty-four). Records made before this ADR are unaffected.
- `daylight-civic` adds `chrono`, `similar` and `roxmltree` to the workspace.
