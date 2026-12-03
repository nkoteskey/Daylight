# North Star

> The single document every agent reads before doing anything. Keep it under 2 pages. Rewrite, don't accrete.

## Vision (1 sentence)

Daylight is a provenance-first journalism platform that makes every article's evidence chain — capture, identity, storage, edits, citations — cryptographically verifiable from the moment of capture, so investigative reporters, protected sources, and readers can tell authentic journalism from synthetic fabrication in an era where the two have become indistinguishable.

## Pillars (3-5)

The non-negotiables. Every decision must trace to one of these. If a feature doesn't, it's out of scope — no matter how clever.

1. **Provenance is the product.** Every article carries a signed evidence chain — capture (C2PA), identity (PQC), storage (Autonomi content addressing), edits (public scrubbable history), citations (linked primary sources). The Daylight Score visualizes this chain. If a feature doesn't strengthen or surface provenance, it doesn't ship.
2. **Post-quantum from day one, no classical fallback.** Identity, source channels, and message integrity all use Saorsa Labs PQC (ML-DSA-65, ML-KEM-768). The harvest-now-decrypt-later threat against today's encrypted source-reporter comms is the founding security premise — no RSA / ECDSA without a PQC overlay, ever.
3. **Sources first, readers second, platform never.** The source intake flow is the most calm and trustworthy surface in the product. Reader experience is local-first and offline-capable. The platform takes 0% on tipping, runs no ads, profiles no readers, and runs no engagement-optimized algorithms — the platform's incentives must never compete with the journalism on it.
4. **Local-first, exportable, durable.** Reading, writing, capture, and source intake all work offline. Full read experience on 2G. Identity and data belong to the user with full export at any time (Markdown, JSON, signed archives). Storage is permanent and content-addressed on Autonomi.
5. **Editorial gravitas, never tech-product gloss.** The interface is luminous, exact, enduring — in the tradition of *The Atlantic*, Reuters, the Internet Archive, Signal Foundation, and the Markup. Sunrise as the central metaphor: light revealing what was hidden. The Daylight Score is a sunrise visualization, never a meter / gauge / progress ring / star rating, and uses warm amber/gold luminance against deep navy — never traffic-light colors.

## What this is NOT

The anti-scope. Be specific.

- **Not a CMS or editor.** Reporters write in existing tools (Google Docs, Notion, Markdown CLI) and publish via the public ingest API. No in-house editor.
- **Not an engagement platform.** No comments, no discussion threads, no annotations, no reactions, no follower counts surfaced as social proof. Engagement happens off-platform.
- **Not a moderation service.** Client-side filtering with transparent block-lists only. No server-side moderation, no shadow-banning, no engagement-based ranking; the only sort key for any list of publications is the Daylight Score (owner decision 2026-09-13, `DECISIONS.md`).
- **Not a wallet or token project.** No new chain, no Daylight token. Uses ANT for storage and x402/USDC for tipping where token primitives are needed.
- **Not advertising-supported.** No ads of any kind, ever. Funded by reader tipping (0% platform fee), publisher storage payments, and fiscal-sponsor-routed grants.
- **Not enterprise sales.** Outlets onboard via the same self-serve flow as individuals. No enterprise sales motion.
- **Not for synthetic-media generation, AI summarization, or AI bias scoring (server-side).** On-device bias analysis with public prompts is a nice-to-have; server-side AI judgment of journalism is not in scope.

## Success in 12 months

Concrete, measurable. If you hit these, you win.

- <TODO> Owner to set: number of independent investigative outlets publishing through Daylight (target persona 1).
- <TODO> Owner to set: number of verified outlet identities + press credential attestations issued.
- <TODO> Owner to set: median Daylight Score across all published articles (input metric for "is the structural verifiability bar working?").
- <TODO> Owner to set: source intake completion rate (started → submitted) on the source intake flow — the calm-and-trustworthy bar.
- <TODO> Owner to set: reader tip volume routed through x402 with 0% platform fee.

## Current phase

One of: `discovery` | `build` | `launch` | `grow` | `scale`.

Phase: **`build`**

Greenfield project freshly scaffolded by `/create`. Discovery is complete (questionnaire response captures problem, users, must-haves, and brand constraints in detail). Architect + implementer lead from here; user-researcher pushes back on assumptions but does not gate the build.

## Constraints

Hard limits — time, money, team, tech, legal, personal. Agents must respect these.

- Budget: <TODO> Owner to set.
- Timeline: <TODO> Owner to set. Trusted Data Layer integration tracked against Saorsa's TDL Phase 3 (~June 2026); Autonomi 2.0 adaptive transport tracked against upstream availability.
- Stack lock-ins:
  - **Tauri 2.0 monorepo** — unified mobile (iOS, Android) + desktop + web client. Per existing patterns from earlier projects on the same stack.
  - **Saorsa Labs PQC** — `saorsa-pqc` upstream for ML-DSA-65 (signatures) and ML-KEM-768 (key exchange). Daylight does not implement its own cryptography.
  - **Autonomi 2.0 SDK** — durable content-addressed storage. No `localStorage` / `sessionStorage` / `IndexedDB` / local `fs` writes outside the Autonomi adapter.
  - **c2pa-rs** — C2PA ingest for photos, video, signed audio.
  - **x402 + USDC** — reader-to-reporter tipping (0% platform fee). Storage paid by publishers in ANT.
  - **Public ingest API only** — no in-house CMS or editor; Google Docs, Notion, Markdown CLI as reference integrations.
- Legal/compliance:
  - Operates under fiscal sponsorship. Preferred: **Freedom of the Press Foundation**. Fallback: **Open Collective Foundation**. No independent foundation incorporation in years 1-2.
  - **Founder pseudonymity** supported throughout. Code commits, donations, and partnerships flow through the project name and the fiscal sponsor — never individuals.
  - **Coinbase x402 partnership** with editorial-independence safeguards baked in (publisher tipping must remain routable through any x402-conformant facilitator; no Coinbase-only lock-in).
  - **iOS App Store compliance** active (see `APP_STORE_CONFLICTS.md`). Default bias when conflict: ship feature on non-iOS targets, log the gap, never silently weaken a non-negotiable.
  - **Press freedom and source-protection norms** apply to every source intake, messaging, and identity decision.

## Taste

Gut-level "feels right" / "feels wrong" calls the team has made. Hard to verbalize, but agents will drift without this.

- **Luminous, exact, enduring.** Editorial-serious. Could appear in a 1968 newsroom or a 2050 research archive without looking dated to either.
- **Warm spectrum only.** Single warm hue (amber/gold) at varying saturations against deep navy. Never cold tech blue.
- **No traffic-light colors anywhere.** Low scores read as faded predawn light, never as warning red. Mid scores never use yellow. High scores never use green.
- **No journalism clichés.** No typewriters, no newspapers, no ink pens, no fountain-pen iconography.
- **No security clichés.** No shields, no locks, no eyes, no magnifying glasses.
- **No tech-startup vibes.** No "modern" sans-serif gradients, no soft-rounded corners that feel toy-like, no animated illustrations of abstract figures.
- **Sunrise is the central metaphor.** Light revealing what was hidden. The Daylight Score visualization is literally a sunrise — five beams (one per pillar), brightness reflects aggregate score, low scores read as predawn dim, high scores read as full sunrise. Never a meter, gauge, progress ring, or star rating. The number is secondary to the visualization.
- **Calm at the source intake.** The source intake flow is the most fragile surface in the product. Every interaction there leans calmer than the rest of the UI.
- **Restraint over flourish.** Stripe Press / Internet Archive / Signal Foundation restraint, not crypto-product flourish.

## Decentralized Stack Constraints

These are non-negotiable for any decentralized-app project. Every spec, design, and code change traces to these primitives or it doesn't ship. ns-compass cites this section by name in BLOCK rationales rather than duplicating URLs across agent files — this section is the single source of truth for the stack.

- **Four-word addressing** — peer discovery via `saorsa-labs/four-word-networking`. No raw IP/hostname addressing in new code paths.
- **x0x gossip** — agent-to-agent communication via `saorsa-labs/x0x`. No direct HTTP/RPC between agents.
- **x402 protocol** — payments via Coinbase x402. No Stripe / PayPal / Braintree / Adyen client-side. iOS in-app digital unlocks route through Apple IAP per the platform adapter; x402 remains for server-to-server, web, and external-browser flows. **Reader tipping platform fee is 0% — always.**
- **saorsa-pqc** — identity + encryption via `saorsa-labs/saorsa-pqc` (ML-KEM-768, ML-DSA-65). No classical RSA / ECDSA without a PQC overlay. **No classical fallback** for source channels or identity — Daylight is post-quantum from day one.
- **Autonomi storage** — durable persistence via `maidsafe/autonomi`. No `localStorage` / `sessionStorage` / `IndexedDB` / local `fs` writes outside the Autonomi adapter. **Article storage is permanent and content-addressed**; edit history is public and scrubbable.

**Reference implementation:** `saorsa-labs/communitas` is the canonical example for unfamiliar decentralized-app *patterns*. Cite it in `DECISIONS.md` when no local analog exists. Do **not** adopt its feature inventory wholesale — Communitas is a collaboration platform, not a feature menu for Daylight. Default features come from the questionnaire's Q5 must-haves.

**Essential Resources** — canonical authoritative URLs. Agents cite this section by name; never duplicate these URLs into agent definitions or skill files.

Saorsa Labs:
- x0x — https://github.com/saorsa-labs/x0x
- x0x-symphony — https://github.com/saorsa-labs/x0x-symphony
- x0x-compute — https://github.com/saorsa-labs/x0x-compute
- saorsa-pqc — https://github.com/saorsa-labs/saorsa-pqc
- four-word-networking — https://github.com/saorsa-labs/four-word-networking
- communitas — https://github.com/saorsa-labs/communitas
- saorsa-multiapp — https://github.com/saorsa-labs/saorsa-multiapp
- fae — https://github.com/saorsa-labs/fae

Autonomi:
- autonomi-llm-docs — https://github.com/maidsafe/autonomi-llm-docs
- ant-ffi — https://github.com/maidsafe/ant-ffi

C2PA:
- c2pa-rs — https://github.com/contentauth/c2pa-rs

## Target Platforms

The build pipeline supports per-target compliance profiles. iOS activates the Apple compliance adapter layer (see `APP_STORE_CONFLICTS.md`); other targets ship the full decentralized stack unimpeded.

Platforms: **`tauri, ios, android, web, desktop`** — mobile-first is a non-negotiable founding principle. Tauri 2.0 is the unification path for mobile + desktop. Web client exists for embeds and external sharing.

## Do Not Touch Without Approval

Hard human-checkpoint gates. ns-implementer refuses to edit anything matching these paths or features without owner sign-off in DECISIONS.md, regardless of `/ship` or `/sail` mode.

- **Cryptographic primitives.** Daylight does not implement its own crypto. All PQC use defers to `saorsa-pqc` upstream — no in-tree alternative implementations, no swapping ML-DSA-65 / ML-KEM-768 for other primitives without owner sign-off.
- **The Daylight Score sunrise visualization.** Visual form, color treatment (warm amber/gold only), structure (five beams = five pillars), and "number is secondary" rule are all locked. Any change to the visual model is a brand-critical decision requiring owner sign-off.
- **The five Daylight Score pillars.** Capture Provenance, Storage Integrity, Identity Verification, Edit Integrity, Citation Density. Renaming, splitting, merging, or adding a pillar requires owner sign-off — these are the public contract of "what verifiability means in Daylight."
- **The 0% reader-tipping platform fee.** Hardcoded; any change requires owner sign-off.
- **The "no advertising, ever" constraint.** Any code path that introduces ads, sponsored content, or promoted positioning requires owner sign-off — and is expected to be rejected.
- **The "no comments / no annotations / no engagement-optimized algorithm" constraint.** Any feature introducing reader-side discussion, threading, reactions, or any ranking signal other than the Daylight Score requires owner sign-off. (Evidence ranking by Daylight Score was signed off 2026-09-13.)
- **Source intake flow surface.** UI, copy, and timing on the source intake flow are calm-by-mandate. Changes require owner sign-off and an explicit calm-pass review.
- **Fiscal sponsorship and pseudonymity surfaces.** Anything that exposes founder identity, names a specific individual in code/config/docs, or routes funds outside the fiscal sponsor requires owner sign-off.
- **The C2PA ingest contract.** Capture provenance is the foundation of the score; changes to which manifest fields are surfaced, validated, or required need owner sign-off.

## Decision Posture

When the team surfaces options or hits ambiguity that isn't covered by the `Do Not Touch` list above, what do you want?

Posture: **`auto-pick-best`** — default. Set to `human-supervised` if you'd rather pause on every escalation.

- **`auto-pick-best` (default):** the team picks the strongest option (clearest pillar fit, smallest diff, lowest risk) and logs rejected alternatives in `DECISIONS.md` for owner audit. ns-supervisor `escalate` decisions write to `.northstar-loop-kb/ESCALATIONS.md` and the run continues with the next non-blocked task. The owner reviews ESCALATIONS.md between sessions.
- **`human-supervised`:** the team pauses on every supervisor escalation in build mode. Use this when the project is high-stakes or you want to learn the team's judgment before trusting it.

The `Do Not Touch Without Approval` list and the template-level non-negotiables (Decentralized Stack Constraints, Apple compliance hard conflicts) are NOT subject to this posture — they always pause for owner sign-off, regardless.
