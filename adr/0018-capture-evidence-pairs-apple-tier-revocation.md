# 0018. Capture evidence: reference pairs with disclosed withholding, a pluggable Apple tier checked at read time, optional per-asset signatures

- **Status:** Accepted
- **Acceptance:** Owner decisions recorded in `docs/DAYLIGHT_NORTH_STAR.md` v0.5–v0.7 (2026-09-26): the reference/derivative pair and compare view (§A2), read-time revocation with a private whole-list check and a 6-hour refresh (§A3, Conflict 13 items 2 and 4), optional per-asset attestation with the unlinkability tradeoff (§A4), device identity as the supplier's choice (Conflict 13 item 3), Apple-native first with one pluggable off-Apple verifier (§A5, Conflict 13 item 1), and immutable publishing (§A7.1–3). Tier weights stay provisional under ADR-0014 / S-5.
- **Date:** 2026-09-26
- **Deciders:** owner
- **Sources:** `docs/DAYLIGHT_NORTH_STAR.md` §A1–§A5, §A7; open owner question (Conflict 13); `crates/daylight-protocol/src/capture.rs`, `crates/daylight-publish/src/capture.rs`, `crates/daylight-app-core/src/provenance.rs`; spec §5.2, §5.19, §6.2

> Redacted per ADR-0026: attribution only; the decision and its rationale are unchanged.

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict. Builds on ADR-0004 (one signing context per record type), ADR-0005 (all article bytes through `daylight-storage`) and ADR-0014 (capture tiers).

## Context

A published image is usually a crop, resize or redaction of what the camera produced. The strongest capture credential (Apple Reference Image) covers the camera's file, not the derivative. Readers need both halves to check the chain, but the camera's file can expose what the derivative redacts, and Autonomi is permanent. Apple can also revoke a credential after publication, Apple has not published its roots or credential format, and asking anyone "is this image revoked?" tells them what a reader is looking at.

## Decision

1. **Reference pairs are part of the signed record.** `MediaItem.reference` names the reference half and the declared transforms (crop, resize, exposure, redaction regions). The publication signature covers it.
2. **Withholding is a public disclosure, decided once.** A reference may be withheld for source safety only on an item's first publish. The record says so and carries a salted commitment (`BLAKE3.keyed_hash(derive_key("daylight.reference-commitment.v1", salt), bytes)`). A later version may reveal it; the bytes must open the commitment. A published reference cannot become withheld, be replaced, or be dropped; a reveal cannot be undone. `publish()` refuses violations and verifiers count any that appear (they lower Edit Integrity).
3. **Publishing a reference needs a separate, explicit confirmation** after the reporter has seen it at full size. Mistakes cannot be deleted, so the gate prevents them.
4. **The Apple tier is one pluggable verifier, checked at read time.** `AppleReferenceVerifier` is the only seam. The default reports every credential as "verify on an Apple device", and the item scores at its next tier; nothing ever claims tier 1 without verifying it. A native iOS/macOS 27 adapter, or an off-Apple one if Apple publishes its roots, switches it on with no other change. No Daylight-run verification server.
5. **Revocation is private and read-time.** Readers hold Apple's whole signed list in memory, relayed over the mesh and opened only by the platform verifier (so relays cannot forge or roll it back). It refreshes at most every 6 hours; older results are shown "as of" their date, never as fresh. The Score is computed, never stored, so the same immutable article can score lower after a revocation.
6. **A credential follows its reference.** While the reference is withheld the credential is withheld too. For an image supplied through source intake, the credential is withheld as `device_not_linked` unless the source chose to link their device.
7. **Per-asset attestations are optional records** (`daylight.asset-attestation.v1`), off by default, never a Score input. The publish surface states the linkability tradeoff in one sentence. A named device is a claim until its enrollment is checked.

## Consequences

- Apple and non-Apple readers can show different Capture values until Apple publishes its roots; surfaces name the platform the check ran on.
- A reporter who loses the device holding a withheld reference's salt cannot reveal it later (seam S-42).
- The source-app question that asks whether to link the source's device is not built: it changes a calm-by-mandate surface and needs the calm-pass review (seam S-43). Until then the desk records the source's choice and defaults to "don't link".
