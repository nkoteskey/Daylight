# Daylight — Plan to Completion

> Derives from [`northstar/NORTH_STAR.md`](northstar/NORTH_STAR.md); the North
> Star wins on conflict. Decisions it relies on are in [`../adr/`](../adr/)
> (ADR-0010 is drafted alongside this plan). Current-state map:
> [`ARCHITECTURE.md`](ARCHITECTURE.md). Written 2026-09-04 in answer to the
> owner's question: *"if this were your project … what would you do next all
> the way to completion, and how would you design it for both sides of use,
> for desktop and mobile?"*

## 0. The one-paragraph answer

Daylight becomes complete when a person on any phone or laptop can open any
article published through it and, with no account, no server and no
judgement from us, see three things about it: **what is proven** (the
provenance chain and its Score), **who stands behind it and who vouches
for them** (the attestation stack and the web of endorsements behind it),
and **what it cost them if they lied** (an optional, public, machine-enforced
bond). Every one of those three is a signed record a stranger can verify
offline. None of them is a verdict. The reader judges; Daylight sheds light.
The production side is built so that the person with the most to lose (a
source) has the smallest, calmest, most disposable surface, and the person
with the most to prove (a reporter or outlet) has tools that make proving
cheap and lying expensive.

## 1. Three layers, deliberately separate

The question folds four words together: identity, trust, attestation,
slashing. They are not one mechanism. Treating them as one is how a
provenance platform quietly becomes a truth oracle, which the North Star
forbids. Daylight keeps three layers with three different epistemic
guarantees, and the UI never blends them.

| Layer | Question it answers | Guarantee | Who computes it | Status |
|---|---|---|---|---|
| **Provenance** | *Is this artifact what it claims to be?* | Deterministic. Same bytes, same answer, forever. | any client, offline | built (F-0) |
| **Trust** | *Who is this, and who is willing to say so?* | Evidential. A public, signed graph; the reader chooses how to weigh it. | any client, from public records | designed, F-3 |
| **Accountability** | *What did the author put at risk, and did they lose it?* | Enforced. A bond that a proof of a specific, machine-checkable offense can take. | the escrow substrate, on proof | this plan; ADR-0010 |

The Score (five pillars, the chain rule) belongs **only** to the provenance
layer. Trust and accountability are shown *next to* the Score as their own
facts, never folded into it. That rule is what keeps "a well-funded liar with
a big bond" from outranking "an unbonded reporter with a photo, a document
and three named sources".

### 1.1 Provenance (built)

Five pillars from a `VerificationReport`, rendered as the chain rule
(ADR-0006). Nothing in this plan changes the pillars, the constants' home,
or the rule that the Score is computed, not asserted.

### 1.2 Trust: attestations plus a public web of endorsement

The attestation stack (`DESIGN_CONTRACT_VERIFICATION.md`): domain,
cross-platform, press credential, outlet, peer. Each is a signed
`Attestation` record whose issuer is itself a Daylight identity with its
own stack. That gives a directed graph: identities → identities, edges
signed, timestamped, revocable, all of it public on Autonomi.

What Daylight adds on top, and what it refuses to add:

- **A public, deterministic propagation.** Every client can run the same
  bounded EigenTrust pass over the same public edges and get the same
  numbers (owner confirmed EigenTrust 2026-05-14). Seeds are explicit and
  visible: press-credential issuers on the allow-list and domain-verified
  outlets. The reader can open "how is this computed" and see the edges.
  Because it is computed from public records, there is no trust server, no
  hidden weighting and nothing to subpoena.
- **Track record as fact, not score.** Corrections and retractions are
  signed records in the edit chain; a byline's correction rate,
  retraction rate, median time-to-correction and challenge outcomes are
  *displayed* as counts with links to the records. They are not turned
  into a number. A high correction rate can mean a careless reporter or a
  courageous one; the reader decides.
- **Challenges are records, not moderation.** Anyone with an identity can
  publish a signed `Challenge` against a specific claim in a specific
  publication, with citations. The author can publish a signed `Response`
  (accept → correction; dispute → with citations). Both are public,
  linked from the article's evidence panel, and counted in the track
  record. Daylight never resolves a challenge. This is how "the story was
  false" is handled: in the open, by people, with evidence, forever.
- **Refused:** any global "trust score" for a person, any ranking of
  articles by trust, any hidden inputs. The propagated number is one
  input the reader may choose to filter on, client-side, with the
  formula in view.

### 1.3 Accountability: a bond that only proof can take

This is where the owner's "slashing if not truthful" lands, and where the
plan draws its hardest line.

**Slashing is only ever for offenses a machine can prove from signed
records.** Never for "the story was false", because there is no proof
system for truth, only for consistency and forgery. The slashable list
(ADR-0010):

1. **Equivocation.** Two validly signed heads for the same publication
   thread that do not share a common ancestor, or two conflicting
   rotation chains for one identity. The proof is the two signed records.
2. **Provenance forgery.** A publication that claims a C2PA manifest,
   a storage reference or an attestation that does not verify, where the
   claim itself was signed by the author. The proof is the record plus the
   failed verification, reproducible by anyone.
3. **Self-endorsement through sybils.** Endorsing an identity whose
   recovery set, device set or funding source intersects your own, where
   the intersection is itself visible in public records.
4. **Publishing under a revoked key** after the revocation was public.
5. **Issuer fraud.** A credential issuer countersigning a card for an
   identity that later proves (by records) to be the issuer's own sybil.

Each is a deterministic predicate over public records. A challenger
submits the records; the escrow verifies the predicate; the bond moves.
No committee, no vote, no oracle, no Daylight key in the loop.

**What a bond is.** Optional, per identity, denominated in USDC (the
tipping asset the North Star already allows; no Daylight token), held in
protocol escrow, with a public amount and a public lock-up. A reader sees
"bonded · $X · locked until date · never slashed" or "slashed on date →
proof" as a chip next to the attestation stack. An outlet may bond its
newsroom key; a freelancer may bond nothing. Unbonded is not a mark
against anyone; absence is the signal, as with attestations.

**Where the escrow lives.** Autonomi's Trusted Data Layer (TDL) is the
substrate Daylight tracks: its published design (canonical datasets with
staked quality guarantees enforced by attestations, plus reputation-by-
track-record and third-party staking for the rest) is the same shape as
this layer. Three honest caveats: TDL is not in the pinned stack today,
its stake/slash primitive is not yet something we can call, and Daylight
will not build a chain of its own. So the escrow sits **behind one
trait**: `daylight-accountability::Escrow { bond, challenge, verify_proof,
slash, release }` with a `MemoryEscrow` for tests and an
`AutonomiTdlEscrow` when TDL ships stake/slash-on-proof. **Owner decision
2026-09-05: wait for TDL.** No interim USDC escrow on Base. F-6 ships the
records, the predicates and the test escrow; live bonds and the bond chip
light only when the TDL primitive is callable from the pinned stack.

**Where slashed funds go** is an owner decision (§8). The recommendation:
the challenger is reimbursed their proof cost, the remainder is burned
or sent to the fiscal sponsor's public-interest fund. Slashed funds must
never flow to Daylight operations; a platform that earns from slashing
has an incentive to slash.

**Third-party staking** (TDL's second tier) is allowed in the record
format from day one, disabled in the UI until the owner decides: an
outlet or a reader may bond *on behalf of* a reporter, at the same slash
conditions. It is how a newsroom underwrites a freelancer and how a
community can back a local reporter. It is never how a reader "votes".

### 1.4 Machine swarms, restated

ADR-0007 stands. Agents on the mesh may run the verifier and publish
signed attestations of what they checked ("this manifest verifies", "this
citation resolves and contains the quoted text"). They are one more issuer
in the trust graph with their own stack (a domain-verified operator, a
public model card). They never contribute to the Score, never file a
slashing proof on their own bond-less authority, and their attestations
are labelled *machine* in every chip.

## 2. The production side

Seven jobs, three roles, two shells (ADR-0008).

| Job | Role | Shell | Desktop | Mobile |
|---|---|---|---|---|
| Capture evidence | reporter, source | `daylight`, `daylight-source` | import + verify | **primary**: signed camera capture |
| Receive from sources | reporter | `daylight` | **primary**: inbox, decrypt, triage, burn | triage, PANIC |
| Write and cite | reporter | `daylight` (+ Docs/Notion add-ins) | **primary** | read-only pre-flight |
| Publish | reporter, outlet | `daylight` | **primary** | emergency publish of a queued draft |
| Attest and endorse | reporter, outlet, issuer | `daylight` | **primary** | approve requests |
| Correct and respond | reporter, outlet | `daylight` | **primary** | respond to a challenge |
| Submit | source | `daylight-source` | supported | **primary** |

### 2.1 Onboarding (both platforms)

- One screen: "Read", "Publish", "Send something to a reporter". Reading
  needs nothing. Publishing creates an identity key (ADR-0002) sealed in
  the OS keystore and enrols this device. "Send something" opens
  `daylight-source` and never creates a durable identity.
- Recovery (3-of-5 Shamir over the sealed blob, F-3) is **not** in
  onboarding. It is prompted at the first publish, when the person has
  something to lose, and can be skipped with the cost stated plainly.
- The attestation ladder is presented once, with "skip this layer" on
  every rung. Readers see how far you went; the app never nags.

### 2.2 Capture (mobile-first)

- The in-app camera produces a C2PA manifest signed by the **enrolled
  device key** via `/agent/sign`, countersigned by the identity key at
  publish. The chip says "signed by the reporter's enrolled device", not
  "hardware-attested"; when a phone with a hardware-backed C2PA pipeline
  is used, the chip says that instead. Honest labels are the product.
- Metadata is stripped on device before anything leaves; the manifest
  carries only what the reporter chooses to assert (time, place are
  opt-in claims, each individually signed).
- Import on desktop verifies an existing manifest and shows the chain it
  would light.

### 2.3 Inbox and source channels (desktop primary, mobile triage)

- Everything arrives sealed to the identity KEM key (ADR-0009), decrypts
  on any enrolled device, and lives only in the local history scope.
- Per-channel: read, reply (continuation channel), **burn** (purge local
  scope, revoke channel key, publish nothing), export a sealed archive.
- **PANIC** (contract: `DESIGN_CONTRACT_VERIFICATION.md` §Panic button):
  one gesture, confirmed once, that revokes every device enrolment, burns
  every channel, wipes local key material, and publishes a signed
  `Revocation`. Recovery restores the identity, not the channels.
- Mobile shows subject lines and sender continuity only; full triage on
  desktop by default (owner-configurable).

### 2.4 Writing, citing, pre-flight (desktop primary)

- Daylight is not a CMS. The desk is a pre-flight surface: paste or import
  a draft (Markdown, Docs add-in, Notion), attach media, annotate claims,
  attach citations to claims, pick named vs anonymous sources.
- The chain rule renders **live** as the draft changes, with a one-line
  note per unlit link saying what would light it ("attach the primary
  document for claim 3"; "this photo has no manifest"). This is the only
  place the app tells a reporter what to do, and it only ever says how to
  prove more, never what to say.
- Publish = sign, store through `daylight-storage`, move the thread
  pointer, announce on gossip. Edits are new heads with an `EditBasis`;
  corrections and retractions are edits with a typed reason, and are
  what the track record counts.

### 2.5 Attest, endorse, respond

- Requests to endorse arrive as sealed DMs; approving on mobile is a
  one-screen review of the requester's public stack and a signature.
- Challenges to your work arrive the same way and appear on the article's
  evidence panel whether or not you respond. Respond = accept (auto-draft
  a correction edit) or dispute (with citations).
- Outlets get a console: newsroom key, member roster (enrolled reporter
  identities with their own keys, never shared keys), outlet endorsement
  issuance and revocation, the outlet bond if any, and the outlet's own
  track record page.
- Institutions (courts, agencies, universities) get the same console
  minus bylines: they publish primary sources under a domain-verified key
  so citations can point at a signed original instead of a URL.

### 2.6 The source app (`daylight-source`, mobile primary)

Calm by mandate; every rule in `DESIGN_CONTRACT_SOURCE_INTAKE.md` holds.
The order of transport work is the ADR-0009 recommendation:

1. **Dead-drop first.** The invite (QR / four-word bundle) carries a
   one-time write capability to a reporter-pre-funded Autonomi scratchpad.
   The source seals to the reporter's identity KEM key and writes straight
   to storage. No contact with the reporter's agent; no wallet; nothing
   on the phone afterwards. Offline: queued, sent on connectivity, then
   wiped.
2. **Durable DMs** over a throwaway embedded x0xd instance only for
   continuation channels the source chooses.
3. **A hiding transport** (Tor or a pluggable transport upstream) when the
   owner accepts it; until then the copy says exactly what is and is not
   hidden.

Plus: on-device metadata stripping, a duress wipe (second passcode empties
the app), no notifications, no badges, no history unless the source keeps
a channel.

## 3. The consumption side

Two jobs: **find** and **judge**. Daylight owes the reader the second one
and refuses to game the first.

### 3.1 Find

- Feed = following, chronological, plus RSS and topic subscriptions the
  reader adds. No ranking. No recommendations. Search is local over
  fetched publications.
- Text first. An article is readable on 2G from its publication record
  before any media arrives; media loads on demand with its verification
  state shown while it does.
- Offline by default: fetched publications, their records and the
  attestation graph slice they reference are cached locally through
  `daylight-storage` and verify without a network.
- Client-side filters, all transparent: minimum Score, required pillars,
  required attestation layers, "bonded only", propagated-trust floor,
  block-lists the reader imports or writes. Each filter shows its
  formula. A filtered-out article is hidden from *this reader*, never from
  the network.

### 3.2 Judge (the article surface)

Every article has one evidence panel and it is the same on every screen
size:

1. **The chain rule** (ADR-0006), tap any link for the facts behind it.
2. **Byline stack**: attestation chips, machine attestations labelled,
   bond chip if any, the identity's four words.
3. **Track record**: corrections, retractions, open and closed challenges,
   with links. Counts, not scores.
4. **History**: every edit as a diff, with its signed reason.
5. **Citations**: inline; each resolves to a signed primary source when
   one exists, to an archived hash when it doesn't, and says which.
6. **Challenges and responses** in the open.
7. **Coverage**: other publications citing the same primary sources
   (the citation graph, computed from public records; not a
   recommendation, a map).
8. **Tip** at the end, 0% fee, x402/USDC, external link on iOS
   (`APP_STORE_CONFLICTS.md`).

### 3.3 Verify anywhere

- A publication bundle (records + referenced hashes) exports as a single
  file; `daylight verify` and the web embed verify it with no daemon.
- `packages/embed` renders the chain rule and byline stack on any site.
- A browser extension (F-6) lights the chain rule on any URL that carries
  a Daylight reference, so the platform's guarantee follows the article
  off the platform.

### 3.4 Desktop vs mobile for readers

Same surface. Desktop gets a wider evidence panel beside the text; mobile
puts it under the byline and as a sheet. No feature is desktop-only on the
reader side.

## 4. Communication

- **Source ↔ reporter**: dead-drop, then durable sealed DMs (§2.6).
- **Reporter ↔ reporter / editorial**: x0x GSS groups (TreeKEM, sealed) for
  newsroom coordination; nothing in a group is ever a publication record.
- **Identity ↔ identity requests** (endorsement, challenge notice, issuer
  countersign): sealed DMs with `logical_id`, the record itself always
  ends up public on Autonomi.
- **Notices** (new publication, new attestation, new challenge, new
  revocation): gossip topics, content never on gossip, every notice a
  pointer to a signed record.

## 5. Roadmap to completion

F-0 is done. On 2026-09-05 the owner asked for the whole plan to be built;
first passes of F-1 through F-6 now exist in code (`ARCHITECTURE.md` §8
lists what remains per rung, §7 the seams). The ladder below keeps the exit
tests; each is a vertical slice a person can run.

| Phase | Ships | Exit test |
|---|---|---|
| **F-1 Real substrate** | Autonomi `ContentStore`/`PointerIndex` (desktop `ant-core`; iOS read path); directory on `self_keyed` KV; publication/attestation/revocation notices on gossip; device enrolment via `/agent/sign`; publication bundle export | publish on one machine, fetch + verify on another with no shared disk; bundle verifies with the CLI offline |
| **F-2 App shells** | `apps/daylight` desktop + iOS + Android; `packages/ui`; the chain rule; OS keystore; mobile daemon lifecycle (skill §mobile); reader feed + article surface (§3.2 items 1, 4, 5); `packages/embed` | reader opens a fetched article and sees the chain lit; reporter publishes from the app on all three targets |
| **F-3 Trust** | five attestation records + verifiers; transparency log; revocation; 3-of-5 recovery; PANIC; `Challenge`/`Response` records; track-record facts; EigenTrust pass (public, deterministic); endorsement requests over DMs; outlet console | all five layers verifiable on a byline; recovery drill passes; two clients compute identical propagated trust from the same records; a challenge and response render on the article |
| **F-4 Capture + sources** | `c2pa-rs` verifier; in-app signed capture on mobile; on-device metadata stripping; `apps/daylight-source` with dead-drop transport and offline queue; continuation channels over throwaway instances; burn; duress wipe | a source in airplane mode queues a submission that lands via dead-drop, leaving nothing on the phone; capture pillar lights for an in-app photo |
| **F-5 Reader surface + economics** | RSS/topic subscriptions; client-side filters with formulas; citation graph; tipping via x402 at 0%; Docs/Notion add-ins; claim annotations replace the word-count proxy (S-4); institution publishing | P1 acceptance bar met; a court filing published by an institution is cited by a signed primary-source link |
| **F-6 Accountability** | `daylight-accountability` crate: bond, challenge, proof, slash records; the five predicates with reproducible proofs; `MemoryEscrow`; `AutonomiTdlEscrow` behind the trait, wired when TDL exposes stake/slash-on-proof (owner: wait for TDL); bond chips (dark until then); third-party bonding in records (UI gated); browser extension | an equivocation proof filed from one client slashes a test bond on `MemoryEscrow`; a false proof is rejected; the chip and the proof page render from records alone; the TDL backend passes the same suite when it lands |
| **F-7 Hardening + hiding transport** | external audit of protocol + identity crates; hiding transport for `daylight-source` (owner decision); Daylight-operated bootstrap peers under the fiscal sponsor; reproducible builds; app-store submissions with pre-resolved conflicts | audit findings closed; the source app's transport copy matches a measured threat model; iOS + Android in stores, desktop notarised |

Rough order of magnitude, one strong engineer with agent help: F-1 and
F-2 are the long rungs (substrate and three shells); F-3 and F-6 are
protocol-heavy but small in code; F-4 is where calm-pass reviews gate the
pace; F-7 is calendar time waiting on auditors and stores.

## 6. What stays fixed

- The five pillars, their order, the chain rule, and the rule that the
  Score is computed from facts and never from trust or money.
- No token, no chain, no custody. Bonds are USDC in protocol escrow.
- No verdicts. Daylight ships predicates and displays records.
- No ranking. Filters are the reader's, transparent, client-side.
- Every byte of article data through `daylight-storage`; every signature
  `DST(context, JCS(record))`; every new record type a new context.
- Sources first: every transport claim in the source app is one the code
  enforces.

## 7. Risks this plan takes on

- **TDL timing.** The owner chose to wait for Autonomi's stake/slash
  primitive rather than ship an interim escrow on Base. If it slips, live
  bonds slip; everything else in F-6 (records, predicates, proofs) lands
  on schedule and is exercised against `MemoryEscrow`. Seam S-9.
- **Bonds and inequality.** A bond is a cost only the funded can pay.
  Mitigations: unbonded is never penalised, third-party bonding lets
  outlets and communities underwrite, and the Score never sees the bond.
- **Proof gaming.** A predicate bug is a theft primitive. The predicates
  are few, pure functions over records, fuzzed, and audited before any
  real bond exists (F-7 before F-6 goes live with real money).
- **Trust-graph capture.** Seeds decide a lot. Seeds are public and the
  reader can change them client-side; the default seed list is an owner
  decision recorded as an ADR.
- **Metadata exposure for sources** until the hiding transport lands
  (ADR-0009). Dead-drop-first removes fact-of-contact; IP to storage nodes
  remains and the copy says so.

## 8. Decisions the owner must make

Resolved 2026-09-05 (owner delegated the ADR decisions): ADR-0007 through
ADR-0013 are Accepted. Slashed funds: challenger reimbursed, remainder
burned until a fiscal sponsor is named. Third-party bonding UI: F-6, outlets
first. Trust seeds: derived from records, no allow-list (ADR-0013).
Transport order: dead-drop, then Tor; deniability decided with the hiding
transport from a written threat model.

Still open:

1. Score and trust constants (S-5), including the trust crate's per-layer
   choices listed in the spec's Appendix B.
2. The fiscal sponsor (which also unlocks the slashed-fund destination).
3. The NORTH_STAR sunrise sentences (write-protected; owner edits).
4. Calm-pass on the source app's copy (eight choices listed in its report).
