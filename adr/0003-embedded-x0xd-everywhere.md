# 0003. Every app shell embeds x0xd as a named `daylight` instance

- **Status:** Accepted
- **Acceptance:** Prospective
- **Date:** 2026-09-04
- **Deciders:** owner (direction: "look hard at how we use the embedded daemon on mobile and desktop"), Claude (drafting)
- **Sources:** x0x ADR-0057 (embedded `serve()`); an earlier private prototype's x0x service (embedded daemon, launch agent and config; mobile lifecycle incidents in August 2026); `docs/northstar/NORTH_STAR.md` Pillar 4 (local-first)

> Redacted per ADR-0026: attribution only; the decision and its rationale are unchanged.

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

An earlier private prototype runs an external `x0xd` on desktop (installed and supervised through a
hand-rolled macOS LaunchAgent, with no Linux or Windows equivalent) and an
in-process daemon on mobile, so the two postures share a `Config` but not a
lifecycle. Its desktop instance is named after the user and shared by every
app in that project, which is why it needed a separate per-app key layer to tell its
own processes apart. Daylight has no companion daemon to share with, three
desktop OSes to support with one developer, and a hard requirement that a
reporter's mesh identity is not whatever else the user runs.

## Decision Drivers

- Zero-install for readers and reporters on every platform.
- One lifecycle to get right (boot, resume, background, relaunch).
- A reporter's device agent must be Daylight's, not a shared personal agent.
- Developers must still be able to point Daylight at an external daemon.

## Considered Options

1. **External daemon on desktop, embedded on mobile** (the prototype's split).
2. **External daemon everywhere** (no mobile support).
3. **Embedded daemon everywhere**, instance name `daylight`, under the app's
   data directory; external discovery kept as an opt-in for developers.

## Decision

**Chosen: Option 3.** Option 2 is ruled out by mobile-first. Option 1 costs
a supervisor per desktop OS and forks the lifecycle code; the only thing it
buys is daemon sharing, which Daylight does not want (a shared agent is a
shared identity). Embedding everywhere means the lifecycle that mobile
forces — health-checked ensure on resume, quiesce on background, random
QUIC port per launch, AddrInUse retry — is exercised on every developer's
laptop every day instead of only on a phone.

## Consequences

### Positive

- No daemon install, no plist, no service unit, no bearer-token file
  outside the app's own sandbox.
- One code path (`daylight_x0x::embedded`) for every platform.
- The `daylight` instance directory never collides with a user's personal
  `x0x` or with another project's per-user instance.

### Negative

- Each Daylight app process is its own mesh node: a machine running the
  reporter app and the source app has two agents. Acceptable — they are
  different identities by design.
- The app binary links the whole daemon (build time ~4 min cold; larger
  binary). Library consumers avoid it via the off-by-default `embedded`
  feature.
- Background behaviour on Android Doze and iOS suspension is inherited from
  upstream's limits and must be verified on device, not in CI.

### Neutral

- `Config::discover()` works unchanged against an external daemon started
  as `x0xd --name daylight`; the app never needs to know which it got.
- Battery posture: the daemon is quiesced when the app backgrounds unless a
  source-intake send is in flight (the one carve-out).

## Validation

- `crates/daylight-x0x/tests/embedded.rs` (feature `embedded`): boot
  offline, discover through the standard files, sign, verify, `local:` SSE
  round trip, relaunch keeps the agent id.
- `.claude/skills/x0x/SKILL.md` lifecycle checklist is the review gate for
  every app-shell change touching the daemon.
