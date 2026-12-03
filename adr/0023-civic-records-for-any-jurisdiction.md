# 0023. Civic records for any jurisdiction: one measure shape, one division id, one adapter per legislature

- **Status:** Accepted
- **Acceptance:** Prospective. Accepted by the owner on 2026-11-08 ("accept and approve all"). The owner set the goal on 2026-11-08 ("I would like for this app to be used anywhere globally so anyone can follow their local politics and news, at the local level and globally"). The shape below needs the owner's confirmation before any record in it is signed and published.
- **Date:** 2026-11-08
- **Deciders:** owner (goal); this session (shape)
- **Sources:** `crates/daylight-civic/src/bill.rs` (`BillId`, `BillType`, `Chamber`); ADR-0020; open owner question (Conflict 21)

> Redacted per ADR-0026: attribution only; the decision and its rationale are unchanged.

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

ADR-0020's records are shaped around the US Congress: `BillId { congress, bill_type, number }`, `BillType::{Hr, S, …}`, `Chamber::{House, Senate}`, sponsors keyed by bioguide id. A city council ordinance, a UK Commons bill, a Bundestag Drucksache, a state assembly bill or an EU procedure does not fit, and every one of them is something a reader may want to follow.

No record in the ADR-0020 shapes has been signed onto the mesh yet (S-51 is open), so this is the cheapest moment to generalise.

## Decision

1. **A measure is identified by a jurisdiction, a session and the legislature's own identifier**, kept verbatim: `MeasureId { division: DivisionId, body: String, session: String, local_id: String }`. Examples: `ocd-division/country:us` · `us-congress` · `119` · `HR 1`; `ocd-division/country:gb` · `uk-parliament` · `2024-25` · `Bill 12`; `ocd-division/country:us/state:ca/place:oakland` · `oakland-city-council` · `2026` · `26-0117`. The legislature's own label is the truth; Daylight never renames it.
2. **Divisions use Open Civic Data division ids** (`ocd-division/country:xx/...`), a public, extensible, country-neutral scheme. Where a place has none yet, a Daylight-namespaced id under the same grammar is allowed and logged as a seam.
3. **Chambers, stages and actions are strings with a small normalised kind beside them.** `stage_label` stays verbatim ("Second reading", "Reported by committee", "Erste Beratung"); `kind` is one of a short list (introduced, committee, amended, passed_body, failed_body, enacted, vetoed, withdrawn, other) used only for alerts and sorting. A kind never replaces the label on screen.
4. **People are keyed by the source's own id** (`person_ids: {scheme: id}`: bioguide, UK member id, Wikidata QID…), with no Daylight-invented id for a public figure.
5. **One adapter per source**, all operator-side (ADR-0020 §5 is unchanged: readers and cores never fetch the open web). First adapters, in order: US Congress (exists), US state legislatures (Open States), UK Parliament (bills and members APIs), then city councils on Legistar/Granicus. Each adapter maps into the one shape; nothing downstream knows which country a record came from.
6. **The US-specific types stay as an adapter detail.** `BillId` becomes `MeasureId` with a `us-congress` adapter that fills it; the reader route becomes `/measure/:division/:body/:session/:local_id` with the old `/bill/119-hr-1` redirecting.
7. **Receipts stay jurisdiction-neutral.** Conflict 21's receipts (who to call, late additions, laws touched, lobbying, cost) exist where the place publishes the underlying record and are simply absent where it does not, with a line saying the place does not publish it. Never a substitute from an unofficial source presented as official.
8. **Language.** Records hold the source text verbatim in its language with a BCP 47 tag. Daylight does not machine-translate (ADR-0015); a human translation is a separate signed record pointing at the original.

## Alternatives considered

- **Keep the US shape and add a parallel type per country.** Rejected: every screen, alert and score would fork per country.
- **Invent Daylight ids for places and people.** Rejected: OCD ids and the sources' own member ids already exist, and a Daylight id would be one more thing to trust.
- **Machine translation for cross-border reading.** Rejected under ADR-0015.

## Consequences

### Positive
- A city ordinance and a national bill are read, scored (ADR-0021 mapping is jurisdiction-neutral) and diffed with the same tools.
- Following a place is one division id, which the reader can pick on the device with nothing sent anywhere.

### Negative
- Coverage depends on what each place publishes in machine-readable form; many councils publish PDFs only. Those adapters are slower to write and some places will show little.
- The bill-specific pieces built so far (`BillId`, `BillType`, `Chamber`, the `/bill/` route) need a migration before S-51 closes.

### Neutral
- The signing contexts in ADR-0020 keep their names; the payload changes before first publication, so no version bump is needed if this is accepted before S-51 closes.
