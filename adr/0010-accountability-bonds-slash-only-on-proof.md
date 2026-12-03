# 0010. Accountability is an optional bond, slashed only on machine-provable offenses

- **Status:** Accepted — owner delegated the decision 2026-09-05 ("go with what you feel fulfills the cause best"); accepted as recorded here
- **Acceptance:** Prospective
- **Date:** 2026-09-04
- **Deciders:** owner
- **Sources:** owner question 2026-09-04 ("identity, trust, attestation (and slashing if not truthful via the Trusted Data Layer autonomi is building and testing) and provenance"); `docs/PRODUCT_PLAN.md` §1; NORTH_STAR anti-scope ("not a moderation service", "not a wallet or token project"); `DESIGN_CONTRACT_VERIFICATION.md` §Verifiability over verdicts; Autonomi's published Trusted Data Layer design (staked quality guarantees on canonical datasets, reputation + third-party staking on the rest); an earlier private prototype's decision record (stake/slash bounty marketplace, read-only reference)

> Redacted per ADR-0026: attribution only; the decision and its rationale are unchanged.

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

Provenance (the Score) and trust (the attestation stack and its public
propagation) are both *evidence*. Neither costs an author anything when
they are wrong. The owner wants a third layer where being untruthful has a
price, and names Autonomi's Trusted Data Layer (TDL) as the substrate.

Two facts constrain the design:

1. **There is no proof system for truth.** A machine can prove that two
   signed records contradict each other, that a claimed manifest does not
   verify, or that a key was used after its public revocation. It cannot
   prove a story false. Any mechanism that slashes on "falsity" must
   introduce a judge, and the North Star forbids Daylight being one.
2. **TDL is not yet in the pinned stack.** Its design matches this layer's
   shape, but its stake/slash-on-proof primitive is not something the
   workspace can call today, and Daylight will not build a chain.

## Decision Drivers

- Lying must be able to cost something, publicly and verifiably.
- Daylight must never issue or imply a verdict on truth.
- No token, no custody, no operating income from penalties.
- Everything a reader is shown must be reproducible from public records.
- The bond must not become a ranking signal that lets money outrank
  evidence.

## Considered Options

1. **No accountability layer.** Provenance and trust only.
2. **Stake with community adjudication** (juries, votes, arbitration
   panels) able to slash on judged falsity.
3. **Optional bond, slashed only by a deterministic predicate over
   public signed records; substrate behind a trait.**

## Decision

**Chosen: Option 3.**

- A Daylight identity may post an **optional bond** in USDC into protocol
  escrow, with a public amount and lock-up, recorded as a signed `Bond`
  record. Unbonded identities are never marked negatively.
- A bond is slashed only when a **`SlashProof`** record satisfies one of
  these predicates, each a pure function over public records that any
  client can re-run:
  1. **Equivocation** — two valid signed heads for one publication thread
     with no common ancestor, or two conflicting rotation chains for one
     identity.
  2. **Provenance forgery** — a signed publication whose asserted C2PA
     manifest, storage reference or attestation does not verify.
  3. **Sybil self-endorsement** — an endorsement whose endorser and
     endorsee share recovery, device or bond-funding records.
  4. **Use of a revoked key** after the revocation record was public.
  5. **Issuer fraud** — a credential countersigned for an identity later
     shown by records to be the issuer's sybil.
  Nothing else slashes. In particular, a `Challenge` to a claim never
  slashes; it is answered by a `Response` and by the public track record.
- The escrow substrate sits behind `daylight-accountability::Escrow`:
  `MemoryEscrow` (tests) and `AutonomiTdlEscrow` once TDL exposes
  stake/slash-on-proof. **Owner decision 2026-09-05: wait for TDL.** No
  USDC escrow contract on Base is built first; live bonds in F-6 gate on
  the TDL primitive being callable from the pinned stack. Until then F-6
  ships the records, the five predicates and `MemoryEscrow` only, and the
  bond chip does not render. Records and predicates are written so a
  different backend could be substituted later without a format change.
- Slashed funds never flow to Daylight operations. **Decided 2026-09-05:**
  the challenger is reimbursed the documented cost of filing the proof
  from the slashed amount first; the remainder is **burned** until a
  fiscal sponsor is named in an ADR, at which point it moves to that
  sponsor's public-interest fund with public accounting. Burning is the
  incentive-clean default; a fund is only safe once there is a named,
  audited recipient with no say over what gets slashed.
- Bonds are shown as a chip beside the attestation stack and are
  **never an input to the Score**.
- Third-party bonding (an outlet or community bonding on behalf of a
  reporter, same predicates) exists in the record format from the first
  version. **Decided 2026-09-05:** its UI ships in F-6 together with live
  bonds, not before, and only for identities of kind `Outlet` as funder at
  first; community funding waits for a sybil analysis of the funding
  intersection rule.

## Consequences

### Positive

- Equivocation and forgery, the two ways to abuse a provenance chain, gain
  a real cost without anyone judging content.
- Every slash is reproducible by any reader from the proof record.
- Bonds live on the same substrate as the content they back, with no
  second chain, contract or custody path to audit.
- TDL timing does not block F-1..F-5 or the record/predicate work in F-6.

### Negative

- **Falsehood without forgery is not punished by this layer.** A reporter
  who signs a consistent, well-cited, wrong story keeps their bond. That is
  deliberate; the cost of the alternative is a truth oracle.
- A predicate bug is a theft primitive. The predicates must be audited
  and fuzzed before any real bond is accepted (F-7 gates live money in
  F-6).
- Bonds favour the funded. Mitigated by "unbonded is not negative",
  by third-party bonding, and by keeping bonds out of the Score, but not
  removed.
- Sybil detection by record intersection is necessarily partial; it
  catches lazy sybils, not careful ones.
- **Live accountability waits on Autonomi.** If TDL's stake/slash
  primitive slips, bonds slip with it; the plan accepts that rather than
  adding a Base escrow contract with its own legal posture. Logged as a
  seam in `docs/ARCHITECTURE.md` §7 (S-9).

### Neutral

- Nothing here touches record formats already Accepted; `Bond`,
  `SlashProof`, `Challenge`, `Response` are new record types with new
  signing contexts under ADR-0004.
- If TDL ships reputation propagation as well, it may replace the
  client-side EigenTrust pass only if the result remains reproducible
  from public records; otherwise Daylight keeps computing locally.

## Validation

- Property tests: for each predicate, a generated true positive slashes
  on `MemoryEscrow`; mutations of the proof are rejected.
- Two independent clients evaluate the same `SlashProof` identically.
- The Score of a bonded and an unbonded identity with identical records
  is byte-identical.
