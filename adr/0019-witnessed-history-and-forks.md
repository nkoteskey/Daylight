# 0019. Witnessed first-seen times and visible forks lower Edit Integrity; nothing is hidden or resolved

- **Status:** Proposed
- **Acceptance:** Pending owner confirmation of open owner question Conflict 14, items 1 (witness mechanism), 2 (tolerance) and 5 (penalty sizes). The principle (history cannot be rewritten; forks shown; witnessed times) is owner-decided in `docs/DAYLIGHT_NORTH_STAR.md` §A7 (v0.6); the numbers here are proposals.
- **Date:** 2026-09-26
- **Deciders:** owner (pending)
- **Sources:** `docs/DAYLIGHT_NORTH_STAR.md` §A7.4–6, §A8; `crates/daylight-publish/src/{capture.rs,discourse.rs,index.rs}`, `crates/daylight-app-core/src/provenance.rs`; spec §5.20, §6.2 step 8a, §7

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict. Consistent with ADR-0010 (equivocation is provable) and ADR-0012 (records, not verdicts).

## Context

A signed `published_at` proves who claimed a time, not that it is true; a publisher could backdate a correction. Two edits of one version are a fork: different readers may have seen different stories. Both must be visible without a Daylight-run timestamp server and without letting anyone damage someone else's record.

## Decision (proposed)

1. **Witness receipts** (`daylight.witness-receipt.v1`): a node signs "I first received version X at T". Only nodes that turn witnessing on sign them, only on mesh delivery, never on reading; readers and sources never witness; byline members cannot witness their own version.
2. **Claimed-time conflict:** a version is flagged when its `published_at` precedes its earliest sighting by a witness outside its byline by more than `CLAIMED_TIME_TOLERANCE_MS` (proposed 10 minutes).
3. **Forks count only when the byline made them:** two or more versions naming the same parent, authored by members of that parent's byline. Versions by strangers are shown but never count, so nobody can fork someone else's article.
4. **Edit Integrity:** each fork ×0.75, each claimed-time conflict ×0.75 (`daylight_score::constants`, provisional). Withheld references and honest corrections cost nothing.
5. **Shown, never resolved:** the Dawnline lists every branch, witness times and flags; the identity ledger lists every publication, edit, withheld or revealed reference, fork, time conflict and claim flag as counts and links.

## Open

- Witness selection (how many, chosen how, so a publisher cannot pick friendly ones). Proposed interim: readers count distinct witnesses and weigh them by attestation stack.
- Orphaned histories (Conflict 14 item 3) are not addressed.
