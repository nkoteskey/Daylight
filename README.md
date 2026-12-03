# Daylight

Provenance infrastructure for journalism on the Saorsa Labs + Autonomi stack.

Every article carries a cryptographically verifiable evidence chain: capture
(C2PA), identity (post-quantum signatures), storage (Autonomi content
addressing), edits (public, scrubbable history), citations (linked primary
sources). The Daylight Score shows how much of that chain is verified. Daylight
never says a story is true; the reader judges.

The platform takes 0% on reader tipping, runs no ads, profiles no readers, and
runs no engagement-optimized algorithms.

- Vision and constraints: [`docs/northstar/NORTH_STAR.md`](docs/northstar/NORTH_STAR.md)
- Decisions: [`adr/`](adr/)
- How it is built: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)
- Contributing: [`CONTRIBUTING.md`](CONTRIBUTING.md) · security reports: [`SECURITY.md`](SECURITY.md)
- Working notes for coding agents: [`CLAUDE.md`](CLAUDE.md)

## Prerequisites

| Tool | Version | Where it is pinned |
|---|---|---|
| Rust | 1.95.0, with `rustfmt` and `clippy` | `rust-toolchain.toml` (rustup picks it up automatically) |
| Node.js | 20 or newer (CI uses 22) | `engines` in `package.json` |
| pnpm | 10.33.2 | `packageManager` in `package.json` (`corepack enable` installs it) |

The Rust workspace builds on macOS and Linux. The Tauri app shells need the
[Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) only if
you build the desktop or mobile apps; the tests do not.

## Quick test

```sh
cargo test --workspace                      # all Rust crates
pnpm install --frozen-lockfile && pnpm -r test   # browser verifier, UI, apps
cargo test -p daylight-protocol             # one crate
pnpm --filter @daylight/embed test          # one package
```

## Try it

```sh
cargo build -p daylight-cli
target/debug/daylight --data-dir /tmp/dl identity init --name "Anika Sharma"
target/debug/daylight --data-dir /tmp/dl publish article.md      # first line `# Title`
target/debug/daylight --data-dir /tmp/dl score <hash>
target/debug/daylight --data-dir /tmp/dl publish article-v2.md --edits <hash> --reason correction --note "Fixed a date"
target/debug/daylight --data-dir /tmp/dl history <hash-v2>
target/debug/daylight --data-dir /tmp/dl bill fetch 119 hr 1 --api-key $CONGRESS_GOV_API_KEY --with-text --sign > hr1.json
target/debug/daylight --data-dir /tmp/dl bill score --record hr1.json       # the five pillars, for a bill
```

Everything above runs offline against a local development store; the same
records verify unchanged once they live on Autonomi.

## Layout

```
crates/daylight-protocol   records, RFC 8785 canonical JSON, signing input, hashes
crates/daylight-identity   ML-DSA-65 / ML-KEM-768 identities, keystore, verification
crates/daylight-x0x        x0x mesh client and embedded daemon
crates/daylight-storage    content-store seam (Autonomi next)
crates/daylight-publish    publish / fetch / verify / edit chains
crates/daylight-score      the five pillars
crates/daylight-civic      civic layer: bills, alerts, verified district counts, votes (ADR-0020)
crates/daylight-cli        the `daylight` command
adr/                       architecture decision records
docs/                      north star, design contracts, architecture
```

## Gates

The full set CI runs is in [`CONTRIBUTING.md`](CONTRIBUTING.md#gates).

```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p daylight-x0x --features embedded --test embedded
```

Apache-2.0.
