# Civic, global: local news and politics anywhere, without giving the reader away

> Plan, not a decision. Owner direction, 2026-11-08: "we do want to expand to any users region, globally for them to stay up to date on local news and politics, hopefully without compromising their security and privacy." Builds on ADR-0009 (anonymity posture), ADR-0023 (records for any jurisdiction) and ADR-0025 (the reader fetches from official hosts). Becomes an ADR before the first non-US adapter ships.

## The problem the plan solves

Today every reader downloads the same US Congress batch from govinfo.gov, so the host learns nothing about any one person. Local sources break that: a phone that contacts only one city council's site tells that site, and anyone watching the network, roughly where the reader lives. In some countries, regular contact with a particular ministry's site is a risk in itself.

## Principles

1. **The place stays on the phone.** The reader picks their place on the device (the place picker already works this way). It is never sent, never put in a request, a topic name or a log.
2. **Download wide, filter on the phone.** The phone fetches at a level many readers share: a whole country, or a whole state in large countries. It never fetches just one town's source. It narrows to the reader's place locally. That costs data; it hides the location.
3. **A privacy level per region.** Each region gets a level, set in the adapter's ADR:
   - *Open:* direct HTTPS to the official host (today's US Congress path).
   - *Shared:* fetch only at the shared level in principle 2.
   - *Relayed:* requests go through an oblivious relay (Oblivious HTTP or similar), so the government host never sees the reader's IP address and the relay never sees what was asked for. On by default where press freedom is at risk.
4. **One adapter per source, one ADR per set of hosts** (ADR-0025 decision 1). Each adds its hosts to `daylight_civic::OFFICIAL_HOSTS`, its region's privacy level, and its own fixtures.
5. **Receipts, never verdicts, everywhere.** The legislature's own ids and labels verbatim (ADR-0023); hostile reader standard unchanged.

## Three kinds of source

| Kind | Examples (to confirm per source) | Path |
|---|---|---|
| Official, keyless, machine-readable | UK Parliament bills, the European Parliament's open data, US city councils on Legistar | The phone fetches directly, at the shared level |
| Official but needs a key, or rate-limited per client | US state legislatures through Open States | The operator fetches and signs snapshots (the archive code in `daylight_civic::delivery`, kept for this). Phones download them from a shared store (Autonomi or a mirror) at the shared level. A key never ships in the app. |
| No machine-readable data | Many local governments | Human volunteers file signed records with the source URL and capture (ADR-0015: people, never generated). Later; a much bigger project. |

## Local news (articles)

Local reporters publish on Daylight as they do today. The same rule applies on the mesh: readers subscribe to coarse topics, such as a country, and filter to their town on the phone. A town-level gossip topic would tell mesh peers where the reader is. Topic names never carry anything finer than the shared level.

## Volunteer fetchers: sharing results, never keys

Owner, 2026-11-08: sources and API keys should not depend on one person's Mac; anyone running the app with a daemon could help, "without privacy, security, or snooping concerns", and "anything malicious to truth on this platform is a real issue".

**Rule: share what was fetched, never a key.** A key works for whoever holds it. Shared over the mesh, even encrypted to a group, any member's device can extract it, one abuser gets it revoked for everyone, and most providers' terms forbid it. So each volunteer uses their own key, and it never leaves their device.

**Shape.**
- A reader opts in: "help fetch bills for my region". They fetch the whole region (never only what they care about), so a fetch reveals no interest.
- The record is **deterministic**: the same official response always gives byte-identical record bytes (no fetch time, no fetcher identity inside). Each fetcher signs a small **fetch receipt** over the record's hash: "I fetched this hash from this official URL, which reported this update time." Same pattern as witness receipts (ADR-0019).
- Pointers go out on coarse regional topics, bytes sit in shared storage, readers filter on the phone, all as above. Readers never contact a government host on this path.
- Keyless official sources stay direct (ADR-0025). Volunteers are only for sources that need a key or limit request rates.

### Fake identities: proof over headcount

Counting agreeing fetchers is not safe on its own: one attacker can make many identities. So agreement is the **last** rung, not the first. Each record carries the strongest proof its source allows, and readers see which rung it reached (in words, like Check's proof ladder in ADR-0024; never a score, never a verdict).

1. **Signed by the government itself.** Checked on 2026-11-08: govinfo's bill PDFs carry a detached PKCS#7 signature naming the U.S. Government Publishing Office. Daylight verifies the signature and the signer's certificate chain. Who fetched it then does not matter at all: a fake identity cannot forge GPO's signature. Other governments sign some documents too (for example eIDAS seals in the EU); each adapter's ADR names what its source signs. Daylight only *checks* this classical signature, as it already checks C2PA; it never signs with a classical key.
2. **Checkable by anyone, keyless.** When the same document is also on a keyless official host, any reader's phone can re-fetch it and compare hashes. A spot-check costs one request, so one honest checker exposes a liar however many identities the liar has.
3. **Proof of what the server sent (zkTLS).** TLS notarisation (TLSNotary, zkTLS) produces a proof that given bytes came from a TLS session with the official host, so the fetcher's identity stops mattering even for keyed APIs. Promising but young: proof size and speed, TLS 1.3 support and which notary to trust (a second, randomly chosen volunteer) need a research spike before it is relied on. Needs its own ADR: the TLS session is classical crypto, checked, never signed by Daylight.
4. **Bonded agreement, last.** Where none of the above exists, a record shows how many independent fetchers signed the same hash, and only fetchers who meet all of these count:
   - **A bond at stake** (ADR-0010). Signing a fetch receipt whose hash a later proof from rungs 1–3 contradicts, or signing two different hashes for the same official URL and update time, is machine-provable: a `SlashProof`, so the bond is slashed. Fake identities cost money each, and lying is provably expensive.
   - **Independent trust paths.** Weight from `daylight-trust` (seeded from public records, ADR-0013), not from count: a hundred new identities vouched only by each other add almost nothing.
   - **A history.** Fetchers whose earlier receipts were confirmed by rungs 1–3 count more than new ones.

**Disagreement is shown, never voted away.** Two hashes for the same official URL and update time are a visible fork (ADR-0019). The reader sees both, which rung each reached, and a "check it yourself" link to the official page. The fork is also the evidence a slash needs.

**Withholding.** A malicious fetcher could stay silent instead of lying. Any one honest fetcher is enough to publish, so the defence is having more than one per region, and readers see "fetched by 1 person" when that is all there is.

### What volunteers expose

- Their key is tied to the email they signed up with, and their IP address is visible to the API and to mesh peers (x0x skill §11). Fine for open data in most places; in high-risk regions fetching goes through the relay, or volunteering is not offered.
- Their Daylight identity is public on every receipt they sign. Volunteering is opt-in and says so in plain words before it starts.

### Order of work (volunteer fetchers)

1. ~~Rung 1 for US bills~~ **built 2026-11-08:** the phone fetches each new version's PDF, verifies GPO's signature to the pinned DigiCert root (`daylight_civic::official_pdf`), keeps the PDF, and the bill page says "Signed by the U.S. Government Publishing Office on <date>". A live check of 39 bills: 58 of 58 versions verified. Revocation is not checked yet (S-57).
2. Deterministic record bytes and the fetch-receipt record (new context, spec §4.7).
3. Rung 2 spot-checks: each phone re-fetches a small random sample of what volunteers published.
4. Bonded agreement with the fork display and the `SlashProof` predicates for contradicted and double-signed receipts.
5. A zkTLS research spike before any keyed source relies on it.

## Order of work

1. Write the ADR for these principles, with the per-region privacy levels and the shared levels.
2. First non-US adapter: UK Parliament (likely keyless, national, so the shared level is the whole country). Its ADR adds its hosts.
3. Wire the place picker to the shared level: the picker chooses the place; the fetch covers the whole level.
4. US states: decide between Open States through the operator path and each state's own site.
5. The relay: who runs it, and which regions default to it. An operator decision.
6. Regional article topics at the shared level.

## Open questions for the owner

- Volunteer fetchers: the bond size, and whether a region with only one fetcher shows its records at all or only with "fetched by 1 person".
- Whether to fund the zkTLS research spike now or after rungs 1 and 2 ship.

- The shared level per country: national everywhere, or state or province in large federations (US, India, Brazil)?
- Who runs the oblivious relay, and is it on by default for every region or only high-risk ones?
- Which countries come first after the UK?
- How much data a refresh may use on mobile networks before it waits for Wi-Fi.

## Costs, stated up front

- Downloading wide uses more data and storage than downloading only the reader's town.
- A relay is infrastructure someone has to run, and it sees reader IP addresses (not requests).
- Every adapter depends on a government's uptime and formats; a changed format breaks reading for that region until an update.
- Bonds put money at stake, so volunteering costs something; regions where few people can afford a bond stay on weaker rungs.
- Rung 1 depends on each government keeping its signing practice; a source that stops signing drops a rung, and readers see it drop.
- Having Daylight installed can itself be risky in some places. The plan cannot fix that; ADR-0009 sets what the app claims about it.
