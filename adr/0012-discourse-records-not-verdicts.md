# 0012. Challenges, responses and forecasts are signed records; nothing scores them

- **Status:** Accepted — owner delegated the decision 2026-09-05 ("go with what you feel fulfills the cause best"); accepted as recorded here
- **Acceptance:** Retrospective — implemented in `daylight-protocol::discourse`, `daylight-publish::{discourse,index}`, 2026-09-05
- **Date:** 2026-09-05
- **Deciders:** owner
- **Sources:** owner question 2026-09-05 ("enforce honesty for the sake of humanity getting access to the most honest information possible"); `docs/PRODUCT_PLAN.md` §1.2; ADR-0007; ADR-0010; NORTH_STAR anti-scope (not a moderation service, no verdicts)

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

Provenance proves what an artifact is. It cannot say whether a claim is
true, and ADR-0010 deliberately refuses to slash on falsity. Something
must still let people contest a claim in a way that is durable, signed,
and visible on the article forever, without Daylight becoming the judge.
And there is exactly one situation where "was it true" becomes checkable
without a judge: when the author fixes the test in advance.

## Decision

1. **`Challenge`**: any non-source identity may sign an objection to one
   quoted passage of one publication version, with citations. It renders
   on the article's evidence panel whether or not the author answers.
2. **`Response`**: a byline identity answers with `Accepted` (pointing at
   the correction edit), `Disputed` (with citations) or `Acknowledged`.
3. **`Forecast` / `ForecastResolution`**: a falsifiable statement with a
   resolution date and named source; the named resolver (default: the
   author) signs the outcome with evidence.
4. **Corrections bind to the original.** Every edit sets a
   `supersedes/<previous hash>` pointer, so a correction is discoverable
   from any earlier version's hash, and can follow the original wherever
   it is rendered.
5. **Counts, not scores.** Clients show a byline's publications,
   corrections, retractions, challenges (received / accepted / disputed /
   unanswered) and forecasts (made / true / false / void) as linked
   counts. No number ranks a person. Nothing here is an input to the
   Score. Daylight never resolves a challenge.

## Consequences

### Positive
- "The story was false" has a home: in the open, by people, with
  evidence, permanently attached to the exact version disputed.
- A forecast track record is the most honest reputation a person can
  hold, and it is computed by anyone from public records.

### Negative
- Challenge spam is possible. The mitigations are the challenger's own
  public track record and client-side filters (minimum challenger
  attestation level), never platform removal.
- Counts without context can mislead; a high correction rate may mean
  carelessness or candour. The UI must show the records, not only the
  numbers.
- Forecast resolvers can be wrong or partial; the evidence citations and
  the resolver's own record are the only remedies.

### Neutral
- Adding a record type meant adding four signing contexts (ADR-0004).
