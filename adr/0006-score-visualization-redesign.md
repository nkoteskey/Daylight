# 0006. The sunrise-beam rendering is withdrawn; the five-pillar score contract stands

- **Status:** Accepted (owner, 2026-09-04: "I like the first score example … the ones that look kind of like sliders")
- **Acceptance:** Prospective
- **Date:** 2026-09-04
- **Deciders:** owner
- **Sources:** owner 2026-09-04: "the sun beam score was weak and gimmicky … something in the vein of shedding light is cool but it was at the very least poorly executed"; `docs/DESIGN_CONTRACT_SCORE.md`; `docs/design/daylight/project/daylight-score.jsx`

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

The North Star locks the Score as "a sunrise — five beams, brightness
reflects aggregate, never a meter/gauge/ring/stars, number secondary". The
prototype's `ScoreA` executes that as five angled beams fanning from a sun
on a horizon. The owner finds the execution weak and gimmicky while keeping
the meaning (daylight; light revealing what was hidden). The computation
contract (five pillars, 0..20 each, sum 0..100, offline-recomputable) is
unaffected and is implemented in `daylight-score`.

## Decision Drivers

- Keep: the name, the metaphor of shedding light, the five locked pillars,
  warm amber on deep navy, no traffic-light colours, number secondary.
- Drop: beams, sun, horizon iconography — anything that reads as an
  illustration rather than an instrument.
- The rendering must scale from a 1-line inline embed to a marquee, and
  read correctly in light and dark.
- It must never read as progress toward a goal (meter/gauge) or as a
  rating (stars).

## Considered Options

1. **Keep ScoreA** as locked.
2. **Strata (ScoreB)** everywhere — five stacked bars. Honest but reads as a
   bar chart, i.e. a meter.
3. **The chain rule** — the evidence chain rendered as a single
   typographic rule across the article, made of five segments (one per
   pillar) each lit to its value: full amber luminance at 20, predawn haze
   at 0. The number sits at the end in mono. The chain *is* the product; in
   daylight you can see which links are there.
4. **Exposure panes** — five vertical panes of light, like dawn through a
   window; luminance per pillar.

## Decision

**Chosen: Option 3, the chain rule.** The owner picked it from the live
candidates in `docs/design/score-candidates-2026-09-04.html` (Option 4 is
not adopted; a marquee form is the chain rule at hero scale). The
rendering contract is now in `docs/DESIGN_CONTRACT_SCORE.md` §"The chain
rule". `NORTH_STAR.md`'s Taste and Do-Not-Touch sentences that name the
sunrise beams are superseded by this ADR; the owner edits that
write-protected file with the `ALLOW-VERIFIER-CONFIG-CHANGE` marker when
convenient — until then this ADR is the authority (ADR precedence rule:
the North Star wins on conflict *as revised*, and this is the revision the
owner made).

## Consequences

### Positive

- One rendering primitive works inline (a rule under the headline), in
  feed cards, in the embed, and as a hero.
- Directly depicts the thing being scored (the chain), not a metaphor for it.

### Negative

- The prototype's `daylight-score.jsx` and `DESIGN_BRIEF.md` 1100 ms
  sunrise timeline become historical; the design handoff must be
  re-issued for whichever candidate wins.
- Superseding a North Star "Do Not Touch" item needs the owner's explicit
  acceptance recorded here and in `NORTH_STAR.md` (with the
  `ALLOW-VERIFIER-CONFIG-CHANGE` marker).

### Neutral

- `daylight_protocol::Score` and `daylight_score::compute` are
  rendering-agnostic and unchanged.

## Validation

- `docs/DESIGN_CONTRACT_SCORE.md` §"The chain rule" is the pixel contract;
  `packages/ui` (F-2) implements it once and every surface imports it.
- `docs/design/score-candidates-2026-09-04.html` candidate A is the
  reference rendering.
