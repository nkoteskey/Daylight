# 0001. Daylight owns its stack crates; an earlier private prototype is a read-only reference

- **Status:** Accepted
- **Acceptance:** Prospective
- **Date:** 2026-09-04
- **Deciders:** owner (direction, "restart from the ground up, [the earlier prototype] as read-only guidance"), Claude (drafting)
- **Supersedes:** the 2026-05-13 `[GOAL-RESTATEMENT]` owner decision (pre-ADR log) to wrap the earlier prototype's x0x client via `DaylightAgent`
- **Sources:** owner instruction 2026-09-04; `docs/northstar/NORTH_STAR.md` Decentralized Stack Constraints; the earlier prototype's x0x service, per-app identity and storage crates

> Redacted per ADR-0026: attribution only; the decision and its rationale are unchanged.

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

The May scaffold made `crates/daylight-agent` a path dependency on the x0x
service crate of an earlier private prototype, in a sibling checkout. That
crate is 7,200 lines of prototype-specific runtime (recommender loopback
pairing, compute jobs, practice compute, a macOS LaunchAgent installer) with
a dependency on the prototype's own domain crate. The path dep only resolves
when both repositories sit side by side, cannot build in CI, and ties
Daylight's build to the prototype's workspace churn. The owner asked for a
ground-up restart with the prototype as read-only inspiration.

## Decision Drivers

- Daylight must build and test from its own checkout (CI, contributors).
- The Saorsa stack is the dependency; the prototype is a fellow consumer of it.
- Daylight needs a small subset of what the prototype built, shaped differently
  (no recommender daemon, no loopback RPC rail, identity that outlives a device).
- Hard-won mobile lifecycle knowledge in the prototype must not be lost.

## Considered Options

1. **Path dependency on the sibling checkout** (status quo).
2. **Git dependency** on the prototype's crates in its private repository.
3. **Vendor** the prototype's x0x service and per-app identity crates into Daylight wholesale.
4. **Daylight-owned crates** (`daylight-x0x`, `daylight-identity`, `daylight-storage`)
   modeled on the prototype's designs, depending only on the upstream Saorsa crates
   (`x0x`, `saorsa-pqc`, `four-word-networking`), with the transferable
   knowledge captured in `.claude/skills/x0x/SKILL.md`.

## Decision

**Chosen: Option 4.** Option 1 cannot build outside one developer's disk
layout. Option 2 would drag the prototype's domain crate and its loopback/recommender
machinery into Daylight and needs credentials for a private repo in CI.
Option 3 copies 12,000 lines to use perhaps 1,500, and every prototype-specific
assumption (per-app keys for RPC sealing, `$USER` instance naming, LaunchAgent
supervision) would have to be unlearned in place. Option 4 keeps the
dependency surface to the upstream crates Daylight already pins, and turns
the prototype's lessons into a written baseline both projects can converge on.

## Consequences

### Positive

- `cargo test --workspace` works from a fresh clone; CI is hermetic.
- Every crate's design is specific to Daylight's needs and documented in place.
- The x0x skill becomes the shared contract; the prototype can adopt it back.

### Negative

- Two implementations of the x0x client now exist in the owner's projects and
  can drift. Mitigation: the skill lists the invariants both must hold, and
  each pins its own `x0x` version explicitly.
- Fixes the prototype makes after this date do not flow to Daylight automatically.

### Neutral

- `x0x`, `saorsa-pqc` and `four-word-networking` are pinned exactly in the
  workspace manifest; bumps are reviewed changes (RISKS.md #5).
- The deprecated `crates/identity`, `crates/daylight-agent`, `apps/desktop`,
  `apps/reader`, `apps/reporter` and `apps/web-embed` scaffolds are deleted;
  their history remains in git.

## Validation

- `.github/workflows/ci.yml` builds and tests the workspace with no sibling
  checkout present.
- No path dependency points outside the workspace
  (`grep -rn 'path = "\.\./\.\./\.\.' Cargo.toml crates/*/Cargo.toml` is empty).
