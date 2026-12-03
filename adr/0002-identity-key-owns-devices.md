# 0002. The reporter is an identity key; x0xd agents are enrolled devices

- **Status:** Accepted
- **Acceptance:** Prospective
- **Date:** 2026-09-04
- **Deciders:** owner (direction), Claude (drafting)
- **Sources:** `docs/DESIGN_CONTRACT_VERIFICATION.md` (multi-device, 3-of-5 recovery, rotation, PANIC); x0x ADR-0007 (three-layer identity), ADR-0018 (key lifecycle), ADR-0036 (owner singleton), ADR-0041 (device sync), ADR-0043 (key-move, off by default); an earlier private prototype's per-app identity rationale; owner decision 2026-05-14 (pure PQC, no hybrid)

> Redacted per ADR-0026: attribution only; the decision and its rationale are unchanged.

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

The May scaffold treated the local x0xd `agent_id` as the reporter's
identity and signed publications through `POST /agent/sign`. An x0xd agent
key is per install: it cannot be rotated while keeping its id, has no
recovery, and cannot be exported. The verification contract requires the
opposite: one identity across several devices, non-destructive key
rotation with a public chain, 3-of-5 recovery, and a PANIC revocation that
survives the loss of every device. x0x's own answer to multi-device is its
owner `user.key` layer, whose key-move ceremony ships disabled by default
(answers 501) and whose recovery story is explicitly application-side.

## Decision Drivers

- Reporter identity must outlive any device and any daemon install.
- Publications must verify offline, years later, from the record alone.
- No bespoke cryptography: primitives come from `saorsa-pqc`.
- Alignment, not dependence, on x0x's owner → agent → machine layering.

## Considered Options

1. **x0xd agent id is the reporter** (status quo).
2. **x0x owner `user.key` is the reporter**, devices via ADR-0041 enrollment.
3. **Daylight-owned identity key** (ML-DSA-65 + ML-KEM-768 via `saorsa-pqc`,
   sealed in `daylight-identity`'s keystore) that signs publications and
   attestations; each x0xd agent is bound to it by a signed
   `DeviceEnrollment`, and device countersignatures via `/agent/sign` are
   attributable only through a valid enrollment.

## Decision

**Chosen: Option 3.** Option 1 fails every driver except "no bespoke
crypto". Option 2 is the right long-term shape and this decision is
designed to bind to it (a `DeviceEnrollment` is the same claim an x0x
`AgentCertificate` makes), but today the owner layer cannot move or recover
a key and its API is marked experimental; making it load-bearing would make
Daylight's recovery and PANIC features hostage to an upstream flag. Option 3
gives Daylight the properties the contract needs now, using the same
primitives x0x uses, and can later publish the identity key as the x0x
owner key without changing any record format.

## Consequences

### Positive

- Rotation, recovery and revocation are Daylight records, verifiable by
  anyone, independent of daemon state.
- One verifier (`daylight_identity::verify_record`) handles identity-key and
  device-key signatures alike (see ADR-0004).
- A reader needs no daemon to verify; a source's ephemeral identity is the
  same type as a reporter's.

### Negative

- Daylight holds secret key material in the app (sealed under an OS-stored
  wrapping key). A debugger on the process sees it; the keystore documents
  this limit. The x0xd agent key, by contrast, never leaves the daemon.
- Two keys per participant to explain in UI: the identity (four-word
  address, fingerprint) and the device set.
- Recovery (Shamir 3-of-5) is still to be built on this envelope (F-3).

### Neutral

- `IdentityId = blake3::derive_key("daylight.identity-id.v1", pubkey)`; a
  different namespace from x0x agent ids, encoded to the same four-word
  address scheme.
- `IdentityDocument` is self-certifying: `id` must derive from the key that
  signed it.

## Validation

- `crates/daylight-identity` tests: self-certifying document, tampered id
  rejected, signer binding on enrollment/attestation/revocation, key
  substitution rejected.
- `crates/daylight-x0x/tests/embedded.rs`: a `/agent/sign` signature
  verifies through `daylight_identity::verify_raw` over the shared DST.
