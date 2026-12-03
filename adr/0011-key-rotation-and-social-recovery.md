# 0011. Rotation is authenticated by the retiring key; recovery is Shamir over a sealed copy

- **Status:** Accepted — owner delegated the decision 2026-09-05 ("go with what you feel fulfills the cause best"); accepted as recorded here
- **Acceptance:** Retrospective — implemented in `daylight-identity` (`Identity::rotate`, `verify_key_rotation`, `recovery::RecoveryKit`), 2026-09-05
- **Date:** 2026-09-05
- **Deciders:** owner
- **Sources:** ADR-0002; `DESIGN_CONTRACT_VERIFICATION.md` §Multi-device + recovery, §Panic button; ADR-0010 (equivocation over rotation chains); seam S-7

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

An identity is a key (ADR-0002). Keys get lost and keys get stolen, and
the two need different answers. `IdentityDocument.previous` already lets
a new document point at an old one, but a pointer anyone can write is not
a succession: an impostor could publish a document "succeeding" a
well-known reporter.

## Decision

1. **Rotation.** A successor document is authentic only with a
   `KeyRotation` record signed by the key being retired, naming both
   documents by content hash. Verifiers walk the chain link by link
   (`verify_key_rotation`). Two `KeyRotation`s from one key to different
   successors is the identity half of the equivocation offense in
   ADR-0010. Rotation for compromise is followed by a `Revocation` of the
   old document.
2. **Recovery.** A `RecoveryKit` seals a copy of the key material under a
   fresh random key, in the same envelope the keystore uses, and splits
   that key with Shamir's scheme over GF(256) (threshold-of-total,
   default 3-of-5). Shares go to guardians; the blob may live anywhere,
   including Autonomi. Recovery yields the *same* key. It is for loss,
   not compromise: after a compromise the reporter rotates.
3. The Shamir arithmetic comes from an existing crate (`sharks`); Daylight
   implements no field math (`CLAUDE.md` stack rule).

## Consequences

### Positive
- A byline survives a lost phone with no operator in the loop.
- Succession is provable from records alone; impersonation by pointer
  fails closed.

### Negative
- Guardians are people; a reporter with fewer than three trusted people
  has no recovery, and the app must say so rather than weaken the
  threshold silently.
- Share distribution (sealing each share to a guardian's KEM key and
  delivering it) is not yet built; until then shares are files the
  reporter hands over. Seam row in `ARCHITECTURE.md` §7.
- A rotated identity has a new id; every consumer that keys on
  `IdentityId` must follow chains. `daylight-trust` and the record index
  are the two places this bites first.

### Neutral
- The recovery envelope is the keystore envelope; one unseal path.
