# Risks

> What could kill this project. Red-team reads this first. Updated after every incident or near-miss.

Format: `likelihood (L/M/H) × impact (L/M/H)`. Focus the top 5.

## Top risks

1. **Risk:** Source channel compromise — a vulnerability in source intake, encrypted messaging, or the offline queue exposes a real-world source to legal, professional, or physical harm.
   **L × I:** L × H
   **Mitigation:** PQC-from-day-one (no classical fallback) closes the harvest-now-decrypt-later vector. Source intake flow surfaced as `Do Not Touch Without Approval`. Defer all crypto to `saorsa-pqc` upstream — Daylight does not write its own crypto. Red-team reviews every source-side change. Bug-bounty stood up before public launch (owner to confirm structure). Incident plan: assume source is at risk until proven otherwise; pull the affected channel; coordinate with the affected publisher's security desk.
   **Trigger to escalate:** any reproducible defect in PQC handshake, queue persistence, or transport fallback that affects source confidentiality. Any external report of source-side metadata leakage.

2. **Risk:** Apple App Store rejection of the iOS target — an Apple reviewer flags x402, Autonomi storage payments, or PQC source channels as a 3.1.1 / 3.1.5 / 4.2 violation despite the documented adapter patterns.
   **L × I:** M × M
   **Mitigation:** `APP_STORE_CONFLICTS.md` pre-resolves the three known conflicts (x402-vs-IAP, Autonomi-paid-storage-vs-IAP, dynamic-AI-vs-2.5.2) with documented adapter patterns. Default bias when ambiguous: `restricted_platforms: ["ios"]` — ship the feature on non-iOS and surface the gap rather than weaken a non-negotiable. iOS is one of five targets; rejection narrows reach but does not stop the project.
   **Trigger to escalate:** any App Review rejection with rationale outside the three pre-resolved conflicts; any rejection that asks Daylight to weaken a Decentralized Stack Constraint primitive.

3. **Risk:** Synthetic media baseline shifts faster than the verifiability stack can keep up — adversaries find a way to forge C2PA manifests, spoof ML-DSA signatures via supply-chain compromise of `saorsa-pqc`, or otherwise produce content that scores high on Daylight without being authentic.
   **L × I:** M × H
   **Mitigation:** Defer crypto to `saorsa-pqc` upstream + monitor their security advisories. The five Daylight Score pillars are independent — a single-pillar compromise does not produce a high aggregate score. Edit history is public and scrubbable, so post-publication tampering surfaces. Architect + red-team review the score formula before the first owner-visible score ships. Owner sign-off required to add or remove a pillar.
   **Trigger to escalate:** any published demonstration of C2PA manifest forgery against `c2pa-rs`; any CVE on `saorsa-pqc` rated High or Critical; any externally-reported "authentic-looking high-score forgery" against a Daylight-published article.

4. **Risk:** Loss of fiscal sponsorship — Freedom of the Press Foundation declines or terminates sponsorship; Open Collective Foundation fallback also unavailable; project loses its institutional + legal home.
   **L × I:** L × H
   **Mitigation:** Two-deep sponsorship plan (FPF preferred, OCF fallback). No reliance on a single org for grant routing or legal cover. Coinbase x402 partnership has editorial-independence safeguards baked in; tipping must remain routable through any x402-conformant facilitator. Founder pseudonymity surface is structured so a sponsorship transition does not require public identity disclosure.
   **Trigger to escalate:** any signal from FPF that sponsorship is at risk; any Coinbase request that would create editorial dependency; any partnership ask that requires founder identity disclosure.

5. **Risk:** Saorsa Labs upstream supply-chain compromise — a malicious release of `saorsa-pqc`, `four-word-networking`, `x0x`, or a related crate is consumed by Daylight before the issue is detected, compromising identity / source channels / storage at the substrate level.
   **L × I:** L × H
   **Mitigation:** Pin all Saorsa Labs dependencies to specific verified versions. Architect reviews every Saorsa version bump as a `/ship` task, not an automatic dep update. Red-team subscribes to Saorsa Labs security advisories. Reproducible builds where possible. Incident plan: roll back to last verified version, pause source intake, coordinate with affected publishers.
   **Trigger to escalate:** any Saorsa Labs security advisory; any dep-update PR that bumps a Saorsa Labs version without explicit architect review.

## Known unknowns

Things we suspect but haven't verified. Worth a research spike.

- Will major outlets adopt a third-party score visualization (the chain rule) in their published article surfaces, or insist on rendering their own UI? Affects Pillar 1 reach.
- Does the C2PA ecosystem have enough hardware support (in-camera signing) by Year 1 for capture-provenance scores to be meaningfully high for breaking-news photo/video? Affects Pillar 1 floor.
- Will Apple's App Review interpret PQC source channels as "encryption transport" (fine) or "communications service" (subject to additional scrutiny)? Affects iOS target risk.
- Is x402 + USDC reader tipping with 0% platform fee actually attractive to readers in jurisdictions with hostile crypto regulation? Affects Pillar 3 funding model.
- Will Saorsa Labs ship Trusted Data Layer on the ~June 2026 timeline mentioned in Q6? Affects nice-to-have roadmap, not must-have.

## Accepted risks

Things we know about and are choosing to live with. Record why.

- **No reader profiling means we cannot personalize, cannot recommend, cannot rank by engagement.** Accepted because Pillar 3 ("platform never") forbids it. Reader retention will be lower than engagement-optimized alternatives. We do not care.
- **No comments / no annotations means no on-platform fact-correction discussion.** Accepted because Pillar 5 ("editorial gravitas, never tech-product gloss") and Pillar 3 forbid the engagement surface. Off-platform discussion is fine.
- **Permanent content-addressed storage means even withdrawn or retracted articles persist on Autonomi.** Accepted; edit history is public and scrubbable; retraction is a public edit, not a delete. Owner aware that this conflicts with some EU "right to be forgotten" claims for primary-source publishers — owner to assess case-by-case.
- **No in-house CMS / editor means we cannot offer a "publish with one click from inside Daylight" UX.** Accepted; reporters write in existing tools and publish via the public ingest API.
- **iOS-only restrictions on certain features (per `APP_STORE_CONFLICTS.md`).** Accepted; iOS is one of five targets and feature gaps are surfaced rather than silently weakening the stack.
