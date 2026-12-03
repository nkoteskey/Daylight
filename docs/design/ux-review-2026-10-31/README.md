# UX review: reader + reporter app, 2026-10-31

**Scope.** `apps/daylight`, run with `pnpm dev` on the fixture backend, at 1280×860 (desktop) and 390×844 (phone). Every screen in the nav was opened: Feed, Article, Desk, Inbox, Attestations, Outlet, Civic (bill), Check, Settings. `apps/daylight-source` was **not** reviewed: changes there need the calm-pass review and owner sign-off.

**Owner's brief.** "The app doesn't look as easy to understand, navigate or as user friendly as it could be, but I do like the colors and concepts."

**Verdict.** The visual system works and should stay as it is: `tokens.css`, the serif/sans pairing, the amber chain rule and the calm spacing. The problems are in three other places:
1. **Order on the phone.** The story is buried under its own evidence.
2. **Navigation.** Up to eight equal-weight tabs mix reading with newsroom work.
3. **Vocabulary.** Internal protocol terms show up in the interface.

None of the fixes below changes a color, a token, the five pillars or the chain rule's form.

Screenshots in this folder: `feed-desktop.png`, `feed-phone.png`, `article-desktop.png`, `article-phone.png`, `settings-desktop.png`.

---

> **Status on `main`, 2026-11-08.** This review was first built on the branch `claude/gifted-carson-y1ogq7` (2026-10-31). That branch was never merged, and the reader plain-reading pass (2026-11-07) has since rewritten the same screens. **The `after-*.png` screenshots show that unmerged branch, not `main`.** The owner's choices from 2026-10-31 still stand: typography option B (Source Sans 3), the §2 navigation and the §4 Score explainer ("whatever is best UI and UX. Go for it").
>
> - **Done by the plain-reading pass:** most of the §3 wording (plain labels, "Technical details", ID words for four-word addresses).
> - **Still to build:** D1, §2 navigation, the Civic list, §5 Settings order, the §4 feed explainer line, and §7 typography.
> - **To check after the plain-reading pass:** D2, D3, D4 and the masthead connection count.
>
> These items were tracked in the project's earlier private issue tracker. That list closed on 2026-11-08 with every item done except the Civic list, which is still open.

## 1. Defects (fix without a design decision)

| # | Where | What happens | Fix |
|---|---|---|---|
| D1 | Article, phone | **The story's first sentence starts 4,639 px down**, about 5½ screens. The whole eight-section evidence panel renders *above* the body (`Article.tsx:117`, `.article__mobile-panel`). On desktop the body starts at 770 px. | Move the mobile panel below the body, or drop it and rely on the existing "Evidence" sheet button (`.article__sheet-btn`), which the phone already shows. |
| D2 | Article aside, desktop | Pillar values sit right-aligned against the *next* label, so they read as "CAPTURE 15STORAGE 20IDENTITY 10EDITS". Each value appears to belong to the wrong pillar. The full-width row under the byline has the same ambiguity, more mildly. | In narrow containers, put the value directly after its label ("Capture 15") or stack label over value. This changes the contract's "value at the right of each label cell" (`DESIGN_CONTRACT_SCORE.md` §Labels, updated). |
| D3 | Article aside → Track record | Two-line labels ("Challenges open", "Challenges closed") overlap the linked story titles beside them. | Give the label column a fixed width and let the value column wrap underneath. |
| D4 | Article, desktop | The byline block (name, four chips, machine check, four-word address) appears twice: under the headline and again in the aside as "2 Byline". | Keep the full block in the aside. Under the headline show the name and outlet only. |

## 2. Navigation

**Now.** Masthead tabs: Feed · Desk · Inbox · Attestations · Outlet · Civic · Check · Settings. A reader without an identity sees four of them, a reporter seven and an outlet manager all eight. On a phone they wrap to two rows (about 150 px) above every screen. There is no bottom bar.

**Proposed: four tabs for everyone, plus one for reporters.**

| Tab | Holds | Who sees it |
|---|---|---|
| **Read** | Feed → Article | everyone |
| **Check** | Check an image (later: check a link or passage) | everyone |
| **Civic** | **A list of bills** (today the tab opens one hard-coded fixture bill, `/bill/119-hr-1`) → Bill | everyone |
| **Newsroom** | Desk, Inbox, Credentials (now "Attestations"), Outlet as sub-tabs | reporters only (ADR-0008 gating unchanged) |
| **You** | Reading preferences, "Send something to a reporter", identity and devices, safety (Panic), diagnostics | everyone |

On a phone these become a bottom tab bar and the masthead keeps only the wordmark. On desktop they stay in the masthead.

## 3. Words

Every row below is something a first-time reader sees today. The technical value is still available in a "Technical details" disclosure; only the default wording changes.

| Today | Where | Proposed |
|---|---|---|
| `mesh · 6 peers` | masthead, every screen | Remove from the masthead; show only "Offline" when offline. The peer count moves to You → Diagnostics. |
| `silver-dawn-pinion-lark` | masthead, byline | The person's name in the masthead. The four words move to You and the byline's details. |
| `L4` | feed card, byline | "4 of 5 identity checks" (tooltip on the feed) |
| `via identity` · `via rss` · `cached` | feed card | "Following" · "From RSS" · drop "cached", or "Saved offline" |
| `MACHINE manifest verifies` | byline chips | "Automated check: capture file is intact" |
| `v3 · … · record 66af2fec67af317f · verified from the local cache` | under byline | "Version 3 · corrected 22 Apr", with the rest in Technical details |
| `Dawnline · Edit history` | evidence §4 | "Edit history" |
| `Attestations · L4` / "Five layers…" | reporter tab | "Your credentials" |
| `Signing key · ML-DSA-65`, `pure post-quantum · no classical fallback` | Settings, top | "Your signing key", with the algorithm in details |
| `Settings · reading and keys` / "Your keys, your devices." | Settings header | Lead with "Reading". Keys come after it. |
| `Ground` | Settings, the theme picker (Follow system · Night · Paper) | "Appearance", which is already its `aria-label` |

## 4. Making the Score readable

A new reader sees five amber lines and a number on every feed card and nothing that says what they are. The feed card is "number only" by contract (`DESIGN_CONTRACT_SCORE.md` §Scales), so the cards stay as they are. Two proposals, both **owner sign-off** because they touch the Score's presentation and the 2026-09-13 "no onboarding screen" decision:

1. **One explainer line under the feed header**, dismissible and shown until dismissed: *"Each story carries a five-link evidence chain: capture, storage, identity, edits, citations. Open a story to see every link. Daylight never says a story is true."* This is not an onboarding screen.
2. **"What's this?"** next to the number on the article's chain rule. It opens the same text with the five pillars named in order.

## 5. Settings order

Settings is 2,974 px tall on desktop. It opens with cryptographic keys, so the reading filters, the setting most readers want, start well down the page. Proposed order:
1. Reading (sort, filters, subscriptions, block-lists, theme)
2. Send something to a reporter
3. Your identity: key, recovery, devices (only when an identity exists)
4. Provenance on this device
5. Safety (Panic)
6. Diagnostics

"Recovery is not configured" should stay prominent for reporters. It belongs at the top of the *identity* section, not of the whole page.

## 7. Typography: keep the serif for headlines, use a sans for reading copy

**Owner, 2026-10-31:** the serif "looks very on point and journalistic and on brand… but for readers or regular copy it feels harder to read."

**What the app does now.** Every piece of text uses Source Serif 4 (`--ff-body` and `--ff-display` in `packages/ui/src/tokens.css`): article bodies, feed summaries, settings descriptions, dialogs and the gray *italic* standfirsts. Labels and metadata use Inter Tight, a tight-spaced font made for display sizes, here at 11–12px in tracked capitals. Monospace covers record ids, dates and addresses.

**Proposal.** Keep Source Serif 4 for headlines, feed headlines, the wordmark and standfirsts, set upright instead of italic. Move reading copy and interface text to a sans. Previews, with the headlines unchanged:
- `type-feed-phone.png`: feed on a phone
- `type-article-phone.png`: article text on a phone
- `type-article-desktop.png`: article top on desktop

| Option | Text font | Size for article text | Look |
|---|---|---|---|
| Now | Source Serif 4 | 18px | Bookish; dense at small sizes |
| **A** | Inter | 17px | Most legible at small sizes; the most "app"-like |
| **B (recommended)** | Source Sans 3 | 19px (it runs small) | Made as Source Serif's companion, so it keeps the editorial feel while reading like a sans |

**Recommendation: B.** It shares the serif's design origin, so headline and text look like one newspaper rather than a newspaper with an app font. It reads as easily as Inter at article sizes. Both fonts are SIL OFL and can be self-hosted like the current ones (`apps/daylight/public/fonts/`).

**Owner's choice, 2026-10-31: B.** On `main` the labels were already 12px or larger after the plain-reading pass, so that item needed no change.

**Changes this would make:**
- `--ff-body` → Source Sans 3; `--ff-sans` → Source Sans 3 (or Inter, for option A). Inter Tight is retired.
- `.feed-card__title` and `.article__summary` → `--ff-display`, so they stay serif. Without this the feed headlines would turn sans.
- Small capitals labels (`.dl-label`, eyebrows) at 12px minimum with lighter tracking.
- Monospace only for ids and keys, which mostly sit in "Technical details" after §3. Dates and counts become ordinary text.
- `--t-body` and `.article__body` sizes as in the table. The text colors already pass contrast and stay as they are.
- `apps/daylight-source` gets the same tokens only after the calm-pass review.

## 6. What works and should stay

- Colors, type and spacing: the paper background, amber accent and serif headlines read as calm and editorial.
- **Check** is the clearest screen in the app: one question, one sentence on privacy, one button. Use it as the model for the others.
- The feed header's "Ranked by evidence, not engagement" is a strong, honest promise.
- The fixture banner is clear.
- The numbered evidence sections (1 The chain … 8 Tip) are a good structure on desktop.

## Suggested order of work

1. **D1–D4.** Layout defects, small and frontend-only. Run the pnpm gates and update the provenance and article tests.
2. **Words (§3).** Copy-only, reader surfaces. No source-app strings.
3. **Settings order (§5) and the Civic list.**
4. **Navigation (§2).** A structural change. Reviewing a clickable prototype before building it would help.
5. **Score explainer (§4).** After owner sign-off.
6. **Typography (§7).** The owner picked B. The token change reaches the reader only: the embed and the extension don't use the `packages/ui` tokens or load font files. They now name Source Sans 3 in their own font lists, so they use it where the host page has it.
