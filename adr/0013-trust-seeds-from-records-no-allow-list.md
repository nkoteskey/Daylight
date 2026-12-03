# 0013. Trust seeds derive from public records; Daylight ships no curated issuer allow-list

- **Status:** Accepted — owner delegated the decision 2026-09-05
- **Acceptance:** Retrospective — implemented in `daylight-trust` (`propagate::default_seeds`, `stack::issuer_rule`)
- **Date:** 2026-09-05
- **Deciders:** owner (delegated)
- **Sources:** `docs/DESIGN_CONTRACT_VERIFICATION.md` §Open items ("issuer-allow-list policy … owner decides"); `docs/PRODUCT_PLAN.md` §1.2 and §7 ("trust-graph capture: seeds decide a lot"); the `daylight-trust` build report 2026-09-05

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

The propagated-trust pass needs seeds. Whoever picks the seeds shapes
every number downstream. A curated allow-list of press-credential
issuers would be a list Daylight maintains, which is a lever over who
counts as press. A list derived from records is a lever nobody holds.

## Decision

1. **Default seeds are computed, not curated:** every identity of kind
   `CredentialIssuer` or `Outlet` that holds a verified `DomainVerified`
   layer, with equal weight. Any client may replace the seed set; the
   set in use is shown next to any propagated number.
2. **Issuer rules as implemented stand** (they are stricter than the
   contract's kind-only wording): a press credential needs an issuer of
   kind `CredentialIssuer` with a domain layer; an outlet endorsement
   needs an `Outlet` with a domain layer; a peer endorsement needs a
   `Reporter` holding at least one non-peer layer. Peer standing never
   comes from peers, so self-endorsing rings are worthless by
   construction.
3. No allow-list ships in any crate or app. Filtering by issuer is a
   reader's client-side choice.

## Consequences

### Positive
- No Daylight-maintained list decides who is press.
- Seeds are reproducible from records by anyone.

### Negative
- A domain is cheap; a well-funded impostor outlet with a domain seeds
  itself. The mitigations are the public track record and readers'
  filters, and the EigenTrust damping that keeps a lone seed from
  dominating.
- The contract's "reporters with active credentials" rule for peer
  endorsers is relaxed to "any non-peer layer". If that proves too weak
  in practice, a superseding ADR tightens it.

### Neutral
- Constants remain provisional (S-5).
