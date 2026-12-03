# 0008. Two app shells (`daylight`, `daylight-source`) and a web embed package

- **Status:** Accepted — owner delegated the decision 2026-09-05 ("go with what you feel fulfills the cause best"); accepted as recorded here (revises the 2026-05-13 three-app default)
- **Acceptance:** Prospective
- **Date:** 2026-09-04
- **Deciders:** owner
- **Sources:** `docs/northstar/CUSTOMERS.md` personas; `docs/DESIGN_CONTRACT_SOURCE_INTAKE.md` (isolated, calm, borrowed-device); an earlier private prototype's decision record (three Tauri apps, one workspace; the mega-app rejected because consent postures differ)

> Redacted per ADR-0026: attribution only; the decision and its rationale are unchanged.

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

May's default was four apps: reader, reporter, source, web-embed. A
reporter is always also a reader, and reader and reporter share the same
identity, store, daemon, and score rendering; separating them doubles the
shell, lifecycle and packaging work for one developer. The source surface
is different in kind: it must be installable on a borrowed phone, hold no
long-lived identity, carry the smallest possible attack surface, and be
reviewed under the calm-pass mandate.

## Considered Options

1. **Four apps** (May default).
2. **One app** with all three roles.
3. **Two apps plus a package**: `apps/daylight` (reader by default;
   reporter surfaces unlock when an identity exists), `apps/daylight-source`
   (mobile-first intake and continuation channel, ephemeral identity only),
   and `packages/embed` (the score rendering for external sites, no daemon).

## Decision

**Proposed: Option 3.** Option 2 puts source-intake code in the same binary
as a reporter's keys, contradicting the isolation the contract asks for.
Option 1 spends effort on a reader/reporter split that has no user-visible
boundary. The two-app split follows the one boundary that matters: who
holds a long-lived key.

## Consequences

### Positive

- Half the Tauri shells to build, sign, and ship on five platforms.
- The source app can be audited as a unit and stays tiny.

### Negative

- Role-gated UI inside `apps/daylight` must be disciplined so reporter
  affordances never leak into a reader-only install.

### Neutral

- Both shells share `packages/ui` (tokens, chips, score rendering) and the
  same Rust crates; the embed shares only `daylight-protocol` +
  `daylight-score` compiled to WebAssembly or re-implemented in TypeScript
  against the same test vectors.

## Acceptance note (2026-09-05)

The boundary is *who holds a long-lived key*, not which persona is
using the app. Outlets and institutions are roles on the same key inside
`apps/daylight`. The one argument for folding the source flow into the
reader app is plausible deniability on a phone where a dedicated source
app is itself evidence; that is a threat-model question and is recorded
under ADR-0009's transport work rather than reopened here.

## Validation

- `docs/ARCHITECTURE.md` F-2: the two shells and their cores exist
  (`daylight-app-core`, `daylight-source-core`).
