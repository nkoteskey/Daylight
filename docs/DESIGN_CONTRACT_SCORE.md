# DESIGN_CONTRACT — Daylight Score

> Contract for the Daylight Score visualization and computation. Derives from `docs/northstar/NORTH_STAR.md` (Pillar 1 + Taste section), `docs/DESIGN_BRIEF.md`, and ADR-0006 (the chain rule; reference: candidate A in `docs/design/score-candidates-2026-09-04.html`; implemented in `packages/ui/src/ChainRule.tsx` and `packages/embed/src/chain-rule.ts`). Conflict resolves to NORTH_STAR.
>
> **Halt-on-uncertainty zone.** Pillar weights and the aggregation function are TBD pending owner sign-off. Do not commit numeric weights without an ADR in `adr/`.

## The single line

The Daylight Score is the evidence chain drawn as a rule: five links, each lit to its pillar. The number is secondary to the picture. (ADR-0006, owner-accepted 2026-09-04.)

## The chain rule (canonical rendering, ADR-0006)

Reference: candidate A in `docs/design/score-candidates-2026-09-04.html`.

- **Form.** One horizontal rule made of five equal segments ("links") in locked pillar order, separated by a gap. No sun, no horizon, no beams, no fill direction. It is a typographic rule, so it sits where a rule sits: under the headline/byline on an article, under the title on a feed card, alone at hero scale.
- **Per-link luminance.** `t = pillar / 20`. Each link is a dim base (`--dim`, predawn haze: `#2A2118` on night, `#EADFC6` on paper) with an amber overlay (`--amber-bright #F4B860` on night, `--amber-deep #C77A28` on paper) at opacity `t`, plus a glow `0 0 (10px × t)` at `rgba(244,184,96, 0.55 × t)`. A link at 0 is still visible as haze — absence of evidence is not absence of the pillar.
- **Scales.** Inline (article): 3px tall, 6px gaps, mono number `NN / 100` right-aligned on the same line, labels row beneath with the five names and their values. Feed card: 2px tall, number only. Hero/share: 8px tall, 10px gaps, number at 40px mono.
- **Labels (the legend; owner sign-off 2026-11-07, "enlarge + explain").** A legend sits under the rule. Pillar names are unchanged (locked) and set in `--ff-sans` at 15px, sentence case, with no tracking. *Full* legend (the default: evidence panel, Desk, Bill): one row per pillar with the name (weight 600, `--ink`), the value as "N of 20" (`--ink-2`, mixing toward the text-safe amber `--lit-ink` by `t`), and one plain sentence of what the pillar checks (`PILLAR_EXPLAIN` / `PILLARS[].explain`; see `docs/PLAIN_WORDS.md`). *Compact* legend (article page, under the byline): short names and values in a wrapping row. Feed cards show no legend. Each legend entry is the control that opens its fact. Was: 11px, 0.08em tracking, uppercase, `--ink-3`, value in mono.
- **Number.** `--ff-mono`, always with "/ 100", never larger than the rule's visual weight at hero scale, never bold on inline.
- **Never.** Traffic-light colours; a single continuous fill that reads as progress; a percentage sign; stars; a ring.
- **Motion.** Opacity transitions ≤ 400 ms on value change; none on first paint; honour `prefers-reduced-motion`.
- **Copy under the rule** (tap/hover per link) states what is known: "Capture: 4 of 5 media items verified", never a verdict.


## Brand lock

The chain rule is on the North Star's `Do Not Touch Without Approval` list: any change to the visual form needs owner sign-off. Locked with it (ADR-0006):

- **The metaphor is daylight.** Light shed on the evidence chain; the reader sees which links are there.
- **Warm amber on deep navy.** The amber dims toward predawn haze as a pillar falls; it never turns red, yellow or green.
- **The number is secondary** to the rule.
- **Never** a meter, gauge, progress ring or star rating.

## The five pillars (LOCKED)

Renaming, splitting, merging, or adding requires owner sign-off (Do Not Touch list). Order is locked — it is the link order in the chain rule.

| # | Pillar | What it measures | Primary input |
|---|---|---|---|
| 1 | **Capture Provenance** | Strength of the C2PA chain from capture to publication for each piece of evidence in the article. | `daylight-c2pa` verification of manifests stored in Autonomi alongside media. |
| 2 | **Storage Integrity** | Content-addressed durability — every referenced asset resolves to a deterministic Autonomi address; edits are public, scrubbable events, never silent overwrites. | Autonomi address resolution + edit-history chain. |
| 3 | **Identity Verification** | Aggregate strength of the byline's attestation stack. | `DESIGN_CONTRACT_VERIFICATION.md` aggregate. |
| 4 | **Edit Integrity** | Public scrubbable edit history exists and is intact. Every edit is a signed event; no silent overwrites. | `daylight-ingest` edit-history chain. |
| 5 | **Citation Density** | Citations exist, link to primary sources, and are themselves verifiable (each citation target is a Daylight identity / Autonomi address or a documented external source). | Citation graph from `daylight-ingest`. |

## Aggregation — prototype contract (awaiting owner ratification)

**The canonical UI prototype** (`docs/design/daylight/project/daylight-extras.jsx`) specifies the scoring algorithm directly. Per the goal brief, "drift = design wins unless logged as an owner decision." The following is a faithful extraction from the prototype; it stands as the contract until / unless the owner ratifies or overrides it.

**Each pillar contributes 0–20 points; aggregate is the integer sum, 0–100.** Equal-weight by construction (no separate `w_i` multipliers — each pillar's max is 20).

```
daylight_score = capture + storage + identity + edits + citations   ∈ 0..100

each pillar ∈ 0..20
```

### Per-pillar algorithms (from the prototype)

| Pillar | Algorithm | Notes |
|---|---|---|
| **01 CAPTURE** (max 20) | `signed_bytes / total_bytes`, rounded to nearest integer of 20 | Article media without capture-signing tools is not penalized — it simply does not contribute. |
| **02 STORAGE** (max 20) | Binary 20 / 0 today: pinned to ≥ 3 content-addressed nodes | Weighted variants "under consideration" per the prototype copy. |
| **03 IDENTITY** (max 20) | Aggregate of reporter's five-layer attestation stack (domain / cross-platform / press credential / outlet / peer) plus the strongest layer available for each named source. The **peer endorsements layer uses EigenTrust** for trust propagation (per `DESIGN_CONTRACT_VERIFICATION.md` §5, ratified 2026-05-14). | **Anonymous sources are valid evidence and do not penalize the score.** Per-layer-strength × layer-weight TBD; see `DESIGN_CONTRACT_VERIFICATION.md`. |
| **04 EDITS** (max 20) | Logistic of (transparent edits − silent edits), bounded 0–20 | Visible corrections strengthen; silent edits weaken; rollbacks are neutral. |
| **05 CITATIONS** (max 20) | Citations per factual claim, with self-citation discount + cross-check bonus | Asymptotic: density above 1.5 citations/claim does not meaningfully raise the score. |

### Reproducibility

Per the prototype copy, the score is computable offline from the article bundle:

```
$ daylight verify ./article.dly
$ daylight score  ./article.dly
→ 86 / 100 · capture 18, storage 18, ident 18, edits 16, cite 16
```

This is part of the contract surface — `daylight verify` and `daylight score` are commands the public ingest reference tooling (per `DESIGN_CONTRACT_INGEST_API.md`) must expose.

## What this contract does NOT yet specify (owner sign-off still required)

- **The logistic curve constants** for the EDITS algorithm. Logistic shape needs concrete `k`/`x_0` per the prototype's "bounded 0–20" framing.
- **The asymptotic constants** for the CITATIONS algorithm. The prototype's "density above 1.5/claim does not meaningfully raise the score" suggests an asymptote near density = 1.5; specific function shape TBD.
- **Per-layer strength × layer-weight** within the IDENTITY pillar aggregate — see `DESIGN_CONTRACT_VERIFICATION.md`.
- **Source-attestation contribution** to IDENTITY: "strongest layer available for each named source." Exact aggregation function (mean? max-of-best-source? weighted by source count?) is TBD.
- **The CAPTURE rounding** ("rounded to nearest integer of 20") — does this mean a step function in 5-point increments, or rounded to nearest of {0, 20}? Prototype copy is ambiguous; **owner clarifies.**

**These sub-items remain halt-on-uncertainty.** Until the owner signs off, agents implementing the score must use the prototype contract's algorithmic intent and surface specific constants as proposals for the owner before committing them.

## Copy guard — verifiability over verdicts

The Score panel must never:

- Use the words "trustworthy", "untrustworthy", "true", "false", "credible", "discredited".
- Use traffic-light language like "green light", "red flag", "warning".
- Suggest the article is good or bad journalism. The Score visualizes the chain. The reader judges the story.

Approved framing examples:
- "Capture chain verified: 4 of 5 media items."
- "Identity stack: 2 attestations (verified domain, outlet endorsement)."
- "Edit history: 7 public events since publication."

## Open items (owner sign-off required)

- [ ] Five pillar weights `w1..w5` summing to 1.0.
- [ ] Per-pillar input score functions (`capture_provenance_score`, etc.).
- [ ] Numeric rounding rule (current: round-half-up to nearest integer 0–100).
- [ ] Behavior when an input is unavailable (e.g., article cites no external sources at all). Default to 0.0 vs. exclude from average vs. require minimum citation count for Score eligibility? **Owner decides.**
- [ ] Re-computation cadence: per-render vs. cached. Caching policy affects how fresh attestation decay is reflected; default proposal is per-render with attestation TTLs from `DESIGN_CONTRACT_VERIFICATION.md`.
