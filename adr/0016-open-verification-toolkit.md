# 0016. An open verification toolkit: one engine, a plug-in per scheme, on-device only, evidence never verdicts

- **Status:** Accepted
- **Acceptance:** Prospective. The owner asked for a tool anyone on the internet can install to detect, flag and filter AI-generated content, and approved the design and the extension distribution ("I agree to all", Conflict 16 items 2–3) on 2026-09-26.
- **Date:** 2026-09-26
- **Deciders:** owner
- **Sources:** `docs/DAYLIGHT_NORTH_STAR.md` §A11; open owner question (Conflict 16); `crates/daylight-verify`, `crates/daylight-c2pa`, `crates/daylight-verify-wasm`, `apps/extension`, `crates/daylight-app-core/src/check.rs`

> Redacted per ADR-0026: attribution only; the decision and its rationale are unchanged.

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict. Consistent with ADR-0007 (agents attest, never score) and ADR-0012 (discourse records, not verdicts).

## Context

People everywhere need to tell verified capture from generated media, on sites Daylight doesn't control. Three kinds of evidence exist, of very different strength:
- **Verified origin**, a trusted signature. Strong.
- **A declared AI source**: C2PA or IPTC "trained algorithmic media", or a generator watermark. Reliable when present, meaningless when absent.
- **Statistical detector guesses.** Weak and biased.

Mixing them produces false accusations at scale.

## Decision

1. **One engine, `daylight-verify`.** Pure Rust, no I/O.
   - It has one `Adapter` per scheme. Built: IPTC digital source type; C2PA via `daylight-c2pa`. Planned: Apple Reference Image, open watermark decoders, platform AI labels, identity schemes.
   - Supporting a new platform's scheme means adding an adapter.
2. **Four verdicts:** verified origin, declared AI, mixed, unknown. Surfaces refine "unknown" into "signed, signer unverified", "provenance broken" and "declared artwork".
   - A detector hint never produces a label.
   - "Unknown" is never shown as "fake".
3. **On-device only.** Surfaces:
   - the library;
   - the WebAssembly build (`daylight-verify-wasm`);
   - the browser extension (`apps/extension`: Chromium and Firefox builds, Safari via the converter);
   - the Press app's **Check** screen (`AppCore::check_media`).

   Nothing about what a person checks leaves their device. There is no Daylight server to pressure or subpoena.
4. **Fingerprints** are exact (BLAKE3) and perceptual (PDQ), so re-encoded copies match. That matters because platforms strip metadata.
5. **Signed claims registry (planned, next).** Claims become a new record type with its own signing context (ADR-0004), stored through `daylight-storage` and gossiped over x0x. Readers look up downloaded shards, never an item-by-item query.
   - Claims are attributed, weighted by the signer's trust stack (ADR-0013 seeds), and shown with disputes.
   - Verified provenance outranks claims. Nothing is taken down.
6. **Distribution:**
   - The extension ships through the browser stores and as signed downloads from Autonomi.
   - A Bluesky labeler may run as a separate, bounded service. Its classical atproto key signs only public labels mirroring PQC-signed claims (Conflict 16 item 2). It is the only classical key anywhere, and it signs nothing else.

## Consequences

### Positive
- Evidence travels to where misinformation spreads, without Daylight becoming a moderator or a surveillance point.
- The same engine enforces ADR-0015 at publish and powers the reader's Check screen, so what Daylight refuses is exactly what the checker flags.

### Negative
- Most platforms strip C2PA on upload. Until the claims registry exists, re-shared copies read "no provenance".
- The WebAssembly engine is about 10 MB, mostly C2PA; first load is slow on weak devices.
- Browser extensions can't see inside native apps. The mobile share-sheet "Check this" needs native work (a Mac session).
- Extension stores are gatekeepers; signed direct downloads are the fallback.

### Neutral
- The extension keeps settings in `chrome.storage.session` (memory, cleared when the browser closes). It keeps no browser persistence of content.
