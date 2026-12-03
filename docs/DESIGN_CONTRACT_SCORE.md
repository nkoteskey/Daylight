# DESIGN_CONTRACT — Daylight Score

> Contract for the Daylight Score visualization and computation. Derives from `docs/northstar/NORTH_STAR.md` (Pillar 1 + Taste section), `docs/DESIGN_BRIEF.md`, and `docs/design/daylight/project/daylight-score.jsx` (canonical visualization). Conflict resolves to NORTH_STAR.
>
> **Halt-on-uncertainty zone.** Pillar weights and the aggregation function are TBD pending owner sign-off. Do not commit numeric weights without an ADR in `adr/`.

## The single line

The Daylight Score is the evidence chain drawn as a rule: five links, each lit to its pillar. The number is secondary to the picture. (ADR-0006, owner-accepted 2026-09-04; the sunrise-beam sections further down are superseded and kept for history.)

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


## Brand-locked visual model (SUPERSEDED 2026-09-04 by the chain rule above; history)

→ See `docs/DESIGN_BRIEF.md` for the visual identity. The sunrise model itself is on the `Do Not Touch Without Approval` list — any change to the visual form requires owner sign-off.

Locked:
- **Sunrise metaphor.** Light revealing what was hidden.
- **Five beams, one per pillar.** Order: Capture Provenance, Storage Integrity, Identity Verification, Edit Integrity, Citation Density.
- **Warm amber/gold against deep navy.** No traffic-light colors.
- **Predawn → full sunrise gradient.** Low aggregate score reads as faded predawn; high aggregate score reads as full sunrise. The amber pales as the score falls; it does not turn red, yellow, or green.
- **Number is secondary.** The numeric score (0–100, integer) appears at smaller weight than the visualization, in `var(--ff-mono)` at `var(--t-h3)`.
- **Never** a meter, gauge, progress ring, or star rating.

## The five pillars (LOCKED)

Renaming, splitting, merging, or adding requires owner sign-off (Do Not Touch list). Order is locked — it matches the beam order in the visualization.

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

## Three score interpretations (from `daylight-score.jsx`) — SUPERSEDED, history

The prototype defines three score visualizations, with **Sunrise (`ScoreA`) named as canonical**. The other two are kept as informational variants for different surface contexts (e.g., editorial dashboards) but the default consumer view is Sunrise.

| ID | Name | Visual model | Where the prototype uses it |
|---|---|---|---|
| `ScoreA` | **Sunrise** (canonical, brand-locked) | Sun on horizon, five beams fanning at angles -32°/-16°/0°/+16°/+32°. Each beam's length and opacity scale with per-pillar value (0..10 prototype convention, equivalent to 0..20 production). | Marquee surfaces — homepage hero, social-share cards, brand-locked default for high-prominence Score display. |
| `ScoreB` | Strata | Five stacked horizontal bars. Reuters/Bloomberg-coded. Information-dense. | **Inline on the article page** (`ArticlePageStrata`), editorial dashboards, drafting desk pre-publish checks, reader-feed compact cards. |
| `ScoreC` | Aperture | Five concentric arcs on horizon. Architectural, layered. | Alt rendering for compact contexts where Strata's horizontal layout doesn't fit. |

**Implementation contract:** the article page MUST use Strata (`ScoreB`) as the inline in-content Score card. The homepage hero MUST use Sunrise (`ScoreA`). The social-share/OG card uses Sunrise. Reader feed cards use a Strata-compact variant. The "single Score visualization" is conceptual (one underlying score model) — the rendering varies by surface.

### Per-beam decoupling (Sunrise)

Each of the five beams reflects its own pillar value, not just the aggregate. The pillar order in beams is canonical and matches the score-doc table above:

| Beam index | Angle | Pillar |
|---|---|---|
| 0 | -32° | Capture Provenance |
| 1 | -16° | Storage Integrity |
| 2 | 0° (central) | Identity Verification |
| 3 | +16° | Edit Integrity |
| 4 | +32° | Citation Density |

Per-beam length: `len = beamMaxLen × (0.06 + 0.94 × v)` where `v = pillar_value / 10` (prototype) or `pillar_value / 20` (production). Base nub (0.06) ensures a beam exists even at score 0 — the absence of evidence is not the same as the absence of a pillar.

Per-beam opacity: `opacity = 0.08 + 0.87 × v`. Predawn dim through full bright.

### Predawn-to-sunrise rendering (aggregate-modulated overlays)

In addition to per-beam scaling, several surfaces (sun radius, sun core opacity, corona intensity) modulate by the aggregate. Per `daylight-score.jsx`:

- Sun radial gradient opacity: `0.4 + 0.6 × aggNorm` (inner) / `0.3 + 0.5 × aggNorm` (mid)
- Corona opacity: `0.25 × aggNorm`
- Sun core radius: `sunR × (0.8 + 0.4 × aggNorm)`
- Sun core opacity: `0.55 + 0.45 × aggNorm`

Implementations match `daylight-score.jsx` pixel-perfectly; drift is a pre-commit gate.

### Token color usage (from `tokens.css` + `daylight-score.jsx`)

| Element | Dark mode | Light mode |
|---|---|---|
| Background | `#0A0E1A` (--bg-deep) | `#FAF7F0` (--paper) |
| Sun core | `#FFE9B3` (--amber-pale) | `#E89A3C` (--amber) |
| Sun mid | `#F4B860` (--amber-bright) | `#F4B860` |
| Beams | `#F4B860` (--amber-bright) | `#C77A28` (--amber-deep) |
| Horizon haze | `#2D2419` (--bg-haze) | `#E8C68A` |
| Horizon line | `#3A2E1C` | `#9C7038` |
| Pillar labels | `#6B6E7A` (--ink-faint) | `#7A7E8A` (--ink-soft) |
| Aggregate numeral | `#E8E4D9` (--ink-cream) | `#0F1623` (--ink-deep) |

Beam animation: `dl-rise 900ms` with 120ms + i*80ms stagger per beam.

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
