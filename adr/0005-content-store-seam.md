# 0005. One content-store seam: immutable blobs plus a pointer index, opaque addresses

- **Status:** Accepted
- **Acceptance:** Prospective
- **Date:** 2026-09-04
- **Deciders:** owner (direction), Claude (drafting)
- **Sources:** `docs/northstar/NORTH_STAR.md` Autonomi constraint; an earlier private prototype's storage crates (`BlobStore`/`PointerIndex`; the antd backend and factory: XorName ≠ blake3, paid writes) and its trait-seam decision

> Redacted per ADR-0026: attribution only; the decision and its rationale are unchanged.

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

Daylight's storage promise is permanence and content addressing on
Autonomi. The Autonomi client stack (`ant-core`, `antd`) is heavy, paid per
write, and — per earlier iOS work on the same stack — needs an in-process read server on
phones. Development, tests and the offline queue need the same semantics
with none of that.

## Decision Drivers

- Every article byte goes through one seam that can be swapped for Autonomi.
- Offline verification must not depend on the backend's addressing.
- The free dev backend must be impossible to mistake for production.

## Considered Options

1. **Direct `ant-core` calls** from the publish pipeline.
2. **A single `Store` trait with a mock** (put/get only).
3. **Two traits** — `ContentStore` (immutable, content-addressed put/get)
   and `PointerIndex` (mutable `namespace/key → ContentRef`) — with
   `ContentRef { hash, address }` carrying both the offline-verifiable
   BLAKE3 hash and the backend's opaque address; backends `MemoryStore`,
   `DevFsStore` now, Autonomi (immutable data + owner-signed Pointer) next.

## Decision

**Chosen: Option 3.** Option 1 makes every test a mainnet test and every
publish a payment. Option 2 conflates two substrates that Autonomi keeps
distinct (immutable data vs. Pointers/Scratchpads) and hides the fact that
the network's address is not `blake3(bytes)`. Splitting the hash from the
address in `ContentRef` is what lets `fetch_verified` check integrity
regardless of backend.

## Consequences

### Positive

- Publish → fetch → verify → score runs hermetically in tests and on a
  laptop with no network.
- The Autonomi backend is an additive implementation, not a refactor.

### Negative

- `DevFsStore` persists locally and is free, which is exactly the trap
  an earlier prototype's flip checklist warns about. It is a **logged pre-production seam**:
  `docs/ARCHITECTURE.md` row S-1; the type name carries "Dev".
- Replication depth (the Storage Integrity pillar's "pinned to ≥3 nodes")
  cannot be reported until the Autonomi backend exists; the pillar
  currently scores resolution + integrity only.

### Neutral

- Addresses are hex strings; callers never parse them.
- Every Autonomi write is a per-record economic decision, never a
  high-frequency shadow write.

## Validation

- `crates/daylight-storage` tests: idempotent put, integrity failure on
  substituted bytes, pointer set/get, dev-fs persistence across reopen.
- `crates/daylight-publish` tests run entirely on `MemoryStore`.
