> **The Daylight Score in this bundle is withdrawn.** The sunrise Score (`ScoreA` in `daylight-score.jsx`: five beams fanning from a sun on a horizon) and its `ScoreB`/`ScoreC` variants were replaced on 2026-09-04 by the *chain rule* (ADR-0006). Build the Score from `docs/DESIGN_CONTRACT_SCORE.md` §"The chain rule"; it is implemented in `packages/ui/src/ChainRule.tsx` and `packages/embed/src/chain-rule.ts`. Everything else in this bundle (tokens, type, layouts) still applies.

# CODING AGENTS: READ THIS FIRST

This is a **handoff bundle** from Claude Design (claude.ai/design).

A user mocked up designs in HTML/CSS/JS using an AI design tool, then exported this bundle so a coding agent can implement the designs for real.

## What you should do — IMPORTANT

**Read `daylight/project/Daylight - Prototype.html` in full.** The user had this file open when they triggered the handoff, so it's almost certainly the primary design they want built. Read it top to bottom — don't skim. Then **follow its imports**: open every file it pulls in (shared components, CSS, scripts) so you understand how the pieces fit together before you start implementing.

**If anything is ambiguous, ask the user to confirm before you start implementing.** It's much cheaper to clarify scope up front than to build the wrong thing.

## About the design files

The design medium is **HTML/CSS/JS** — these are prototypes, not production code. Your job is to **recreate them pixel-perfectly** in whatever technology makes sense for the target codebase (React, Vue, native, whatever fits). Match the visual output; don't copy the prototype's internal structure unless it happens to fit.

**Don't render these files in a browser or take screenshots unless the user asks you to.** Everything you need — dimensions, colors, layout rules — is spelled out in the source. Read the HTML and CSS directly; a screenshot won't tell you anything they don't.

## Bundle contents

- `daylight/README.md` — this file
- `daylight/project/` — the `Daylight` project files (HTML prototypes, assets, components)
