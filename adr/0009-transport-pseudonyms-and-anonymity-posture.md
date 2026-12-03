# 0009. Publishing identities are separate from mesh identities; anonymity posture

- **Status:** Accepted — owner delegated the decision 2026-09-05 ("go with what you feel fulfills the cause best"); accepted as recorded here
- **Acceptance:** Prospective
- **Date:** 2026-09-04
- **Deciders:** owner
- **Sources:** owner question 2026-09-04 ("do we use saorsa PQC or what's already native in x0x … privacy and security and even anonymity are important … journalists and whistleblowers"); x0x 0.41.1 `docs/api-reference.md` (§Identity: `/agent/sign` is the only arbitrary-bytes signing route and uses the agent key; `/owner/*` only signs certificates, enrollments and invites), ADR-0018, ADR-0021 (DM origin-machine attestation), ADR-0035, ADR-0051, the `observed_prefix` option; `docs/DESIGN_CONTRACT_SOURCE_INTAKE.md`; ADR-0002

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict.

## Context

x0x ships post-quantum identity natively: an ML-DSA-65 agent key per
daemon install, a machine key, an optional owner `user.key`, ML-KEM-768
sealed direct messages, and `/agent/sign` + `/agent/verify`. The question
is whether Daylight should simply *be* that identity, or hold its own
keys through `saorsa-pqc` as ADR-0002 decided.

Three facts from the pinned x0x decide it:

1. **Only the agent key signs arbitrary bytes.** `/agent/sign` uses the
   per-install agent key. The owner key signs only x0x's own certificates,
   device enrollments and invites; there is no route to sign a Daylight
   publication with it. An agent key cannot rotate while keeping its id
   and has no recovery.
2. **The agent id is a network identity.** Identity announcements carry
   the agent id, machine id and reachable addresses so peers can dial it;
   gossip frames carry the sender agent id; DM events carry the sender's
   machine id. Presence and friend-of-friend walks make agents
   discoverable by design. That is correct for a mesh and wrong for a
   byline.
3. **x0x is not an anonymity network, though it does relay.** Three
   mechanisms carry traffic through other machines, all designed for
   reachability behind NAT (x0x ADR-0020, ADR-0050, ADR-0051, ADR-0035):

   | Path | What the far end sees | What the intermediaries see | Sender identity |
   |---|---|---|---|
   | Direct QUIC | the sender's IP | — | authenticated at the transport (agent + machine) |
   | ant-quic MASQUE transport relay (always-on fallback for symmetric NAT) | the relay's IP | the sender's IP and the destination; ciphertext only | authenticated at the transport |
   | Gossip-inbox DM (the default DM path since 0.38) | the last gossip hop's IP, not the sender's | every forwarding peer sees the recipient's inbox topic and the envelope's cleartext `sender_agent_id`, `sender_machine_id`, machine attestation and timestamp; the body is ML-KEM-768 sealed | in the clear in the envelope, signed |
   | Application peer relay (ADR-0051) | the relay's IP | a signed routing header naming source and destination agents; inner envelope opaque; one hop; off by default | in the clear in the header |

   So a relay never reads a message body, and the recipient of a
   gossip-carried DM does not learn the sender's IP. But no path hides the
   sender's IP from its first-hop peers (for a phone behind NAT those are
   very often the ~6 operator-run bootstrap/coordinator nodes, ADR-0035),
   no path hides *which agent wrote to which agent when* from the peers
   that forward it, and there is no mixing, padding or cover traffic. The
   "Tor" references in ADR-0035 concern how relays earn seniority, not
   anonymity.

## Decision Drivers

- A reporter's public identity must survive device loss, rotate on
  compromise, and recover through people, not a daemon.
- A publication must be verifiable offline, years later, from its bytes.
- A source must be able to submit without creating a durable identity,
  and without their publishing-side identity being linkable to a network
  endpoint.
- A reader needs no identity at all.
- No bespoke cryptography, and no second copy of what x0x already does well
  (transport, sealed delivery, groups).

## Considered Options

1. **x0x agent identity is the Daylight identity.** Publications signed
   via `/agent/sign`.
2. **x0x owner identity is the Daylight identity.** Not possible today
   for publication signing (fact 1); revisit when upstream exposes it.
3. **Two layers, both post-quantum, both from Saorsa code.** The
   *publishing identity* (ML-DSA-65 + ML-KEM-768 via `saorsa-pqc`, sealed in
   Daylight's keystore, ADR-0002) is what a person publishes, attests and
   is verified as. The *mesh identity* (x0xd agent key) is a transport
   pseudonym: it carries traffic, countersigns as an enrolled device, and
   can be discarded by discarding its instance directory. The two are
   bound only by an explicit, signed, revocable `DeviceEnrollment`.

## Decision

**Chosen: Option 3.** This is not "extra control" for its own sake. It is
the minimum that gives each participant the property they need:

| Participant | Publishing identity | Mesh identity |
|---|---|---|
| Reporter, outlet, institution | long-lived key; rotation chain; 3-of-5 recovery; PANIC | one enrolled device agent per install; replaceable |
| Source | ephemeral, in memory only (`MemoryWrappingKey`); never announced; discarded unless the source chooses a continuation channel | a throwaway embedded instance per channel, wiped after |
| Reader | none | none required for reading; verification is offline |

Everything a source sends is sealed to the reporter's *identity* KEM key
before it leaves the device, then carried as an x0x DM sealed again to the
reporter's *device* KEM key. Daemons, relays and the recipient's history
store hold only ciphertext; the reporter decrypts on any enrolled device;
"burn" is a purge of the local history scope plus revocation of the
channel key.

Because the source's mesh identity is a throwaway agent, the cleartext DM
metadata reduces to "a never-before-seen agent wrote to reporter R's inbox
at time T". That is still the fact of contact plus timing, visible to
forwarding peers, and the throwaway agent's IP is visible to its first
hop. Those two residues are what the hiding-transport work must remove.

The same primitives (saorsa-pqc's ML-DSA-65 / ML-KEM-768) are what x0xd
uses internally, and both layers sign under one DST layout (ADR-0004), so
this adds no algorithm, no format, and no verifier. It adds one secret in
the app's sealed keystore, which ADR-0002 already records as the cost.

## Consequences

### Positive

- A byline never resolves to an IP-bearing network identity.
- Losing a phone loses a device, not a name; compromise is a rotation
  event with a public chain, not the end of a career.
- Sources have no account to be subpoenaed for and nothing on their device
  to be found.

### Negative

- **Network-layer anonymity is not delivered by this decision.** A
  source's throwaway agent still talks QUIC to first-hop peers that see
  its IP, and the fact-of-contact metadata rides in the clear on every
  forwarding peer. Product copy must say so
  (`DESIGN_CONTRACT_SOURCE_INTAKE.md`, "What the network does and does not
  hide"); the prototype's "3 hops, no exit logging" line is withdrawn.
- Metadata protection therefore depends on a roadmap item this ADR only
  names: a hiding transport for the source app. Candidates: (a) route the
  throwaway daemon through Tor (x0x's QUIC needs UDP; a pluggable
  transport or a TCP fallback would be an upstream ask); (b) a set of
  Daylight-operated relay/bootstrap peers under the fiscal sponsor so the
  first hop is not a third party's VPS; (c) **pre-funded Autonomi
  dead-drops**: the reporter creates and pays for a pool of owner-keyed
  scratchpads in advance, and a one-time write capability travels in the
  source's invite (QR / four-word bundle); the source writes a sealed blob
  straight to Autonomi and never contacts the reporter's agent at all; the
  reporter polls. (c) removes the fact-of-contact metadata entirely and
  removes any need for the source to hold a wallet (a paid upload would be
  a linkability vector), leaving only the source's IP as seen by Autonomi
  storage nodes, which (a) then addresses. **Decided 2026-09-05: order is
  (c), then (a).** (c) is built (`daylight-intake`, `daylight-source-core`);
  (a) is F-7 work and needs an upstream pluggable transport or TCP fallback.
- **Deniability is unresolved.** A dedicated source app on a phone is
  itself evidence. The alternative, a "send something to a reporter" flow
  inside the reader app so the install reads as ordinary reading, trades
  the source app's isolation (ADR-0008) for cover. Decide with (a), from a
  written threat model, not before.
- Two keys per participant to explain and to custody.

### Neutral

- Reader anonymity comes for free: Autonomi reads and offline verification
  need no identity and no daemon.
- Publisher pseudonymity is by construction: a Daylight identity is a key,
  and every attestation layer that ties it to a real-world name is opt-in.
- When x0x exposes owner-key signing, rotation and recovery, ADR-0002's
  identity key can be bound to (or become) the x0x owner key without
  changing a record format.

## Validation

- `daylight-identity` never writes a `kind: Source` identity to disk unless
  a continuation channel is chosen (F-4 test).
- `daylight-x0x` can create and wipe a throwaway instance directory; the
  agent id changes (`tests/embedded.rs` extension in F-4).
- The source-intake copy contains no routing claim the code cannot enforce.
