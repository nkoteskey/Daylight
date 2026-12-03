# Daylight North Star — v0.12

> **Base contract + amendment layer.** The project has exactly one north star: **`docs/northstar/NORTH_STAR.md`** (write-protected; changes need the `ALLOW-VERIFIER-CONFIG-CHANGE` marker). This file resolves the `/goal` brief's `/docs/DAYLIGHT_NORTH_STAR.md` reference to it and, as of v0.5, carries **owner-directed amendments** (§A1–§A11 below) that layer on top of the base. Amendments **add to or refine** the base; they do not override any existing decision. Where a base line is reclassified (only §A6 does this), the reclassification is called out explicitly. Folding these amendments into `NORTH_STAR.md` itself requires the `ALLOW-VERIFIER-CONFIG-CHANGE` marker at `/sail` Phase D.

## Changelog

### v0.12 — 2026-09-26 (everything pending in v0.11 built)

No decision changes. The v0.11 status table below is updated in place: §A2, §A3, §A4, §A5, §A7, §A8 and §A11 now have code on this line. Binding records are ADR-0018 (Accepted: pairs, Apple tier, revocation, per-asset signatures, device choice) and ADR-0019 (Proposed: witness mechanism, 10-minute tolerance and fork/time-conflict penalties await the owner, Conflict 14). Remaining gaps are seams S-38 to S-49 in `docs/ARCHITECTURE.md` §7.

### v0.11 — 2026-09-26 (moved onto the architecture line)

The architecture line (`claude/daylight-architecture-review-nwwjzp`) is the real Daylight; the amendments below were first built on the older `main` line and are now carried onto it. **Every decision below stands unchanged.** Where the architecture line already had an equivalent, its implementation wins and the amendment is satisfied by it. Where it didn't, the amendment is added. Binding decisions are recorded as ADRs, per this line's rules.

| § | Decision | On this line |
|---|---|---|
| §A1 | Capture tiers (Apple Reference Image > capture C2PA > software C2PA) | **Built.** `daylight_score::CaptureTier` + `constants::TIER_WEIGHT_*`; tiers from `daylight-c2pa`. ADR-0014 (Proposed: confirm the ADR-0013 framing). |
| §A2 | Reference/derivative pair + compare view | **Built (v0.12).** `MediaItem.reference` (published / withheld with salted commitment / revealed), declared transforms, separate full-size confirmation on the Desk, compare view with redactions outlined. ADR-0018. |
| §A3 | Read-time revocation, private list, 6 h refresh | **Built (v0.12)** as the mechanism: whole list in memory, 6 h freshness, "as of" when stale, Score recomputed at read time. Nothing fetches Apple's list yet (S-39). |
| §A4 | Per-asset reporter attestation optional; device identity is the supplier's choice | **Built (v0.12)** on the reporter side: `daylight.asset-attestation.v1`, off by default, tradeoff sentence; source-supplied credentials withheld as `device_not_linked` unless the source chose to link. The source-app question awaits the calm-pass review (S-43). |
| §A5 | Apple-native verification first; pluggable off-Apple verifier | **Seam built (v0.12):** `AppleReferenceVerifier`; default is "verify on an Apple device" and the next tier. The native adapter needs iOS/macOS 27 and Apple's documentation (S-38). |
| §A6 | Trusted Data Layer future/optional | **Satisfied.** `daylight-accountability` runs on `MemoryEscrow` until TDL exists; nothing waits on it. |
| §A7 | History cannot be rewritten: disclosed withholding, witnessed times, forks shown | **Built (v0.12):** withholding only at first publish, reveals must match, violations counted; `daylight.witness-receipt.v1` (opt-in, never on reading); forks by the byline and claimed-time conflicts lower Edit Integrity; branches shown. ADR-0019 (Proposed: numbers await the owner). |
| §A8 | Dawnline ("Edit history") | **Built.** Evidence panel section "Dawnline · Edit history" with branches, witness times and reference events; per-identity ledger at `/ledger/:id` (counts and links, no ranking). |
| §A9 | Web delivery over Autonomi WebRTC | Plan stands; `daylight-storage` is the seam an Autonomi browser backend plugs into (ADR-0005). |
| §A10 | No generated content on Daylight | **Built.** ADR-0015; `daylight_publish::check_content_policy`; Desk, Institution and CLI require the declaration. |
| §A11 | Open verification toolkit | **Partly built.** `daylight-verify` engine, `daylight-c2pa` (C2PA validation + trust list), `daylight-verify-wasm`, `apps/extension`. Platform hooks: Mastodon bot and Bluesky labeler built in `daylight-hooks` (ADR-0017, Proposed; not yet run live, S-45). Mobile "Check this" built, untested on a device (S-44). Claims registry: signed `ContentClaim` records, claim batches over gossip, lookups on-device; Check shows them and anyone with an identity can sign one. |

References below to crates that exist only on the older line (`daylight-capture`, `daylight-dawnline`, `daylight-ingest`) and to its D-1..D-16 phase ladder are historical. See the table above, `docs/ARCHITECTURE.md` §8 (F-phases) and `docs/PRODUCT_PLAN.md`.

### v0.10 — 2026-09-26 (owner-directed)

| # | Change | Section |
|---|---|---|
| 18 | **No generated content on Daylight.** Generative-model text, images, audio and video are banned. Assistive tools (transcription, translation, grammar/spelling) are allowed only when disclosed and checked by a named person. In-camera processing is fine. Enforced in four layers: refuse AI-declared media at ingest, reward verified capture, require a signed authorship declaration, and flag violations found later on the permanent record. | §A10 |
| 19 | **Open verification toolkit for the whole internet.** One engine with a plug-in adapter per verification scheme, shipped as a library, a WebAssembly build, a browser extension, a mobile "Check this" action, platform hooks, and a signed claims registry that serves as the open API. Four-state labels; detector guesses never produce a label. | §A11 |
| 20 | Mission widened: beyond scoring provenance, Daylight works against misinformation, disinformation and propaganda, and helps people identify AI-generated writing, images and video anywhere online. Anti-scope unchanged: Daylight removes nothing (not a moderation service) and runs no server-side AI judgement (all detection runs on the user's device). | §A10, §A11 |
| 21 | New phases **D-15** (verification engine + extension) and **D-16** (claims registry + platform hooks) added to the phase table. | CLAUDE.md |

### v0.9 — 2026-09-26 (owner-directed)

| # | Change | Section |
|---|---|---|
| 15 | Dawnline keeps its name, with **"Edit history"** as its plain label wherever a reader might not know the word. | §A8 |
| 16 | **Web delivery over Autonomi WebRTC** planned: browsers read articles straight from Autonomi and verify them locally, with no gateway to trust. Reads fold into D-2 (adapter) and D-6 (reader); a Daylight web reader published on Autonomi itself is planned; per-outlet publication sites wait for Autonomi's mutable Pointer type. Upstream is experimental, so nothing depends on it yet. | §A9 |
| 17 | **Implementation started:** capture tiers, private revocation checks, withheld-reference commitments, dynamic score, and the Dawnline core are in code (`daylight-capture`, `daylight-dawnline`, `daylight-score`, `daylight-protocol`). | §A1–§A8 |

### v0.8 — 2026-09-26 (owner-directed)

| # | Change | Section |
|---|---|---|
| 14 | The version-history surface is named **Dawnline** (replaces the working name "Article Rolodex", which was only an example). | §A8 |

### v0.7 — 2026-09-26 (owner answers to Conflict 13)

| # | Change | Section |
|---|---|---|
| 9 | **Both Apple outcomes designed for.** Off-Apple verification is one pluggable verifier: it switches on if and when Apple publishes certificates and revocation data; until then the v0.5 fallback applies. Nothing else changes either way. | §A5 |
| 10 | **Private revocation checks.** Readers never ask Apple (or anyone) about a specific image. They download the whole signed revocation list, shared over the Daylight network, and check it on their own device. | §A3, §A5 |
| 11 | **Device identity is the image supplier's choice.** Sources default to not linking their device; reporters choose per device. If the Apple credential can't be separated from device identity, "don't link" means the credential is withheld (disclosed per §A7). | §A4 |
| 12 | **Refresh time set:** revocation list refreshed every **6 hours** when online. | §A3 |
| 13 | **Tier weights proposed:** Apple Reference Image **100%**, hardware C2PA **80%**, app-level C2PA **50%**. Ratified at D-5 with the other score numbers. | §A1 |

### v0.6 — 2026-09-26 (owner-directed)

| # | Change | Section | Touches Do-Not-Touch item? |
|---|---|---|---|
| 7 | **History cannot be rewritten.** Closes three gaps in the v0.5 source-safety gate: withholding a reference is now a **public, signed disclosure** with a salted commitment; it is decided **only at first publish** and never later; publisher-asserted timestamps are backed by **independent first-seen witness times**; **forks** (two edits from one version) are detected and shown. | §A7 (revises §A2) | Yes — Edit Integrity semantics. Owner sign-off 2026-09-26 (v0.6). |
| 8 | **Version-history surface** (named **Dawnline** in v0.8): a reader surface for walking every timestamped version of an article, plus a per-journalist / per-publisher ledger of every edit, correction, retraction, withheld reference, and fork across all their articles. Extends the base "public scrubbable edit history" (D-4). | §A8 | No (extends D-4's diff viewer; adds no engagement surface). Open items: open owner question, Conflict 14. |

**Unchanged by v0.6:** everything listed as preserved under v0.5, plus §A1 and §A3–§A6 as written. Only §A2's source-safety gate is revised.

### v0.5 — 2026-09-26 (owner-directed)

| # | Change | Section | Touches Do-Not-Touch item? |
|---|---|---|---|
| 1 | **Apple Reference Image** added as **capture-integrity Tier 1** inside the Capture Provenance pillar, ranked above hardware C2PA (Tier 2) and app-level C2PA (Tier 3). Pillar name, position, and 0–20 range unchanged. | §A1 | Yes — C2PA ingest contract / capture pillar. Owner sign-off 2026-09-26. |
| 2 | **Storage spec:** reference JPEG + published derivative stored as a **linked, content-addressed pair** on Autonomi; reader UI gains a **side-by-side compare view**. | §A2 | Yes — C2PA ingest contract (new stored artifact). Same sign-off. |
| 3 | Capture pillar **re-evaluates revocation status at read time**. Score is **dynamic**; evaluation results are cached with a TTL. | §A3 | Yes — score semantics. Same sign-off. |
| 4 | **Reporter per-asset attestation** (saorsa-pqc ML-DSA-65 signature) is **OPTIONAL**. Unlinkability tradeoff for high-risk sources documented. | §A4 | No (additive; article-envelope signature stays mandatory). |
| 5 | **Verification path:** native iOS/macOS via Apple Reference Image APIs (iOS/macOS 27) first. Web and non-Apple verification marked **open** pending Apple cert / revocation-list availability. | §A5 | No. Open owner question (Conflict 13). |
| 6 | **Autonomi Trusted Data Layer** moved to **future / optional**. Candidate use: zkTLS attestation of source-document fetches. **No roadmap dependency.** | §A6 | No. Reclassifies the TDL line in base `Constraints → Timeline`. |

**Unchanged by v0.5 (explicitly preserved):** the five pillars and their order/names; 0–20 per pillar / 0–100 aggregate (`[SCORE-SCALE]`); pure PQC, no hybrid (`[CRYPTO]` 2026-05-14); in-process verify / daemon sign split (`[VERIFY]`); sunrise visualization (since replaced by the chain rule, ADR-0006) and warm-only palette; mandatory ML-DSA-65 article-envelope signature on ingest; Autonomi as the sole persistence path; iOS pre-resolution posture; 0% tipping fee; every anti-scope item; the D-1..D-14 phase table and ordering.

### ≤ v0.4

Unnumbered. `docs/northstar/NORTH_STAR.md` authored by `/create` (2026-05-03); this file added as a thin pointer (2026-05-13). Version numbering starts at v0.5; no content from earlier revisions was removed.

---

## Amendments (v0.5 – v0.6)

### §A1 — Capture-integrity tiers inside Capture Provenance

The Capture Provenance pillar (pillar 1, max 20) now grades **each evidence asset by capture-integrity tier** instead of treating every valid capture credential as equal. Tier is per asset; the pillar aggregates across the article's assets.

| Tier | Credential | Trust anchor | Notes |
|---|---|---|---|
| **1** | **Apple Reference Image** | Apple-issued device/capture credential, verified via Apple Reference Image APIs (iOS/macOS 27) | Strongest. Subject to read-time revocation (§A3). Requires the linked reference/derivative pair (§A2). |
| **2** | **Hardware C2PA** | C2PA manifest signed by a capture-device secure element (camera-embedded signing) | Existing `daylight-c2pa` path. |
| **3** | **App-level C2PA** | C2PA manifest signed by capture software, not hardware | Existing `daylight-c2pa` path. |
| — | None | — | Unchanged rule: not penalized, simply does not contribute. |

Rules:
- An asset scores at the **highest tier it currently verifies at**. An asset may carry credentials for several tiers (e.g. Apple Reference Image + C2PA); if the top credential fails or is revoked, the asset falls to the next valid tier rather than to zero.
- The existing byte-weighted contribution rule (`DESIGN_CONTRACT_SCORE.md`, CAPTURE row) is retained; tier becomes a **per-asset multiplier** on that contribution. Tier 1 ≥ Tier 2 ≥ Tier 3 > none is ratified. **Proposed multipliers (v0.7): Tier 1 = 1.0, Tier 2 = 0.8, Tier 3 = 0.5, none = 0.** Example: an article whose only image is hardware-C2PA-signed gets 16 of 20 Capture points; the same image with an Apple Reference Image gets 20. Rationale: hardware signing is close to Apple-grade but has a weaker revocation story; app-level signing proves the software, not the sensor. Final numbers are ratified at D-5 with the other score constants (owner sign-off).
- Surfaces name the tier in plain language ("Captured with Apple Reference Image", "Hardware-signed capture", "App-signed capture"). No badges shaped like shields/locks; no traffic-light coding by tier — tier reads as beam brightness only.

### §A2 — Storage: linked reference/derivative pair + compare view

- **Stored pair.** For every Tier 1 asset, the article bundle stores two content-addressed objects on Autonomi: the **reference JPEG** (bit-for-bit as produced under the Apple credential) and the **published derivative** (the crop/resize/redaction the reader sees).
- **Link record.** A small link record binds the pair: both Autonomi addresses, the declared transform list (crop, resize, exposure, redaction regions), and the asset's credential/manifest address. The link record is part of the article envelope and is therefore covered by the mandatory ML-DSA-65 envelope signature. Permanence and edit semantics are unchanged: replacing either half is a public edit event, never an overwrite.
- **Compare view.** Reader UI offers a side-by-side reference ↔ derivative view with the declared transforms listed beneath (and redaction regions outlined). It is opt-in (tap/click), works offline once the pair is fetched, and follows `DESIGN_BRIEF.md` (warm palette, editorial restraint; no magnifier iconography).
- **Source-safety gate (required; revised v0.6 — see §A7).** Autonomi storage is permanent. A reference image may contain what the derivative redacts (faces, locations, metadata). The publish flow must require the reporter to confirm the reference is safe to publish **permanently**. If it is not, the asset is published **without** the reference half and cannot claim Tier 1 publicly (it falls to Tier 2/3 if it has those credentials). Source protection outranks score. Withholding is **not silent** and is available **only at first publish** (§A7).

### §A3 — Read-time revocation; dynamic score with TTL cache

- Apple can **retroactively revoke** a Reference Image credential. Therefore the Capture pillar **re-evaluates revocation status at read time**, not only at ingest. The Daylight Score is **dynamic**: the same immutable article can score lower tomorrow than today.
- **Stored vs. computed.** What is stored on Autonomi (pair, link record, manifests) is immutable and never rewritten on revocation. Revocation status and the resulting score are **computed**, never persisted into the article bundle.
- **How readers check (private by design, v0.7).** A reader never asks Apple, Daylight, or any server "is *this* image revoked?". A per-image question reveals, to whoever answers it, which article that person is looking at and from what network address. That is reader profiling (forbidden by the base guardrails) and can endanger readers in hostile jurisdictions. Instead, the reader's app downloads the **whole revocation list** (or a compact filter of it) and checks locally. The list is fetched from Apple by any node, then shared over x0x gossip / Autonomi; because it is Apple-signed, relaying nodes cannot tamper with it. If Apple only offers per-image lookups, readers still do not query: volunteer relay nodes check all Tier 1 credentials on a schedule and gossip Apple's signed answers, and readers read those.
- **Refresh (v0.7).** The revocation list is refreshed at most every **6 hours** while online. Each article shows "revocation checked <time>". Worst case, a newly revoked credential keeps Tier 1 for up to 6 hours plus gossip delay.The downloaded list lives in memory or behind the Autonomi adapter — never `localStorage` / `sessionStorage` / `IndexedDB` / raw `fs` (verifier invariant `no_browser_persistence_outside_autonomi` is unchanged).
- **Offline / stale.** When a check cannot complete (offline, 2G timeout) and the cache is expired, show the last-known result with an "as of <date>" note; never present a stale result as fresh, and never block article rendering on the check.
- **On revocation.** The asset drops to its next valid tier (§A1). The surface says so plainly ("Apple capture credential revoked on <date>"). The chain rule dims accordingly — no red, no warning iconography.

### §A4 — Reporter per-asset attestation is OPTIONAL

- A reporter **may** sign an individual asset with their saorsa-pqc ML-DSA-65 identity (via x0xd, per `[CRYPTO]` / `[VERIFY]`). This is **optional per asset**.
- **Not affected:** the article-envelope signature remains **mandatory** on ingest (`DESIGN_CONTRACT_INGEST_API.md`). Byline identity is established there.
- **Score effect:** omitting a per-asset attestation **never lowers** Capture Provenance. Capture tier comes from the capture credential (§A1), not the reporter's signature.
- **Unlinkability tradeoff (documented for high-risk sources).** A per-asset signature is a permanent, publicly verifiable statement that *this reporter handled this exact asset*. On permanent content-addressed storage, that enables:
  - **cross-asset linkage** — the same key across assets reveals which assets came through one reporter, which can narrow down a shared source;
  - **cross-article correlation** — assets reused or re-cropped across stories become linkable to one handler;
  - **timeline inference** — signature timing relative to capture can narrow when/where a handoff occurred.
  For assets supplied by high-risk sources, the reporter should default to **no** per-asset attestation. The publish flow surfaces this choice calmly, with the tradeoff in one plain sentence, defaulting to *off* for assets that arrived via source intake. The Apple credential itself may also be device-linked (see below).
- **Device identity: the supplier's choice (v0.7).** Whether the Apple credential identifies the capturing device is not yet known. It cuts both ways: for a reporter, a stable device identity across many images is evidence ("all these came from my phone, on these dates"); for a source, it is a trail back to them. Daylight respects both by letting **whoever supplied the image** decide:
  - **Source-supplied images:** default is *don't link my device*. The source intake asks once, in plain calm language, and "no" needs no explanation. This adds a question to the source intake flow, which is a Do-Not-Touch surface, so the copy needs the calm-pass review before it ships.
  - **Reporter's own captures:** the reporter chooses per device, with the tradeoff in one sentence. No default is forced.
  - **If the credential can't be separated from device identity** (to be confirmed once Apple documents it), *don't link* means the Apple credential is **not published** for that image. The image then scores at its next tier, and the record shows "Apple credential withheld for source safety" (same disclosure rule as §A7). If the credential can be presented without device identity, it is published that way and keeps Tier 1.

### §A5 — Verification path: Apple-native first; web/non-Apple open

- **First path:** native verification on **iOS 27 / macOS 27** via Apple Reference Image APIs, inside the Tauri iOS/macOS targets through the platform adapter. Verified results feed the same Capture pillar computation as other tiers.
- **Off-Apple verification: designed for both outcomes (v0.7).** Web, Android, Windows, and Linux get a single pluggable Apple verifier. If Apple publishes the certificate chain and revocation data (likely, eventually), the verifier switches on and off-Apple readers verify Tier 1 exactly like Apple readers, with no other code or contract change. If Apple never does, the fallback below stays permanent. Until then, non-Apple readers show Tier 1 assets as **"Apple capture credential — verify on an Apple device"** and score the asset at its **highest tier verifiable on that platform** (Tier 2/3 if present, otherwise none). They never claim Tier 1 without verifying it.
- **Consequence to accept:** until resolved, the same article can show different Capture values on Apple vs. non-Apple readers. Surfaces must state which platform the check ran on.
- **Not permitted as a workaround:** a Daylight-run verification server that non-Apple clients query. That would be a centralized trust point, which conflicts with Decentralized Stack Constraints and the in-process verify posture (`[VERIFY]`).

### §A6 — Autonomi Trusted Data Layer: future / optional

- TDL moves from "tracked against Saorsa's TDL Phase 3 (~June 2026)" (base `Constraints → Timeline`) to **future / optional**. **No phase in D-1..D-14 depends on it**, and no must-have waits on it.
- **Candidate use (not scheduled):** zkTLS attestation of source-document fetches — proof that a cited primary document was fetched from a given origin at a given time, strengthening Citation Density (pillar 5) without trusting the reporter's copy.
- The earlier Q6 TDL ideas (EigenTrust-style reputation propagation, citation quality weighting) stay recorded in `CREATE_QUESTIONNAIRE_RESPONSES.md` as nice-to-haves. The `[SCORE]` decision to use EigenTrust for the Identity pillar's peer-endorsement layer is **not** TDL-dependent and stands.

### §A7 — History cannot be rewritten (v0.6)

**Principle.** Publishing is immutable. Nothing that has been published can be removed, replaced in place, or re-dated. A journalist or publisher can *add* to the record (edits, corrections, retractions) but can never subtract from it. Every addition is signed, timestamped, and visible.

**Why §A2 needed this.** As written in v0.5, the source-safety gate could be misused to hide a manipulation: withhold the reference, publish only the derivative, and the reader never learns a reference existed. It could not erase anything already published, because the gate runs before anything reaches Autonomi. v0.6 closes the remaining gaps:

1. **Withholding is a public disclosure.** When a reporter withholds a reference, the link record says so: `reference: withheld`, with a reason code (`source_safety` is the only reason in v0.6) and a **salted hash commitment** to the reference. The commitment lets the reporter reveal the reference later and prove it is the same file. The salt stops an adversary who already holds a candidate image from confirming a match by hashing it. Readers see "Reference withheld for source safety", which is not an accusation but is part of the permanent record and counted in the Dawnline ledger (§A8).
2. **Withholding is decided once, at first publish.** A reference that has been published stays published. A later edit cannot convert a published reference to withheld, and cannot remove either half of a pair; replacing a half is a new version, and the old one stays reachable. A withheld reference can be revealed later (it must match the commitment); it can never be un-revealed.
3. **Mistakes cannot be undone, so the gate must prevent them.** This is the deliberate cost of immutability: if an unsafe reference is published by mistake, Daylight cannot delete it. A retraction edit can stop clients from rendering it by default, but the bytes remain on Autonomi. The publish flow therefore makes the reference check an explicit, separate confirmation (not bundled with "Publish"), and shows the reference at full size before confirming. This extends the base's accepted risk ("retraction is a public edit, not a delete", `RISKS.md`).
4. **Timestamps are witnessed, not just claimed.** The envelope timestamp is signed by the publisher, which proves who claimed the time but not that the time is true. A publisher could backdate an edit to make a correction look earlier. Each version therefore also carries **first-seen times** from independent x0x peers that co-sign receipt of the envelope. The Dawnline shows both; if the claimed time is earlier than the earliest witness time by more than a tolerance, the version is marked "claimed time precedes first sighting". Witness mechanism and tolerance are open (open owner question, Conflict 14). No Daylight-run timestamp server.
5. **Forks are detected.** Every edit names its parent (`edit_basis`). Two different versions with the same parent are a **fork**: a sign that different readers may have been shown different stories. Clients that see both publish that fact via gossip; the Dawnline shows both branches side by side. A fork is never auto-resolved and never hidden.
6. **Edit Integrity reflects this.** Detected forks and claimed-time-before-first-sighting conflicts lower the Edit Integrity pillar (pillar 4). Withheld references and ordinary corrections do **not** lower it. Honest corrections are good journalism. Amounts are TBD at D-5 with the other score constants.

**Known gap (open).** A publisher could abandon an article and publish a near-duplicate as a *new* article, leaving the old history orphaned. Both remain public and the old one stays in the Dawnline ledger under their identity, but nothing links them automatically. Whether to detect this, and how without server-side AI judgement (anti-scope), is open owner question Conflict 14.

### §A8 — Dawnline: the article's version history (v0.6; named v0.8)

A reader surface built on the D-4 edit-history chain. Two views:

- **Article view — how the story developed.** Flip through every version of one article in order, from first publish to now. Each card shows: version number, signed publish time, witnessed first-seen time (§A7.4), who signed it, and the kind of change (edit, correction, retraction, reference revealed, reference withheld). Any two versions can be diffed side by side (text, citations, media, and reference/derivative pairs). The current Daylight Score and the score at each version are both shown, so a reader can see when provenance got stronger or weaker. Forks show as parallel branches.
- **Identity view — the ledger.** For any journalist or publisher identity: every article, and every edit, correction, retraction, withheld reference, fork, and timestamp conflict across all of them, in time order. Counts are shown as plain facts with no ranking, no leaderboard, and no "trust grade". This is how a reader checks whether someone is quietly rewriting history.

Rules:
- Read-only, public, and computed from what is already on Autonomi; no new data is collected about readers. Browsing happens locally; nothing about what a reader flipped through is recorded or gossiped (no reader profiling).
- Works offline for any version already fetched; loads versions lazily so it stays usable on 2G.
- Not an engagement surface: no comments, reactions, or annotations on versions.
- Visual form follows `DESIGN_BRIEF.md`: warm palette, no traffic-light colors on conflicts, no clock/magnifier/eye iconography. Implemented against the prototype's `EditHistory` diff viewer (`daylight-tooling.jsx`) as the starting point.
- **Name: Dawnline (v0.8).** A story's line from first light (first publish) to now; every version is a point on it. Fits the sunrise metaphor without clichés. It works like a Wayback Machine for one article, except versions come from signed, immutable publications, not outside snapshots. Used in copy as "the Dawnline" / "View Dawnline". A quick search (2026-09-26) found no software, news, or archive product using the name; existing uses are a musician, a fashion label, a tabletop game, and an investment firm. Get a formal trademark clearance before public launch.
- **Plain label (v0.9).** UI copy pairs the name with a plain label: "Dawnline · Edit history". The plain label alone is fine in compact surfaces.
- **Code (v0.9).** `crates/daylight-dawnline`: ordering, forks, witnessed-time flags, withdrawn-reference flags, any-two-version diff, per-identity ledger, and `EditSignals` for the Edit Integrity pillar.
- **Phase fit.** Article view belongs to D-4 (edit history + diff viewer). Identity view needs D-7 identities and ships with D-6/D-7 reader surfaces. No new phase needed.

### §A9 — Web delivery over Autonomi WebRTC (v0.9)

**What upstream has (checked 2026-09-26).** Autonomi merged browser-direct access on 2026-09-22 (ant-node #220, saorsa-transport #160, ant-client #186 in the WithAutonomi org). A browser can connect straight to Autonomi nodes over WebRTC and download, stream, or upload files. The browser checks every chunk against its content address itself (BLAKE3), so there is no gateway to trust. Nodes prove identity with an ML-KEM-768 / ML-DSA handshake, which matches Daylight's pure-PQC rule. The client is `@withautonomi/browser-sdk` (repo `WithAutonomi/ant-browser-sdk`). **It is labelled experimental, is not yet on npm, and node, client and SDK must be upgraded together.** Mutable data (the Pointer type, needed for a "latest version" link) is still an open PR, and there is no site format or naming system for Autonomi 2.0 yet.

**Why it matters for Daylight.** Today a web reader needs someone's server to fetch articles. With this, the web build can read articles, media, reference/derivative pairs and Dawnline versions directly from Autonomi and verify them in the tab. That is the local-first, verify-in-the-renderer posture (`[VERIFY]`) extended to the plain web.

**Plan (no new phase; fits the existing ladder):**
1. **D-2 — browser backend for the Autonomi adapter.** A TypeScript adapter under `packages/autonomi-adapter/` that wraps the browser SDK behind the same interface as the Rust `AutonomiAdapter`. **Read-only first.** Pin the SDK to an exact version. Keep the SDK's upload staging (it uses IndexedDB) inside the adapter directory, which is where the verifier invariant `no_browser_persistence_outside_autonomi` allows it.
2. **D-6 — web reader reads from Autonomi.** Articles, media, and the Dawnline load by address over WebRTC and are verified locally. Revocation lists (§A3) and witness receipts (§A7.4) travel the same way. Works with no Daylight server.
3. **Daylight on Autonomi (with D-6).** Publish the web reader itself as an immutable bundle on Autonomi, one address per release. Each release is announced with its address and signed by the project identity. Readers can pin a release. Honest caveat: the very first page load still has to come from somewhere a normal browser can reach (any static host or mirror); after that, everything is fetched and verified from Autonomi.
4. **Outlet publication sites (future; waits on upstream Pointer).** Each outlet's site as a set of immutable versions, with a signed Pointer marking the current one. This maps directly onto the Dawnline: every version stays, the pointer is just "head". Not scheduled. It needs the Pointer type in browsers and an owner decision to add it to the phase table.
5. **Publishing from the browser: later, and not on iOS.** The SDK can upload and pay from the browser with an EVM wallet. Reporters keep publishing through the ingest API / CLI for now. In-browser paid upload is excluded on iOS (verifier invariant `ios_no_in_app_autonomi_payment`).

**Guards before anything depends on it:**
- The SDK ships seven built-in seed addresses for joining the network, and its network manifest has no authenticity check. Daylight bundles and signs its own seed list and never loads a manifest from an unauthenticated source.
- The SDK does not cap what it pays for upload quotes. Any Daylight upload path sets its own spending cap.
- Limits: 1 GB per file; WASM transfers are 6–8× slower than native; nodes behind NAT are unreachable from browsers.
- Status is tracked as open owner question Conflict 15; re-check upstream before starting D-2's browser backend.

### §A10 — No generated content on Daylight (v0.10)

**Rule (policy v1, `daylight.no-generated-content.v1`):**
- **Banned:** text, images, audio or video created by a generative model, including real captures with generated elements added.
- **Allowed if disclosed:** transcription, translation, grammar and spelling tools. Each use is listed in the article's signed declaration with the tool and the named person who checked the output. An unchecked machine transcript or translation is not allowed. This covers D-11 translations.
- **Allowed without disclosure:** ordinary in-camera processing (phone HDR, noise reduction).
- **Non-generative artwork** (CGI, data visualizations, digital art): only in the `illustrative` role, never as evidence.

**Why not just detect AI?** Detection can't prove a negative. Metadata and most watermarks disappear with a screenshot, text watermarks don't survive paraphrasing, and statistical detectors are unreliable and biased against non-native writers. So the rule rests on four layers:
1. **Refuse at ingest.** Every media file runs through every verification adapter. Anything that declares itself generated or AI-edited is refused. Media the ingest path can't see is refused too.
2. **Reward proof.** Verified capture (C2PA, Apple Reference Image) is the only positive guarantee, and it is what the Capture pillar already scores.
3. **Signed declaration.** Every article carries the publisher's signed "no generated content" declaration. Publishing is permanent and tied to identity, so a false declaration is provable later and stays on the record.
4. **Flag later.** If a published item is later shown to be generated (a generator watermark found, a weighted registry claim), its Dawnline and the publisher's ledger get a permanent flag. Nothing is deleted.

**Code (v0.10):** `AuthorshipDeclaration` in `daylight-protocol`; `daylight-verify::policy`; `daylight-ingest::{check_content_policy, publish_checked}`; the reporter app requires an explicit, signed confirmation before publishing. Layer 4 (Dawnline flags from registry claims) is not built yet.

### §A11 — Open verification toolkit (v0.10)

**Goal.** Anyone, on any site or app, can see whether media has verified origin, declares itself AI, or has no provenance, and can filter on that. It supports every verification scheme platforms use, and is open to everyone without keys or a gatekeeper.

**Labels.** Four engine verdicts: **Verified origin**, **Declared AI**, **Mixed** (a verified capture with a declared AI edit), **Unknown**. When the verdict is Unknown, surfaces add two plain facts: "Signed, signer unverified" and "Provenance broken". Detector guesses are shown as hints with their uncertainty and never produce a label. "No provenance" means unknown, not fake. Styling follows `DESIGN_BRIEF.md`: warm palette, no traffic-light colors, no shields or checkmark clichés.

**Architecture: one engine, many surfaces.**
1. **Engine** (`crates/daylight-verify`): an `Adapter` per scheme; pure Rust, no I/O. Built so far:
   - IPTC digital source type (XMP)
   - full C2PA validation (`crates/daylight-c2pa`, `c2pa-rs` 0.85, pure-Rust crypto, no remote fetches)
   - exact and PDQ perceptual fingerprints
   - claims index
   - Daylight content policy

   Planned adapters: Apple Reference Image (via `daylight-capture`), open watermark decoders (SynthID text, Video Seal, AudioSeal), platform AI labels in page metadata, and identity schemes (Bluesky domain handles, Mastodon `rel="me"`, Daylight attestations; D-7).
2. **WebAssembly build** (`crates/daylight-verify-wasm`): the engine plus full C2PA validation, runs in any browser tab.
3. **Browser extension** (`apps/extension`, Manifest V3): labels images on any page and can blur declared-AI images. Checks run on-device; settings are memory-only. Chromium build done; Firefox and Safari packages to follow.
4. **Mobile "Check this"** (built, untested on a device, S-44): a share-sheet action in the Tauri apps, because extensions can't see inside native apps. iOS Share Extension `DaylightShare` and an Android `ACTION_SEND` handler hand the original file bytes to the app through a share inbox; the app runs the Check screen's check.
5. **Platform hooks** (built v0.12, `crates/daylight-hooks`, untested live, S-45): a Mastodon bot and a Bluesky labeler whose classical key signs only public labels (ADR-0017, Proposed). The `apps/web-embed` widget is still planned.
6. **Claims registry = the open API** (built v0.12, ADR-0016; automatic batch fetching waits on the notice consumer, S-37/S-12): signed claims keyed by fingerprint, stored on Autonomi and shared over x0x. Lookups use downloaded shards, so no one learns what a person is checking. Anyone can run an HTTP relay for sites that want one.

**Guards against misuse.**
- Verified provenance outranks claims.
- Claims are attributed and weighted by the signer's identity strength.
- Disputes are shown, not resolved. Nothing is taken down.
- Checks never de-anonymize a source through metadata (§A4).

**Known limits.**
- Most social platforms strip C2PA data and watermarks on upload; perceptual fingerprints plus registry claims are the answer.
- Without trust lists, nothing reaches "Verified origin". Loading the C2PA trust list and camera makers' roots is next.
- The WebAssembly engine is about 10 MB, mostly C2PA.

### Downstream follow-ups (not done in v0.5 / v0.6)

These docs still describe pre-v0.5 behavior and should be reconciled when the relevant phase is picked up (D-3 / D-5 for §A1–§A3, D-10 for §A6):
- `docs/northstar/NORTH_STAR.md` — `Constraints → Timeline` TDL line (write-protected; fold in at `/sail` Phase D).
- `docs/northstar/RISKS.md` (TDL timeline question).
- `docs/DESIGN_CONTRACT_INGEST_API.md` — Edit history section: `reference: withheld` + salted commitment in the link record; witness co-signatures; fork detection (§A7). Its open item "Edit-history retention policy — confirm no exception cases" is answered by §A7: **no exceptions**.


---

## Authoritative base

→ **`docs/northstar/NORTH_STAR.md`** — vision, pillars, anti-scope, success metrics, current phase, constraints, taste, Decentralized Stack Constraints, Target Platforms, Do Not Touch Without Approval list, Decision Posture. Write-protected; requires the `ALLOW-VERIFIER-CONFIG-CHANGE` exception marker to amend. Read it first, then the amendments above.

## Why this file exists

The `/goal` brief lists `/docs/DAYLIGHT_NORTH_STAR.md` as a READ FIRST file. The scaffold uses `docs/northstar/NORTH_STAR.md` (the `/create` template's convention), and the project has exactly one north star. This file lets goal-prompts that reference `DAYLIGHT_NORTH_STAR.md` resolve to the base contract without duplicating it. Since v0.5 it also holds owner amendments until they are folded into the write-protected base.

## Companion foundation docs

All in `docs/northstar/`:
- `CUSTOMERS.md` — three personas (investigative journalist, whistleblower/source, reader) + tertiary publisher persona; refuses scope creep
- `METRICS.md` — north-star metric (median Daylight Score across published articles, weighted by reads); guardrails
- `RISKS.md` — top 5 risks with mitigations
- `APP_STORE_CONFLICTS.md` — pre-resolved iOS App Store conflicts
- `X0X_COMMUNITAS_FEATURE_MAP.md` — what the decentralized stack provides
- `CREATE_QUESTIONNAIRE_RESPONSES.md` — audit trail for `[INFERRED-*]` decisions

## When the goal brief asks for "DAYLIGHT_NORTH_STAR.md"

Read `docs/northstar/NORTH_STAR.md` (the base contract), then this file's amendments (§A1–§A8, as revised through v0.7).
