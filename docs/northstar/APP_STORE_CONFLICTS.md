# Apple App Store Compliance — Pre-Resolved Conflicts

> Companion to `NORTH_STAR.md` Decentralized Stack Constraints. Loaded by ns-compass when `Target Platforms` includes `ios`.
>
> **Replace this file with `<NOT APPLICABLE>` (or delete it) if iOS is not a target platform.**

When iOS App Store is a target, the team enforces Apple's App Review Guidelines alongside the decentralized non-negotiables. Conflicts get resolved by a documented platform adapter layer — never by silently weakening the non-negotiables. This file lists each conflict and the pre-resolved adapter pattern so ns-compass can apply it automatically and the autonomous run does not stall waiting for human adjudication.

## Apple Guidelines That Matter

- **2.5.2 (Self-Containment).** Apps cannot download or execute code that introduces or changes features after review. AI features must be static at submission time.
- **3.1.1 (In-App Purchase).** Apps may not use cryptocurrencies, crypto wallets, QR codes, or license keys to unlock content or functionality. All in-app digital unlocks route through Apple IAP.
- **3.1.5 (Cryptocurrency).** Wallets allowed only for organization-enrolled developers; no on-device mining; exchanges only with appropriate regional licensing.
- **4.2 (Minimum Functionality).** App must offer real value beyond a webview. "Would this exist as a real product without AI?" test applies.
- **4.2.6 (Template Spam).** No mass-produced template apps; each must have distinct functionality and value.
- **5.1 (Privacy & AI Disclosure).** Full disclosure when third-party AI processes user data; App Privacy labels list all SDK collection; explicit consent before sharing personal data with AI services.

## Pre-Resolved Conflicts

### x402 vs. IAP (Major)

**Conflict.** x402 is a crypto-rails payment protocol. Using x402 to unlock in-app content on iOS is an automatic 3.1.1 rejection.

**Resolution.** x402 ships unimpeded on web, Android, desktop, and Tauri builds. On iOS, in-app digital unlocks route through Apple IAP. x402 remains available on iOS for server-to-server, web, or external-browser flows that don't unlock on-device content.

**Daylight-specific note.** Daylight's reader tipping flow is **0% platform fee, always** (encoded in `Do Not Touch Without Approval`). Apple IAP takes 30% (or 15% for small-business). Daylight cannot route reader tipping through IAP without violating its own non-negotiable. Pre-resolved approach for iOS: tipping flow on iOS opens an external Safari view per the recent App Review precedent for AI / vibe-coding tools (or per the equivalent External Linking Entitlement). The in-app experience surfaces "Tip the reporter" affordance; the actual payment happens off-app. ns-compass treats this as the default iOS adapter for tipping; owner sign-off only required if Apple precedent shifts.

**ns-compass action.** When a feature gates in-app content via x402 on iOS, apply the IAP adapter automatically. For reader tipping specifically, apply the external-Safari adapter (above). Do not BLOCK; emit `PASS_WITH_PLATFORM_RESTRICTION` if no adapter exists yet, with `restricted_platforms: ["ios"]` so the build profile ships the feature only to non-iOS targets until the adapter lands.

### Autonomi paid storage vs. IAP

**Conflict.** Any feature gated by Autonomi storage payments inside an iOS app reads as a wallet-style unlock under 3.1.1.

**Resolution.** Two acceptable patterns:
1. **Pre-pay storage server-side.** Developer absorbs storage cost or charges via Apple IAP; the iOS app never initiates a storage payment.
2. **External-browser flow.** Surface storage-payment flows in an external Safari view per recent App Review precedent for AI / vibe-coding tools.

**Daylight-specific note.** Storage costs in Daylight are paid by **publishers**, not readers. Most iOS users are readers, who never trigger a storage payment. Publishers using the iOS app to publish (rare — most publishing flows through the ingest API on desktop / web) get pattern (1): publisher pre-pays storage off-device or via the publisher dashboard on web; the iOS app surfaces "publish" but the storage transaction lands server-side.

**ns-compass action.** When a feature triggers an in-app Autonomi storage payment on iOS, apply pattern (1) by default. Pattern (2) requires explicit owner sign-off in DECISIONS.md.

### Dynamic AI code generation vs. 2.5.2

**Conflict.** AI features that dynamically alter app behavior post-submission (downloaded code, runtime-generated executable logic) get rejected.

**Resolution.** iOS builds emit AI-generated **content** (text, images, suggestions, plans) — never AI-generated **executable app logic**. Code-generation flows ship to non-iOS targets only.

**Daylight-specific note.** Daylight has an explicit "no server-side AI bias scoring" stance. The Q6 nice-to-have for "on-device AI bias analysis" generates *content* (a bias commentary), not *executable logic*, so it does not conflict with 2.5.2 even on iOS. AI prompts are public, ensuring the "static at submission time" bar is met.

**ns-compass action.** When a feature generates code at runtime on iOS, BLOCK with rationale "iOS 2.5.2 — code generation flows ship to non-iOS targets only" and emit `PASS_WITH_PLATFORM_RESTRICTION` with `restricted_platforms: ["ios"]`.

## What Doesn't Conflict

PQC encryption, four-word addressing, x0x gossip, and Autonomi storage as a network/encryption layer are all fine on iOS — Apple cares about disclosure, not transport choice. Decentralized identity is fine. PQC is actively encouraged. C2PA capture provenance is fine. Source intake (read-only or write-only with no in-app payment) is fine.

## Per-Target Build Profiles

- **iOS.** Apple compliance layer active. IAP for in-app digital unlocks where they exist (Daylight has none today). External-Safari for reader tipping. AI features static. Privacy nutrition labels auto-generated by ns-legal-lite + ns-marketer at Phase 5 (Launch Prep). ATT prompt copy reviewed.
- **Android, web, desktop, Tauri.** Full decentralized stack ships unimpeded. x402 active for all payment flows including reader tipping at 0%. No platform adapter overhead.

The decentralized non-negotiables in `NORTH_STAR.md` remain non-negotiable on iOS too — they just route through the documented adapter patterns above. Silently weakening a non-negotiable to satisfy Apple is never an acceptable resolution; emitting `PASS_WITH_PLATFORM_RESTRICTION` and shipping the feature to non-iOS targets is.

## Default Bias (when ambiguous)

When a feature falls outside every pre-resolved adapter pattern listed above, ns-compass biases toward `restricted_platforms: ["ios"]` (ship on non-iOS targets only) by default. This preserves both the non-negotiable and the iOS build, lets the autonomous run continue without owner intervention, and surfaces the gap in `ESCALATIONS.md` for the owner to resolve later by either authoring a new adapter or accepting the iOS-only restriction.
