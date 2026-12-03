# @daylight/embed

Offline verification of Daylight publication bundles and the chain-rule
Score renderer, for any site. Zero framework. Ships as an ES module
(`dist/index.js`) and an IIFE (`dist/embed.js`, global `Daylight`).

> Derives from `docs/northstar/NORTH_STAR.md`, ADR-0004 (canonical JSON +
> shared DST), ADR-0006 (the chain rule), `docs/DESIGN_CONTRACT_SCORE.md`
> and the open record spec `docs/spec/DAYLIGHT_RECORDS_V1.md` (§2, §4, §7,
> §8). Those win on conflict.

```html
<div id="daylight"></div>
<script src="https://…/embed.js"></script>
<script>
  Daylight.mountEmbed(document.getElementById("daylight"), { bundleUrl: "/article.dly" });
</script>
```

```ts
import { verifyBundle, renderChainRule } from "@daylight/embed";
const report = verifyBundle(bundleJsonText);   // no network, no daemon
renderChainRule(el, report.score, { pillarFacts: report.pillarFacts });
```

## What it reproduces, byte for byte

| Module | Rust it matches | Proven by |
|---|---|---|
| `src/json.ts` + `src/jcs.ts` | `daylight_protocol::canonical` (RFC 8785, UTF-16 key order, integer-only numbers, serde_json escaping, duplicate keys last-wins, lone surrogates rejected) | `canonical_cases` in `test/vectors.json`; spec §2.1 examples |
| `src/hash.ts` | `ContentHash::of` (BLAKE3) and `identity_id_for` (`blake3::derive_key("daylight.identity-id.v1", pk)`) | `hash_cases`, `derive_key_cases`, spec Appendix A constants |
| `src/dst.ts` | `SigningContext::signing_input` — `[0xF0] ‖ "x0x.external-agent-sign.v1" ‖ u32be(len) ‖ ctx ‖ payload` | `dst_cases`, `signing_input_hex` per record, Appendix A |
| `src/verify.ts` | `daylight_identity::verify_signed_json` in its exact check order, plus the per-type signer binding of spec §5.13 / `daylight_publish::signed::parse_any` | 7 positive and 8 negative record vectors, error kinds identical |
| `src/score.ts` | `daylight_score::compute` and `constants` | the Rust unit tests, ported; both bundles below |
| `src/bundle.ts` | `daylight_publish::bundle::verify_bundle` (spec §8) with the bundle as the content store | `test/vectors.json` `bundle` **and** `demo/bundle.rust-report.json`, the report `daylight bundle verify` printed for the demo bundle |

`src/json.ts` exists because `JSON.parse` rounds `9007199254740993` to
2^53 and forgets that `1.0` was a float; Rust rejects the first and
accepts the second, and a verifier must agree with Rust on every byte.

### ML-DSA-65 interop

`saorsa-pqc` 0.5.1 signs with `fips204::try_sign_with_rng(OsRng, msg, b"")`:
FIPS 204 **final**, **pure** (non-prehash) ML-DSA-65, **hedged**, **empty
context**. `@noble/post-quantum` 0.7.1's `ml_dsa65.verify(sig, msg, pk)`
(note the argument order: signature first) is the same variant with an
empty context by default, and verifies every vector. Hedged vs
deterministic signing is invisible to a verifier.

### Where the TypeScript verifier is wider than the Rust one

`verifySignedRecord` binds every context in `contexts::ALL` (attestation,
revocation, device enrollment, bond, slash proof, key rotation, invite)
per spec §5.13; the Rust `parse_any` reads six kinds today. Such records
in a bundle verify here and are surfaced (`attestations`), never scored;
`daylight bundle verify` would list them as unsupported. The exporter
never emits them, so the two verifiers agree on every exported bundle.

## Regenerating the vectors

```
cargo run -p daylight-identity --example vectors > packages/embed/test/vectors.json
```

Keys are fresh on every run; tests read every expectation from the file.

## The chain rule

`renderChainRule(el, score, { scale, pillarFacts, theme })` renders the
contract in `docs/DESIGN_CONTRACT_SCORE.md` §"The chain rule": five links
in locked order, `--t = pillar / 20`, amber overlay at opacity `t` with a
`10px × t` glow over a predawn base, `NN / 100` in mono, labels row
beneath (inline), number only (card), 40 px number (hero). Tokens from
`docs/design/daylight/project/tokens.css` are inlined as `--dl-*` custom
properties with a paper/night scheme following `prefers-color-scheme`
(`theme: "light" | "dark"` pins one). Each label is a button that
expands the pillar's facts. `role="group"` with an accessible name like
"Daylight Score 81 of 100, 4 of 5 links lit" (a link counts as lit at
10 or more). No transition on first paint; 400 ms on updates;
`prefers-reduced-motion` honoured.

All user-visible strings live in `src/copy.ts`; a test greps every source
file for verdict language.

## Demo

```
pnpm --filter @daylight/embed build
pnpm --filter @daylight/embed demo    # http://localhost:8787/
```

`demo/bundle.json` was exported by the real CLI (`daylight identity init`,
`daylight publish` ×2 with a correction edit and a URL citation,
`daylight bundle export <head>`), then the reporter's signed identity
document from `daylight identity export` was appended to `records` so the
byline can show a name — `bundle export --with` cannot include it yet
because `identity init` does not put the document in the content store.
`demo/bundle.rust-report.json` is `daylight bundle verify`'s report for
exactly that file; the test suite asserts the TypeScript report equals it.

## Seams (pre-production; see `docs/ARCHITECTURE.md` §7)

| Seam | Where | Production target | Trigger |
|---|---|---|---|
| Identity pillar is 0 offline: no attestation decay or directory in a bundle | `src/bundle.ts` (`emptyIdentityEvidence`) | bundles carry attestation records + the verifier applies `daylight-trust` stack rules in TS | `daylight-trust` stabilises (F-3) |
| C2PA manifests are "present, unverified" | `src/bundle.ts` media loop | a WASM `c2pa-rs` verifier behind the same `manifest_verified` field | F-4 (mirrors Rust S-3) |
| Four-word address not shown; fingerprint only (`data-dl-gap="four-word-address"`) | `src/embed.ts` byline | a wordlist + encoder module pinned to the `four-word-networking` version x0xd uses (48-bit prefix, spec §3.3) | owner decision on shipping the wordlist to browsers |
| Score constants duplicated from `daylight_score::constants` | `src/score.ts` | generated from Rust (build step) once ratified | S-5 ratification |
| Device countersignatures verify unbound unless a device key is passed | `src/verify.ts` | bind through a `DeviceEnrollment` record in the bundle (spec §6.4) | enrollment records ship in bundles |
| Live URL citations are not fetched (`target_resolved: null`) | `src/bundle.ts` | optional online check behind a caller flag | reader-app integration |
| Identity document cannot ride in a CLI-exported bundle | `daylight identity init` / `bundle export --with` | `identity init` stores the signed document so `--with <hash>` works | daylight-cli change |
