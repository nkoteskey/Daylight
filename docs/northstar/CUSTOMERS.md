# Customers

> Who we're building for. If an agent can't map a feature to a persona here, it shouldn't be built.

## Primary persona

- **Name:** Working investigative journalist or outlet security desk
- **Role / context:** Reporters and security/desk leads at major publications (NYT, WaPo, Guardian, Reuters, AP) and independent investigative outlets (ProPublica, Bellingcat, The Marshall Project). They publish reporting that depends on source-document authenticity and that adversaries have an active interest in discrediting via synthetic-media claims, post-hoc edit allegations, or source-channel compromise.
- **The job they hire us for:** Make every article's evidence chain — capture, identity, storage, edits, citations — cryptographically verifiable from the moment of capture, so an adversary cannot plausibly claim "this photo is fake," "you edited this after publication," or "your source channel was always readable." The Daylight Score gives readers a single, transparent, structural signal of that verifiability.
- **What they do today (the alternative):** Ad-hoc combinations: SecureDrop for source intake (no PQC, no offline/transport fallback), in-house CMS edit logs (private, not cryptographically scrubbable), C2PA support uneven across outlets, classical TLS / RSA on source-reporter comms vulnerable to harvest-now-decrypt-later, no machine-checkable signal to readers about evidentiary integrity. The pieces exist; nobody has assembled them into a single verifiable chain.
- **Quote (real or synthesized from research):** "We can prove this story is true to ourselves and to a court. We can't prove it to the reader scrolling past on a phone. By the time the synthetic version goes viral, our denial is the slow link."

## Secondary persona(s)

### Whistleblowers and protected sources
- **Role / context:** Individuals with legal, professional, or physical exposure who need to transmit evidence to a journalist. May be in hostile network environments (corporate firewall, censored country, no internet at the moment of capture). May be using a borrowed device. May not trust the journalist's organization fully and need the source-side experience to be calm and unambiguous about what happens to their data.
- **The job they hire us for:** Submit evidence through a post-quantum-secure channel that works offline (queues submissions until network is reachable, including via Bluetooth/LoRa fallback), gives the source full control over channel persistence (Autonomi-pinned vs. ephemeral), and never logs or retains identifying metadata the source did not consent to.
- **What they do today (the alternative):** SecureDrop (desktop-only, Tor-only, classical crypto, no offline queue), email + PGP (deeply hostile UX, no PQC, source-side metadata exposure), Signal (excellent UX, but classical primitives and not designed for one-shot evidence handoff), in-person handoff (limited geography).
- **Quote:** "I have ten minutes on this network and I don't get to choose when. Can it just hold the document until it can send it, without me having to think about it?"

### Readers verifying journalism
- **Role / context:** Anyone consuming reporting on a phone, tablet, or desktop who wants to know whether an article's evidence chain is real before they share it, cite it, or believe it. Includes citizens, students, researchers, fact-checkers, and downstream journalists.
- **The job they hire us for:** See, in one glance, the structural verifiability of an article — without having to be a cryptographer or a journalism-school graduate. The Daylight Score visualization (the chain rule) communicates aggregate verifiability; the five pillars are clickable for the curious. Reader experience is local-first, works offline, and works on 2G.
- **What they do today (the alternative):** Trust the outlet's brand. Read the byline. Check if the photo "looks real." Search Twitter/Bluesky for cross-references. There is no machine-checkable signal of evidentiary integrity that survives the article being copy-pasted, screenshot-shared, or quoted.
- **Quote:** "I don't have time to verify this. I want a thing on the page that tells me whether this story has receipts."

## Tertiary persona

### Politicians, NGOs, and courts as primary-source publishers
- **Role / context:** Institutions that publish primary-source documents (legislation drafts, court rulings, NGO reports, FOIA releases) where authenticity is the entire point of publishing. They are downstream customers of the same identity, storage, and provenance primitives the journalist persona uses.
- **The job they hire us for:** Publish a document that any journalist or reader can cryptographically verify came from this institution, has not been edited after publication without a public diff, and is permanently retrievable.
- **What they do today (the alternative):** PDF on a `.gov` domain with TLS. Cryptographically weak; unverifiable once the document leaves the original site.

## Not our customer

Segments we deliberately do not serve. Agents should refuse scope creep toward these.

- **General-purpose social media users.** Daylight is not a substitute for Twitter, Bluesky, Mastodon, Threads. We do not build follow graphs as social fabric, comment threads, reactions, or engagement-ranked feeds.
- **Bloggers and creators outside investigative or primary-source publishing.** Substack, Ghost, Medium serve them well. Daylight is provenance infrastructure, not a publishing platform for personal essays or hobbyist content.
- **Enterprises seeking a CMS replacement.** No CMS, no editor. Outlets onboard via the same self-serve flow as individuals. No enterprise sales motion.
- **Synthetic-media generators / AI summarization tools / AI bias-scoring services.** Daylight verifies authentic capture; it does not generate, summarize, or judge journalism via server-side AI.
- **Crypto traders or speculators.** ANT and USDC are infrastructure for storage and tipping. No Daylight token, no on-platform exchange, no wallet UI for speculation.

## Evidence

Where the above comes from — interviews, analytics, support tickets. Dates matter.

- `2026-05-03` — Source: `/create` questionnaire response (Q1, Q2, additional context). Three primary personas explicitly named. Tertiary persona explicitly named. Adversary model (synthetic media + stealth-edit claims + harvest-now-decrypt-later) explicitly stated as the founding security premise.
- <TODO> Owner to add: at least one named source per primary persona (interview note, public statement, support ticket, or research document) before the first major launch milestone. ns-user-researcher will push back on persona claims that lack non-questionnaire evidence after the initial buildout phase.
