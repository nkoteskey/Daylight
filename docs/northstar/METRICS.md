# Metrics

> The only numbers that matter. If it's not here, agents shouldn't optimize for it.

## North-star metric

The single number that, if it moves, the business is working. Pick one.

- **Metric:** <TODO> Owner to set. Candidate: **median Daylight Score across all published articles in the trailing 30 days**, weighted by reads. Rationale: directly measures the structural verifiability bar Daylight exists to raise. Alternative candidate: **count of independent investigative outlets actively publishing through Daylight in the trailing 30 days** — measures real adoption by the primary persona.
- **Current:** 0 (pre-launch)
- **Target (12mo):** <TODO> Owner to set.
- **Why this one:** <TODO> Owner to confirm. Daylight is provenance-first; the score is the public contract; movement of the median proves either (a) more publishers cleared the bar, or (b) the bar moved up because the verification stack improved.

## Input metrics (2-4)

Things you can actually move that feed the north-star metric.

| Metric | Current | Target | Updated |
|---|---|---|---|
| <TODO> Independent investigative outlets onboarded | 0 | <TODO> | 2026-05-03 |
| <TODO> Verified outlet identity attestations issued | 0 | <TODO> | 2026-05-03 |
| <TODO> Source intake completion rate (started → submitted) | n/a | <TODO> | 2026-05-03 |
| <TODO> Reader tip volume routed via x402 (USDC, monthly) | $0 | <TODO> | 2026-05-03 |

## Guardrails

Numbers you must NOT break while chasing the others. Quality floors.

- **Platform fee on reader tipping = 0%.** Always. (Encoded in `Do Not Touch Without Approval`.)
- **Zero ad impressions.** No advertising of any kind.
- **Zero reader profiling fields.** No tracking, no analytics tied to reader identity, no engagement-optimized ranking.
- **Source intake p99 reachability ≥ 99.9% across the trailing 30 days, including offline queue + transport-fallback paths.** A source intake that fails is a press-freedom failure.
- **PQC primitives only on identity + source channels.** Zero classical-fallback code paths in production.
- **Article storage permanence.** Once published and pinned, no silent removal. Edits are public and scrubbable.

## Vanity metrics to ignore

Explicit list so agents don't drift into optimizing them.

- Total registered readers (not a measure of journalism quality or reach).
- Time-on-page, scroll depth, session length (not in scope; we don't track engagement).
- Follower counts surfaced as social proof (deliberately not surfaced).
- DAU / WAU / MAU on the reader app (we are not optimizing for habit-forming).
- App Store ranking on iOS (the iOS build is one of five targets, not the primary surface).
- Crypto / token-related metrics (no Daylight token; ANT and USDC are infrastructure, not KPIs).
