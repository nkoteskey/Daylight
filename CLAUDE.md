# Daylight — Working Notes for Claude Code

## What this project is

Daylight is provenance infrastructure for journalism on the Saorsa Labs +
Autonomi stack. Every article carries a cryptographically verifiable
evidence chain — capture (C2PA), identity (PQC), storage (Autonomi content
addressing), edits (public scrubbable history), citations (linked primary
sources). The Daylight Score makes that chain visible in one glance. The
platform takes 0% on reader tipping, runs no ads, profiles no readers, and
runs no engagement-optimized algorithms. It never says a story is true; it
shows how much of the chain is verified and the reader judges.

## Read when relevant

Don't preload these; open the one the task needs.

| Doc | Read before |
|---|---|
| `docs/northstar/NORTH_STAR.md` | Product, scope or architectural decisions. Vision, pillars, anti-scope, Do Not Touch list. Write-protected; wins every conflict. |
| `adr/README.md` + index | Any architectural change. Accepted ADRs are immutable (attribution-only redactions excepted, ADR-0026); contradicting one needs a superseding ADR first. |
| `docs/spec/DAYLIGHT_RECORDS_V1.md` | Touching records, signing, hashing or verification. Code and spec must agree; Appendix B lists known divergences. |
| `docs/ARCHITECTURE.md` | Cross-crate work: crate map, chain as records, identity, x0x, storage seam, seam table (S-1..), phase ladder F-0..F-5. |
| `docs/PRODUCT_PLAN.md` | Scoping a feature or phase (F-1..F-7, the three layers, desktop + mobile). |
| `docs/CIVIC_GLOBAL_PLAN.md` | Any civic source outside US Congress, regional news topics, or anything that could reveal a reader's place. |
| `.claude/skills/x0x/SKILL.md` | Anything that starts, discovers, talks to or subscribes to x0xd, or bumps the `x0x` crate. |
| `docs/DESIGN_CONTRACT_*.md`, `docs/DESIGN_BRIEF.md`, `docs/design/daylight/` | UI work. ADR-0006: the Score renders as the *chain rule* (`DESIGN_CONTRACT_SCORE.md`); sunrise beams are history. `tokens.css`, typography and calm-by-mandate intake rules stay authoritative. |
| `docs/northstar/{CUSTOMERS,METRICS,RISKS,APP_STORE_CONFLICTS}.md` | Positioning, metrics, risk or iOS questions. |
| `CONTRIBUTING.md` | Opening a pull request: workflow, gates, what needs owner sign-off. |

## Layout

```
crates/daylight-protocol       records (chain, discourse, accountability, rotation) + RFC 8785
                               canonical JSON + signing DST + hashes (no I/O)
crates/daylight-identity       ML-DSA-65 / ML-KEM-768 via saorsa-pqc, ids + four-word addresses,
                               sign/verify, device enrollment, rotation, sealed keystore,
                               Shamir recovery kit
crates/daylight-x0x            x0xd client + embedded daemon; self_keyed directory, enrollment +
                               countersign via /agent/sign, gossip notices, throwaway instances
crates/daylight-storage        ContentStore + PointerIndex seam; Memory + DevFs; Autonomi
                               behind feature `autonomi`
crates/daylight-publish        publish / fetch / verify / edit chains → VerificationReport;
                               correction binding, challenges/responses/forecasts, local record
                               index (coverage, track record), offline bundles, primary sources;
                               no-generated-content policy (ADR-0015); reference pairs, Apple tier
                               seam + revocation cache, witnesses, forks (ADR-0018/0019); content
                               claims + claim batches (ADR-0016)
crates/daylight-score          the five pillars from a VerificationReport
crates/daylight-trust          attestation stack evaluation + deterministic EigenTrust (evidence,
                               never a Score input)
crates/daylight-accountability bonds, the five slash predicates (fail closed), Escrow seam
crates/daylight-intake         dead-drop source intake: sealed envelopes, invites, offline queue,
                               duress wipe
crates/daylight-verify         open verification engine (no I/O, wasm-friendly): adapters, four
                               verdicts, IPTC source type, BLAKE3 + PDQ fingerprints, claims index
crates/daylight-c2pa           C2PA validation via c2pa-rs against the bundled C2PA trust list
                               (ADR-0014); the publish and accountability hooks
crates/daylight-verify-wasm    the engine + C2PA for browsers (the extension)
crates/daylight-app-core       the reader + reporter shell's commands: article, desk, check, provenance …
crates/daylight-hooks          platform hooks (ADR-0017, Proposed): `daylight-mastodon-bot` and
                               `daylight-bsky-labeler`; the labeler's secp256k1 key is the only
                               classical key and signs public atproto labels only (boundary test)
crates/daylight-cli            `daylight` — identity, publish, get, verify, score, history,
                               versions, challenge, respond, forecast, resolve, record,
                               coverage, bundle, ingest
apps/daylight                  reader + reporter shell (Vite/React; src-tauri scaffold)
apps/daylight-source           calm source app (Vite/React; src-tauri scaffold)
apps/extension                 MV3 browser extension labelling images on any page (ADR-0016)
packages/embed                 browser verifier (JCS, BLAKE3, ML-DSA-65) + chain rule renderer
packages/ui                    shared React components + tokens
adr/                           decisions
docs/                          north star, contracts, architecture, spec, plan, logs
```

## Stack lock-ins (pinned exactly in the workspace `Cargo.toml`)

- **`x0x`** — the mesh daemon, embedded in every app shell (ADR-0003).
  Requires rustc ≥ 1.95; `rust-toolchain.toml` pins it.
- **`saorsa-pqc`** — ML-DSA-65 signatures, ML-KEM-768 key exchange. Pure PQC,
  no hybrid, no classical fallback (owner, 2026-05-14). Daylight composes
  these; it never implements a primitive.
- **`four-word-networking`** — human-readable addresses over 32-byte ids,
  same encoder version as x0xd.
- **Autonomi** — permanent content-addressed storage, behind
  `daylight-storage` (F-1).
- **c2pa-rs** — capture provenance, behind `daylight_publish::C2paVerifier` (F-4).
- **x402 + USDC** — reader tipping at a hardcoded 0% platform fee (F-5).
- **Tauri 2** — desktop + iOS + Android shells; web embed for external sites.

## Gates (run before every commit)

```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p daylight-x0x --features embedded --test embedded   # boots a real daemon, ~15 s
pnpm install && pnpm -r typecheck && pnpm -r test && pnpm -r build   # embed, ui, apps
cargo clippy -p daylight-storage --all-targets --features autonomi -- -D warnings   # ~3 min cold
```

CI runs all of them (the autonomi feature and pnpm in their own jobs). `#![forbid(unsafe_code)]` everywhere; `missing_docs` is a
warning that clippy turns into an error, so document public items.

## Hard rules

- **Foundation docs are write-protected.** `NORTH_STAR.md`,
  `APP_STORE_CONFLICTS.md`, `X0X_COMMUNITAS_FEATURE_MAP.md`,
  `CREATE_QUESTIONNAIRE_RESPONSES.md` change only with the
  `ALLOW-VERIFIER-CONFIG-CHANGE` marker and owner sign-off.
- **The five pillars are locked** — Capture Provenance, Storage Integrity,
  Identity Verification, Edit Integrity, Citation Density; that order.
  `daylight_protocol::Pillar` is the only spelling.
- **Every signature is `DST(context, JCS(record))`** (ADR-0004). New record
  type ⇒ new context constant. Verifiers check the JSON as received and the
  signer binding, never just the math.
- **Identity key signs; devices are enrolled** (ADR-0002). Never treat an
  x0xd `agent_id` as a person.
- **Every byte of article data goes through `daylight-storage`** (ADR-0005).
  No direct `ant-core` calls, no `localStorage`/`IndexedDB`/raw `fs` for
  article data in any frontend.
- **Pre-production seams are logged.** A stub, permissive default, or
  interim backend adds a row to `docs/ARCHITECTURE.md` §7 in the same change
  and a code comment pointing there.
- **Score constants live only in `daylight_score::constants`** and are
  provisional until the owner ratifies them (S-5). Never encode a
  "trustworthy / untrustworthy" verdict anywhere.
- **Calm-by-mandate at the source surface.** UI, copy and timing changes in
  `apps/daylight-source` need the calm-pass review and owner sign-off.
- **iOS conflicts pre-resolve, never weaken** (`APP_STORE_CONFLICTS.md`).
  Default when ambiguous: ship on non-iOS targets and log the gap.
- **Saorsa version bumps are reviewed changes**, never automatic
  (`RISKS.md` #5). Re-read `docs/api-reference.md` at the pinned `x0x`
  release tag (the crate no longer ships `docs/`) and update the skill on
  every bump.

## Anti-scope (unchanged)

Not a CMS or editor. Not an engagement platform. Not a moderation service.
Not a wallet or token. Not advertising-supported. Not enterprise sales. Not
synthetic-media generation, AI summarization, or machine judgment of
journalism (ADR-0007: agents may attest, never score).

## Session hygiene

Every message re-reads the whole conversation; the prompt cache drops after
1 h idle, and the next message then costs ~20× a warm one.
- **Hand off while the cache is warm.** At a natural boundary with context
  over ~80k, or over ~150k at any point, or before the owner steps away with
  context over ~60k: run `/handoff`, then say the session is ready to
  `/clear`. A fresh session resumes with `/pickup`.
- **Unrelated prompt, heavy context:** say so and suggest `/clear` before
  answering, unless the old context is needed.
- **Don't toggle MCP servers or tools mid-session**; it invalidates the cache.
