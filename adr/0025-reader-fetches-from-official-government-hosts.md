# 0025. The reader fetches civic records straight from official government hosts, over HTTPS, from a fixed host list

- **Status:** Accepted
- **Supersedes:** ADR-0020 decision 5 only ("External fetch lives only in the CLI"). Every other ADR-0020 decision stands.
- **Acceptance:** Prospective. The owner asked on 2026-11-08: "honestly i would just accept official government websites. even if we need an adr to cover that", and accepted this ADR as drafted the same day ("accept and agreed"), keeping the operator fetcher as the archive witness (decision 5).
- **Date:** 2026-11-08
- **Deciders:** owner (direction); this session (shape)
- **Sources:** `crates/daylight-civic` (`congress`, `delivery`, `sync`); `crates/daylight-cli/src/bill_sync.rs`; `crates/daylight-app-core/src/{civic,civic_feed}.rs`; `docs/ARCHITECTURE.md` §7 S-50, S-51, S-53, S-56; ADR-0005, ADR-0020, ADR-0023

> Redacted per ADR-0026: attribution only; the decision and its rationale are unchanged.

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

ADR-0020 kept every call to a government site in the operator's CLI, so a reader's phone saw bills only through records the operator fetched, signed, stored and sent over the mesh. The build of that path (2026-11-08) showed its cost. It needs a scheduled fetcher on the owner's Mac, signed snapshots and indexes, mesh notices that only go out while the desktop app runs, a list of trusted publishers on every phone, and a shared Autonomi backend with a funded payer before a single bill reaches a phone (S-56). None of that makes a bill more true: it is still copied from the government's own site.

Measured on 2026-11-08 from a cloud session:

- `https://www.govinfo.gov/bulkdata/BILLSTATUS/<congress>/<type>/BILLSTATUS-<id>.xml` returns the full bill status (sponsors, actions, text versions) with **no API key**.
- `https://www.govinfo.gov/rss/bills.xml` lists newly published bill texts with no key.
- `https://api.congress.gov/v3/…` refuses requests without an api.data.gov key (403). A key in a shipped app is a shared secret with a shared rate limit, so the reader does not use it.

## Decision

1. **The reader's core fetches civic records itself, from official hosts only.** The hosts are one list in code (`daylight_civic::OFFICIAL_HOSTS`), named exactly, HTTPS only. For US Congress: `www.govinfo.gov` (bill status, bill texts, the new-bills feed) and `clerk.house.gov` (House roll calls). A redirect to a host off the list is refused. Fetching happens in the Rust core, never in the webview. Each further adapter (ADR-0023) adds its hosts through a new ADR.
2. **Keyless sources only on the reader.** Anything that needs a key (Congress.gov API, FEC) stays in the CLI.
3. **What arrives is kept as the CLI keeps it.** Every fetched byte is hashed and stored through `daylight-storage` (ADR-0005). Text versions are signed by the reader's own identity as "fetched from this URL" (`BillVersionRecord`, as the sample does today). The bill Score reads the same facts (ADR-0021).
4. **Fetch the list, not the interest.** The core downloads the newest bills and their texts as one batch on a timer and on "Check for new bills", whether or not the reader opens them. Opening a bill reads what is already on the device, so the government host learns that a Daylight phone checked for new bills, not which bill the reader cares about.
5. **The operator path becomes an archive witness, off the reading path.** The CLI fetcher and its signed snapshots stay. Their job is to prove later that a government text changed after it was first published. The reader does not need them to show a bill. The civic mesh notices (`NoticeKind::{MeasureSnapshot, MeasureIndex}`) and the reader's "Who sends these bills" setting are removed; S-56 then concerns the archive only.

## Alternatives considered

- **Keep ADR-0020 (operator fetch, mesh, Autonomi).** It keeps the reader off non-stack hosts, but bills reach no phone until Autonomi is funded and the Mac's app is running. Rejected by the owner for its cost.
- **A static mirror of the operator's signed files** (GitHub Pages, S3). It is easy and keeps reader interest private, but it fetches from a host that is neither the stack nor the government, and still needs the operator's Mac. The owner prefers the government's own sites.
- **Ship a Congress.gov API key in the app.** Rejected: a key in an app is public, rate-limited per key, and can be revoked for every reader at once.

## Consequences

### Positive

- Bills reach a phone with no operator, no mesh and no paid storage, on every platform.
- The source is the government's own site, the strongest provenance a copied record can have.
- About half of the 2026-11-08 delivery code (notices, publisher trust, the announce step) goes away.

### Negative

- **Government hosts see reader IP addresses.** Batch fetching (4) hides which bill a reader cares about, not that the device uses Daylight. A reader who opens Daylight on a work network tells that network's operator and the host that much. Settings must say so in plain words.
- The reader now depends on government uptime, rate limits and formats. A changed XML shape breaks reading on every phone until an app update, not just on the operator's Mac.
- `govinfo.gov` texts appear later than Congress.gov's, sometimes by days. "Newest" on the reader can lag the CLI.
- Senate sources: `senate.gov` blocked automated requests from this environment (S-53). Senate roll calls may stay CLI-only.
- More HTTP code ships in the app, outside the four-word-addressing intent of the `no_fetch_to_non_fwn_hosts` rule. That rule's grep pattern does not match this code, and the verifier contract is unchanged. If the owner wants the exemption written into the rule, that contract needs the `ALLOW-VERIFIER-CONFIG-CHANGE` marker.
- The signed snapshots built on 2026-11-08 lose their reader-side use until the archive witness ships.

### Neutral

- Civic records stay "receipts, never verdicts" (ADR-0020 decisions 1–4, 6, 7 unchanged).
- Article delivery is untouched: articles still move only through storage and the mesh.
