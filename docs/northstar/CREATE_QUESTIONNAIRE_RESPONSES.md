# Daylight — Create-Mode Questionnaire Responses

> Captured verbatim on 2026-05-03 at the start of the `/create` session. This file is the audit trail for every downstream `[INFERRED-*]` decision in `DECISIONS.md`.

## Q1. What problem are you solving?

A provenance-first journalism platform that solves three converging crises: synthetic media making authentic capture indistinguishable from fabrication, stealth-editing of articles after publication, and the harvest-now-decrypt-later threat against today's encrypted source-reporter communications. Daylight makes every article's evidence chain cryptographically verifiable from the moment of capture through every edit, with a transparent "Daylight Score" reflecting structural verifiability.

## Q2. Who are your target users?

Three primary personas: (1) working investigative journalists and outlet security desks at major publications (NYT, WaPo, Guardian, Reuters, AP) plus independent investigative outlets (ProPublica, Bellingcat, The Marshall Project), (2) whistleblowers and protected sources needing post-quantum secure intake channels, and (3) readers who want to verify the evidentiary integrity of journalism they consume. Politicians, NGOs, and courts are a secondary persona as primary-source publishers.

## Q9. Target platforms?

tauri, ios, android, web, desktop — mobile-first is a non-negotiable founding principle since most readers and most sources reach the platform on phones. Tauri 2.0 is the implementation path for unified mobile + desktop. Web client exists for embeds and external sharing. iOS App Store compliance adapter activated.

---

## Q3. Industry?

other — journalism / press freedom infrastructure (closest adjacencies: education and entertainment, but neither fits; this is civil-society publishing infrastructure)

## Q4. Consumer-facing or enterprise?

consumer-facing for readers and individual reporters; lightweight enterprise surface for outlets and credentialing organizations (verified outlet identities, staff endorsement flows). No traditional enterprise sales motion — outlets onboard via the same self-serve flow as individuals.

## Q5. Must-have features?

- PQC identity system using Saorsa Labs' ML-DSA-65 signatures and ML-KEM-768 key exchange (no classical fallback, no in-house crypto)
- Layered verification protocol with five attestation types: domain (Bluesky-style), cross-platform (Mastodon rel="me" model), press credential, outlet endorsement, and decaying web-of-trust
- Encrypted source intake with submissions queued offline, transmitted when network reachable (including via Bluetooth/LoRa fallback)
- Native C2PA ingest for photos, video, and signed audio with verified-capture badges and full chain-of-custody
- Permanent content-addressed storage on Autonomi with public, scrubbable edit history and diff viewer
- Citation linking — every factual claim can link to its primary source, building a global citation graph over time
- The Daylight Score: five-pillar verifiability score (Capture Provenance, Storage Integrity, Identity Verification, Edit Integrity, Citation Density) rendered as a sunrise visualization, never as traffic-light colors
- Reader feed with following, RSS, chronological sorting, and a "how others covered this" challenged-views panel for cross-outlet comparison
- Encrypted source-reporter messaging using PQC primitives (channels persist on Autonomi or ephemeral, source's choice)
- Translation provenance tracking with signature chain back to source-language version
- Full data and identity export at any time (Markdown, JSON, signed archives)
- Local-first architecture: reading, writing, capture, and source intake all work offline; full read experience on 2G
- Reader tipping via x402/USDC at 0% platform fee; storage costs paid by publishers in ANT
- Public ingest API and reference integrations for Google Docs, Notion, Markdown CLI (no in-house editor or CMS)

## Q6. Nice-to-haves?

- Trusted Data Layer integration when Saorsa ships TDL (~Phase 3, June 2026): EigenTrust-style reputation propagation, citation quality weighting
- Adaptive transport hardening for hostile-environment journalism via Autonomi 2.0 (Bluetooth, LoRa fallback)
- White-label deployment option for major outlets
- Embedded Daylight Score widgets for external sites
- Additional ingest integrations: Substack, Ghost, WordPress, SecureDrop bridge
- Politician/NGO primary-source publisher role with distinct UI affordance
- On-device AI bias analysis (transparent, prompts public, no server-side bias scoring)
- Webhook infrastructure for downstream syndication

## Q7. UX vibe and feel?

Luminous, exact, enduring. Editorial-serious in the tradition of *The Atlantic*, Reuters, the Internet Archive, Signal Foundation, and the Markup — never tech-startup, never crypto-product, never security-vendor. Warm spectrum (amber and gold luminance against deep navy) rather than cold tech blue. Sunrise as the central metaphor: light revealing what was hidden. Calm and trustworthy at every interaction surface, especially the source intake flow. No traffic-light colors anywhere — low scores read as faded predawn light, never as warning. No journalism clichés (no typewriters, newspapers, ink pens), no security clichés (no shields, locks, eyes, magnifying glasses). The interface should feel like it could appear in a 1968 newsroom or a 2050 research archive without looking dated to either.

## Q8. Reference apps or designs?

**Primary UI reference (implement this):**
https://api.anthropic.com/v1/design/h/20I_2g9xfYYJj0y2HjGPtQ?open_file=Daylight+-+Prototype.html

Fetch the design file, read its readme, and implement the relevant aspects of the design. Treat `Daylight - Prototype.html` as the canonical UI reference for the build.

**Tonal references (for brand alignment, not direct imitation):**
- The Atlantic — https://www.theatlantic.com (Pentagram identity, editorial gravitas)
- Reuters — https://www.reuters.com (information design rigor)
- Internet Archive — https://archive.org (warm, mission-driven, durable)
- Signal Foundation — https://signal.org (calm, restrained, trustworthy)
- The Markup — https://themarkup.org (contemporary investigative editorial)
- ProPublica — https://www.propublica.org (mission-aligned editorial seriousness)
- MIT Technology Review — https://www.technologyreview.com (serious editorial design)
- Bluesky — https://bsky.app (verification model reference for the layered attestation stack)
- Stripe Press — https://press.stripe.com (book design — restrained luxury)

---

## Additional context provided alongside the questionnaire

**Stack and dependencies:** Tauri 2.0 monorepo (per existing patterns from earlier projects on the same stack). Rust backend integrating Saorsa Labs PQC libraries (ant-quic, signature crate, KEM crate) and Autonomi 2.0 SDK for storage. C2PA ingest via c2pa-rs. Frontend shared across mobile and desktop. Daylight does **not** implement its own cryptography — Saorsa Labs is the upstream provider. Daylight does **not** build a CMS or editor — reporters write in existing tools and publish via API.

**Institutional structure:** Operates under fiscal sponsorship (preferred: Freedom of the Press Foundation; fallback: Open Collective Foundation) rather than independent foundation incorporation in years 1-2. Founder pseudonymity supported throughout — code commits, donations, and partnerships flow through the project name and the fiscal sponsor, not individuals. Coinbase is a strategic x402 partner with editorial-independence safeguards baked in.

**Hard architectural constraints (non-negotiable):**
- Post-quantum from day one, no classical fallback
- No advertising, ever
- No comments, no discussion threads, no annotations system — engagement happens off-platform
- No content moderation service (client-side filtering with transparent block-lists only)
- No platform fee on reader-to-reporter tipping (0% always)
- No CMS or editor (publishing endpoint only)
- No blockchain (uses Autonomi infrastructure, not a new chain)
- No token (uses ANT where token primitives are needed)
- No surveillance, no reader profiling, no engagement-optimized algorithms
- Local-first architecture; data and identity belong to the user with full export at any time

**Brand-critical visual constraints (cannot drift):**
- The Daylight Score visualization is a **sunrise** — never a meter, gauge, progress ring, or star rating
- Color system is single warm hue (amber/gold) at varying saturations against deep navy darks
- **No traffic-light colors anywhere** — no red/yellow/green for low/medium/high scores
- Low scores read as predawn (faded amber, dim sun); high scores read as full sunrise (strong beams, bright sun)
- Five beams represent the five pillars; brightness of sun reflects aggregate score
- The score's number is secondary to the visualization, not primary

**Design implementation:**

Fetch this design file, read its readme, and implement the relevant aspects of the design.

https://api.anthropic.com/v1/design/h/20I_2g9xfYYJj0y2HjGPtQ?open_file=Daylight+-+Prototype.html

Implement: Daylight - Prototype.html
