# 0007. Machine agents on the mesh may attest; they never score

- **Status:** Accepted — owner delegated the decision 2026-09-05 ("go with what you feel fulfills the cause best"); accepted as recorded here
- **Acceptance:** Prospective
- **Date:** 2026-09-04
- **Deciders:** owner
- **Sources:** owner question 2026-09-04 ("altruistically aligned truth-seeking AI swarms on x0x that … satisfy their own confidence scores … or does that muddy up the solid provenance and attestation approach?"); `docs/northstar/NORTH_STAR.md` anti-scope ("no server-side AI judgment of journalism"); `docs/DESIGN_CONTRACT_VERIFICATION.md` "verifiability over verdicts"; x0x ADR-0039 (sub-agent harness boundary, rider tokens)

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

The Daylight Score is deterministic: anyone holding the bundle recomputes
the same number, and every point traces to a checked fact. An AI agent's
"confidence" is a judgment: two runs differ, its inputs are not in the
bundle, and it asserts truth rather than verifiability. Folding confidence
into the Score would break the property the product exists for and cross
the North Star's line against machine judgment of journalism. Yet agents on
the mesh could do real provenance work.

## Decision Drivers

- The Score stays recomputable offline from the bundle by anyone.
- Daylight never declares a story true; readers judge.
- Agents can strengthen the chain by producing **verifiable artifacts**.
- Sybil swarms must not be able to manufacture standing.

## Considered Options

1. **Agents contribute a confidence term to the Score.**
2. **Agents are excluded entirely.**
3. **Agents are attestors with their own identity kind**, whose output is
   signed records that verifiers check like any other: archived copies of
   cited URLs (citation permanence), C2PA manifest re-verification receipts,
   Autonomi availability checks (storage witness), cross-reference indexes
   ("other publications citing these primary sources"). Their attestations
   are a separate class from the five human layers; they never count as
   Peer Endorsements, never issue Press Credentials or Outlet Endorsements,
   and carry the agent's own identity document with `kind: Agent` so every
   reader can see which claims are machine-made. Their weight in any
   pillar is bounded by the verifiability of the artifact, never by the
   agent's stated confidence.

## Decision

**Proposed: Option 3.** Option 1 muddies exactly what the owner feared:
it turns a verifiability instrument into a credibility oracle. Option 2
leaves genuine provenance work (web archiving at publication time, manifest
re-checks, replication witnessing) undone. Option 3 admits agents on the
same terms as everyone else: sign what you did, and let verifiers check it.
"Truth-seeking" agents that want to publish an analysis do so as a
*publication* of their own with its own Score, cited like any other source.

## Consequences

### Positive

- Machine work strengthens Storage Integrity and Citation Density through
  facts, not opinions.
- x0x's rider-token/sub-agent boundary (ADR-0039) maps directly: an agent
  is a certified sub-agent of a human or outlet identity.

### Negative

- A new identity kind and attestation class to design, verify and render.
- Agents can flood; verifiers must rate-limit and prefer agents certified
  by identities with standing. Deferred to the phase that introduces them.

### Neutral

- Nothing in F-0..F-5 depends on this; it is a post-P1 phase.

## Validation

- When implemented: `daylight-score` has no input that is an agent's
  confidence value; the report shape stays a list of checked facts.
