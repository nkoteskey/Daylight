# Design Brief

> Visual identity contract. Derives from `docs/northstar/NORTH_STAR.md` (Taste section), `docs/design/daylight/project/tokens.css` (authoritative tokens), and the Claude Design handoff README at `docs/design/daylight/README.md` (which is itself directive for coding agents). Conflict resolves to NORTH_STAR + tokens.css. The Daylight Score's rendering, the chain rule (ADR-0006), is brand-locked and on the `Do Not Touch Without Approval` list — changes require owner sign-off.

## The single line

Luminous, exact, enduring. Daylight as the central metaphor — light revealing what was hidden.

## Tone

- Editorial-serious, not tech-product. Could appear in a 1968 newsroom or a 2050 research archive without looking dated to either.
- Restraint over flourish. Stripe Press / Internet Archive / Signal Foundation restraint, not crypto-product flourish.
- Calm at the source intake. Calmer than the rest of the UI, by mandate.

## What this is NOT (anti-vibes)

- No journalism clichés: typewriters, newspapers, ink pens, fountain-pen iconography.
- No security clichés: shields, locks, eyes, magnifying glasses.
- No tech-startup vibes: "modern" sans-serif gradients, soft-rounded corners that feel toy-like, animated illustrations of abstract figures.
- No traffic-light colors anywhere. Low scores read as faded predawn light, never as warning red. Mid scores never use yellow. High scores never use green.

## Color — warm spectrum only

Authoritative token file: `docs/design/daylight/project/tokens.css`. Copy verbatim to production CSS; do not re-derive.

### Amber family (light) — dawn → late-dawn → deep-amber

| Token | Hex | Usage |
|---|---|---|
| `--amber-pale` | `#FFE9B3` | highlights, brightest sun core |
| `--amber-bright` | `#F4B860` | canonical brand amber |
| `--amber` | `#E89A3C` | core |
| `--amber-deep` | `#C77A28` | shadow accents, hover |
| `--amber-ember` | `#8A4A14` | deepest pillar dim |

### Background family (dark) — predawn → night

| Token | Hex | Usage |
|---|---|---|
| `--bg-deep` | `#0A0E1A` | canonical dark — the moment before dawn |
| `--bg-warm` | `#14151F` | warmer composition base |
| `--bg-haze` | `#2D2419` | horizon glow / atmospheric |
| `--bg-elev` | `#161A26` | card / panel |

### Neutrals on dark

| Token | Hex | Usage |
|---|---|---|
| `--ink-cream` | `#E8E4D9` | primary text on dark |
| `--ink-muted` | `#9DA0AD` | |
| `--ink-faint` | `#6B6E7A` | |
| `--rule` | `#2A2F3C` | hairline |
| `--rule-faint` | `#1C2030` | |

### Light mode (warm off-white)

| Token | Hex | Usage |
|---|---|---|
| `--paper` | `#FAF7F0` | warm off-white background |
| `--paper-2` | `#F2EDE0` | card on paper |
| `--ink-deep` | `#0F1623` | primary on paper |
| `--ink-mid` | `#4A4F5C` | |
| `--ink-soft` | `#7A7E8A` | |
| `--rule-paper` | `#DCD6C7` | |

## Typography

Modular scale at **1.250 ratio**, 4px spacing base.

| Token | Value | Use |
|---|---|---|
| `--t-display` | `clamp(48px, 7vw, 96px)` | hero |
| `--t-h1` | `44px` | page |
| `--t-h2` | `32px` | section |
| `--t-h3` | `22px` | subsection |
| `--t-body` | `18px` | body (article text is 19px) |
| `--t-small` | `14px` | meta |
| `--t-micro` | `12px` | hairlines |
| `--t-mono` | `13px` | code / hashes |

### Type families

Owner, 2026-10-31 (UX review §7, option B): serif headlines over sans
reading text.

| Family | Variable | Use |
|---|---|---|
| Source Serif 4 | `--ff-display` | headlines, feed titles, standfirsts, the wordmark |
| Source Sans 3 | `--ff-body`, `--ff-sans` | reading copy and interface text |
| JetBrains Mono | `--ff-mono` | ids, keys, fingerprints and code only; dates and counts are ordinary text |

The reader self-hosts all three (`apps/daylight/src/styles/fonts.css`, SIL
OFL; `apps/daylight/public/fonts/LICENSE.md`), with no third-party font host.
Daylight Source keeps its own tokens (Source Serif 4 body, Inter Tight labels)
until a calm-pass review moves it. The embed and the extension name the same
families but load no font files, so they render in the reader's fonts only
where the host page has them, and otherwise in the system faces.

## Readability

Owner, 2026-11-07: the text "all blend[s] together" and reads too formally.
These rules apply to the reader, Daylight Source and the shared `packages/ui`
components. The owner approved the before/after review the same day. Words
follow `docs/PLAIN_WORDS.md`.

- **Nothing a person reads is under 14px.** `--t-micro` (12px) is for
  hairline marks only, never words.
- **Sentence case.** No uppercase or small-caps labels, and no wide
  letter-spacing on words.
- **No opacity on text.** Quiet text uses a colour token, never `opacity`.
- **Three text tones.** `--ink` for anything you act on or must read,
  `--ink-2` (`.dl-muted`) for supporting text, and `--ink-3` (`.dl-faint`) only
  for incidental marks. Each meets 4.5:1 on every ground in both themes.
- **Labels (`.dl-label`)** are sans, 15px, weight 600, in full ink. A label
  heads its item; it does not trail it.
- **Mono is for machine text only:** hashes, addresses, record IDs and
  algorithm names. They go under "Technical details", never in prose.
- **Four-word addresses never appear bare.** They sit behind `IdWords`
  ("ID words"), which explains them when opened.
- **The Score legend names each pillar in readable type** with its value
  and one plain sentence (`DESIGN_CONTRACT_SCORE.md` §The chain rule).

## Spacing — 4px base

`--s-1` 4px → `--s-2` 8px → `--s-3` 12px → `--s-4` 16px → `--s-5` 24px → `--s-6` 32px → `--s-7` 48px → `--s-8` 64px → `--s-9` 96px.

## Geometry — restrained corner radii

`--r-0` 0 → `--r-1` 2px → `--r-2` 4px → `--r-3` 6px. **No `--r-4+` exists.** Soft-rounded toy-like corners are out of scope. Most surfaces sit at `--r-0` or `--r-1`.

## The Daylight Score: the chain rule (BRAND-LOCKED)

→ See `docs/DESIGN_CONTRACT_SCORE.md` §"The chain rule" for the contract (ADR-0006). Summary:

- **The evidence chain drawn as a rule.** Five links, one per pillar, in locked order. Each link is lit to its own pillar.
- **Predawn haze → full amber.** A weak pillar reads as dim haze; a strong one as full amber light. A link at 0 is still visible.
- **Single warm hue.** Amber/gold at varying luminance against deep navy. **Never traffic-light colors.**
- **Number is secondary** to the rule. The rule reads first; the numeral (`NN / 100`, mono) supports it.
- **Never** a meter, gauge, progress ring, or star rating.

## Iconography rules

- No shields, locks, eyes, magnifying glasses.
- No typewriters, newspapers, ink pens, fountain pens.
- No abstract floating geometric shapes pretending to be brand marks.
- When an icon is needed: minimal, geometric, single-stroke, warm-amber on deep-navy. Prefer text labels and provenance-chain visualizations to icons.

## Motion

Subtle. Earned, not decorative. `dl-rise` (vertical scale-in), `dl-fill` (stroke-dashoffset draw), `dl-fade-in` (8px translateY fade), `dl-fill-w` (width grow from 0). Used sparingly on key transitions; the Score itself does not animate on first paint. Source intake flow is calmer — even fewer motion cues there.

### Score motion (per `DESIGN_CONTRACT_SCORE.md` §"The chain rule")

The Score renders at its final state on first paint: no bloom, no rise. When a value changes, the link's opacity transitions in ≤ 400 ms.

**Principles (locked):** Light arrives. It does not flicker. It does not pulse. Once present, it holds. Easing is always asymmetric — fast in, slow settle — to suggest the moment of dawn rather than mechanical motion.

**Reduced motion:** no transitions at all; value changes apply immediately. The score is information first, motion second.

**NEVER (locked):**
- Loop the animation.
- Use easing functions that overshoot.
- Animate the score number counting up (the number shows its final value; no count-up animation).
- Play sound on Score render or any other product surface.

## Brand-locked behaviors (touching any of these requires owner sign-off)

1. The chain rule: visual form (five links, one per pillar), color treatment (warm amber/gold only), "number is secondary" rule.
2. Five Daylight Score pillars: Capture Provenance / Storage Integrity / Identity Verification / Edit Integrity / Citation Density. Names, order, count locked.
3. Single warm hue only — no traffic-light colors anywhere in the product.
4. Source intake flow surface (calm-by-mandate).
5. The `tokens.css` file itself — the production CSS copies these tokens verbatim; do not re-derive.

## Where the implementation reference lives

- `docs/design/daylight/project/Daylight - Prototype.html` — the canonical prototype shell. Read it end-to-end before frontend code.
- `docs/design/daylight/project/tokens.css` — authoritative tokens.
- 11 JSX component modules in the same dir (read after the shell, in import order):
  - `tweaks-panel.jsx` — provides `useTweaks`; loads first
  - `daylight-score.jsx` — the withdrawn sunrise Score (history only; see below)
  - `daylight-applications.jsx` / `daylight-strata.jsx` / `daylight-pages.jsx` / `daylight-extras.jsx` / `daylight-final.jsx` / `daylight-tooling.jsx` / `daylight-trust.jsx`
  - `daylight-prototype.jsx` — shell, loaded last

**The Score is the exception:** the prototype's sunrise Score (`ScoreA`, and the `ScoreB`/`ScoreC` variants) was withdrawn by ADR-0006. The Score's reference is candidate A in `docs/design/score-candidates-2026-09-04.html`, implemented in `packages/ui/src/ChainRule.tsx` and `packages/embed/src/chain-rule.ts`. Don't rebuild the sun.

These prototypes are React-via-Babel-standalone for review only. Implementers recreate the visual output pixel-perfectly in whatever stack fits — Tauri 2.0 frontends and the web embed must match the prototypes.

## Drift handling

`prototype-design conformance` is a pre-commit gate and a halt-on-uncertainty trigger. Drift between implementation and prototype is logged as an owner decision with rationale, or the implementation is corrected to match. Design wins on conflict unless the override is logged. For the Score, "design" means the chain rule (ADR-0006), not `daylight-score.jsx`.
