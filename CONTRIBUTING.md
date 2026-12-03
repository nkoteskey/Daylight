# Contributing to Daylight

Thanks for your interest. Daylight is provenance infrastructure for
journalism: every article carries a verifiable evidence chain, and the
Daylight Score shows how much of it checks out. Contributions of code, tests,
docs and bug reports are welcome.

By taking part you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).
Security problems go through [SECURITY.md](SECURITY.md), never a public issue.

## Before you start

- Read [`docs/northstar/NORTH_STAR.md`](docs/northstar/NORTH_STAR.md) (vision,
  pillars, anti-scope), then [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)
  and the ADR index in [`adr/README.md`](adr/README.md). The North Star wins
  every conflict; an Accepted ADR binds until a newer ADR supersedes it.
- For anything larger than a small fix, open an issue first so the approach
  can be agreed before you write code. Good first areas: tests, docs, the
  CLI, the browser verifier in `packages/embed`, and accessibility in the
  apps.
- Some areas need owner sign-off and are slow to change on purpose: the
  five pillars, Score constants, the 0% platform fee, signing contexts,
  anything on the North Star's "Do Not Touch Without Approval" list, and UI
  or copy in `apps/daylight-source`.

## Set up

Prerequisites are in the [README](README.md#prerequisites). Then:

```sh
git clone <your fork>
cd daylight
cargo test --workspace        # Rust workspace
pnpm install --frozen-lockfile
pnpm -r test                  # TypeScript packages and apps
```

## Workflow

1. Fork the repository and branch from `main`.
2. Make the change with tests. A bug fix starts with a test that fails
   without it.
3. Run the gates below.
4. Open a pull request against `main` and fill in the template. CI must pass
   before review.

## Gates

Run before every push; CI (`.github/workflows/ci.yml`) runs the same.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm -r typecheck && pnpm -r test && pnpm -r build
```

Slower gates CI also runs, worth running locally when you touch those areas:

```sh
cargo test -p daylight-x0x --features embedded --test embedded   # boots a real x0x daemon
cargo clippy -p daylight-storage --all-targets --features autonomi -- -D warnings
```

`missing_docs` is a warning promoted to an error by clippy: every public item
gets a doc comment. `unsafe_code` is forbidden; `todo!` / `unimplemented!`
are denied.

## Rules that do not bend

- **No bespoke crypto.** Signing and key exchange go through `daylight-identity`
  → `saorsa-pqc` (ML-DSA-65, ML-KEM-768). No classical fallback (ADR-0004).
- **No persistence outside `daylight-storage`.** No `localStorage`,
  `sessionStorage`, `IndexedDB` or raw `fs` writes elsewhere.
- **No fetch to hosts outside the stack** from readers or cores. The CLI is
  the only open-web call site (`daylight bill …`, S-53).
- **No generated content** (ADR-0015). Publishing paths collect a signed
  author declaration; nothing drafts, summarizes or rewrites for the reader.
- **Five locked pillars**, one chain rule (ADR-0006, ADR-0021). No sixth
  pillar, no meter, gauge, ring, stars or traffic-light colours.
- **Records, never verdicts** (ADR-0007, ADR-0012). Daylight shows evidence
  and stops.

## The hostile reader standard (civic layer, and good practice everywhere)

Every record, screen and sentence must survive a deeply biased reader from
either side who is looking for the lie (`docs/DESIGN_CONTRACT_CIVIC.md` §2):

1. **Show, don't characterise.** Quote the action, the vote, the filing.
   Never "shady", "generous", "corrupt", "clearly", "obviously".
2. **One number, one source.** Each figure links to exactly one primary
   document. No derived figure without its inputs on screen.
3. **Symmetry on display.** Whatever is shown for one side, party or member
   is shown for the other with the same fields, order and typography.
4. **Grade-school language.** Short sentences, common words.
5. **No conclusions.** The reader draws them. The page ends at the record.

Context notes are labelled **"context"**, never "disputed", "misleading" or
"fact-check", and never touch the Score.

`daylight_civic::hostile_reader::check_statement` enforces the banned-word
rule in code; the PR template asks you to confirm the rest by hand.

## Changing a record or a context

A new record type is a new signing context in `daylight_protocol::contexts`
(never shared), a row in `docs/spec/DAYLIGHT_RECORDS_V1.md` §4.7 and §5.13, a
section in §5, and an ADR if the decision is architectural. Keep
`contexts::ALL`'s length and the spec's count in step.

## Seams

Anything pre-production gets a row in `docs/ARCHITECTURE.md` §7 (`S-nn`) and
a code comment pointing at it. Do not quietly leave a stub.

## Decisions and docs

- An architectural decision gets an ADR in `adr/` (process in
  `adr/README.md`). Accepted ADRs are not edited (apart from
  attribution-only redactions, ADR-0026); a new ADR supersedes them.
- The foundation docs (`NORTH_STAR.md`, `APP_STORE_CONFLICTS.md`,
  `X0X_COMMUNITAS_FEATURE_MAP.md`, `CREATE_QUESTIONNAIRE_RESPONSES.md`) are
  write-protected: propose a change in an issue rather than a PR.
- Anything that needs an owner decision goes under "Open questions" in your
  pull request.

## Commits and pull requests

- Keep each pull request to one logical change.
- Commit messages say what changed and why; name the phase (`F-n` / `C-n`)
  and the seams (`S-nn`) touched when there are any.
- Contributions are licensed under Apache-2.0, the project's
  [license](LICENSE).
