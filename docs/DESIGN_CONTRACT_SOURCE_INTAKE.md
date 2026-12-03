# DESIGN_CONTRACT — Source Intake

> Contract for the encrypted source intake flow. Derives from `docs/northstar/NORTH_STAR.md` (Pillar 3 — "Sources first, readers second, platform never"), `CLAUDE.md` phase D-8, and the design handoff at `docs/design/daylight/`. Conflict resolves to NORTH_STAR.
>
> **Do Not Touch Without Approval.** Source intake is one of the most fragile surfaces in the product. UI, copy, and timing changes require explicit owner sign-off and a calm-pass review per `patterns/source-intake-calm.md`.

## The single line

Sources contact reporters from any device, on any network, without leaving evidence of contact. Every step is calm, plain-spoken, and answerable offline.

## Hard requirements

- **Post-quantum from day one. No hybrid.** RESOLVED 2026-05-14: x0x deprecated hybrid composition; Daylight uses pure PQC at whatever level `saorsa-pqc` exposes through `daylight-identity` (currently ML-DSA-65 signatures + ML-KEM-768 encapsulation per `saorsa-pqc 0.5.1`). The prototype's `ML-KEM-1024 + X25519` label in the SourceIntake screen is stale — must be updated to pure ML-KEM at whatever level the source-channel surface ends up using.
- **Offline-first submission queue.** A submission begun on a flight or on 2G in a basement parking lot must persist, encrypt locally, and submit when transport returns. The local queue itself is content-addressed and PQC-sealed.
- **Adaptive transport.** Autonomi primary; ant-quic over IP when available; Bluetooth + LoRa when not (per Autonomi 2.0 adaptive transport, tracked upstream). No HTTPS fallback.
- **No identifying metadata.** No IP-based geolocation, no device fingerprint, no analytics. The reporter receives the submission contents and the source's chosen pseudonymous handle — nothing more.
- **No "Daylight account required" upsell.** A source can submit without an active Daylight identity beyond the ephemeral one generated for the channel.
- **Continuation channel is the source's choice.** Persistent encrypted channel on Autonomi vs. ephemeral one-shot — the source picks. Reporter cannot force persistence.
- **Always exits cleanly.** The "I've finished, close this" path is the most prominent action on every screen of the flow.

## What this flow is NOT

- Not a chat product. The continuation channel (D-9) is a separate flow built on this one; intake itself is a one-direction-at-a-time encrypted submission, not a real-time chat surface.
- Not a tip line for the publication. The recipient is a **reporter identity**, not an org. Reporters choose to publish their intake address; orgs do not allocate them centrally.
- Not anonymous-comment infrastructure. There is no public visibility on the source side; the submission contents reach the reporter and no one else.

## Calm-by-mandate UX rules

These are not optional — they encode the "calm" promise to the source. Every change to the flow must pass the calm-pass review.

1. **One screen, one decision.** No multi-pane wizards. Each step is a single question with a primary action and an obvious back / exit.
2. **Plain language.** No jargon, no compliance disclaimers, no "by clicking submit you agree…" walls. Where legal text is needed it is summarized in one sentence with a "read more" expand.
3. **Generous whitespace.** Spacing scale starts at `var(--s-5)` (24px); use `var(--s-6)` (32px) and `var(--s-7)` (48px) for vertical rhythm between sections. The intake flow is more spacious than any other surface.
4. **Slower motion.** Default motion duration for intake-specific transitions is 1.2x the rest of the product. Subtle. Never bouncy.
5. **Body type at `var(--t-h3)` (22px), not `var(--t-body)` (17px).** Easier to read on a phone in poor lighting.
6. **No progress indicators.** Progress bars suggest a finish line that creates urgency. The flow says how many steps are left in plain language, no chrome.
7. **No timers.** No "this code expires in" countdowns. The system uses long-lived ephemeral keys with backend rotation; the source sees no clock.
8. **No required identity.** The flow generates an ephemeral pseudonym; the source can name themselves if they choose, or stay un-named. The reporter cannot force a name.
9. **No upload preview that re-reads files into memory unnecessarily.** Files are encrypted to the channel as they enter the queue; previews of file contents are off by default.
10. **Default to "close without sending."** A source who reaches the final screen and pauses for ten minutes should not be auto-submitted. Closing the app discards the encrypted draft locally unless the source explicitly chooses to keep it.

## The flow (structural; prototype-confirmed)

Per `daylight-pages.jsx::SourceIntake` and `daylight-tooling.jsx::SourceConversation`:

1. **Reach the reporter.** Source enters reporter's four-word address or scans a QR code from a published article. Recipient screen shows reporter name + `5/5 attestation layers verified` (or whatever level is present).
2. **Channel established.** Local PQC keys generated. Channel details shown to source (locked copy, monospace):
   - `encryption · ML-KEM-1024 + X25519` (hybrid — see open question)
   - `routing · 3 hops, no exit logging`
   - `retention · sender-controlled (default 30d)`
3. **Compose.** Source writes message, attaches files. Evidence upload area shows: "Drop documents, photos, or audio" with the note "Hidden details in photos (metadata) are removed on this phone before sending." (plain words, owner sign-off 2026-11-07; see Locked copy).
4. **Submit.** Queue drains via the next available transport. The button shows `SEND TO <NAME>`. Footer reassurance: "no account · no email · no phone".
5. **Continuation channel (D-9, `SourceConversation`).** After submission the source can receive replies in an encrypted messenger surface with:
   - Top-right badge: `● END-TO-END · POST-QUANTUM`
   - Reporter's signing-key fingerprint visible: e.g., `fingerprint 4f9c · b21e · 8a30 · ee04`
   - Bottom bar: `burn this channel · settings · panic`
   - Auto-deletion: `messages auto-delete after 30 days`
   - File attachments show as system rows: `— archive_02.tar.gz · 14.2 MB · capture-signed`

## Channel handles (D-9 reporter inbox surface)

Per `daylight-tooling.jsx::ReporterInbox`: channel handles are **random word-pairs assigned by the x0x network** (e.g., `silver-dawn-91`, `tide-marker-44`, `fold-sparrow-12`, `bright-stone-77`, `maple-river-08`). Sources can rotate handles at any time. **Daylight does not log source identities.** Channel states the reporter sees: `NEW` / `OPEN` / `CLOSED` / `BURNED` / `WITHDRAWN`.

## Channel takedown latency (performance contract)

Per `ReporterInbox` copy: "Closing or burning a channel removes content from x0x within 60 seconds." Implementation must meet this. Burn is reversible by the operating party (source or reporter) within the 60s window; after that, content is unrecoverable.

## What the network does and does not hide (ADR-0009)

The prototype's channel copy (`routing · 3 hops, no exit logging`) describes a property x0x does not provide today: x0x is a QUIC mesh with NAT traversal, not an anonymity network. What Daylight guarantees at the source surface is what it can enforce in code: the submission is sealed to the reporter's *identity* key before it leaves the device, so no daemon, relay or store ever sees plaintext; the source's mesh identity is a throwaway daemon instance created for the channel and wiped after; nothing about the source is persisted on the source device unless the source chooses a continuation channel. What it cannot yet guarantee is network-layer unobservability: the source's first-hop peers see its IP, and the peers that forward a gossip-carried message see that some agent wrote to this reporter's inbox and when (x0x ADR-0050); the message body itself is sealed twice and unreadable to any of them. The copy must say this plainly until a transport that hides it is wired (see ADR-0009 for the roadmap options). "No exit logging" is a policy claim about other people's machines and is not shown.

## Adaptive transport (per prototype)

`ReporterInbox` copy: "The network itself does not go down — when the internet is unreachable, x0x falls back to **Bluetooth-mesh** and **LoRa**." This is more specific than the goal brief's generic "Bluetooth/LoRa." Implementation contract: Bluetooth uses mesh networking (not just point-to-point); LoRa is the long-range fallback for offline regions.

## Locked copy (prototype reassurances on the source-facing screen)

These specific phrases are part of the calm-by-mandate contract. Changes require calm-pass review.

- Heading: `Take your time. This channel is yours.`
- Subtext: `Nothing leaves your device until you press send. The reporter sees only what you choose to share. You can stop or delete at any point.`
- Channel detail row labels: `Sending to` / `How it is sent` / `Files`
- Evidence upload prompt: `Drop documents, photos, or audio` (then italicized: `Hidden details in photos (metadata) are removed on this phone before sending.`)
- Footer: `no account · no email · no phone`

**Plain-words change, owner sign-off 2026-11-07** (calm-pass reviewed on the
before/after screenshots). The row labels were `RECIPIENT` / `CHANNEL` /
`EVIDENCE` and the evidence note was `metadata stripped on your device before
send`. The labels now say what each row is in everyday words. The old note
claimed every file; stripping covers EXIF/XMP in photos only today (see the
"Metadata stripping" open item), so the new note says photos. The first
"what is hidden" sentence states the guarantee in the section above in plain
words and is held verbatim by `apps/daylight-source/src/test/copy.test.tsx`:
`Your message and files are sealed before they leave this phone, so only the
reporter's key can open them. No computer they pass through can read them.`

## What the reporter sees on the other side

- A submission notification in their `daylight-reporter` app.
- The decrypted contents (text + attachments).
- The source's chosen pseudonymous handle, if any.
- The continuation choice (closed / keep-open / one-way).
- **No metadata** about the source's device, network, or location. The reporter cannot derive any of those from the submission.

## Visual rules

- Color palette: same as the rest of the product (warm amber on deep navy) — calm is achieved through spacing, type, motion, and copy, not by introducing a separate color theme. No traffic-light colors. Ever.
- Typography: `var(--ff-body)` (Source Serif 4) for body. `var(--ff-sans)` (Inter Tight) for action labels only. `var(--ff-mono)` for the source's pseudonym hash if shown.
- Composition: long-form vertical layout. One column. Reading width ≤ `680px` even on wide screens.
- Iconography: avoided. Where unavoidable (file attachment), use simple, minimal, single-stroke amber on navy.
- No background images, no decorative patterns, no animated illustrations.

## Open items (owner sign-off required)

- [x] ~~Channel crypto reconciliation~~ RESOLVED 2026-05-14: pure PQC, no hybrid. Whatever x0x and `saorsa-pqc` ship. Currently ML-KEM-768.
- [ ] **Retention default:** prototype shows `retention · sender-controlled (default 30d)`. Goal does not specify a retention default. Confirm 30d default and that "sender-controlled" means the source can override before send.
- [ ] **Routing:** prototype shows `routing · 3 hops, no exit logging`. Confirm this is the published x0x mesh routing policy for source-channel traffic, and that 3 hops is the protocol minimum (not a UX setting).
- [ ] **Metadata stripping:** prototype showed "metadata stripped on your device before send."; since 2026-11-07 the note says photos only, which is what the code strips today (EXIF/XMP). Confirm scope — EXIF (photos), audio metadata, document properties (DOCX/PDF). Is the stripping client-side only, or is there a server-side belt-and-suspenders pass at ingest?
- [ ] **The four explicit reassurances** the prototype shows: "no account · no email · no phone" / "Take your time. This channel is yours." / "Nothing leaves your device until you press send." / "You can stop or delete at any point." Are these locked copy or representative?
- [ ] Reporter address publication format — does the reporter publish a stable four-word address, a rotating one, or both?
- [ ] Default file size limit before chunked submission kicks in.
- [ ] Default behavior of the local queue when the device is offline for > 30 days.
- [ ] Whether the Daylight Score ever surfaces the source intake address on an article view (e.g., "tip this reporter").
- [ ] Localization scope at P1.
