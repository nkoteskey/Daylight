# 0014. Capture Provenance grades media by capture tier; C2PA trust comes from the C2PA conformance list, replaceable by the reader

- **Status:** Proposed. The owner approved the substance on 2026-09-26: tiers, Apple Reference Image as tier 1, the C2PA trust list. Waiting on the owner to confirm the framing against ADR-0013 below.
- **Acceptance:** Prospective
- **Date:** 2026-09-26
- **Deciders:** owner
- **Sources:** `docs/DAYLIGHT_NORTH_STAR.md` §A1–§A5 (amendments v0.5–v0.7), open owner question (Conflict 13), `crates/daylight-c2pa`, `crates/daylight-score`

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict. Touches the Do-Not-Touch "C2PA ingest contract" (what is validated and how it scores); owner-gated.

## Context

Capture Provenance counted any verified manifest the same, and nothing verified manifests (`NoC2paVerifier`, seam S-3). Evidence differs in strength:
- An Apple Reference Image credential is issued by the device maker and can be revoked.
- A camera or phone C2PA signature proves capture.
- A C2PA signature from editing software proves only the tool.

"Verified" also needs a meaning. Anyone can self-sign a C2PA manifest, so a signature proves integrity, not who signed.

## Decision

1. **Tiers inside the pillar (the five pillars are unchanged).**
   - Tier 1: Apple Reference Image, verified and not revoked.
   - Tier 2: a trusted C2PA signature declaring a capture.
   - Tier 3: any other trusted C2PA signature.
   - Weights are `daylight_score::constants::TIER_WEIGHT_*`: 1.0 / 0.8 / 0.5, provisional under S-5.
   - An item with no tier keeps the pre-tier rule.
   - Media that declares generated content never counts (ADR-0015).
2. **"Verified" means the signer chains to a trust anchor.** The default anchors are the **C2PA conformance program's trust list**, bundled in `crates/daylight-c2pa/trust/`: 30 roots, source and hash recorded there.
   - An intact signature from an unlisted signer is "present, unverified".
   - A broken or tampered one is "failed".
3. **Relationship to ADR-0013 (no curated allow-list).** ADR-0013 forbids a list *Daylight maintains* that decides who counts as press. This list is maintained by the C2PA organization, covers media-signing certificates, not people, and is:
   - **replaceable by the reader:** `C2paInspector::with_trust_anchors`, surfaced in Settings in a later change;
   - **shown with every result:** the signer's name appears in the evidence.

   Daylight holds no lever over it beyond choosing the default.
4. **Read-time revocation (Apple tier)** is checked against a locally held, whole revocation list shared over x0x / Autonomi. No reader ever queries per item, because that would reveal what they read.
5. **Implementation.**
   - `daylight-c2pa` (c2pa-rs 0.85, pure-Rust crypto, no remote fetch) implements `daylight_publish::C2paVerifier` (feature `publish`), including manifests embedded in the media, and `daylight_accountability::predicates::C2paCheck` (feature `accountability`).
   - The accountability check reports integrity only: an untrusted signer is not a forgery.

## Consequences

### Positive
- Capture Provenance reflects how strong the evidence is, and real C2PA validation replaces the S-3 stub.
- A camera photo with its manifest embedded now counts; before, only separately stored manifests were read.

### Negative
- A bundled default list is still a default: readers who never change it inherit the C2PA organization's choices.
- C2PA certificates don't say whether the signer is capture hardware. The tier 2/3 split uses the declared source type, a heuristic (seam S-36).
- The Apple tier depends on Apple's APIs: iOS/macOS 27 first, other platforms once Apple publishes its certificates (Conflict 13).

### Neutral
- The weights are provisional (S-5).
- The list is refreshed with `scripts/update-c2pa-trust-list.sh`.
