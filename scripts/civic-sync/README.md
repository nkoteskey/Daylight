# Civic sync (the scheduled bill fetcher, S-53)

`daylight bill sync` keeps the newest US Congress bills fetched, stored and
signed. "Newest" means the most recent official action. It runs on a Mac on
a timer (owner decision, 2026-11-07) and signs with a dedicated
**Daylight Civic** identity. It refuses to sign with any other identity, so
the operator's own key is never used by mistake.

## Set up once

1. Install the CLI. The macOS Keychain holds the identity's wrapping key with
   `--features os-keystore`; without it the key is a dev-only file next to
   the identity:
   ```bash
   cargo install --path crates/daylight-cli --features os-keystore
   ```
2. Put the key in an env file. The default is `~/.daylight/congress.env`;
   set `DAYLIGHT_CONGRESS_ENV=/path/to/file` (or pass `--env-file`) to use
   another one:
   ```
   CONGRESS_GOV_API_KEY=<your api.data.gov key>
   ```
   The CLI reads it at run time. It is never printed or written to a record,
   and `DEMO_KEY` is refused. The installer passes the same file to the timer.
3. Install the timer. This creates the Daylight Civic identity in
   `~/.daylight/civic` if it isn't there yet:
   ```bash
   scripts/civic-sync/install-macos.sh
   ```
   It runs hourly while the Mac is awake. To remove it, run
   `scripts/civic-sync/install-macos.sh --remove`.

The first time the background job opens the Keychain, macOS may ask to allow
it. Choose "Always Allow", or the job can't sign.

## What it writes (`~/.daylight/civic/civic/`)

- `records/*.json`: one `BillRecord` per bill. Every text version is hashed,
  stored through `daylight-storage` (`~/.daylight/civic/store`) and signed.
- `index.json`: every held bill, newest official action first.
- `alerts.jsonl`: early-warning alerts, one per line.
- `state.json`: what was last seen. The next run fetches only new or changed
  bills, and it keeps text versions that are intact and already signed.
- `published.json`: which signed snapshot each bill has, and the latest
  signed index.
- `../sync.log`: one summary line per run, plus any bills that failed. A bill
  that fails is retried on the next run.

## The archive witness (ADR-0025)

Readers fetch bills from govinfo.gov themselves; they do not need this
fetcher. What it adds is an archive. After fetching, each run signs a
**snapshot** of every new or changed bill and an **index** of all of them,
and stores both through `daylight-storage`. It points
`daylight.civic/<publisher id>/index` at the index. That is signed proof of
what each government text said when this Mac first saw it.

## Not yet

The archive lives in the dev filesystem folder `~/.daylight/civic/store`,
and nothing yet compares it with what readers fetched (seam S-56 in
`docs/ARCHITECTURE.md` §7).
