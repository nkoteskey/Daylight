# 0015. Daylight publishes no generated content; the author signs a declaration, and publish refuses AI-declared media

- **Status:** Accepted
- **Acceptance:** Prospective. The owner decided the rule and its boundaries on 2026-09-26 ("no AI generated anything is allowed" on Daylight; the proposed line "I agree to all").
- **Date:** 2026-09-26
- **Deciders:** owner
- **Sources:** `docs/DAYLIGHT_NORTH_STAR.md` §A10; `crates/daylight-publish` `check_content_policy`; `docs/spec/DAYLIGHT_RECORDS_V1.md` §5.2

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

The owner wants nothing AI-generated on Daylight. Detection can't prove a negative:
- Metadata and most watermarks vanish with a screenshot or re-encode.
- Text watermarks don't survive paraphrase.
- Statistical detectors are unreliable and biased against non-native writers.

A detector-enforced ban would be both leaky and unfair.

## Decision

**Rule (policy `daylight.no-generated-content.v1`):**

| | What |
|---|---|
| Banned | Text, images, audio or video created by a generative model, including real captures with generated elements added |
| Allowed if disclosed | Transcription, translation, grammar and spelling tools, each named in the declaration with the identity that checked the output |
| Allowed | Ordinary in-camera processing |
| Illustration only | Non-generative artwork (CGI, data visualization, digital art); never evidence |

**Enforcement, four layers:**
1. **Refuse at publish.** `daylight_publish::publish` refuses:
   - a missing, unknown-version or non-affirming declaration;
   - any media whose own metadata or C2PA manifest declares generated, AI-composite or synthetic content;
   - artwork used as evidence.

   Every surface goes through `publish`:
   - the desk only sends the declaration when the author ticks the box (`Draft.no_generated_content`);
   - the CLI requires `--no-generated-content`.
2. **Reward proof.** Verified capture is the only positive guarantee, and it is what Capture Provenance scores (ADR-0014). Media declaring generated content never counts there, even with a trusted signature.
3. **Signed declaration.** `Publication.authorship` is inside the signed record. A false declaration is permanently attributable to the author's identity.
4. **Flag later.** Evidence that surfaces after publication (a generator watermark, a weighted claim) attaches to the record as public discourse (ADR-0012), never a takedown. The claims registry is ADR-0016.

## Consequences

### Positive
- The ban is enforceable where it can be (declarations, provenance) and accountable where it can't (signed declarations on a permanent record).
- No machine judgment of journalism (ADR-0007): nothing is refused on a detector's guess.

### Negative
- A determined author can strip metadata from generated media and sign a false declaration. Layers 3–4 make that a permanent, attributable lie, but publish can't stop it.
- Tools that silently use generative models (some phone "enhance" modes) sit on the line between assistive and generative. Policy v1 treats declared generative output as banned and ordinary processing as fine; edge cases will need a v2.
- Every publishing path must now collect an explicit declaration. Integrations built before this change must add it.

### Neutral
- `authorship` is optional on the wire, so records made before this ADR still verify; they simply carry no declaration.
