# DESIGN_CONTRACT — Reader Tipping

> Contract for reader-to-reporter tipping. Derives from `docs/northstar/NORTH_STAR.md` (Pillar 3 — "platform takes 0%"), `CLAUDE.md` phase D-12, and `docs/northstar/APP_STORE_CONFLICTS.md` (iOS adapter). Conflict resolves to NORTH_STAR.
>
> **Do Not Touch Without Approval.** Payment splits and the 0% platform fee are on the locked list. Any change requires owner sign-off.

## The single line

Readers tip reporters directly in USDC via x402. Daylight takes 0%. Always.

## Hard requirements

- **0% platform fee. Always. Hardcoded.** Touching this is on the `Do Not Touch Without Approval` list. Owner sign-off required. Prototype `TippingFlow` shows the `● 0% FEE` badge visibly in the surface.
- **x402 + USDC over Base.** Coinbase x402 protocol; Base L2 (Coinbase L2 chain) for fast / cheap settlement. Prototype copy: "Settles on Base in roughly 2 seconds. Daylight charges 0%. The reporter receives the full amount minus network gas (~$0.02)." ANT is used for Autonomi storage payment; reader tipping is USDC on Base via x402.
- **Editorial-independence safeguard.** No Coinbase-only lock-in. The reader's tip must remain routable through any x402-conformant facilitator and any USDC-compatible chain. The reporter's receiving wallet is not Coinbase-bound; Base is the default settlement layer per the prototype but the wire model accepts any USDC chain.
- **iOS adapter via external Safari.** Per `APP_STORE_CONFLICTS.md` and `patterns/ios-platform-adapter.md`: in-app x402 client unlock on iOS is forbidden by App Store policy. The iOS reader app surfaces a "tip externally" affordance that opens Safari to a hosted tipping page; web/desktop/Android/Tauri run x402 inline.
- **No reader profiling.** No tracking of who tipped what to whom beyond the cryptographic settlement record on Autonomi. No "you've tipped 12 reporters this month" engagement loop.
- **Tipping is optional.** Articles render fully without a tip prompt. The affordance is present but unobtrusive.

## What this flow is NOT

- Not a paywall. Articles are free to read; tipping is voluntary.
- Not a subscription. Recurring patronage is out of scope for P1; tipping is one-shot.
- Not a tip jar for the publication. The recipient is a **reporter identity**, not an org. If a publication wants to receive tips on behalf of its reporters, it does so by being a co-byline (which means it's also part of the article's verification chain).
- Not analytics infrastructure. Daylight does not surface tip volume to readers (no "this article has received $X in tips") because that turns tipping into a social-proof signal that competes with the journalism itself.

## Wire model

`daylight-protocol` defines the structural type. Payment-split logic is **TBD pending owner sign-off** — do not implement numeric splits without an ADR.

```rust
pub struct TipIntent {
    pub from_identity: DaylightIdentityRef,    // reader's identity (may be ephemeral)
    pub to_byline:     Vec<DaylightIdentityRef>, // who the article's byline is
    pub amount_usdc:   UsdcAmount,             // u64 micro-USDC
    pub article:       AutonomiAddress,        // which article (for receipt + citation graph)
    pub timestamp:     chrono::DateTime<chrono::Utc>,
    pub signature:     Vec<u8>,                // ML-DSA-65 over canonical-encoded intent
}
```

The settlement itself is executed by the agent layer (`daylight-x0x`, the x0x client) for the x402 facilitator handshake. **Daylight code never touches the USDC transfer directly** — the agent layer is the only path to the settlement primitives.

## Multi-byline splits (RESOLVED 2026-05-14)

**The split is between co-bylines only. Platform takes 0% always.** When `to_byline` has more than one identity:

- **Default policy: equal split across all bylines.** Ratified by owner 2026-05-14: the only thing being split is the tip among co-authors; the platform is never a destination. No "author gets X, platform gets Y" arrangement exists or will exist. Hardcoded 0% platform fee.
- Reporters can publish an alternate per-article split policy at publication time (e.g., lead reporter gets 60%, two contributors get 20% each). The total still routes 100% to the byline set; platform is never on the recipient list.
- The split policy is part of the article's publication envelope, immutable once published.
- The reader sees the split policy before confirming the tip. No hidden allocation.

**Still open: what happens to a tip when a co-byline's wallet is unreachable?** Hold in escrow on Autonomi until they claim? Re-allocate to other bylines? **Owner decides.**

## UI affordance (prototype-confirmed)

- Single low-emphasis button at the **end** of the article, never in the header or sticky overlay.
- Label: `Tip a reporter` / `Tip this reporter`. Heading inside the flow per the prototype: `To <Name>, directly. Daylight takes nothing.`. No money emoji, no heart icon, no "support" framing.
- Recipient surface: avatar + reporter name + abbreviated wallet address (e.g., `0x7c81…c41e`). The wallet address is shown so the reader can verify destination off-platform if desired.
- Amount selector (per prototype): **`$5` / `$15` / `$50`** as the three suggested values, with $15 visually emphasized as the default. A free-form `custom · ___` input field accepts arbitrary amounts.
- Heading at the top of the flow: `TIP A REPORTER` (label) above the line `To <Name>, directly. Daylight takes nothing.` Top-right corner shows `● 0% FEE` badge.
- Settlement progress: a single line of plain text. Completes silently; receipt visible from the reader's identity history.
- Below the suggested amounts: italicized note "Settles on Base in roughly 2 seconds. Daylight charges 0%. The reporter receives the full amount minus network gas (~$0.02)."
- After settlement: brief acknowledgement (`Sent.`), no animation. No social share prompt.

## What the reporter sees

- Tips arrive in the reporter's wallet via x402 settlement. The settlement record is on Autonomi.
- Reporter can see per-article tip totals from their `daylight-reporter` app. Daylight does not surface per-tipper identity except where the reader explicitly attaches a non-ephemeral identity to the intent.

## What readers never see

- Aggregate tip volume on an article. (Turns tipping into social proof, competes with the journalism.)
- Other readers' tip amounts or identities.
- "Top tippers" leaderboards. Out of scope, ever.

## Editorial-independence safeguard

The reporter's wallet address is published in the article's publication envelope. A reader's `daylight-agent` resolves the address at tip time and routes the x402 settlement to **any** x402-conformant facilitator the reader's wallet supports. Daylight does not require Coinbase as the facilitator; the protocol is the contract.

If Coinbase deprecates or restricts x402, Daylight switches facilitators without changing the wire model or the user-visible flow. This is a NORTH_STAR-locked requirement (see "Constraints" → Coinbase x402 partnership clause).

## Open items (owner sign-off required)

- [ ] Default multi-byline split when no per-article policy is published. Equal split is the proposed default.
- [ ] Unreachable-byline policy (escrow vs. re-allocate).
- [ ] Suggested tip amounts: **prototype uses $5 / $15 / $50** with $15 default emphasized. Confirm or adjust.
- [ ] Whether per-reporter tip totals visible to the reporter are timestamp-truncated (e.g., daily aggregate) to defend against traffic-analysis correlation of reader behavior + tip timing.
- [ ] iOS hosted tipping page hosting plan. The page is the iOS-adapter destination; lives under what domain, served by whom?
- [ ] **Base L2 commitment:** the prototype hard-codes "Settles on Base in roughly 2 seconds." Is Base the canonical settlement chain for P1, or is the wire model neutral and Base is one of several supported chains? Affects the editorial-independence safeguard.

## Donation flow is separate (not this contract)

`docs/design/daylight/project/daylight-final.jsx` `DonationPage` is a **separate flow** — fiscal-sponsor-routed donations supporting the foundation as a whole. This contract is reader-to-reporter tipping only. Note that the prototype DonationPage advertises `USDC / BTC / ACH` channels — BTC and ACH are out of the goal's stated stack (which is x402/USDC only); the donation flow is a fiscal-sponsor concern and lives under a different decision boundary than tipping. Logged as a separate open owner question.

## What this contract does NOT decide

- Per-stream-type splits for non-tipping monetization (subscriptions, ads, sponsorships). Daylight does not have those — they're out of scope per NORTH_STAR anti-scope.
- Mechanical / performance royalties. Daylight is journalism, not music; no PRO / MLC analog.
- Fiscal-sponsor pass-through fees. Donations routed via the fiscal sponsor (Freedom of the Press Foundation / Open Collective Foundation) are outside the x402 tipping flow.
