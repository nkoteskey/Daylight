# 0022. AI watermark results from any vendor enter Daylight only as signed, attributed claims; shown for transparency, never run by readers, never judged or scored

- **Status:** Accepted
- **Acceptance:** Prospective. Owner, 2026-10-31, answering Conflict 20: "I'll go with your recommendations but I would keep any judgement pretty light. It's just about transparency really. And if checks are available for other AI companies/models that is good too." Decisions 4, 6 and 8 below were revised to match before acceptance. Vendor terms (Conflict 20 item 4) are still to be checked before implementation.
- **Date:** 2026-10-31
- **Deciders:** owner
- **Sources:** Anthropic, "How Claude's text watermarking works" (anthropic.com/news/claude-text-watermark, read 2026-10-31); ADR-0007, ADR-0012, ADR-0015 (enforcement layer 4), ADR-0016; `crates/daylight-protocol/src/discourse.rs` (`Challenge`, `ContentClaim`); `crates/daylight-protocol/src/records.rs` (`AuthorshipDeclaration`); `crates/daylight-app-core/src/provenance.rs` (`CLAIM_FLAG_THRESHOLD`)

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict. Implements ADR-0015's fourth enforcement layer ("flag later") for text. Builds on ADR-0016 (evidence, never verdicts) and ADR-0012 (discourse records, nothing scores them).

## Context

AI vendors now watermark generated text:

- **Anthropic** says text from Claude models launched on or after 2026-08-02 carries an invisible statistical watermark, keyed by Anthropic. The detection API is in **private preview** for eligible organizations (regulators, law enforcement, media, fact-checkers, researchers, educational and EU civil-society groups). The general public and developers building on Claude cannot use it. Older models will be watermarked "over the coming months".
- Anthropic says a positive result shows **Claude processed the text, not that Claude wrote it**. A reporter's own article, lightly polished by Claude, can test positive.
- **Google** watermarks Gemini text with SynthID. Its SynthID Detector opened to the public in English on 2026-10-07, according to press reports. Reports disagree on whether it checks text or only images, audio and video. The open-source SynthID Text release is for watermarking your own model with your own keys (Conflict 16 item 4 tracks licensing).
- **Other vendors:** this session found no public text-watermark check from OpenAI or Meta as of 2026-10-31. Independent evaluations report false positives on human-written text for the text schemes they tested.

Four facts follow for Daylight:

1. **Detection is remote and gated.** The key stays with the vendor. Anyone who checks has to send the text to the vendor, and only approved organizations can.
2. **A positive result is weak about authorship.** It cannot tell an AI-written article from a human one that went through a grammar pass. ADR-0015 *allows* disclosed grammar, spelling, transcription and translation tools.
3. **A negative result means nothing.** Paraphrase, older models and other vendors all produce "not detected".
4. **Article text is not media.** `ContentClaim` keys on a BLAKE3 + PDQ media fingerprint. Text needs an anchor to an exact signed version and, ideally, a passage.

## Decision

1. **A new signed record, `TextSignalClaim`** (context `daylight.text-signal-claim.v1`, ADR-0004), filed by any identity except `Source`:
   - `claimant`: the identity that ran the detector, on its own vendor access.
   - `publication`: the exact signed publication version (`ContentRef`), like `Challenge`.
   - `passages`: optional verbatim quotes. Empty means the whole body.
   - `scheme`: a namespaced vendor scheme id, e.g. `anthropic.claude-text.v1` or `google.synthid-text.v1`. See decision 8.
   - `result`: `detected` or `inconclusive` only. **There is no `not_detected`.** A negative result is not evidence of human authorship, and showing it would read as a clean bill.
   - `vendor_report`: the vendor's own wording and any score, verbatim. Optionally the vendor's response is stored content-addressed through `daylight-storage`, if the vendor's terms allow publishing it.
   - `run_at`: claimant-asserted.
2. **Daylight never runs vendor detection on a reader's device, and never sends article text to a vendor on a reader's behalf.** That would be a per-article call to a central party (ADR-0016 on-device rule, North Star no-profiling guardrail). There is no Daylight-run detection server. A fact-checker's identity runs the check itself and signs the result. A machine agent may do the same as an attesting identity under ADR-0007.
3. **The wording is plain and light: a report, never an accusation.** A surface shows: *"<claimant> ran <vendor>'s watermark check on this passage: watermark found. A watermark means the text passed through <model>. It doesn't say who wrote it."* Never "AI-written", "AI-generated", "suspicious" or a warning color.
4. **The author's declaration is shown next to the result, with no comment.** `AuthorshipDeclaration.assistive_tools` already lists disclosed tools. The surface states both facts side by side, e.g. *"Author's declaration: grammar check (Claude)"* or *"Author's declaration: no assistive tools listed."* Daylight adds no label such as "consistent" or "discrepancy". The reader judges (owner, 2026-10-31: "keep any judgement pretty light").
5. **Weight, disputes and responses reuse the existing machinery.**
   - Weight comes from the claimant's attestation stack (`daylight-trust`), as for `ContentClaim`.
   - Anyone can dispute a claim (`ClaimAssertion::Dispute` generalised to point at a `TextSignalClaim`). A disputed claim carries no weight.
   - The byline answers with a signed `Response` (ADR-0012).
   - Nothing is removed, ever.
6. **Never a Score input and never a flag.** The five pillars are locked, and a text watermark fits none of them. It sits under the Evidence panel's discourse section next to challenges. It does **not** count toward the publisher-ledger flag (`CLAIM_FLAG_THRESHOLD`), whatever its weight (owner, 2026-10-31).
7. **Interim path, no code.** Until this record exists, an eligible fact-checker can file a `Challenge` that quotes the passage, gives the detector result as the `basis`, and cites the vendor report. The author can respond. This uses records that already exist, but loses the structured scheme, the declaration cross-check and the claims weighting.

8. **Any vendor, any model.** Daylight keeps no allow-list of vendors (as ADR-0013 keeps none of issuers). A scheme id is `<vendor>.<scheme>.v<n>`. Surfaces show the vendor and model names the claim carries. A scheme with a known published description gets a one-line explainer; an unknown scheme still displays, labelled with the claimant's own wording. The same applies to media: a vendor's image, audio or video watermark result (e.g. SynthID Detector) is filed as a `ContentClaim` with the detector named in `ClaimEvidence`, using the declared-AI path ADR-0016 already defines.
9. **Daylight does not run detection itself.** It holds no vendor access and runs no attesting agent for watermark checks, so Daylight is never the party making the report (owner, 2026-10-31).

## Alternatives considered

- **Reader-side detection** (the app calls the vendor API when an article opens). Rejected. It sends what a reader is reading to a third party, depends on gated access that readers don't have, and creates a central trust point (the same reasoning as the Apple verifier in ADR-0018).
- **A sixth pillar or a Score deduction.** Rejected. The pillars are locked, ADR-0007 forbids machine judgment, and a "processed by" signal would penalise disclosed grammar help that ADR-0015 allows.
- **Reuse `ContentClaim` with a text hash as the fingerprint.** Rejected. A whole-body hash breaks on the first correction, cannot point at a passage, and `ClaimAssertion::Generated` asserts authorship, which is what the watermark does *not* show.
- **Reuse `Challenge` permanently.** Workable as the interim (decision 7), but a challenge is about factual accuracy. Mixing the two blurs the Track record counts ("Challenges open").

## Consequences

### Positive
- Fact-checkers with vendor access can publish what they found on a permanent, attributable record, and readers see it without contacting any vendor.
- The "processed, not authored" limit is built into the wording, so the feature cannot be used to accuse a reporter of AI authorship on a detector's word.
- Any vendor's check (Anthropic, Google, and others as they publish one) fits the same record. A new vendor is a new scheme string, not new code.

### Negative
- **The evidence is only as good as a closed, vendor-held detector.** No one outside the eligible group can reproduce a claim. Readers are trusting the claimant and the vendor.
- **False positives on legitimate help.** A reporter who used Claude for spelling and forgot to disclose it has a watermark report beside a declaration that lists no tools, on a permanent record. Daylight doesn't comment on it, but readers will draw conclusions. The reporter can answer with a signed `Response`.
- **Paraphrase defeats it.** The absence of claims means nothing, and surfaces must never imply otherwise.
- **Another record type:** a new signing context, a spec section (`DAYLIGHT_RECORDS_V1.md`), verifier code, a gossip notice kind and UI.
- **Vendor terms may forbid publishing raw detector output.** Then `vendor_report` carries only the claimant's paraphrase, which is weaker.

### Neutral
- Nothing here changes `publish()`: ADR-0015 layer 1 (refuse at publish) stays limited to declarations and media metadata.
