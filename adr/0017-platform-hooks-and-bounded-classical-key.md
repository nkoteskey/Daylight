# 0017. Platform hooks: a Mastodon bot and a Bluesky labeler whose classical key signs public labels only

- **Status:** Proposed
- **Acceptance:** Prospective. The owner answered Conflict 16 item 2 with "probably option two" (option (b)): a separate, clearly bounded labeler service. "Probably" is not a final answer, so this stays Proposed until the owner confirms. The code is built behind that boundary so nothing needs to change if it is accepted; if it is rejected, the labeler binary and the `bluesky` module are deleted and nothing else depends on them.
- **Date:** 2026-09-26
- **Deciders:** owner (pending)
- **Sources:** `docs/DAYLIGHT_NORTH_STAR.md` §A11 item 5; open owner question (Conflict 16 item 2); ADR-0016; `crates/daylight-hooks`

> Derives from [`NORTH_STAR.md`](../docs/northstar/NORTH_STAR.md). NORTH_STAR wins on conflict. Refines ADR-0016 decision 6 (distribution); consistent with ADR-0007 (agents attest, never score) and ADR-0012 (discourse records, not verdicts). Daylight's cryptography rule (pure PQC, no hybrid, no classical fallback, owner 2026-05-14) stands unchanged for everything Daylight signs.

## Context

The open verification toolkit (ADR-0016) runs on people's devices. Misleading media spreads on platforms where people never install an extension, so §A11 item 5 plans platform hooks:

- **Mastodon.** A bot account people mention on a post. It needs only the Mastodon REST API and an access token; no new cryptography.
- **Bluesky.** The native way to annotate posts is a *labeler*: a service that publishes signed labels which Bluesky clients show to anyone who subscribes to it. atproto requires labels to be signed with a classical key (secp256k1 or P-256). There is no PQC option.

Daylight's rule is no classical crypto. Conflict 16 item 2 offered three options: (a) no labeler, (b) a separate, clearly bounded labeler whose classical key signs only public labels while the underlying claims stay PQC-signed, (c) wait for PQC in atproto. The owner leaned to (b).

## Decision

1. **One crate, `daylight-hooks`, holds both hooks.** It runs the same engine as every other surface: `daylight_verify::Engine` with `daylight_c2pa::C2paAdapter` and, when registry shards exist, a `ClaimIndex`. It reports the four ADR-0016 verdicts, with Unknown refined into "Signed, signer unverified", "Provenance broken" and "No provenance". Detector hints never produce a label or a line of text. Nothing is called fake or true.

2. **The Mastodon bot** (`daylight-mastodon-bot`) answers mentions with one short line per attachment.
   - It downloads the fullest copy the server holds (the origin's `remote_url`, else `url`; never the preview).
   - Mastodon re-encodes uploads and drops their metadata. When nothing is found, the reply says so: no provenance found, most platforms remove it on upload, which means unknown.
   - Replies are never more public than the mention and never `public`. They never quote, attach or link the media.
   - The bot keeps no database and no log of who asked about what. It remembers only its paging cursor, in memory.

3. **The Bluesky labeler** (`daylight-bsky-labeler`) is option (b).
   - **The rule:** its classical secp256k1 key signs **only public atproto labels**. It lives only in `daylight-hooks`, is loaded only by the labeler binary, and never signs, wraps, derives or is derived from anything Daylight: no identity, record, claim, article, bundle, or anything stored through `daylight-storage` or sent over x0x.
   - **Enforced in code.** `LabelerKey` has no general-purpose signing method; it signs a `Label` and nothing else. `daylight-hooks` depends on no identity, publishing, storage or mesh crate and not on `saorsa-pqc`. `crates/daylight-hooks/tests/boundary.rs` fails the test run if that changes, or if any other crate starts depending on `k256`, `p256`, `ecdsa`, `ed25519-dalek` or `secp256k1`.
   - **The evidence stays PQC or C2PA.** A label is a public pointer: "Daylight's open verifier found X in this post's media". The evidence behind it is the C2PA signature in the media or PQC-signed claims in the registry (ADR-0016 decision 5), which anyone can re-check with the same engine. Forging or compromising the labeler key can mislabel posts in Bluesky clients; it cannot forge any Daylight record.
   - **Labels:** `daylight-verified-origin`, `daylight-declared-ai`, `daylight-mixed`, `daylight-signature-unverified`, `daylight-provenance-broken`. No label for plain "no provenance" or declared artwork: unknown is not an accusation. Every value is `severity: inform`, `blurs: none`; nothing is hidden. Withdrawn values are negated, never deleted.
   - **Format:** labels are DAG-CBOR encoded without `sig`, hashed with SHA-256, and signed ECDSA low-S compact (64 bytes), per the atproto label spec. Served over `com.atproto.label.queryLabels` and `com.atproto.label.subscribeLabels`.
   - **Input:** the operator submits post URIs to a loopback-only endpoint; the labeler reads the original blobs from the author's PDS (`com.atproto.sync.getBlob`). There is no public endpoint that triggers a check.

## Consequences

### Positive
- Evidence reaches Mastodon and Bluesky readers without an install, and without Daylight hosting, moderating or removing anything.
- Every surface says the same thing about the same file, because every surface runs the same engine.
- The classical key has a blast radius of one: mislabeled public labels, which Daylight can negate and readers can re-check.

### Negative
- **A classical key now exists in the Daylight codebase.** The boundary is enforced by a test and by review, not by the type system across crates. A careless dependency change could weaken it; the boundary test catches the obvious ones.
- A compromised labeler key lets an attacker publish labels under Daylight's name until the DID document's `#atproto_label` key is rotated. Labels are also subject to Bluesky's label infrastructure and moderation policies, which Daylight does not control.
- Both platforms strip provenance on upload, so until the claims registry ships (S-37, S-49) most answers will be "no provenance found". The bot and labeler are honest about that, but their usefulness is limited until then.
- The Mastodon bot and the labeler are operated services. Someone has to run them, and whoever runs them sees which posts were submitted, even though the software keeps no record.
- Neither hook has run against a live Mastodon instance or a Bluesky relay yet (S-45). The label log is memory-only (S-46); user report intake (`createReport`) is not built (S-48).

### Neutral
- If atproto adds a PQC signature scheme (option (c)), the labeler switches keys and this ADR is superseded; the label values and service shape stay.
