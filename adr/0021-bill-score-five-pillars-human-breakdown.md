# 0021. A bill's Daylight Score uses the five locked pillars and the same chain rule; no sixth pillar; breakdowns are written and signed by people

- **Status:** Accepted
- **Acceptance:** Prospective. Accepted by the owner on 2026-11-08 ("accept them and continue"). The brief floated a sixth "witness" pillar and AI-written breakdowns; both are deferred to the owner (Conflicts 17 and 18). The pillar mapping below ships as provisional constants (S-5).
- **Date:** 2026-10-24
- **Deciders:** this session, pending owner
- **Sources:** `crates/daylight-civic/src/score.rs`; `crates/daylight-civic/src/bill.rs` (`Breakdown`, `verify_breakdown`); CLAUDE.md "The five Daylight Score pillars are locked"; ADR-0006; ADR-0015

> Redacted per ADR-0026: attribution only; the decision and its rationale are unchanged.

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

The owner's brief (C-2) asks for a bill Daylight Score with a plain-language breakdown, and (C-7) suggests a sixth pillar for citizen witness evidence. CLAUDE.md locks the five pillars by name and order; adding one needs owner sign-off in the owner's decision log. ADR-0006 fixes a single chain-rule rendering for every score. ADR-0015 (Accepted) bans generated text on Daylight.

## Decision

1. **Same `Score`, same five pillars, same `ChainRule`.** A bill's score is `daylight_protocol::Score` computed by `daylight_civic::score::compute_bill_score` and rendered with `ChainRule scale="hero"` exactly as an article's. The reader page labels it "Daylight Score · bill". No bill-specific visualization.
2. **Pillar mapping** (each 0..20, provisional):

   | Pillar | What it reads for a bill |
   |---|---|
   | Capture Provenance | fraction of text versions fetched from the official record (congress.gov, api.congress.gov, govinfo.gov) whose stored hash still matches |
   | Storage Integrity | fraction of versions with a `ContentRef` in `daylight-storage` |
   | Identity Verification | 10 if the sponsor has a bioguide id in the official record, plus up to 10 scaled by the fraction of sponsors with an FEC crosswalk link |
   | Edit Integrity | fraction of versions carrying a valid publisher signature, so every diff between drafts is attributable |
   | Citation Density | fraction of verified-breakdown statements with a `source_url`; with no breakdown, 4 points per linked primary source, capped at 20 |

   `pillar_facts` supplies one factual sentence per link. Constants live in `daylight_civic::score::constants` and are provisional under S-5 with the article constants.
3. **No sixth pillar.** Witness evidence, if the owner wants it scored, must be expressed through the five pillars (a witness capture is Capture Provenance; a witness receipt is Edit Integrity, as ADR-0019 already does) or ratified as a pillar change in the owner's decision log. Until then C-7 does not start.
4. **Breakdowns are human-authored.** A `Breakdown` (`daylight.civic.breakdown.v1`) is signed by its author, carries an `AuthorshipDeclaration` with `no_generated_content`, names its perspective, and cites a `source_url` on every statement. `verify_breakdown` rejects anything else and runs the hostile reader check on the copy. Daylight does not generate, summarize or draft one. Perspectives render side by side with identical layout.

## Alternatives considered

- **A sixth "witness" pillar.** Deferred, not rejected: it changes a locked list, and the brief's witness economy is not designed yet (Conflict 17).
- **A bill-specific score shape or weights.** Rejected: ADR-0006's single chain rule is the point of the Score; a reader should not learn two vocabularies.
- **AI-written breakdowns with a disclosure.** Rejected under ADR-0015, which bans generated text regardless of disclosure. If the owner wants an exception for civic breakdowns, that is a supersession of ADR-0015, not an edit (Conflict 18).

## Consequences

### Positive
- One Score, one rule, one renderer. The TS mirror in `@daylight/ui` needed no change.
- A bill with no captured text scores zero on Capture, which is the truth.

### Negative
- Without human-written breakdowns the Citation pillar rests on primary-source links alone and tops out quickly.
- Identity Verification for a bill measures the sponsor's resolvability, not the sponsor's character, and must be explained that way in copy.

### Neutral
- Constants will move when the owner ratifies S-5; the mapping (what each pillar reads) is the decision here, not the numbers.
