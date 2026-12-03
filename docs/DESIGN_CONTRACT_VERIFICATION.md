# DESIGN_CONTRACT — Verification

> Contract for the layered verification protocol. Derives from `docs/northstar/NORTH_STAR.md` (Pillar 1 — Provenance is the product) and `CLAUDE.md` phase D-7 (Layered verification protocol). Conflict resolves to NORTH_STAR.
>
> **Halt-on-uncertainty zone.** Scoring weights are TBD pending owner sign-off. Do not commit numeric weights without an ADR in `adr/`.

## What this protocol does

Surfaces who is making a claim, how strongly, and from which source — without ever asserting that the underlying claim is true. The protocol gives readers a stack of evidence about an outlet/byline identity; the **reader** judges the resulting picture. Daylight never declares truth.

## Names — aligned with the canonical UI prototype (2026-05-13)

After deep-read of `docs/design/daylight/project/daylight-applications.jsx` (ReporterProfile) and `daylight-tooling.jsx` (AttestationFlow), the **prototype-canonical layer names** are:

1. **DOMAIN VERIFIED**
2. **CROSS-PLATFORM LINK**
3. **PRESS CREDENTIAL**
4. **OUTLET ENDORSEMENT**
5. **PEER ENDORSEMENTS** (NOT "decaying web-of-trust" — prototype uses "peer")

The prototype framing: "Each strengthens the next; none alone is sufficient. You can stop at any layer; readers see how far you've gone." A reporter's overall level **L0..L5** = number of completed layers. Plus each completed layer has an internal **strength scalar** (e.g., 1.0 for fresh domain, 0.6 for a peer-endorsement set with only some confirmations).

## Five attestation types (renamed to match prototype)

Per `CLAUDE.md` phase D-7 + prototype. Renaming, splitting, merging, or adding requires owner sign-off (Do Not Touch list).

### 1. Domain verified (Bluesky-style)

- **Prototype label:** `DOMAIN VERIFIED`
- **Claim:** "This Daylight identity controls the DNS-listed website `example.com`."
- **Proof (per prototype):** sign a Daylight signing key and publish at `/.well-known/daylight` on the controlled domain. Reader's Daylight client re-fetches and verifies. (The prototype uses example: `anikasharma.press · DNS-attested 2025-09-12` and `anika.daylight.press`.)
- **Verifier:** any Daylight client. Outlet does not delegate trust.
- **Decay:** zero (re-checks on every render).
- **UI affordance:** outlined chip next to byline. Label: the domain (e.g., `anikasharma.press`). No checkmark glyph; no shield; no lock.
- **Strength scalar example (prototype):** 1.0 fresh; can degrade on stale fetches.

### 2. Cross-platform link (Mastodon `rel="me"` + counter-attestation)

- **Prototype label:** `CROSS-PLATFORM LINK`
- **Claim:** "This Daylight identity is the same identity behind these external profiles."
- **Proof (per prototype):** external profiles **sign a counter-attestation** referencing the Daylight identity (the prototype mentions Mastodon, ORCID, GitHub as example platforms). Bidirectional link via signed payloads, not just `rel="me"` HTML — the prototype's framing strengthens the original Mastodon `rel="me"` model with cryptographic counter-signing.
- **Verifier:** any Daylight client. Re-fetches and verifies each linked profile's counter-attestation; level reflects count of confirmed platforms.
- **Decay:** re-check at TTL (default TBD pending owner sign-off).
- **UI affordance:** chip per platform OR a single chip with count (e.g., `4 platforms`). Inherits chip styling from Domain.
- **Strength scalar example (prototype):** `0.9` when 3/3 platforms confirmed, `0.6`-ish when only some.

### 3. Press credential

- **Prototype label:** `PRESS CREDENTIAL`
- **Claim:** "This Daylight identity holds press credential X from issuer Y."
- **Proof (per prototype):** an existing press organization countersigns the reporter's existing press card. Prototype example: "Indian Federation of Working Journalists countersigned your IFJ press card. IFWJ countersignature · valid through 2027-12-31." The issuer must itself have an attestation chain (Domain at minimum).
- **Verifier:** any Daylight client; the issuer chain is verified end-to-end.
- **Decay:** linear to expiry (1.0 weight at issue, 0.0 at `expires_at`). The prototype `TransparencyLog` shows attestation revocations are public events: "ATTESTATION REVOKED ... L3 press credential expired without renewal."
- **UI affordance:** chip + issuer name. Hover/press reveals expiry. No "press pass" glyph; no shield.
- **Strength scalar example (prototype):** `0.85` for a valid but mid-life credential.

### 4. Outlet endorsement

- **Prototype label:** `OUTLET ENDORSEMENT`
- **Claim:** "Outlet Y endorses this reporter as a contributor."
- **Proof (per prototype):** outlet signs an endorsement payload referencing the reporter's Daylight identity, role, and scope. The prototype models this as a request → response flow: the reporter sends a request; the outlet receives it and responds within a defined window. Prototype example: "East Review can endorse you as a contributor. They have received the request and will respond. request sent 2026-04-22 · response expected within 5 business days." Outlet must itself be a verified domain at minimum.
- **Verifier:** any Daylight client.
- **Decay:** zero while the endorsement is active; the outlet can publish a revocation event on Autonomi to retract. Revocations are permanent and visible.
- **UI affordance:** chip with outlet name. Tap reveals the endorsement record on Autonomi.
- **Strength scalar example (prototype):** `0.7` for an endorsed reporter.

### 5. Peer endorsements

- **Prototype label:** `PEER ENDORSEMENTS`
- **Claim:** "Other verified Daylight reporters co-endorse this identity."
- **Proof (per prototype):** signed endorsements from N other reporters with active credentials. The prototype `AttestationFlow` says: "Three Daylight reporters with active credentials can co-endorse you. The system suggests peers based on overlapping beats." Prototype example: "12 verified reporters · 3 editors."
- **Verifier:** any Daylight client; weights computed locally.
- **Aggregation:** **EigenTrust** — peer-trust propagation, where the weight of any endorsement is bounded by the endorser's own attestation-stack strength (so a reporter at L5 endorsing you carries more weight than one at L2). Confirmed 2026-05-14 by owner. The EigenTrust update is bounded and deterministic; the algorithm is public and identical across clients.
- **Decay:** age-based — older endorsements weaken. Half-life shape is an implementation detail, not user-facing.
- **UI affordance:** chip with count or "12 verified peers" framing. No social-graph visualization.
- **Strength scalar example (prototype):** `0.6` for a moderate peer-endorsement set.

## Stacking and rendering

- Chips render in the order above when present, left-to-right after the byline.
- No more than three chips render inline; overflow collapses to `+ 2 more` which expands to a stacked panel.
- A reporter with **zero** verified attestations renders no chips and no negative space ("unverified" is not a label; absence is the signal). The Score reflects the absence via the Identity Verification pillar; copy in the score panel explains the reading.

## How attestations feed the Daylight Score (per `daylight-extras.jsx` prototype contract)

The IDENTITY pillar (max 20 of 100; see `docs/DESIGN_CONTRACT_SCORE.md`) is:

> *"Aggregate of the reporter's five-layer attestation stack (domain, cross-platform, press credential, outlet, peer) plus the strongest layer available for each named source. Anonymous sources are valid evidence and do not penalize the score."* — `daylight-extras.jsx` line 24

This is the prototype-contract source of truth. The pillar produces 0..20 points; the function that maps `(reporter_layer_strengths, source_layer_strengths_per_named_source)` to that 0..20 range is **not** specified by the prototype.

Provisional implementation schema (subject to owner sign-off — do not commit numeric constants without ADR):

```
identity_verification_pillar =
    reporter_stack_contribution(reporter_layer_strengths)        ∈ 0..15
  + sources_contribution(per_named_source_strongest_layer)        ∈ 0..5
                                                                  (anonymous sources contribute 0, do not penalize)

clamped to 0..20.

reporter_stack_contribution and sources_contribution are TBD pending owner sign-off.
```

The 15/5 split between reporter and sources is one proposal; the prototype does not lock it. Per-layer-strength × layer-weight inside `reporter_stack_contribution` is TBD.

### What the prototype does NOT say (still owner-sign-off territory)

- Numeric per-layer weights for the reporter stack inside the IDENTITY pillar.
- The aggregation function over source attestations (mean of strongest-per-source? max? weighted by source count?).
- The decay constants for peer-endorsement aging.
- The TTL for cross-platform re-checks.

These remain halt-on-uncertainty triggers and Do-Not-Touch items.

## Verifiability over verdicts

This contract enforces the NORTH_STAR Pillar 1 + the goal's "verifiability over verdicts" hard constraint:

- The Score never says "trustworthy" or "not trustworthy." It says how thoroughly the evidence chain is verified.
- The chip labels never include adjectives ("strong", "weak", "suspicious"). They state what is known.
- Copy on the Score panel explicitly tells the reader: "Daylight verifies the chain. You decide the story."

## Rendering rules

- Chips: outlined `1px solid var(--rule)` on dark backgrounds, `1px solid var(--rule-paper)` on light. Background transparent. Text `var(--ink-cream)` (dark) / `var(--ink-deep)` (light). Padding `0 var(--s-3)`. Height `28px`. Corner radius `var(--r-1)`.
- Active/hover: text shifts to `var(--amber-bright)`. No background fill. No shadow.
- Pressed: nothing — chips are not buttons by default; tapping expands the source panel via a separate affordance.
- No glyphs inside chips. Text only.
- Type: `var(--ff-sans)`, `var(--t-small)`, weight 500.

## What is NOT verified by this protocol

- The factual accuracy of any claim made in an article.
- The motives or biases of the reporter / outlet.
- The completeness of the citation list.
- Whether the article is "good journalism" by any taste standard.

The Score visualizes verifiability of the chain. The reader judges everything else.

## Open items (owner sign-off required)

- [ ] Numeric per-layer weights inside the IDENTITY pillar (Domain / Cross-platform / Press credential / Outlet / Peer).
- [ ] Decay function shapes (cross-platform TTL, press credential decay curve, peer-endorsement half-life).
- [ ] Reporter-vs-source split inside IDENTITY pillar (15/5 proposed; prototype does not lock).
- [ ] Source-attestation aggregation function (strongest layer per named source; how do multiple named sources combine?).
- [ ] Issuer-allow-list policy: does Daylight ship with a curated list of recognized press credential issuers, or is any signed issuer chain accepted (subject to the issuer's own attestation level)? Privacy/inclusion trade-off — owner decides.

## Skip semantics — the "stop at any layer" affordance

Per the prototype's AttestationFlow (`daylight-tooling.jsx`): every layer has a "SKIP THIS LAYER" button alongside the primary action. Skipping a layer is a one-click choice, not a buried setting. Readers see the resulting incomplete stack and judge accordingly. Daylight does not penalize skipping; the protocol surfaces what is, not what could have been.

## Transparency log surface

The `TransparencyLog` page in `daylight-trust.jsx` shows attestation revocations as public, signed, mirrored events. Example entry: `2026-04-02 ATTESTATION REVOKED · L3 press credential expired without renewal. Reporter notified; profile updated. sig 0xa201·7790`. The verification contract requires this surface to render every revocation event in chronological order with the signing key fingerprint.

## Signing-key model (RESOLVED 2026-05-14)

**Pure PQC, no hybrid.** Per owner ratification of Conflict 9: x0x itself deprecated hybrid composition; Daylight follows x0x. Signing keys are pure **ML-DSA-65** as provided by `saorsa-pqc` through `daylight-identity`. Channel encryption is pure **ML-KEM** at the level x0x ships (currently ML-KEM-768 per `saorsa-pqc 0.5.1`; ML-KEM-1024 only if x0x exposes it for source-channel high-risk surfaces). The prototype's `Ed25519 + ML-DSA-65 (post-quantum hybrid)` label in `SettingsKeys` and `ML-KEM-1024 + X25519` in `SourceIntake` are stale — they predate x0x's removal of hybrid. Prototype copy should be updated when those surfaces are implemented.

**Four-word addressing** is the human-readable layer over long PQC public keys. Every Daylight identity has both:
- A **PQC public-key fingerprint** (cryptographic), e.g., `4f9c · b21e · 8a30 · ee04` — four 16-bit hex groups separated by `·`. Surfaced in Settings panel, source-conversation header, transparency log.
- A **four-word address** (human), e.g., `silver-dawn-91-pinion`. Sources remember and share these; reporters publish them on articles. The four-word address resolves via `saorsa-labs/four-word-networking` to the underlying PQC key.

Fingerprint surfaces:
- The reporter's Settings panel (their own key).
- The source-conversation header (the reporter's key, so the source can verify).
- The transparency log (revoked keys with their final fingerprint).

## Multi-device + recovery (per `SettingsKeys`)

- **Multiple trusted devices** per identity. Each device has its own key fingerprint and a "last seen" timestamp. Primary device is marked `PRIMARY`. Air-gapped recovery keys exist as a special device type marked `OFFLINE`.
- **3-of-5 recovery countersign** is the default for key recovery (matching a common Shamir (SSS) wallet-recovery pattern, but here it's an identity-level rather than wallet-level mechanism). Recovery contacts are other Daylight reporters / editors with verified identities.
- **Key rotation:** "Rotating keeps your old signatures valid; new articles will be signed with the new key. Old keys are kept in your transparency log." Rotation is non-destructive of past signatures.

## Panic button (per `SettingsKeys`)

A reporter under threat can initiate `PANIC`, which:
1. Revokes all device keys.
2. Burns active source channels.
3. Posts a signed dormancy notice on the reporter's profile.

**Reversible within 72 hours by recovery countersignature; permanent after.** This is a load-bearing security feature for journalists facing acute threat (e.g., border crossing, raid). Implementation contract: each of the three actions is a separate signed event; the 72h window is enforced cryptographically (the recovery quorum produces a signed restoration event that the network accepts only within the window).
