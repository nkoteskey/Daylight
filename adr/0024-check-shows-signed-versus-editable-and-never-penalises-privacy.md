# 0024. Check an image: show what is signed apart from what anyone can edit, offer a privacy-stripped copy, and never count privacy against the file

- **Status:** Accepted
- **Acceptance:** Prospective. Accepted by the owner on 2026-11-08 ("accept and approve all"). The owner asked on 2026-11-08 for Check to read metadata, confirm provenance, let the image be removed, flag "anything that can't be edited", offer to strip personal identifiers, and state "proof effectiveness", asking whether stripping should count against it.
- **Date:** 2026-11-08
- **Deciders:** owner (ask); this session (shape)
- **Sources:** `apps/daylight/src/screens/Check.tsx`; `crates/daylight-app-core/src/check.rs`; `crates/daylight-verify`; `crates/daylight-c2pa`; `crates/daylight-source-core/src/strip.rs`; ADR-0006, ADR-0014, ADR-0016

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

Check today runs the C2PA validator, the IPTC digital-source-type reader and the fingerprints, then shows one label. It does not show the picture, cannot be cleared, and says nothing about ordinary metadata (camera, time, place, editing software). Most images from the web carry none of this, so most checks end at "Nothing in the file says where it came from", which reads as the feature doing nothing.

The key fact for the owner's question: **ordinary metadata (EXIF, XMP, IPTC) is not proof.** Anyone can rewrite it with free tools. Only a signature binds a claim to the pixels: a C2PA manifest signed by a known signer, whose hash of the image still matches. And C2PA lets the holder **redact** assertions (location, device serial) while the signature over everything else still verifies.

## Decision

1. **Two columns, always.** "Signed: changing it would break the signature" (C2PA assertions whose signature and hash binding verify, with the signer named) and "Written in the file: anyone could have changed it" (EXIF, XMP and IPTC fields, shown verbatim). A field never moves from the second column to the first because it agrees with the first.
2. **Proof strength is a plain ladder, not a new score.** One sentence from a fixed ladder: signed at capture by a known camera or app and unchanged → signed by a known editing tool (edits listed) → signed by an unknown signer → signature present but broken → only editable metadata → nothing. This is the existing `Verdict` set from `daylight-verify`, worded per step. No number and no new chain rule (ADR-0006: one Score, for records). On an article, the same evidence keeps feeding Capture Provenance as today.
3. **Privacy is never scored against.** Removing editable metadata removes nothing that counted as proof (decision 1), so the ladder step is unchanged. Removing signed assertions is done by C2PA redaction where possible, which keeps the signature valid; the ladder notes "some signed details were redacted by the holder" without lowering the step. Only a plain strip of a signed file, which destroys the manifest, lowers the step, and the screen says so *before* the reader strips: "This copy will no longer carry its signature. Keep the original if you may need to prove where it came from."
4. **Personal identifiers are pointed out, not judged.** Fields that can identify a person or place (GPS, device serial, owner or artist name) are marked; faces in the picture are out of scope. The marking reads "can identify you or where this was taken". The reader may save a stripped copy using `daylight-source-core::strip` (JPEG, PNG; other formats say they cannot be stripped yet). The original is never altered and nothing leaves the device.
5. **The picture is shown, and can be cleared.** A thumbnail of the checked file and a "Clear" control that drops the bytes and the result from memory. Nothing about the file is stored unless the reader signs a claim (ADR-0016).

## Alternatives considered

- **A per-file proof score out of 100.** Rejected: a second number would compete with the Score and imply editable metadata is partial proof.
- **Scoring stripped files lower.** Rejected for editable metadata (it was never proof) and for redaction (the signature survives). Kept only for the one case where the proof is actually destroyed, and shown before it happens.

## Consequences

### Positive
- A file with rich EXIF and no signature no longer looks like "nothing"; the reader sees what it says and that none of it is binding.
- Sources and reporters can share safely without being told they weakened their evidence when they did not.

### Negative
- C2PA redaction on the phone needs the c2pa-rs builder path, which is heavier than reading; until it lands, stripping a signed file warns and destroys the manifest.
- HEIC and video stripping are not covered by `strip.rs` yet.
