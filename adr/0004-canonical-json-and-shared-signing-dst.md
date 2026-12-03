# 0004. RFC 8785 canonical JSON and the x0x external-signing DST for every signature

- **Status:** Accepted
- **Acceptance:** Prospective
- **Date:** 2026-09-04
- **Deciders:** owner (direction), Claude (drafting)
- **Sources:** `docs/DESIGN_CONTRACT_INGEST_API.md` open item "canonical encoding"; x0x ADR-0054 and `src/api/agent_signing.rs` (issue #133); an earlier private prototype's signed-envelope contract (its v1→v2 signing incident)

> Redacted per ADR-0026: attribution only; the decision and its rationale are unchanged.

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

The May scaffold signed only the raw Markdown body, so title, media,
citations, byline and edit basis were not bound by the signature, and the
canonical-encoding question was left open. Meanwhile x0x replaced its
optional `domain || 0x00 || payload` framing with a mandatory,
length-prefixed external DST; an earlier prototype was broken for weeks by that change
because its verifiers checked a client-side prefix inside the payload.

## Decision Drivers

- The whole record must be signed, including fields added later.
- Reference integrations in other languages must reproduce the signing
  input byte-for-byte.
- Device-key signatures (made by x0xd) and identity-key signatures (made
  in-process) must verify through one code path.
- No record type's signature may be replayable as another's.
- Records written by a newer client must still verify on an older one.

## Considered Options

1. **postcard** of the struct — compact, but not self-describing, Rust-only,
   and any struct change silently changes the bytes.
2. **Deterministic CBOR** (RFC 8949 §4.2) — good, but implementations vary on
   canonical map ordering and there is no CBOR elsewhere in the stack.
3. **Explicit newline-joined field lists per record type** (the earlier
   prototype's payment-signing pattern) — robust, but every new field is a hand-edit
   to a signing function and a versioning event.
4. **RFC 8785 JSON Canonicalization Scheme** over the whole record,
   integer-only numbers, with the signing input being x0x's external DST
   (`[0xF0] ‖ "x0x.external-agent-sign.v1" ‖ len(ctx) ‖ ctx ‖ payload`) under
   a per-record-type context (`daylight.publication.v1`, …); verifiers
   canonicalize the JSON **as received**.

## Decision

**Chosen: Option 4.** JCS is a short published algorithm every language can
implement (the Google Docs add-on will run in JavaScript); integer-only
numbers remove the one hard part of it. Adopting x0x's DST layout verbatim
means a `/agent/sign` signature and an in-process `saorsa-pqc` signature
are the same format, `POST /agent/verify` can check any Daylight record, and
Daylight records can never be replayed as x0x announcements or group
messages. Per-type contexts make cross-type replay impossible. Verifying
the JSON as received (not a re-serialized struct) is what keeps forward
compatibility.

## Consequences

### Positive

- One signature struct, one verifier, one DST for every key in the system.
- Reference integrations need JCS and base64 — nothing Rust-specific.
- Content hash = BLAKE3 of the same canonical bytes; anyone can recompute.

### Negative

- JSON is larger on the wire than postcard/CBOR (a signature alone is
  ~7 KB base64). Acceptable for records; media bytes are never in JSON.
- Non-integer numbers are forbidden in protocol records forever. Money is
  integer micro-units, time is integer milliseconds, scores are integers.
- A verifier must keep the raw JSON alongside the parsed struct
  (`daylight_publish::Fetched.raw`) — a small discipline every reader must
  follow.

### Neutral

- Signing contexts are validated against x0xd's grammar `[a-z0-9._-]{1,64}`
  so the same string is accepted by `/agent/sign`.
- Adding a record type means adding a context constant in
  `daylight_protocol::signing::contexts`.

## Validation

- `daylight-protocol` tests: RFC 8785 key order (UTF-16), escapes, integer
  rule, DST byte layout equals x0x ADR-0054.
- `daylight-identity` test `verify_signed_json_tolerates_fields_this_build_does_not_know`.
- `daylight-x0x` embedded test: daemon-made signature verifies in-process.
