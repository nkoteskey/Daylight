# Daylight Records v1 — open specification

> Derives from [`../northstar/NORTH_STAR.md`](../northstar/NORTH_STAR.md);
> the North Star wins on conflict. Binding decisions it restates:
> [ADR-0002](../../adr/0002-identity-key-owns-devices.md) (identity key owns
> devices), [ADR-0004](../../adr/0004-canonical-json-and-shared-signing-dst.md)
> (canonical JSON + shared DST), [ADR-0005](../../adr/0005-content-store-seam.md)
> (content refs), [ADR-0006](../../adr/0006-score-visualization-redesign.md)
> (five-pillar contract), [ADR-0007](../../adr/0007-agents-attest-never-score.md),
> [ADR-0009](../../adr/0009-transport-pseudonyms-and-anonymity-posture.md),
> [ADR-0010](../../adr/0010-accountability-bonds-slash-only-on-proof.md).
> The normative source of truth for shapes is the code in
> `crates/daylight-protocol`; where this document and that crate disagree,
> the crate is right and this document has a bug (§10.3).

**Status:** DRAFT v1, 2026-09-05. Written against workspace commit `8dedf03`
(protocol shapes as of `55dbccf`) plus the then-uncommitted crates
`daylight-publish::{bundle, discourse, index, signed}`, `daylight-intake`,
`daylight-trust`, `daylight-accountability` and `daylight-x0x::{enroll,
directory}` as they stood that day. Sections
marked **reference convention** describe what the reference implementation
does beyond the protocol; sections marked **not yet implemented** describe
decided shapes with no code.

## 1. Status and intent

1. **Purpose.** Everything a Daylight participant signs is a *record*. This
   document is enough for a third party with no access to the Daylight
   repository to (a) parse any record, (b) verify every signature and hash
   in it, (c) walk its references, and (d) recompute the Daylight Score. If
   Daylight the organisation disappears, every record still verifies
   (`PRODUCT_PLAN.md` §6).
2. **No verdicts.** A conforming verifier reports *facts* — "signature
   verifies", "3 of 4 references resolved", "manifest present, unverified".
   It never emits "true", "false", "trustworthy", "credible" or a ranking.
   The Score counts verified links in a chain; it does not judge the story.
3. **Fail closed.** Every check here is a rejection when it cannot be
   completed. "Unknown" is never "pass". Where a fact is optional (a URL
   citation the verifier could not fetch) the report says *unchecked*,
   which is distinct from *failed*.
4. **Two audiences.** Producers (publishing tools, the reference apps) and
   verifiers (readers, embeds, archives, other implementations). Producer
   rules say what MUST be emitted; verifier rules say what to check on what
   was received.
5. **Words.** MUST / SHOULD / MAY as in RFC 2119. "Reference implementation"
   means the Rust crates under `crates/` at the commit above.

## 2. Encoding

### 2.1 Canonical JSON (RFC 8785, restricted)

Every signature and every content hash is computed over the **canonical
JSON** of a value: RFC 8785 (JSON Canonicalization Scheme) with one
restriction — **numbers are integers only**.

| Rule | Normative statement |
|---|---|
| Whitespace | None outside strings. |
| Member order | Object members sorted by the **UTF-16 code unit sequence** of the member name, ascending, code unit by code unit (RFC 8785 §3.2.3). Not UTF-8 byte order, not code point order: a supplementary-plane character (surrogate pair `D8xx DCxx`) sorts *before* any BMP character in `U+E000..U+FFFF`. |
| Duplicate keys | Producers MUST NOT emit them. The reference parser (`serde_json`) keeps the **last** occurrence; a verifier MAY reject instead. A duplicate can never appear in canonical output. |
| Numbers | Integers only, `\|n\| ≤ 2^53` (`9007199254740992` inclusive). Shortest decimal, optional leading `-`, no `+`, no leading zeros, no fraction, no exponent. A parsed float with zero fractional part in range (`1.0`, `1e2`) is emitted as the integer (`1`, `100`). Any other number (`1.5`, `2^53 + 1`) is a canonicalization **error**: the value is not a Daylight record. |
| Strings | UTF-8. Escapes exactly `\b \t \n \f \r \" \\`; every other code point below U+0020 as `\u00xx` with **lowercase** hex; everything else verbatim, including `/`, U+007F, U+2028/2029 and all non-ASCII. |
| Literals | `true`, `false`, `null`. |
| Arrays | Element order preserved. |
| Output | UTF-8 bytes. No BOM, no trailing newline. |

Reference: `crates/daylight-protocol/src/canonical.rs` (`to_canonical_bytes`,
`canonicalize_value`, `MAX_SAFE_INTEGER`).

Worked examples (input → canonical bytes):

```
{"z": 1, "a": {"y": [1, 2, {"b": null, "a": true}], "x": "s"}}
→ {"a":{"x":"s","y":[1,2,{"a":true,"b":null}]},"z":1}

{"！": 1, "😀": 2, "a": 3}
→ {"a":3,"😀":2,"！":1}          (U+1F600 sorts before U+FF01 in UTF-16)

{"s": "\b\t\n\f\r\"\\/é€😀"}
→ {"s":"\b\t\n\f\r\"\\/é€😀"}   (only the seven short escapes; '/' verbatim)

{"n": 1.0}   → {"n":1}
{"n": 1e2}   → {"n":100}
{"n": 1.5}   → ERROR (non-integer)
{"n": 9007199254740993} → ERROR (unsafe integer)
```

### 2.2 Content hashes

A **content hash** is the 32-byte BLAKE3 digest (default parameters; no
key, no derivation context) of a byte string, written as **64 lowercase hex
characters**. Reference: `crates/daylight-protocol/src/hash.rs`.

- Hash of a *record*: `BLAKE3(canonical(SignedRecord))` — the whole signed
  envelope, record **and** signature (§4.6).
- Hash of a *blob* (media, manifest, archived page): `BLAKE3(raw bytes)`.
- Producers MUST emit lowercase. The reference parser accepts either case
  when decoding, but a hash string inside a signed record is part of the
  signed bytes — never normalise it.

Test vectors (`BLAKE3` of the ASCII bytes shown):

| Input | BLAKE3 (hex) |
|---|---|
| `""` (empty) | `af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262` |
| `daylight` | `6669232f4d9335d34a306c60f76d5452f122e0330c25d20710a4088577e06538` |
| `{"a":1,"b":[true,null]}` | `1fb9c58b4f400e362936d1c5be0ee7b2369bcd03f9c923bc2b8c716517716e00` |
| `{"v":1}` | `a122c9c1c4a049739faab492b1836cad8d709d1215698427ba3592174b01743f` |

### 2.3 Scalar conventions

| Name | JSON | Rule |
|---|---|---|
| `ContentHash` | string | 64 lowercase hex (§2.2). |
| `IdentityId` | string | 64 lowercase hex; derivation §3.1. |
| `AgentId` | string | An x0xd device agent id: 64 lowercase hex, `SHA-256("AUTONOMI_PEER_ID_V2:" ‖ agent ML-DSA-65 public key)` (ant-quic / x0xd convention, reproduced by `daylight_x0x::enroll::agent_id_for_public_key`). Never an `IdentityId`: different namespace, same shape. |
| `AutonomiAddress` | string | Opaque backend locator (hex by convention). Verifiers MUST NOT assume `address == hash(bytes)`; on Autonomi it is the XorName of the data map. |
| `ContentRef` | object | `{"hash": ContentHash, "address"?: AutonomiAddress}`. `address` absent while a record is only local. Integrity is checked against `hash` only (§6.1). |
| `UnixMillis` | integer | Milliseconds since 1970-01-01T00:00:00Z, `0 ≤ n ≤ 2^53`. Always self-asserted by the signer; a claim. |
| `LanguageTag` | string | BCP-47 (`en`, `hi-IN`). Not validated by the reference. |
| base64 | string | RFC 4648 §4 standard alphabet, **padded**. The reference decoder is strict: missing padding, non-canonical trailing bits and the URL-safe alphabet are rejected. (One exception, the QR form of an invite, is base64url without padding — §5.17.) |
| basis points | integer | `0..=10000`. |
| minor units | integer | Money is an integer count of the asset's minor unit (USDC: 6 decimals). No fractional numbers exist anywhere in a record. |
| `v` | integer | Record version; `1` for every type today (§5.1). |

### 2.4 Enumerations on the wire

- **Unit enums** (`EditReason`, `MediaRole`, `CitationKind`, `IdentityKind`,
  `DeviceRole`, `RevocationTarget`, `Outcome`, `Pillar`) are `snake_case`
  **strings**: `"correction"`, `"direct_primary"`, `"credential_issuer"`.
  `Outcome` values `"true"` / `"false"` are *strings*, not JSON booleans.
- **Data-carrying enums** are **internally tagged objects**: one member
  names the variant (`snake_case`) and the variant's fields are siblings of
  the tag. The tag member name is fixed per enum:

| Enum | Tag | Variants |
|---|---|---|
| `PublicationKind` | `type` | `article`, `primary_source` |
| `ArticleBody` | `format` | `markdown` |
| `CitationTarget` | `type` | `publication`, `asset`, `url` |
| `AttestationClaim` | `layer` | `domain_verified`, `cross_platform_link`, `press_credential`, `outlet_endorsement`, `peer_endorsement` |
| `Disposition` | `kind` | `accepted`, `disputed`, `acknowledged` |
| `ResolutionSource` | `type` | `url`, `institution`, `described` |
| `Offense` | `kind` | `equivocation`, `provenance_forgery`, `sybil_self_endorsement`, `revoked_key_use`, `issuer_fraud` |
| `ForgedItem` | `type` | `manifest`, `content_ref`, `attestation` |

A variant with no fields is still an object: `{"kind":"acknowledged"}`,
`{"type":"article"}`.

### 2.5 Optional members

A member marked *opt* in §5 is **omitted** when absent, never `null`.
Producers MUST omit. Verifiers verify the JSON as received (§4.5), so a
record carrying `"summary":null` verifies if that is what was signed; the
reference parser accepts `null` for any optional member. Lists marked
*omit-if-empty* are omitted when empty; lists not so marked are always
present, possibly `[]`.

## 3. Identities

An identity is an ML-DSA-65 signing key (FIPS 204) plus an ML-KEM-768
encapsulation key (FIPS 203), both from `saorsa-pqc 0.5.1`. Pure
post-quantum; no hybrid, no classical fallback. Reference:
`crates/daylight-identity/src/{id,keys}.rs`.

| Key material | Bytes | Wire form |
|---|---|---|
| ML-DSA-65 public key | 1952 | base64 |
| ML-DSA-65 signature | 3309 | base64 |
| ML-KEM-768 public key | 1184 | base64 |
| ML-KEM-768 ciphertext | 1088 | base64 (intake, §5.15) |

### 3.1 Identity id

```
identity_id = BLAKE3.derive_key(context = "daylight.identity-id.v1",
                                key_material = ml_dsa_65_public_key_bytes)
```

`derive_key` is BLAKE3's key-derivation mode: the context string is hashed
in `DERIVE_KEY_CONTEXT` mode to a 32-byte context key, then the key
material is hashed in `DERIVE_KEY_MATERIAL` mode under that key; output 32
bytes. Input is the raw 1952 public-key bytes, **not** the base64 text.
The id commits to the signing key only; the KEM key is bound by the signed
identity document. Shown as 64 lowercase hex. Reference: `identity_id_for`,
`IDENTITY_ID_DOMAIN`.

Test vectors (synthetic key bytes, *not* valid ML-DSA keys; the derivation
does not care):

| public key bytes | identity id |
|---|---|
| `0x01` × 1952 | `142269de862f97f2be8747e53862d34d4e4f835cbeaab54d40afc8dcd7909123` |
| `0x07` × 1952 | `b33a43f99d037d66917524f389a6bd0db8a4a2c0d284e225005df2e903dbb226` |

Plain `BLAKE3(0x07 × 1952)` is
`0d98b2b929c431160791de9dcd3a8d5a84183bba53758d16879795eff8af5f1e`: an
implementation that forgets the derivation context produces the wrong id.

### 3.2 Fingerprint (display only)

The first 16 hex characters of the id in four groups of four, joined by
`" · "` (U+0020 U+00B7 U+0020): `1422 · 69de · 862f · 97f2` for the first
vector. 64 bits, for human comparison, never for lookup. Reference:
`IdentityId::fingerprint`.

### 3.3 Four-word address (display and search only)

Encoder: crate `four-word-networking` **2.7.0**,
`IdentityEncoder::encode_agent` over the 32 id bytes, words joined with `-`:

1. Take the **first 6 bytes** (48 bits) of the id as a big-endian integer.
2. Split into four 12-bit indices, most significant first.
3. Map each index to the crate's fixed 4096-word dictionary (`dictionary4k`).
4. Join the four lowercase words with `-`.

Vectors: `1422…9123` → `baku-carol-sustain-genre`; `b33a…b226` →
`proceed-output-whatever-situate`; `0x4f × 32` →
`enormous-vincent-enormous-vincent` (indices `0x4f4, 0xf4f, 0x4f4, 0xf4f`).

The address is a **48-bit prefix**, not a name for the key: many ids share
one address and it cannot be inverted without a directory. Records carry
the full `IdentityId`; implementations MUST NOT use a four-word address as
an identifier. x0xd agent ids use the same encoder, so an agent and an
identity are *spoken* alike but never collide (§3.1 namespace).

### 3.4 Identity kinds

| `kind` | Who | Notes |
|---|---|---|
| `reporter` | A reporter or editor. | Issues `peer_endorsement`. |
| `outlet` | A publication or newsroom. | Issues `outlet_endorsement`. |
| `credential_issuer` | A press organisation. | Issues `press_credential`. |
| `institution` | A primary-source publisher (court, legislature, agency, NGO). | Publishes `kind: primary_source` (§5.2). |
| `source` | Ephemeral identity created for one intake channel. | In memory only; never in a directory (ADR-0009). Cannot file challenges. |
| `reader` | A reader identity, used only to sign tips. | |

ADR-0007 (proposed) adds an `agent` kind for machine attestors. It is **not
in v1**; an unknown kind string MUST be rejected (the reference parser
does).

### 3.5 Rotation — `KeyRotation`, `daylight.key-rotation.v1`

A rotation is two documents plus one proof. The successor
`IdentityDocument` (new key, `previous` = ref of the old document) is
self-certified by the **new** key; that alone would let anyone claim to
succeed a well-known identity. The chain is authentic only where each link
also has a `KeyRotation` (§5.16) signed by the **retiring** key. Verification
in §6.3. Two rotations from one `from` to different `to`s is equivocation
material (§6.9).

### 3.6 Recovery kit — reference convention, not protocol

`daylight-identity::recovery` (seam S-7) recovers a *lost* identity; it
produces no record and changes no key. For interoperability of guardians'
files only:

- A random 32-byte recovery key seals the identity's key material with
  ChaCha20-Poly1305 in the keystore envelope `SealedBlob {v: 1, aead:
  "chacha20poly1305", nonce: base64 (12 bytes), ciphertext: base64}` with
  AAD = `"daylight.recovery.v1:" ‖ identity id (32 raw bytes)`.
- `kit_id = BLAKE3(serde_json::to_vec(SealedBlob))` — the compact
  **non-canonical** serde serialisation in struct order (`v, aead, nonce,
  ciphertext`). It is a label for matching shares to a blob, not a content
  hash of a record.
- The key is split with Shamir's scheme over GF(256) (`sharks` crate) into
  `total` shares (`2 ≤ threshold ≤ total ≤ 32`; default 3-of-5). Share
  bytes = one index byte ‖ 32 field elements, base64.
- `RecoveryBlob {v, kit_id, identity, threshold, total, created_at,
  sealed}`; `RecoveryShare {v, kit_id, identity, index (1-based),
  threshold, share}`. Recovery re-verifies the unsealed document against
  the keys and the blob's `identity`; mismatch fails closed.
- Compromise is handled by rotation (§3.5) and a `Revocation`, then a fresh
  kit.

## 4. Signatures

### 4.1 Signing input (the DST)

Every signature — identity key or x0xd device key — is over the same byte
layout, x0x's external-agent-sign DST (x0x ADR-0054; pinned `x0x 0.41.1`,
`src/api/agent_signing.rs`):

```
signing_input = 0xF0
             ‖ "x0x.external-agent-sign.v1"        (26 ASCII bytes)
             ‖ len(context) as u32, big-endian      (4 bytes)
             ‖ context                              (ASCII, [a-z0-9._-]{1,64})
             ‖ payload                              (canonical JSON of the record)
```

`payload` is `canonical(record)` — the **record only**, not the signed
envelope — for every record type. (The device countersignature, §5.14, is
the one signature whose payload is the canonical bytes of a whole
`SignedRecord`, because it attests to a record somebody else signed.)
Reference: `SigningContext::signing_input`; `DST_NAMESPACE_TAG`, `DST_MAGIC`.

Hex dump for `context = "daylight.publication.v1"`, `payload = {"v":1}`
(61 bytes):

```
f0                                              namespace tag
78 30 78 2e 65 78 74 65 72 6e 61 6c 2d 61 67   "x0x.external-agent-sign.v1"
65 6e 74 2d 73 69 67 6e 2e 76 31
00 00 00 17                                     len(context) = 23
64 61 79 6c 69 67 68 74 2e 70 75 62 6c 69 63   "daylight.publication.v1"
61 74 69 6f 6e 2e 76 31
7b 22 76 22 3a 31 7d                            {"v":1}
```

Concatenated:
`f07830782e65787465726e616c2d6167656e742d7369676e2e7631000000176461796c696768742e7075626c69636174696f6e2e76317b2276223a317d`

The `0xF0` prologue is disjoint from every internal x0x signing input (no
Daylight record can be replayed as an x0x message); the length-prefixed
context makes `("daylight.a", "x")` and `("daylight.ax", "")` distinct.

### 4.2 Signature algorithm

ML-DSA-65 (FIPS 204), **pure** mode (not HashML-DSA), **empty context
string** (`ctx = ""`), as `saorsa-pqc 0.5.1` implements it
(`MlDsa65::sign` → fips204 `try_sign_with_rng(rng, message, b"")`). Signing
is hedged (randomised); only verification is reproducible. The message is
the full `signing_input` of §4.1.

### 4.3 `Signature` object

```json
{
  "scheme":     "daylight.sig.v1.ml-dsa-65",
  "context":    "daylight.publication.v1",
  "public_key": "<base64, 1952 bytes>",
  "signature":  "<base64, 3309 bytes>"
}
```

| Member | Rule |
|---|---|
| `scheme` | MUST equal `daylight.sig.v1.ml-dsa-65`; anything else → reject. |
| `context` | MUST equal the context the verifier expects for this record type (§4.7); else → reject (cross-type replay). |
| `public_key` | Signer's ML-DSA-65 public key, exactly 1952 bytes. Travels with the signature so records verify with no directory, years later. |
| `signature` | Detached signature, exactly 3309 bytes. |

x0xd's `POST /agent/sign` returns `public_key_b64` / `signature_b64` and its
own scheme (`x0x.agent-sign.v2.ml-dsa-65`); the reference client re-wraps
them into this object with the Daylight scheme (`Client::device_sign`). The
bytes verify identically because the DST is shared.

### 4.4 `SignedRecord` object

```json
{ "record": { …the record… }, "signature": { …§4.3… } }
```

Exactly two members. This is what is stored, hashed, bundled and exchanged.

### 4.5 Verify the JSON as received

A verifier MUST compute the payload as `canonical(received["record"])` from
the parsed JSON **as received**, never by deserialising into a struct and
re-serialising: a newer producer may add members this verifier does not
know, and re-serialising would drop them. Keep the raw JSON beside the
parsed struct (`daylight_publish::Fetched.raw`). Unknown members are
ignored for interpretation but are part of the signed bytes. Reference:
`verify_signed_json` in `crates/daylight-identity/src/sign.rs`.

### 4.6 Content hash of a signed record

```
content_hash(SignedRecord) = BLAKE3( canonical(SignedRecord) )
```

Producers MUST store the canonical bytes of the `SignedRecord`, so that
`BLAKE3(stored bytes)` equals this value; `fetch_verified` (§6.1) hashes the
bytes *as fetched*. Reference: `SignedRecord::content_hash`,
`daylight_publish::signed::parse_any`.

### 4.7 Signing contexts

One context per record type; `contexts::ALL` has **26** entries. A new type
means a new context; no two types ever share one. Grammar
`[a-z0-9._-]{1,64}` (x0xd's `/agent/sign` grammar).

| Context | Record | § |
|---|---|---|
| `daylight.publication.v1` | `Publication` | 5.2 |
| `daylight.identity-document.v1` | `IdentityDocument` | 5.3 |
| `daylight.device-enrollment.v1` | `DeviceEnrollment` | 5.4 |
| `daylight.attestation.v1` | `Attestation` | 5.5 |
| `daylight.revocation.v1` | `Revocation` | 5.6 |
| `daylight.device-countersign.v1` | device countersignature (a `Signature`, no record) | 5.14 |
| `daylight.challenge.v1` | `Challenge` | 5.7 |
| `daylight.response.v1` | `Response` | 5.8 |
| `daylight.forecast.v1` | `Forecast` | 5.9 |
| `daylight.forecast-resolution.v1` | `ForecastResolution` | 5.10 |
| `daylight.bond.v1` | `Bond` | 5.11 |
| `daylight.slash-proof.v1` | `SlashProof` | 5.12 |
| `daylight.intake-envelope.v1` | `IntakeEnvelope` | 5.15 |
| `daylight.intake-invite.v1` | `Invite` | 5.17 |
| `daylight.key-rotation.v1` | `KeyRotation` | 5.16 |
| `daylight.content-claim.v1` | `ContentClaim` | 5.18 |
| `daylight.asset-attestation.v1` | `AssetAttestation` | 5.19 |
| `daylight.witness-receipt.v1` | `WitnessReceipt` | 5.20 |
| `daylight.civic.bill-version.v1` | `BillVersionRecord` | 5.22 |
| `daylight.civic.breakdown.v1` | `Breakdown` | 5.22 |
| `daylight.civic.district-attestation.v1` | `DistrictAttestation` | 5.22 |
| `daylight.civic.stance.v1` | `Stance` | 5.22 |
| `daylight.civic.context-note.v1` | `ContextNote` | 5.22 |
| `daylight.civic.note-rating.v1` | `Rating` (context note) | 5.22 |
| `daylight.civic.measure-snapshot.v1` | `MeasureSnapshot` | 5.22 |
| `daylight.civic.measure-index.v1` | `MeasureIndex` | 5.22 |

### 4.8 Generic verification algorithm

`VERIFY_SIGNED(json, expected_context, expected_signer)`:

1. `json` is an object with members `record` and `signature`; else reject.
2. Parse `signature` as §4.3; malformed → reject.
3. `signature.scheme == "daylight.sig.v1.ml-dsa-65"`; else reject.
4. `signature.context == expected_context`; else reject.
5. `pk = base64_decode(signature.public_key)`, `len(pk) == 1952`; else reject.
6. Bind the signer (§5.13):
   - `Identity(id)`: `identity_id(pk) == id` (§3.1); else reject.
   - `DeviceKey(bytes)`: `pk == bytes`; else reject.
   - `Any`: skip — only for records whose binding is checked afterwards
     (identity documents, intake envelopes).
7. `sig = base64_decode(signature.signature)`, `len(sig) == 3309`; else reject.
8. `payload = canonical(json.record)`; canonicalization error → reject.
9. `ML-DSA-65.verify(pk, signing_input(context, payload), sig)`; false → reject.
10. Accept. The content hash is `BLAKE3(canonical(json))`.

Steps 3–6 come before any signature arithmetic; a verifier that does only
step 9 has checked mathematics, not provenance.

## 5. Records

### 5.1 Versioning

- Every top-level record carries `v`. All types are at `v = 1`.
- **Additive** changes (a new *opt* or *omit-if-empty* member) keep `v` and
  the context; older verifiers ignore the member and still verify (§4.5).
- A change to the **meaning** of an existing member bumps `v` **and** gets a
  new context (`….v2`). A verifier seeing a `v` it does not know MUST NOT
  interpret the record (it MAY report that the signature verifies under
  the declared context). The reference verifiers for attestations, bonds,
  proofs, invites and envelopes reject unknown `v` outright.
- A new record type gets a context and rows in §4.7, §5, §5.13 and §6 in
  the same change.

### 5.2 `Publication` — `daylight.publication.v1`

Signed by `author`. An article, or an edit of one. Edits never overwrite:
each version is a new record whose `edit.previous` names the version it
replaces.

| Member | Type | Opt. | Meaning |
|---|---|---|---|
| `v` | integer | | `1` |
| `author` | IdentityId | | The signer. MUST appear in `byline`. |
| `byline` | IdentityId[] | | Every credited identity; co-bylines explicit. Always present. |
| `title` | string | | Plain text; non-empty after trim (producer rule). |
| `summary` | string | opt | Standfirst / dek, plain text. |
| `body` | ArticleBody | | `{"format":"markdown","content":"…"}`. CommonMark is the only v1 format. Non-empty after trim (producer rule). |
| `media` | MediaItem[] | omit-if-empty | Attached media. |
| `citations` | Citation[] | omit-if-empty | Claims tied to sources. |
| `language` | LanguageTag | | Language of `body`. |
| `translation_of` | ContentRef | opt | Source-language publication. |
| `edit` | EditBasis | opt | Present on every version after the first. |
| `published_at` | UnixMillis | | Author-asserted. |
| `tip_split` | TipSplit | opt | `{"shares_bps":[…]}`, one share per `byline` entry in order, summing to 10000. Absent = equal split. The platform is never a recipient; there is no member for it. |
| `kind` | PublicationKind | opt | Omitted for `article`. `{"type":"primary_source","document_type":"…","official_reference"?:"…"}` for a primary source published by its issuing institution. |
| `authorship` | AuthorshipDeclaration | opt | The author's signed "no generated content" statement (ADR-0015). Optional on the wire so earlier records verify; the reference `publish` refuses to produce a record without it. |

| Object | Members |
|---|---|
| `EditBasis` | `previous`: ContentRef · `reason`: EditReason · `note`: string |
| `EditReason` | `correction` · `update` · `retraction` (withdrawn; record stays) · `rollback` · `style` |
| `MediaItem` | `content`: ContentRef · `mime`: string · `bytes`: integer (declared size; Capture weighs by it) · `c2pa_manifest`?: ContentRef · `role`: MediaRole · `caption`?: string · `reference`?: ReferencePair (`content` is then the derivative) · `apple_credential`?: CredentialSlot · `attestation`?: ContentRef (an `AssetAttestation`, §5.19) |
| `ReferencePair` | `reference`: ReferenceHalf · `transforms`?: Transform[] (omit-if-empty; in order, reference → derivative) |
| `ReferenceHalf` | tagged by `state`: `{"state":"published","content":ContentRef,"mime":string,"bytes":integer}` · `{"state":"withheld","reason":"source_safety","commitment":hex64}` · `{"state":"revealed","content":ContentRef,"mime":string,"bytes":integer,"salt":hex64}` |
| `Transform` | tagged by `type`: `{"type":"crop","region":Region}` · `{"type":"resize","width":integer,"height":integer}` · `{"type":"exposure","note":string}` · `{"type":"redaction","regions":Region[]}` · `{"type":"other","note":string}` |
| `Region` | `x`, `y`, `w`, `h`: integers, pixels in the reference |
| `CredentialSlot` | tagged by `state`: `{"state":"present","credential":ContentRef}` · `{"state":"withheld","reason":"source_safety"\|"device_not_linked"}` |
| `MediaRole` | `primary` · `supporting` · `archival` · `illustrative` (never evidence) |
| `Citation` | `claim`: string · `target`: CitationTarget · `kind`: CitationKind |
| `CitationTarget` | `{"type":"publication","content":ContentRef}` · `{"type":"asset","content":ContentRef,"mime"?:string}` · `{"type":"url","url":string,"archived"?:ContentRef}` |
| `CitationKind` | `direct_primary` · `archival` · `secondary` · `quote_attribution` · `data_source` |
| `TipSplit` | `shares_bps`: integer[] |
| `PublicationKind` | `{"type":"article"}` (omitted) · `{"type":"primary_source","document_type":string,"official_reference"?:string}` |
| `AuthorshipDeclaration` | `policy`: string (`"daylight.no-generated-content.v1"`) · `no_generated_content`: boolean · `assistive_tools`?: AssistiveUse[] |
| `AssistiveUse` | `kind`: `transcription` · `translation` · `grammar_spelling` · `tool`: string · `reviewed_by`: IdentityId · `scope`?: string |

Producer rules enforced by the reference `publish`: title and body
non-empty; `tip_split` length equals byline length and sums to 10000; a
`primary_source` MUST carry the document as a `media` item with `role:
"primary"`; `authorship` MUST be present under policy
`daylight.no-generated-content.v1` with `no_generated_content: true`, and no
media item's own metadata or C2PA manifest may declare an IPTC digital
source type of `trainedAlgorithmicMedia`,
`compositeWithTrainedAlgorithmicMedia` or `compositeSynthetic` (artwork
types only with `role: "illustrative"`). The reference *verifier* checks only the byline rule (§6.2); a
tipping client MUST refuse to act on a malformed `tip_split`.

Reference pairs (NORTH_STAR §A2, §A7): a `published` reference requires the
reporter's separate confirmation that it is safe to publish permanently; a
`withheld` reference MAY appear only on a media item absent (by
`content.hash`) from the previous version; its `commitment` is

```
key        = BLAKE3.derive_key("daylight.reference-commitment.v1", salt)   // salt: 32 random bytes
commitment = hex( BLAKE3.keyed_hash(key, reference bytes) )
```

A `revealed` half replaces a `withheld` one in a later version; its bytes
MUST open the earlier commitment with `salt`. For a media item present in
both versions the only allowed transitions are: none → `published`;
`published` → the same `published`; `withheld` → the same `withheld` or a
matching `revealed`; `revealed` → the same `revealed`. An edit that omits
the pair keeps it. A credential `present` requires a public reference (the
credential covers the reference); while the reference is withheld the slot
is `withheld` with `source_safety`. For an image supplied through source
intake, the slot is `withheld` with `device_not_linked` unless the source
chose to link their device (§A4).

Illustrative example — first version (signatures truncated; ids from §3.1;
hashes are placeholders of the right shape):

```json
{
  "record": {
    "v": 1,
    "author": "142269de862f97f2be8747e53862d34d4e4f835cbeaab54d40afc8dcd7909123",
    "byline": ["142269de862f97f2be8747e53862d34d4e4f835cbeaab54d40afc8dcd7909123"],
    "title": "The river that disappeared from the maps",
    "summary": "A survey programme stopped in 2021. Nobody said so.",
    "body": { "format": "markdown", "content": "In 2019 the district ..." },
    "media": [
      {
        "content": { "hash": "a122c9c1c4a049739faab492b1836cad8d709d1215698427ba3592174b01743f",
                     "address": "a122c9c1c4a049739faab492b1836cad8d709d1215698427ba3592174b01743f" },
        "mime": "image/jpeg",
        "bytes": 2481930,
        "c2pa_manifest": { "hash": "6669232f4d9335d34a306c60f76d5452f122e0330c25d20710a4088577e06538",
                           "address": "6669232f4d9335d34a306c60f76d5452f122e0330c25d20710a4088577e06538" },
        "role": "primary",
        "caption": "The dry bed at Harangi, 14 March."
      }
    ],
    "citations": [
      { "claim": "Surveys stopped in 2021",
        "target": { "type": "url", "url": "https://example.gov/water/surveys/2021",
                    "archived": { "hash": "1fb9c58b4f400e362936d1c5be0ee7b2369bcd03f9c923bc2b8c716517716e00" } },
        "kind": "direct_primary" },
      { "claim": "The 2019 order",
        "target": { "type": "publication",
                    "content": { "hash": "2222222222222222222222222222222222222222222222222222222222222222",
                                 "address": "2222222222222222222222222222222222222222222222222222222222222222" } },
        "kind": "direct_primary" }
    ],
    "language": "en",
    "published_at": 1788393600000
  },
  "signature": {
    "scheme": "daylight.sig.v1.ml-dsa-65",
    "context": "daylight.publication.v1",
    "public_key": "AQEBAQEB…(1952 bytes)…AQE=",
    "signature": "k3Rt9Q…(3309 bytes)…Zg=="
  }
}
```

Illustrative example — a correction (second version) of the record above,
whose content hash is taken as `3333…3333`:

```json
{
  "record": {
    "v": 1,
    "author": "142269de862f97f2be8747e53862d34d4e4f835cbeaab54d40afc8dcd7909123",
    "byline": ["142269de862f97f2be8747e53862d34d4e4f835cbeaab54d40afc8dcd7909123"],
    "title": "The river that disappeared from the maps",
    "body": { "format": "markdown", "content": "In 2019 the district ... (date corrected)" },
    "language": "en",
    "edit": {
      "previous": { "hash": "3333333333333333333333333333333333333333333333333333333333333333",
                    "address": "3333333333333333333333333333333333333333333333333333333333333333" },
      "reason": "correction",
      "note": "The survey programme ended in 2021, not 2020."
    },
    "published_at": 1788480000000
  },
  "signature": { "scheme": "daylight.sig.v1.ml-dsa-65", "context": "daylight.publication.v1",
                 "public_key": "…", "signature": "…" }
}
```

Illustrative example — a primary source published by an institution:

```json
{
  "record": {
    "v": 1,
    "author": "b33a43f99d037d66917524f389a6bd0db8a4a2c0d284e225005df2e903dbb226",
    "byline": ["b33a43f99d037d66917524f389a6bd0db8a4a2c0d284e225005df2e903dbb226"],
    "title": "Order 2019/114: suspension of district hydrological surveys",
    "body": { "format": "markdown", "content": "Issued 3 June 2019. Full text attached." },
    "media": [ { "content": { "hash": "4444444444444444444444444444444444444444444444444444444444444444",
                              "address": "4444444444444444444444444444444444444444444444444444444444444444" },
                 "mime": "application/pdf", "bytes": 184320, "role": "primary" } ],
    "language": "en",
    "published_at": 1788300000000,
    "kind": { "type": "primary_source", "document_type": "ruling", "official_reference": "2019/114" }
  },
  "signature": { "scheme": "daylight.sig.v1.ml-dsa-65", "context": "daylight.publication.v1",
                 "public_key": "…", "signature": "…" }
}
```

### 5.3 `IdentityDocument` — `daylight.identity-document.v1`

Self-certifying: signed by the very key it publishes; `id` derives from that
key (§6.3).

| Member | Type | Opt. | Meaning |
|---|---|---|---|
| `v` | integer | | `1` |
| `id` | IdentityId | | MUST equal `identity_id(base64_decode(signing_public_key))`. |
| `signing_public_key` | base64 | | ML-DSA-65 public key. MUST be byte-for-byte the same string as `signature.public_key`. |
| `kem_public_key` | base64 | | ML-KEM-768 public key (1184 bytes); sealed-intake target. |
| `display_name` | string | | A claim, not an attestation. |
| `kind` | IdentityKind | | §3.4. |
| `issued_at` | UnixMillis | | |
| `previous` | ContentRef | opt | Prior document in a rotation chain; authentic only with a `KeyRotation` (§3.5, §5.16). |

```json
{
  "record": {
    "v": 1,
    "id": "142269de862f97f2be8747e53862d34d4e4f835cbeaab54d40afc8dcd7909123",
    "signing_public_key": "AQEBAQEB…(1952 bytes)…AQE=",
    "kem_public_key": "sQxK…(1184 bytes)…9w==",
    "display_name": "Anika Sharma",
    "kind": "reporter",
    "issued_at": 1788000000000
  },
  "signature": { "scheme": "daylight.sig.v1.ml-dsa-65", "context": "daylight.identity-document.v1",
                 "public_key": "AQEBAQEB…(1952 bytes)…AQE=", "signature": "…" }
}
```

### 5.4 `DeviceEnrollment` — `daylight.device-enrollment.v1`

Signed by `identity`. Binds an x0xd device agent to an identity so that a
device countersignature (§5.14) is attributable.

| Member | Type | Opt. | Meaning |
|---|---|---|---|
| `v` | integer | | `1` |
| `identity` | IdentityId | | The enrolling identity; the signer. |
| `agent_id` | AgentId | | 64 lowercase hex. MUST equal `SHA-256("AUTONOMI_PEER_ID_V2:" ‖ agent_public_key bytes)` (§2.3). |
| `agent_public_key` | base64 | | The device agent's ML-DSA-65 key (1952 bytes). |
| `label` | string | | Human label. |
| `role` | DeviceRole | | `primary` (holds the identity key, publishes) · `secondary` · `offline` (air-gapped recovery device). |
| `enrolled_at` | UnixMillis | | |
| `expires_at` | UnixMillis | opt | |

```json
{
  "record": {
    "v": 1,
    "identity": "142269de862f97f2be8747e53862d34d4e4f835cbeaab54d40afc8dcd7909123",
    "agent_id": "8a3f5c0e8a3f5c0e8a3f5c0e8a3f5c0e8a3f5c0e8a3f5c0e8a3f5c0e8a3f5c0e",
    "agent_public_key": "AwMDAwMD…(1952 bytes)…AwM=",
    "label": "Anika's phone",
    "role": "primary",
    "enrolled_at": 1788000100000
  },
  "signature": { "scheme": "daylight.sig.v1.ml-dsa-65", "context": "daylight.device-enrollment.v1",
                 "public_key": "AQEBAQEB…", "signature": "…" }
}
```

### 5.5 `Attestation` — `daylight.attestation.v1`

Signed by `issuer`. One of the five verification layers, in stack order.

| Member | Type | Opt. | Meaning |
|---|---|---|---|
| `v` | integer | | `1` |
| `subject` | IdentityId | | Whom the claim is about. |
| `issuer` | IdentityId | | Who makes it; the signer. |
| `claim` | AttestationClaim | | Tagged by `layer`. |
| `issued_at` | UnixMillis | | |
| `expires_at` | UnixMillis | opt | MUST be `> issued_at` when present. |

| `layer` (index) | Members | Meaning |
|---|---|---|
| `domain_verified` (0) | `domain`: string | Subject controls `domain`; proof at `https://<domain>/.well-known/daylight`. Issuer = subject. |
| `cross_platform_link` (1) | `platform` · `profile_url` · `proof_url`: strings | An external profile counter-signs the subject at `proof_url`. Issuer = subject. |
| `press_credential` (2) | `credential`: string · `reference`?: string | A press organisation countersigns a credential. |
| `outlet_endorsement` (3) | `role`: string | An outlet endorses the subject as a contributor. |
| `peer_endorsement` (4) | `beat`?: string | A verified reporter endorses the subject. |

```json
{
  "record": {
    "v": 1,
    "subject": "142269de862f97f2be8747e53862d34d4e4f835cbeaab54d40afc8dcd7909123",
    "issuer":  "b33a43f99d037d66917524f389a6bd0db8a4a2c0d284e225005df2e903dbb226",
    "claim": { "layer": "outlet_endorsement", "role": "contributor" },
    "issued_at": 1788100000000,
    "expires_at": 1819636000000
  },
  "signature": { "scheme": "daylight.sig.v1.ml-dsa-65", "context": "daylight.attestation.v1",
                 "public_key": "BwcHBwcH…(issuer's key)…", "signature": "…" }
}
```

### 5.6 `Revocation` — `daylight.revocation.v1`

Signed by `issuer`. Public and permanent.

| Member | Type | Opt. | Meaning |
|---|---|---|---|
| `v` | integer | | `1` |
| `issuer` | IdentityId | | The signer (§6.6 binding). |
| `target` | ContentRef | | The revoked signed record. |
| `target_kind` | RevocationTarget | | `attestation` · `device_enrollment` · `identity_document` |
| `reason` | string | | Public. |
| `revoked_at` | UnixMillis | | |

```json
{
  "record": {
    "v": 1,
    "issuer": "b33a43f99d037d66917524f389a6bd0db8a4a2c0d284e225005df2e903dbb226",
    "target": { "hash": "5555555555555555555555555555555555555555555555555555555555555555",
                "address": "5555555555555555555555555555555555555555555555555555555555555555" },
    "target_kind": "attestation",
    "reason": "Contributor left the outlet.",
    "revoked_at": 1790000000000
  },
  "signature": { "scheme": "daylight.sig.v1.ml-dsa-65", "context": "daylight.revocation.v1",
                 "public_key": "BwcHBwcH…", "signature": "…" }
}
```

### 5.7 `Challenge` — `daylight.challenge.v1`

Signed by `challenger`. A cited objection to one claim in one exact version.
Never slashes, never changes a Score.

| Member | Type | Opt. | Meaning |
|---|---|---|---|
| `v` | integer | | `1` |
| `challenger` | IdentityId | | The signer. Any kind except `source`. |
| `publication` | ContentRef | | The exact signed version challenged. |
| `claim_index` | integer | opt | Index into that version's `citations`. |
| `quote` | string | | The passage, verbatim. Non-empty. |
| `basis` | string | | The objection. Non-empty. |
| `citations` | Citation[] | omit-if-empty | Evidence; valid without, shown as uncited. |
| `filed_at` | UnixMillis | | |

```json
{
  "record": {
    "v": 1,
    "challenger": "b33a43f99d037d66917524f389a6bd0db8a4a2c0d284e225005df2e903dbb226",
    "publication": { "hash": "3333333333333333333333333333333333333333333333333333333333333333",
                     "address": "3333333333333333333333333333333333333333333333333333333333333333" },
    "claim_index": 0,
    "quote": "Surveys stopped in 2021",
    "basis": "The department's annual report lists a 2022 survey at Harangi.",
    "citations": [ { "claim": "A survey was conducted in 2022",
                     "target": { "type": "url", "url": "https://example.gov/water/annual/2022" },
                     "kind": "direct_primary" } ],
    "filed_at": 1788500000000
  },
  "signature": { "scheme": "daylight.sig.v1.ml-dsa-65", "context": "daylight.challenge.v1",
                 "public_key": "…", "signature": "…" }
}
```

### 5.8 `Response` — `daylight.response.v1`

Signed by `author`, who MUST be on the challenged publication's byline.

| Member | Type | Opt. | Meaning |
|---|---|---|---|
| `v` | integer | | `1` |
| `author` | IdentityId | | The signer. |
| `challenge` | ContentRef | | The challenge answered. |
| `publication` | ContentRef | | MUST equal the challenge's `publication`. |
| `disposition` | Disposition | | `{"kind":"accepted","correction":ContentRef}` · `{"kind":"disputed","basis":string,"citations"?:Citation[]}` (`citations` omit-if-empty; `basis` non-empty) · `{"kind":"acknowledged"}` |
| `responded_at` | UnixMillis | | |

```json
{
  "record": {
    "v": 1,
    "author": "142269de862f97f2be8747e53862d34d4e4f835cbeaab54d40afc8dcd7909123",
    "challenge": { "hash": "6666666666666666666666666666666666666666666666666666666666666666",
                   "address": "6666666666666666666666666666666666666666666666666666666666666666" },
    "publication": { "hash": "3333333333333333333333333333333333333333333333333333333333333333",
                     "address": "3333333333333333333333333333333333333333333333333333333333333333" },
    "disposition": { "kind": "accepted",
                     "correction": { "hash": "7777777777777777777777777777777777777777777777777777777777777777",
                                     "address": "7777777777777777777777777777777777777777777777777777777777777777" } },
    "responded_at": 1788600000000
  },
  "signature": { "scheme": "daylight.sig.v1.ml-dsa-65", "context": "daylight.response.v1",
                 "public_key": "…", "signature": "…" }
}
```

### 5.9 `Forecast` — `daylight.forecast.v1`

Signed by `author`. A falsifiable statement with its test named in advance.

| Member | Type | Opt. | Meaning |
|---|---|---|---|
| `v` | integer | | `1` |
| `author` | IdentityId | | The signer. |
| `publication` | ContentRef | opt | Where it was made; MUST resolve when present. |
| `statement` | string | | Non-empty. |
| `resolves_at` | UnixMillis | | MUST be `> made_at` (producer rule). |
| `resolution_source` | ResolutionSource | | `{"type":"url","url":…}` · `{"type":"institution","identity":IdentityId}` · `{"type":"described","description":…}` |
| `resolver` | IdentityId | opt | Who signs the resolution. Absent = the author. |
| `confidence_bps` | integer | opt | `0..=10000`; > 10000 → reject. Displayed, never aggregated. |
| `made_at` | UnixMillis | | |

```json
{
  "record": {
    "v": 1,
    "author": "142269de862f97f2be8747e53862d34d4e4f835cbeaab54d40afc8dcd7909123",
    "publication": { "hash": "3333333333333333333333333333333333333333333333333333333333333333",
                     "address": "3333333333333333333333333333333333333333333333333333333333333333" },
    "statement": "The district will publish a 2026 survey before 31 December 2026.",
    "resolves_at": 1798761599000,
    "resolution_source": { "type": "url", "url": "https://example.gov/water/surveys/" },
    "confidence_bps": 3000,
    "made_at": 1788393600000
  },
  "signature": { "scheme": "daylight.sig.v1.ml-dsa-65", "context": "daylight.forecast.v1",
                 "public_key": "…", "signature": "…" }
}
```

### 5.10 `ForecastResolution` — `daylight.forecast-resolution.v1`

Signed by `resolver`.

| Member | Type | Opt. | Meaning |
|---|---|---|---|
| `v` | integer | | `1` |
| `resolver` | IdentityId | | The signer. MUST equal `forecast.resolver`, or `forecast.author` when none was named. |
| `forecast` | ContentRef | | |
| `outcome` | Outcome | | `"true"` · `"false"` · `"ambiguous"` · `"void"` — strings. |
| `evidence` | Citation[] | omit-if-empty | |
| `resolved_at` | UnixMillis | | |

```json
{
  "record": {
    "v": 1,
    "resolver": "142269de862f97f2be8747e53862d34d4e4f835cbeaab54d40afc8dcd7909123",
    "forecast": { "hash": "8888888888888888888888888888888888888888888888888888888888888888",
                  "address": "8888888888888888888888888888888888888888888888888888888888888888" },
    "outcome": "false",
    "evidence": [ { "claim": "No 2026 survey listed as of 31 Dec 2026",
                    "target": { "type": "url", "url": "https://example.gov/water/surveys/",
                                "archived": { "hash": "9999999999999999999999999999999999999999999999999999999999999999" } },
                    "kind": "archival" } ],
    "resolved_at": 1798800000000
  },
  "signature": { "scheme": "daylight.sig.v1.ml-dsa-65", "context": "daylight.forecast-resolution.v1",
                 "public_key": "…", "signature": "…" }
}
```

### 5.11 `Bond` — `daylight.bond.v1`

Signed by `funder`. `funder != identity` is third-party bonding.

| Member | Type | Opt. | Meaning |
|---|---|---|---|
| `v` | integer | | `1` |
| `identity` | IdentityId | | Whose conduct the bond backs. |
| `funder` | IdentityId | | Who put up the funds; the signer. |
| `amount_minor` | integer | | Minor units (USDC: 6 decimals). MUST be `> 0`. |
| `asset` | string | | MUST be `"USDC"` in v1. No Daylight token exists. |
| `escrow` | EscrowRef | | `{"substrate":string,"reference":string}`; `substrate` ∈ {`memory`, `autonomi-tdl`, …}, `reference` opaque. |
| `locked_until` | UnixMillis | | Not withdrawable before. |
| `posted_at` | UnixMillis | | |

```json
{
  "record": {
    "v": 1,
    "identity": "142269de862f97f2be8747e53862d34d4e4f835cbeaab54d40afc8dcd7909123",
    "funder":   "b33a43f99d037d66917524f389a6bd0db8a4a2c0d284e225005df2e903dbb226",
    "amount_minor": 500000000,
    "asset": "USDC",
    "escrow": { "substrate": "autonomi-tdl", "reference": "tdl:stake:0c1f…" },
    "locked_until": 1819929600000,
    "posted_at": 1788393600000
  },
  "signature": { "scheme": "daylight.sig.v1.ml-dsa-65", "context": "daylight.bond.v1",
                 "public_key": "BwcHBwcH…", "signature": "…" }
}
```

### 5.12 `SlashProof` — `daylight.slash-proof.v1`

Signed by `challenger`. Carries only refs; a verifier fetches them and
re-runs the predicate (§6.9). A proof that does not reproduce is invalid.

| Member | Type | Opt. | Meaning |
|---|---|---|---|
| `v` | integer | | `1` |
| `challenger` | IdentityId | | The signer. |
| `bond` | ContentRef | | The bond filed against. |
| `accused` | IdentityId | | MUST equal the bond's `identity`. |
| `offense` | Offense | | Tagged by `kind`. |
| `filed_at` | UnixMillis | | |

| `kind` | Members |
|---|---|
| `equivocation` | `a`: ContentRef · `b`: ContentRef (both publications, or both identity documents) |
| `provenance_forgery` | `publication`: ContentRef · `item`: ForgedItem |
| `sybil_self_endorsement` | `attestation`: ContentRef · `evidence`: ContentRef[] (always present) |
| `revoked_key_use` | `record`: ContentRef · `revocation`: ContentRef |
| `issuer_fraud` | `attestation`: ContentRef · `evidence`: ContentRef[] (always present) |

`ForgedItem`: `{"type":"manifest","index":integer}` ·
`{"type":"content_ref","content":ContentRef}` ·
`{"type":"attestation","attestation":ContentRef}`.

```json
{
  "record": {
    "v": 1,
    "challenger": "b33a43f99d037d66917524f389a6bd0db8a4a2c0d284e225005df2e903dbb226",
    "bond": { "hash": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
              "address": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" },
    "accused": "142269de862f97f2be8747e53862d34d4e4f835cbeaab54d40afc8dcd7909123",
    "offense": { "kind": "equivocation",
                 "a": { "hash": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                        "address": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb" },
                 "b": { "hash": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
                        "address": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc" } },
    "filed_at": 1789000000000
  },
  "signature": { "scheme": "daylight.sig.v1.ml-dsa-65", "context": "daylight.slash-proof.v1",
                 "public_key": "BwcHBwcH…", "signature": "…" }
}
```

### 5.13 Signer binding rule, per type

The signature's embedded key MUST bind to a member of the record (step 6 of
§4.8). Without it any key can sign any claim about anyone.

| Record | Expected signer | Further binding (where checked) |
|---|---|---|
| `Publication` | `Identity(author)` | `author ∈ byline` (`fetch`, `parse_any`) |
| `IdentityDocument` | `Identity(id)` | `signature.public_key == signing_public_key`, string equality (`verify_identity_document`) |
| `KeyRotation` | `Identity(from_identity)` = the **old** document's id | §6.3 (`verify_key_rotation`) |
| `DeviceEnrollment` | `Identity(identity)` | `agent_public_key` derives to `agent_id` (`daylight_x0x::enroll`) |
| `Attestation` | `Identity(issuer)` | issuer rules, §6.5 (`daylight-trust`) |
| `Revocation` | `Identity(issuer)` | issuer/target binding, §6.6 (`daylight-trust` for attestations; spec-level for the rest) |
| device countersign | `DeviceKey(enrollment.agent_public_key)` | enrollment valid, §6.4 (`verify_countersign`) |
| `Challenge` | `Identity(challenger)` | publication resolves; `claim_index` in range (`verify_challenge`). Challenger kind ≠ `source` is enforced at filing only. |
| `Response` | `Identity(author)` | `author ∈ publication.byline`; `publication == challenge.publication`; correction chain, §6.7 (`verify_response`) |
| `Forecast` | `Identity(author)` | `confidence_bps ≤ 10000`; named publication resolves (`verify_forecast`) |
| `ForecastResolution` | `Identity(resolver)` | `resolver == forecast.resolver ?? forecast.author` (`verify_resolution`) |
| `Bond` | `Identity(funder)` | `v == 1`, `amount_minor > 0`, `asset == "USDC"` (`verify_bond`) |
| `SlashProof` | `Identity(challenger)` | `accused == bond.identity`, `bond.hash == hash(bond)`; predicate, §6.9 |
| `Invite` | `Identity(recipient)` | `signature.public_key == recipient_signing_pk`; KEM key 1184 bytes; slot well-formed (`verify_invite`) |
| `AssetAttestation` | `Identity(attester)` | `asset` and `reference` resolve (`verify_asset_attestation`). Attester kind ∉ {`source`, `reader`} at signing only. A named `device` is a claim until its enrollment by `attester` is checked (§6.4). |
| `WitnessReceipt` | `Identity(witness)` | `subject` resolves and verifies as a publication; `witness ∉ subject.byline` (`verify_witness_receipt`). Witness kind ∉ {`source`, `reader`} at signing only. |
| `ContentClaim` | `Identity(claimant)` | subject hashes well-formed; evidence non-empty; a dispute's `claim` resolves to a `ContentClaim` with the same `subject.blake3` (`verify_content_claim`). Claimant kind ≠ `source` is enforced at filing only. |
| `IntakeEnvelope` | `Any`, then `source_id = identity_id(signature.public_key)` | `recipient == opening reporter`; AEAD opens (`open_bytes`) |
| `BillVersionRecord` | `Identity(publisher)` | `text_hash` equals the hash of the stored text (`BillVersion::signature_valid`) |
| `Breakdown` | `Identity(author)` | `authorship.no_generated_content`; every statement has a `source_url`; hostile reader check (`verify_breakdown`) |
| `DistrictAttestation` | `Identity(issuer)` | issuer ∈ the counter's `CountPolicy::trusted_issuers`; `expires_at > now` (`count_district`) |
| `Stance` | `Identity(subject)` | an attestation for `subject` covering `district` verifies; latest stance per subject per bill wins (`count_district`) |
| `ContextNote` | `Identity(author)` | `note_well_formed`: `cites` non-empty, each with a `document_hash` |
| `Rating` (context note) | `Identity(rater)` | `note_id` resolves to a well-formed note; one rating per rater counts (`bridging_status`) |
| `MeasureSnapshot` | `Identity(publisher)` | `publisher` is the archive the verifier expects; every version has no inline `text`, a `content` whose hash is its `text_hash`, and a valid `BillVersionRecord` signature by the same `publisher`; each text fetched by `content` must hash to `text_hash` (`verify_snapshot`, `fill_text`) |
| `MeasureIndex` | `Identity(publisher)` | `publisher` is the archive the verifier expects; one entry per route; each listed snapshot is verified on its own when fetched (`verify_index`) |

### 5.14 Device countersignature — `daylight.device-countersign.v1`

Not a record type: a `Signature` object (§4.3) with this context, made by an
enrolled device's x0xd through `POST /agent/sign`, attesting that the
device saw a specific signed record. Reference: `daylight_x0x::enroll::
{countersign, verify_countersign}`.

- `payload` = **`canonical(SignedRecord)`** of the record being
  countersigned (its `SignedRecord::canonical_bytes()`, i.e. the bytes
  whose BLAKE3 is the record's content hash), never a blob. ≤ 64 KiB
  (x0xd's `/agent/sign` cap).
- `public_key` = the device agent key that a `DeviceEnrollment` (§5.4)
  names; `scheme` = `daylight.sig.v1.ml-dsa-65`.
- Where it is carried (a bundle member, a pointer, a sidecar) is **not yet
  implemented**; it MUST NOT be placed inside the countersigned record,
  which would change the signed bytes.
- Verification: §6.4.

### 5.15 `IntakeEnvelope` — `daylight.intake-envelope.v1`

The sealed dead-drop submission (ADR-0009 option c). Signed by the source's
**ephemeral** identity (`kind: source`, memory-only); the signer is bound
only through the signature's own key (`Any`, then `signer_of`). Reference:
`crates/daylight-intake/src/envelope.rs`.

| Member | Type | Meaning |
|---|---|---|
| `v` | integer | `1` |
| `recipient` | IdentityId | The reporter identity sealed to. |
| `kem_ciphertext` | base64 | ML-KEM-768 ciphertext against the recipient's identity KEM key (1088 bytes). |
| `nonce` | base64 | 12-byte ChaCha20-Poly1305 nonce. |
| `ciphertext` | base64 | AEAD output: plaintext ‖ 16-byte tag. |
| `sent_at` | UnixMillis | The source's clock (may be rounded by the source). |

Key schedule (part of the v1 wire contract):

```
(kem_ciphertext, ss) = ML-KEM-768.Encaps(recipient identity KEM public key)
key                  = BLAKE3.derive_key("daylight.intake.v1", ss)      // 32 bytes
nonce                = 12 random bytes
aad                  = canonical({"recipient": <hex>, "sent_at": <int>, "v": 1})
ciphertext           = ChaCha20-Poly1305.Encrypt(key, nonce, aad, plaintext)
```

The header is bound into the AEAD, so an envelope cannot be re-addressed or
re-dated. The plaintext is opaque to the protocol; the reference apps seal
`canonical(Submission {text: string, attachments: [{name, mime, bytes:
base64}]})` (`attachments` present, possibly `[]`).

```json
{
  "record": {
    "v": 1,
    "recipient": "142269de862f97f2be8747e53862d34d4e4f835cbeaab54d40afc8dcd7909123",
    "kem_ciphertext": "pT2c…(1088 bytes)…Qw==",
    "nonce": "3q2+7w0KCwwNDg8=",
    "ciphertext": "Zm9v…(plaintext + 16 bytes)…",
    "sent_at": 1788393600000
  },
  "signature": { "scheme": "daylight.sig.v1.ml-dsa-65", "context": "daylight.intake-envelope.v1",
                 "public_key": "…(ephemeral source key)…", "signature": "…" }
}
```

### 5.16 `KeyRotation` — `daylight.key-rotation.v1`

Signed by the **retiring** key (`from_identity`). Authenticates that the new
document succeeds the old one (§3.5). Reference:
`daylight_identity::{Identity::rotate, verify_key_rotation}`.

| Member | Type | Meaning |
|---|---|---|
| `v` | integer | `1` |
| `from_identity` | IdentityId | The identity being retired; the signer. |
| `from` | ContentRef | The retired identity document. |
| `to_identity` | IdentityId | The successor identity. |
| `to` | ContentRef | The successor's document, whose `previous` MUST equal `from`. |
| `reason` | string | Public (`scheduled`, `device lost`, `compromise`). |
| `rotated_at` | UnixMillis | |

```json
{
  "record": {
    "v": 1,
    "from_identity": "142269de862f97f2be8747e53862d34d4e4f835cbeaab54d40afc8dcd7909123",
    "from": { "hash": "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd" },
    "to_identity": "b33a43f99d037d66917524f389a6bd0db8a4a2c0d284e225005df2e903dbb226",
    "to": { "hash": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee" },
    "reason": "scheduled",
    "rotated_at": 1790000000000
  },
  "signature": { "scheme": "daylight.sig.v1.ml-dsa-65", "context": "daylight.key-rotation.v1",
                 "public_key": "AQEBAQEB…(the OLD key)…", "signature": "…" }
}
```

The reference `rotate` copies `display_name` and `kind` into the successor;
verification does not require them to be equal. A verifier SHOULD display
a kind change across a rotation.

### 5.17 `Invite` — `daylight.intake-invite.v1`

What a reporter hands a source (QR / link), signed by the reporter. It is
never stored on the network. Reference: `crates/daylight-intake/src/dropbox.rs`.

| Member | Type | Opt. | Meaning |
|---|---|---|---|
| `v` | integer | | `1` |
| `recipient` | IdentityId | | The reporter; the signer. |
| `recipient_kem_pk` | base64 | | Reporter's ML-KEM-768 key (1184 bytes). |
| `recipient_signing_pk` | base64 | | Reporter's ML-DSA-65 key; MUST equal `signature.public_key` as a string. |
| `slot` | string | | Slot token, 64 lowercase hex (32 random bytes). One-time write capability: private. |
| `store_hint` | string | opt | Backend / network hint, opaque. |
| `issued_at` | UnixMillis | | |

QR / deep-link form: **base64url without padding** of
`canonical(SignedRecord<Invite>)` (~9 KB; multi-symbol QR or a link).
Decoding verifies over the bytes as received against
`record.recipient`.

### 5.18 `ContentClaim` — `daylight.content-claim.v1`

Signed by `claimant`. An attributed statement about a piece of media
anywhere on the internet — the signed claims registry of ADR-0016.
Evidence, never a verdict (ADR-0012): a claim never changes a Score,
verified provenance over the media outranks any claim, a disputed claim
carries no weight, and nothing is taken down. Reference:
`crates/daylight-publish/src/discourse.rs` (`file_content_claim`,
`verify_content_claim`), `crates/daylight-verify/src/claims.rs`
(lookup and weighing).

| Member | Type | Opt. | Meaning |
|---|---|---|---|
| `v` | integer | | `1` |
| `claimant` | IdentityId | | The signer. Any kind except `source`. |
| `subject` | ContentFingerprint | | The media. |
| `assertion` | ClaimAssertion | | The claim. |
| `evidence` | ClaimEvidence[] | omit-if-empty | Why. Producers MUST include at least one item; verifiers reject an empty list or a blank description. |
| `issued_at` | UnixMillis | | Claimant-asserted. |

| Type | Members |
|---|---|
| `ContentFingerprint` | `blake3`: 64 lowercase hex, BLAKE3 of the exact media bytes · `pdq`?: 64 lowercase hex, PDQ perceptual hash (images) |
| `ClaimAssertion` | tagged by `type`: `{"type":"generated","class":GeneratedClass}` · `{"type":"authentic_capture"}` · `{"type":"dispute","claim":ContentRef}` |
| `GeneratedClass` | `generated` · `ai_composite` · `synthetic` (the IPTC `trainedAlgorithmicMedia`, `compositeWithTrainedAlgorithmicMedia`, `compositeSynthetic` codes) |
| `ClaimEvidence` | `description`: string, non-empty · `content`?: ContentRef to supporting material |

Matching: a claim applies to media whose BLAKE3 equals `subject.blake3`,
or whose PDQ hash is within Hamming distance 31 of `subject.pdq`. A
`dispute` targets a claim, not media, and names the same subject as the
claim it disputes. Readers weigh undisputed claims by the claimant's
attestation stack (§6.10 is evidence, not a Score input); undisputed
`generated` claims reaching a reader-chosen threshold surface as a
declared-AI finding, never as a verified origin.

```json
{
  "record": {
    "v": 1,
    "claimant": "b33a43f99d037d66917524f389a6bd0db8a4a2c0d284e225005df2e903dbb226",
    "subject": { "blake3": "5555555555555555555555555555555555555555555555555555555555555555",
                 "pdq": "0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f" },
    "assertion": { "type": "generated", "class": "ai_composite" },
    "evidence": [ { "description": "The generator's C2PA manifest, stripped on repost, matches the original upload." } ],
    "issued_at": 1788500000000
  },
  "signature": { "scheme": "daylight.sig.v1.ml-dsa-65", "context": "daylight.content-claim.v1",
                 "public_key": "…", "signature": "…" }
}
```

### 5.19 `AssetAttestation` — `daylight.asset-attestation.v1`

Signed by `attester`. An optional, standalone statement that the attester
handled these exact bytes (NORTH_STAR §A4). Never a Score input; omitting
it never lowers anything. It is permanent and links every asset the same
key signs, so the reference publish flow leaves it off unless asked.
Reference: `daylight_publish::discourse::{attest_asset, verify_asset_attestation}`.

| Member | Type | Opt. | Meaning |
|---|---|---|---|
| `v` | integer | | `1` |
| `attester` | IdentityId | | The signer. |
| `asset` | ContentRef | | The asset bytes (the published derivative). |
| `reference` | ContentRef | opt | The reference image, when also vouched for. |
| `device` | AgentId | opt | The capturing device, only when the attester links it. |
| `attested_at` | UnixMillis | | |

### 5.20 `WitnessReceipt` — `daylight.witness-receipt.v1`

Signed by `witness`. "My node first received this version at
`first_seen_at`" (NORTH_STAR §A7.4). Receipts record mesh delivery, never
reading; readers and sources do not witness. Reference:
`daylight_publish::discourse::{witness, verify_witness_receipt}`.

| Member | Type | Opt. | Meaning |
|---|---|---|---|
| `v` | integer | | `1` |
| `witness` | IdentityId | | The signer; not on `subject`'s byline. |
| `subject` | ContentRef | | The publication version seen. |
| `first_seen_at` | UnixMillis | | |

A version's *earliest independent sighting* is the minimum `first_seen_at`
over held receipts whose `witness ∉ byline`. The version has a *claimed-time
conflict* when `published_at + CLAIMED_TIME_TOLERANCE_MS < earliest
sighting` (§7.2). Witness selection is open (open owner question,
Conflict 14): readers count distinct witnesses and should weigh them by their
attestation stacks.

### 5.21 Claim batch (a container, not a record)

`{"v":1,"claims":[SignedRecord<ContentClaim>, …]}`, canonical JSON, claims
deduplicated and sorted by record hash so a set of claims has one address.
Unsigned: its integrity is its content hash, and each claim carries its own
signature. Readers download batches whole (at most 5 000 claims) and look up
locally; entries that fail verification, or disputes whose target is
neither in the batch nor resolvable, are dropped and counted. Announced over
gossip as a pointer (topic `daylight.claims.v1`). Reference:
`daylight_publish::claims_registry`.

### 5.22 Civic records — `daylight.civic.*.v1` (ADR-0020; PROVISIONAL)

Eight record types for the civic transparency layer, each an ordinary
`SignedRecord<T>` under its own context (§4.7). Reference:
`crates/daylight-civic`; contract: `docs/DESIGN_CONTRACT_CIVIC.md` §4.

| Record | Members | Notes |
|---|---|---|
| `BillVersionRecord` | `label`, `code?`, `date?` (`UnixMillis`), `text_hash`, `source_url`, `fetched_at` (`UnixMillis`), `publisher` (`IdentityId`) | a signed snapshot of one text version of a bill as fetched from the official record; the text itself is a `ContentRef` in storage |
| `Breakdown` | `bill` (`MeasureId`), `version_hash`, `author`, `perspective`, `statements[]` (`text`, `source_url`, `locator?`), `authorship` (`AuthorshipDeclaration`), `signed_at` | human-authored (ADR-0015, ADR-0021); one per perspective |
| `DistrictAttestation` | `subject`, `district` (`DistrictId`: an Open Civic Data division id string), `issuer`, `method`, `issued_at`, `expires_at` | says only that `subject` is a constituent of `district` according to `issuer` |
| `Stance` | `bill` (`MeasureId`), `subject`, `district`, `position` (`support`/`oppose`), `pledged`, `signed_at` | one per subject per bill; a later stance supersedes |
| `ContextNote` | `target` (`NoteTarget`), `text`, `cites[]` (`EvidenceRef`), `author`, `signed_at` | labelled "context"; never scored |
| `Rating` | `note_id` (hash), `rater`, `cluster` (opaque agreement group), `helpful`, `rated_at` | input to the bridging rule only |
| `MeasureSnapshot` | `record` (`BillRecord`, every version's `text` omitted), `publisher`, `published_at` | one measure as the operator fetcher holds it (archive witness, ADR-0025) |
| `MeasureIndex` | `publisher`, `published_at`, `entries[]` (`row`: `route`, `citation`, `title`, `latestActionDate?`, `latestActionText?`, `sourceUrl`; `snapshot`: `ContentRef`) | the archive's list, newest official action first |

**Identifiers (ADR-0023).** A `MeasureId` is the object `{division,
body, session, local_id}`: `division` is an Open Civic Data division id
(`ocd-division/country:xx(/type:id)*`, lower-case, validated on parse),
`body` a short slug (`us-congress`), `session` and `local_id` the body's
own strings verbatim (`119`, `HR 1`). A US congressional seat is
`ocd-division/country:us/state:tx/cd:19`; a state is
`…/state:tx`. A `Sponsor` carries `person_ids` (scheme → id, e.g.
`bioguide`), `full_name`, `party` and `seat?` (a division id); a
`BillAction`'s `chamber?` is the verbatim label (`House`). No record in
these shapes had been published when they changed, so the contexts keep
their `v1` names.

`BillRecord` and `DistrictCount` are **containers / derived values, not
records**: a `BillRecord` holds the official record (sponsors, actions
verbatim with `source_url`, amendments, versions, primary sources,
breakdowns) and is addressed by content hash; a `DistrictCount` is
recomputed from stances and attestations under a `CountPolicy` and
carries numbers only. Member names and constants are provisional until
the owner ratifies ADR-0020/0021.

**Reading and the archive (ADR-0025).** A reader fetches bills itself
from official hosts (`daylight_civic::OFFICIAL_HOSTS`) and signs each
text version it fetched as a `BillVersionRecord` with its own identity.
`MeasureSnapshot` and `MeasureIndex` are the operator fetcher's **archive
witness**: signed proof of what a text said when the operator first saw
it. Inside a snapshot a version's `text` member is absent (an empty text
is not serialised); the text is fetched by `content` and checked against
`text_hash`. A verifier checks a snapshot or index against the
publisher it expects. Alerts are not records and never travel: each
device runs `detect_alerts(held, new)` itself.

**Government signatures (rung 1).** A `BillVersion` may carry `official`
(`pdf_url`, `pdf`: `ContentRef`, `signature`: `signer`, `unit?`,
`certified_by`, `signed_at?`). It is set only when the government's own
PDF signature verified on the device: the signature covers the whole file
except its slot, the SHA-256 of the covered bytes equals the signed
`messageDigest`, the RSA signature over the signed attributes verifies,
and the chain reaches a pinned root with every certificate valid at the
signing time (`daylight_civic::official_pdf::verify_pdf_signature`;
revocation not checked, S-57). It is evidence about the PDF, which sits
beside the text Daylight diffs; it is not a Daylight signature.

## 6. Verification procedures

All procedures fail closed: a step that cannot be completed rejects, or —
where a report is being built — records *failed* / *unchecked* exactly as
stated.

### 6.1 `FETCH_VERIFIED(ref)`

1. `ref.address` present; else not found.
2. Fetch bytes at `ref.address`.
3. `BLAKE3(bytes) == ref.hash`; else integrity failure (reject).
4. Return the bytes.

Reference: `daylight_storage::fetch_verified`. A bundle (§8) satisfies this
by hash.

### 6.2 `VERIFY_PUBLICATION(ref)` → `VerificationReport`

**Fetch** (`daylight_publish::fetch`):

1. `bytes = FETCH_VERIFIED(ref)`; parse JSON → `raw`.
2. Parse `raw` as `SignedRecord<Publication>`; malformed → reject.
3. `VERIFY_SIGNED(raw, "daylight.publication.v1", Identity(record.author))`.
4. `record.author ∈ record.byline`; else reject.
5. Keep `raw` and `ref`.

A publication failing 1–4 has no report: it is not a Daylight publication.
(`signature_valid` is therefore always `true` in a report that exists; a
client showing an unverifiable record MUST render the all-zero Score.)

**Verify** (`daylight_publish::verify_with`), producing §7.1:

6. `refs_total = 1`, `refs_resolved = 1` (the record itself).
7. For each `m` in `media`, in order:
   - `refs_total += 1`; `content_resolved` = `FETCH_VERIFIED(m.content)`
     succeeds; if so `refs_resolved += 1`.
   - If `m.c2pa_manifest` present: `refs_total += 1`; try
     `FETCH_VERIFIED(m.c2pa_manifest)`. Success → `refs_resolved += 1` and,
     if the media bytes resolved, `manifest_verified = C2PA.verify(media,
     manifest)` ∈ {`true`, `false`, *undecided*}; if the media did not
     resolve, *undecided*. Fetch failure → `manifest_verified = false`.
   - Without `c2pa_manifest`, a manifest embedded in the media bytes is
     checked the same way.
   - If `m.reference` has a public half: `refs_total += 1`;
     `FETCH_VERIFIED` it (count on success).
   - If `m.apple_credential` is `present`: `refs_total += 1`;
     `FETCH_VERIFIED` it (count on success); `apple.state` =
     `APPLE.verify(reference bytes, credential)` on this platform:
     `verified` (then `revoked{at}` if its id is on the held revocation
     list), `failed`, `unavailable` (the platform cannot verify), or
     `no_reference` (reference not public). `withheld` slots report
     `withheld` with the reason. The report names the platform and when the
     revocation list was fetched, and whether it is older than 6 hours.
   - If `m.attestation`: `refs_total += 1`; `FETCH_VERIFIED` (count).
   - `capture_tier` = `apple_reference` when `apple.state == verified`,
     else the C2PA tier, if any (ADR-0014).
   - Emit `MediaCheck{bytes: m.bytes (declared), role, manifest_present,
     manifest_verified, content_resolved, capture_tier?,
     declares_generated?, apple?}`.
8. Edit chain, newest first; `cur = this record`. While `cur.edit` present:
   - `refs_total += 1`; `prev = FETCH(cur.edit.previous)` (steps 1–4).
   - Failure → emit `EditCheck{reason: cur.edit.reason, link_intact: false}`
     and **stop**.
   - Success → `refs_resolved += 1`; `link_intact = (cur.author ∈
     prev.byline) ∨ (prev.author ∈ cur.byline)`; emit; `cur = prev`.
   - Stop after 10 000 hops (`MAX_CHAIN_HOPS`).
   A link whose previous version exists but was authored by a stranger is
   *not intact* and the walk continues (a hijacked thread is reported, not
   hidden). For each resolved link, if `cur` breaks the reference-pair
   transitions relative to `prev` (§5.2) or a `revealed` half fails to open
   `prev`'s commitment, `edit_signals.reference_violations += 1`.
8a. With a local record index (`verify_full`), for every version `v` on
    the walked chain: if two or more held versions naming `v` as
    `edit.previous` are authored by members of `v.byline`,
    `edit_signals.forks += 1`; if `v` has a claimed-time conflict (§5.20),
    `edit_signals.time_conflicts += 1`. Versions by strangers never count:
    nobody can fork someone else's article.
9. For each citation `c`, in order, `kind = c.kind`:
   - `publication` target: `refs_total += 1`; `t = FETCH(content)`. Success
     → `refs_resolved += 1`, `target_resolved = true`, `self_citation =
     (this.author ∈ t.byline)`; and if an identity resolver is available,
     `t.kind` is `primary_source`, and the resolver yields a verified
     document for `t.author` with `kind == institution`, then `kind =
     direct_primary` (upgrade only). Failure → `target_resolved = false`,
     `self_citation = false`.
   - `asset` target: `refs_total += 1`; `target_resolved =
     FETCH_VERIFIED(content)` succeeds (count on success).
   - `url` with `archived`: `refs_total += 1`; `target_resolved =
     FETCH_VERIFIED(archived)` succeeds (count). Without `archived`:
     `target_resolved = unchecked` (URLs are never fetched here).
   - Emit `CitationCheck{kind, target_resolved, self_citation}`.
10. `body_words` = count of maximal runs of non-whitespace (Unicode
    `White_Space`) in `body.content`.
11. `identity` = `IdentityEvidence` supplied by the caller (§6.5).
12. Return the report.

Not checked, and a client MUST NOT infer: that `published_at` is true; that
URL citations exist; that `tip_split` is well-formed; that a
`primary_source` carries a `primary` media item.

### 6.3 `VERIFY_IDENTITY_DOCUMENT` and `VERIFY_KEY_ROTATION`

Document:

1. `VERIFY_SIGNED(json, "daylight.identity-document.v1", Identity(record.id))`.
2. `signature.public_key == record.signing_public_key` as **strings**; else
   reject.
3. `record.kind` is a known kind (§3.4); else reject.

Rotation (`verify_key_rotation(old, new, rotation)`):

4. `old` and `new` each pass 1–3.
5. `VERIFY_SIGNED(rotation, "daylight.key-rotation.v1", Identity(old.record.id))`.
6. `rotation.from_identity == old.id` ∧ `rotation.to_identity == new.id` ∧
   `rotation.from.hash == content_hash(old)` ∧ `rotation.to.hash ==
   content_hash(new)` ∧ `new.previous.hash == content_hash(old)`; else
   reject.
7. A document with `previous` but no verifying rotation is **not** a
   successor: verifiers MUST treat it as a fresh identity making an
   unproven claim (display allowed, attribution not).
8. Effect: signatures by the old key stay valid for records dated before
   the rotation; readers walk the chain to present one principal. Two
   verifying rotations from one `from` to different `to`s are public
   evidence of equivocation (§6.9 note).

### 6.4 `VERIFY_DEVICE_ENROLLMENT` and `VERIFY_COUNTERSIGN`

Enrollment (`verify_device_enrollment` + `enrolled_agent_key`):

1. `VERIFY_SIGNED(json, "daylight.device-enrollment.v1", Identity(record.identity))`.
2. `pk = base64_decode(agent_public_key)`, 1952 bytes; `agent_id` is 64
   lowercase hex; `SHA-256("AUTONOMI_PEER_ID_V2:" ‖ pk)` in hex `== agent_id`;
   else reject.
3. If `expires_at` present and the time of interest `≥ expires_at`:
   *expired* for that time.
4. A valid `Revocation` with `target_kind = device_enrollment`, `target.hash
   = content_hash(enrollment)` and `issuer = record.identity` makes it
   *revoked* from `revoked_at`.

Countersignature (`verify_countersign(enrollment, payload, signature)`):

5. Enrollment passes 1–2.
6. `signature.scheme == "daylight.sig.v1.ml-dsa-65"` ∧ `signature.context ==
   "daylight.device-countersign.v1"`; else reject.
7. `base64_decode(signature.public_key) == pk` (the enrolled key, byte
   equality); else reject.
8. `sig` is 3309 bytes; `ML-DSA-65.verify(pk, signing_input(context,
   payload), sig)`; else reject. `payload` is as §5.14.
9. `Ok` means "this enrolled device signed exactly these bytes". Steps 3–4
   (expiry, revocation at the countersigned record's time) and "enrollment
   identity ∈ the record's byline" are **spec-level**: not in
   `verify_countersign`, which takes the enrollment as given. A verifier
   MUST apply them before attributing a countersignature to a byline.
10. Report as "countersigned by the author's enrolled device *label*";
    never "hardware-attested" unless a separate C2PA claim says so.

### 6.5 `VERIFY_ATTESTATION` and the stack

Reference: `daylight-trust::stack` (`evaluate`, `evaluate_all`, `decay`,
`identity_evidence`). Inputs: all attestations, all revocations, a
directory of identity documents, and the caller's results for the two
off-network proofs (`ExternalProof::Verified{at} | Unverified`, keyed by
attestation content hash). Output per identity: a `Stack` — five strengths
in `[0,1]`, `level` = number of non-zero layers, the attestations that
counted, and every attestation rejected with its reason.

Per attestation about `subject`, in order; the first failure is the
`RejectReason`:

1. `v == 1` (`unknown_version`).
2. Canonicalizable (`unhashable`).
3. `VERIFY_SIGNED(json, "daylight.attestation.v1", Identity(issuer))`
   (`bad_signature`).
4. No verified `Revocation` with `target_kind = attestation` and
   `target.hash = content_hash(attestation)` whose `issuer` is the
   attestation's **issuer or subject** (`revoked{by, at}`). Either party
   may withdraw an attestation.
5. `now ≥ issued_at` (`not_yet_valid`); if `expires_at` present:
   `expires_at > issued_at` (`malformed`) and `now < expires_at`
   (`expired`).
6. Issuer rule by layer (`IssuerRule`):

| `layer` | Rule | Reject reasons |
|---|---|---|
| `domain_verified`, `cross_platform_link` | `self_attested`: `issuer == subject` | `issuer_not_subject` |
| `press_credential` | `credential_issuer_with_domain`: directory has a verified document for `issuer` with `kind == credential_issuer`, and the issuer's *prerequisite* stack has layer 0 > 0 | `issuer_unknown`, `issuer_document_invalid`, `issuer_kind{expected, found}`, `issuer_lacks_standing{rule}` |
| `outlet_endorsement` | `outlet_with_domain`: `kind == outlet`, prerequisite stack layer 0 > 0 | same |
| `peer_endorsement` | `reporter_with_standing`: `kind == reporter`, prerequisite stack has **any non-peer layer** > 0 | same |

   A *prerequisite* stack is the issuer's own stack evaluated with peer
   endorsements excluded, so peers never lend standing to peers; a ring of
   otherwise-unattested identities has no standing by construction. A cycle
   (an identity whose standing is already being asked about) evaluates as
   empty.
7. For layers 0 and 1: the external proof for this attestation's hash is
   `Verified{at}` with `now − at ≤ 7 days` (`EXTERNAL_PROOF_TTL_MS`,
   provisional); else `proof_unverified` / `proof_stale{checked_at}`. The
   proofs themselves — the document at
   `https://<domain>/.well-known/daylight` (the subject's signed
   `IdentityDocument`) and the counter-attestation at `proof_url` — are
   fetched by the client, never by the evaluator; their formats are out of
   scope.
8. **Strength** (`decay`), fixed-point with `SCALE = 10^12`:
   `press_credential` with `expires_at`: `(expires_at − now) / (expires_at −
   issued_at)`, truncating; every other case: `1`. (The contract's
   peer-age half-life and cross-platform fractional strength are **not
   applied**; provisional.)
9. Layer strength = max over counted attestations of that layer. `level` =
   count of layers > 0. Stack `weight` (for §6.10) = mean of the five.

**Bridge to the Score** (`identity_evidence(reporter, named_sources)`):
`reporter_layers` = the reporter's layers with strength > 0, as
`{layer, strength}`; `named_source_best` = for each named source's stack,
its strongest layer. Anonymous sources are not passed and therefore
neither help nor cost. The reference CLI still passes an empty
`IdentityEvidence`; the bundle verifier always does (§8).

Agents (ADR-0007, proposed): an `agent`-kind identity may issue a
*separate class* of attestation (archive receipts, manifest re-checks,
availability witnesses); never one of the five layers. Not in v1.

### 6.6 `VERIFY_REVOCATION`

1. `VERIFY_SIGNED(json, "daylight.revocation.v1", Identity(record.issuer))`.
2. Fetch the target and verify it by `target_kind` (§6.3 / 6.4 / 6.5).
   Unresolvable → *dangling*: a signed fact that revokes nothing.
3. Binding: `attestation` → `issuer ∈ {target.issuer, target.subject}`;
   `device_enrollment` → `issuer == target.identity`; `identity_document`
   → `issuer == target.id`. Mismatch → invalid (revoking what one did not
   issue). Only the attestation case is implemented (`daylight-trust`).
4. Effect from `revoked_at`: the target is withdrawn. For
   `identity_document`: records signed by that key and dated after
   `revoked_at` are *signed by a revoked key* (§6.9 predicate 4). Not
   retroactive.
5. Permanent: there is no un-revoke record. PANIC = a `Revocation` of the
   identity document plus one per enrollment. The design contract's
   72-hour recovery reversal is **not a v1 record**; v1 verifiers treat
   every revocation as final.

### 6.7 `VERIFY_CHALLENGE` / `VERIFY_RESPONSE`

Reference: `daylight_publish::discourse::{verify_challenge, verify_response}`.

Challenge:

1. `bytes = FETCH_VERIFIED(ref)`; `parse_any` → a Challenge under
   `daylight.challenge.v1` with `VERIFY_SIGNED(…, Identity(challenger))`.
2. `P = FETCH(record.publication)` (§6.2 steps 1–4); failure → reject.
3. If `claim_index` present: `< len(P.citations)`; else reject.
4. Challenger kind ≠ `source` is enforced when **filing** (the filer's own
   document); a verifier with a directory SHOULD report the kind. `quote`
   occurrence in the body is **not** checked.

Response:

5. `parse_any` → a Response with `VERIFY_SIGNED(…, Identity(author))`.
6. `C = VERIFY_CHALLENGE(record.challenge)`; `record.publication.hash ==
   C.publication.hash`; else reject.
7. `P = FETCH(record.publication)`; `record.author ∈ P.byline`; else reject.
8. `accepted{correction}`: `X = FETCH(correction)`, `X.hash ≠ P.hash`; walk
   `X`'s edit chain newest-first (`history`): `P` MUST appear as a strict
   ancestor, and at least one version from `X` down to (but excluding) `P`
   MUST have `edit.reason ∈ {correction, retraction}`. Else reject.
9. Never resolve a challenge. Clients show both records and count them
   (`daylight_publish::index::TrackRecord`).

### 6.8 `VERIFY_FORECAST` / `VERIFY_FORECAST_RESOLUTION`

1. Forecast: `parse_any` (signature by `author`; `confidence_bps ≤ 10000`);
   if `publication` present it MUST `FETCH` (§6.2 1–4); else reject.
2. Resolution: `parse_any` (signature by `resolver`); `F =
   VERIFY_FORECAST(record.forecast)`; `record.resolver == (F.resolver ??
   F.author)`; else reject.
3. `resolved_at < F.resolves_at` is displayed ("resolved early"), not
   rejected. Outcomes are displayed and counted per author; never
   aggregated into a number.

### 6.9 `VERIFY_BOND` / `EVALUATE_SLASH_PROOF` — the five predicates

Reference: `daylight-accountability::{records, predicates, evaluate_proof}`.

Bond (`verify_bond_json`): `VERIFY_SIGNED(json, "daylight.bond.v1",
Identity(funder))`; `v == 1`; `amount_minor > 0`; `asset == "USDC"`.
Whether funds sit in `escrow` is a substrate question (S-9); without the
substrate a bond is *declared*. An identity with no bond is shown as
nothing — never "unbonded".

Proof — common steps (`evaluate_proof_with`):

1. `VERIFY_SIGNED(proof, "daylight.slash-proof.v1", Identity(challenger))`;
   `v == 1`. Failure → **error** (the proof is not evaluated).
2. `B = FETCH_VERIFIED(proof.bond)` verifies as a Bond;
   `proof.accused == B.identity`; `proof.bond.hash == content_hash(B)`.
   Failure → error.
3. Fetch every record the offense names through `FETCH_VERIFIED`. Absent,
   corrupt, or of the wrong type → verdict `not_proven{reason}` (not an
   error). Every signature is re-verified over the JSON as fetched and
   every hash recomputed from it; nothing rests on the caller.
4. Run the predicate → `proven` or `not_proven{reason}`.
5. Only on `proven` may an escrow move funds; never twice; release only to
   `funder` and only at `now ≥ locked_until`; a slashed bond is never
   released. Slashed funds go to a destination fixed at escrow construction
   (`burn` or a named public-interest fund); there is no variant for
   Daylight.
6. The verdict is a pure function of the referenced bytes; two clients MUST
   agree. Only two non-record inputs exist and both default to "cannot
   decide": a C2PA checker and a storage-observed time.

Predicates (`A` = accused):

| `kind` | `proven` iff (all clauses) |
|---|---|
| `equivocation`, both refs publications | Load each head's full chain (`history`). Each chain: every element `author ∈ byline` and signed by its own `author`; each `edit.previous.hash` equals the next element's recomputed hash; the last element has no `edit`; ≤ 10 000 long. Heads: both `author == A` and signed by `A`; `hash(a) ≠ hash(b)`; both chains end at the **same root**; `hash(b) ∉ chain(a)` and `hash(a) ∉ chain(b)`. |
| `equivocation`, both refs identity documents | Both self-certifying (§6.3 1–2) with `id == A` (so both were signed by `A`'s key); `hash(a) ≠ hash(b)`; both have `previous` and `a.previous.hash == b.previous.hash`. *A successor signed by a different key cannot be attributed to `A` here; two `KeyRotation`s from one `from` are the proof of that case but no predicate consumes them yet (Appendix B).* |
| `equivocation`, mixed | `not_proven`. |
| `provenance_forgery` | `publication` is signed by `A` with `author == A ∈ byline`. Then by `item.type`: **`content_ref`** — `content` appears as a `{hash, address?}` object *anywhere* in the signed `record`, and a **raw** read of `content.address` (no integrity check) returns bytes with `BLAKE3 ≠ content.hash`. **`manifest`** — `media[index]` exists with `c2pa_manifest`; raw media bytes hash to `media[index].content.hash` (else `not_proven`: "file a content_ref item"); then **either** the raw manifest bytes do not hash to the manifest ref, **or** the C2PA checker returns `false`. Checker undecided → `not_proven`. **`attestation`** — the attestation hash appears anywhere in the signed `record`, the supplied JSON hashes to it, parses as `SignedRecord<Attestation>`, and its signature does **not** verify for its stated `issuer`. Not-found bytes are never forgery. |
| `sybil_self_endorsement` | `attestation` verifies for its `issuer`; `layer ∈ {peer_endorsement, outlet_endorsement}`; `issuer ≠ subject`; `A ∈ {issuer, subject}`; and the evidence (only `DeviceEnrollment`s and `Bond`s are considered; each must verify or is ignored) shows **either** a valid enrollment by `issuer` and one by `subject` with the same `agent_id`, **or** valid bonds where `subject` funds both its own bond (`identity == funder == subject`) and the issuer's bond (`identity == issuer, funder == subject`). The endorser funding the endorsee is third-party bonding and never counts. |
| `issuer_fraud` | Same mechanics with `layer == press_credential`. |
| `revoked_key_use` | `revocation` signed by `A` with `issuer == A` and `target_kind == identity_document`; the revoked document hashes to `revocation.target.hash`, is self-certifying, `id == A`; `record` is a `{record, signature}` of **any** type whose `signature.context` is a valid context and whose signature verifies under it with `Identity(A)`; the record's **asserted time** — the maximum of its top-level `record.*_at` integer members — is `> revoked_at`; **and** a storage-observed time supplied by the store is `> revoked_at`. Absent observed time → `not_proven`. *No backend supplies an observed time yet, so this predicate cannot be proven in current builds; Autonomi's backend is expected to (F-1).* |

Nothing else slashes. A `Challenge` never does.

### 6.10 Trust propagation — not a Score input

Reference: `daylight-trust::propagate`. An optional, client-side,
reproducible EigenTrust pass a reader may switch on. It is **never** an
input to the Score and never ranks articles.

- Graph: node = identity; edge `issuer → subject` for every
  `outlet_endorsement` or `peer_endorsement` that counted in a stack;
  weight = attestation strength × the **issuer's** stack `weight` (mean of
  its five layers).
- Seeds (`default_seeds`): identities whose verified document is
  `credential_issuer` or `outlet` **and** whose stack has layer 0 > 0, equal
  weight; a client MAY substitute any seed set.
- Iteration, all integer fixed-point (`SCALE = 10^12`, identities in id-byte
  order):
  `t₀ = p`; `tₖ₊₁[j] = (1 − a)·(Σᵢ tₖ[i]·c[i][j] + Σ_{i dangling} tₖ[i]·p[j]) + a·p[j]`
  with `c[i][j] = w[i][j] / Σⱼ w[i][j]`, damping `a = 0.15`, stop when no
  score moves by more than `10⁻⁹` or after 200 iterations. Constants
  provisional.
- The parameters and seeds travel with the output; `explain(id)` lists
  every edge behind a number. An identity with no path from a seed is
  exactly 0.

## 7. The Daylight Score — PROVISIONAL (seam S-5)

The pillar *shapes* are the contract (`DESIGN_CONTRACT_SCORE.md`, ADR-0006);
every numeric constant below is **provisional pending owner ratification**
(`docs/ARCHITECTURE.md` §7 S-5; open owner question, Conflict 7) and
lives only in `daylight_score::constants`. A conforming verifier implements
exactly this arithmetic so every client shows the same number.

**Invariants (not provisional):**

- Five pillars, this order, each `0..=20`; aggregate = integer sum `0..=100`.
- Inputs are the checked facts of §7.1 and nothing else. **Bonds, slash
  verdicts, propagated trust, challenge counts, forecast outcomes, agent
  confidence, reader behaviour and money are never inputs.** A bonded and
  an unbonded (or slashed) identity with identical records get
  byte-identical Scores; `daylight-score` has no dependency on
  `daylight-accountability` or `daylight-trust`.
- An unverifiable signature is all zeros.
- Offline and deterministic.

### 7.1 `VerificationReport` (input; a report, not a record)

Unsigned; may contain floats.

```
VerificationReport {
  signature_valid: bool,
  body_words:      integer,
  media:           [ MediaCheck { bytes, role: MediaRole, manifest_present: bool,
                                  manifest_verified: true|false|null, content_resolved: bool,
                                  capture_tier?: apple_reference|capture_c2pa|software_c2pa,
                                  declares_generated?: bool,
                                  apple?: { state: {state: verified|revoked|unavailable|failed|withheld|no_reference, …},
                                            platform: string, revocation_checked_at?: integer,
                                            revocation_stale?: bool } } ],
  refs_total:      integer,
  refs_resolved:   integer,
  edits:           [ EditCheck { reason: EditReason, link_intact: bool } ],   // newest first
  citations:       [ CitationCheck { kind: CitationKind,
                                     target_resolved: true|false|null, self_citation: bool } ],
  identity:        IdentityEvidence { reporter_layers: [ { layer: 0..4, strength: float } ],
                                      named_source_best: [ float ] },
  edit_signals?:   { forks: integer, time_conflicts: integer, reference_violations: integer }
}
```

### 7.2 Constants (provisional)

| Constant | Value |
|---|---|
| `PILLAR_MAX` | 20 |
| `CITATION_SATURATION_DENSITY` | 1.5 |
| `SELF_CITATION_WEIGHT` | 0.5 |
| `UNRESOLVED_CITATION_WEIGHT` | 0.5 |
| `ILLUSTRATIVE_MEDIA_WEIGHT` | 0.0 |
| `WORDS_PER_CLAIM_PROXY` | 250 (seam S-4) |
| `IDENTITY_REPORTER_MAX` | 15.0 |
| `IDENTITY_SOURCES_MAX` | 5.0 |
| `IDENTITY_LAYER_WEIGHTS` | [0.2, 0.2, 0.2, 0.2, 0.2] (layers 0..4) |
| `BROKEN_EDIT_LINK_FACTOR` | 0.5 |
| `RETRACTION_FACTOR` | 1.0 |
| `TIER_WEIGHT_APPLE_REFERENCE` | 1.0 |
| `TIER_WEIGHT_CAPTURE_C2PA` | 0.8 |
| `TIER_WEIGHT_SOFTWARE_C2PA` | 0.5 |
| `FORK_FACTOR` | 0.75 |
| `TIME_CONFLICT_FACTOR` | 0.75 |
| `CLAIMED_TIME_TOLERANCE_MS` | 600 000 (10 minutes) |
| `REFERENCE_VIOLATION_FACTOR` | 0.5 |

### 7.3 Arithmetic

IEEE-754 binary64. `scale(f) = round(clamp(f, 0, 1) × 20)`, **round half away
from zero** (Rust `f64::round`), integer `0..=20`.

```
if not signature_valid: return (0, 0, 0, 0, 0)

capture:
  total  = Σ_m  m.bytes × w(m)        w(m) = 0.0 if m.role == illustrative else 1.0
  verified(m) = m.content_resolved ∧ ¬m.declares_generated ∧
                ( (m.capture_tier == apple_reference ∧ m.apple.state == verified)
                  ∨ (m.manifest_present ∧ m.manifest_verified == true) )
  signed = Σ_m  m.bytes × w(m) × t(m)  over m with verified(m)
             t(m) = TIER_WEIGHT[m.capture_tier] if present, else 1.0
  capture = 0 if total == 0 else scale(signed / total)     (undecided = unsigned, S-3)

storage:
  storage = 0 if refs_total == 0 else scale(refs_resolved / refs_total)   (S-6)

identity:
  reporter = Σ_{l ∈ reporter_layers, 0 ≤ l.layer ≤ 4}
               IDENTITY_LAYER_WEIGHTS[l.layer] × clamp(l.strength, 0, 1)
  reporter_points = min(reporter, 1.0) × 15.0
  sources_points  = 0 if named_source_best is empty
                    else mean(clamp(s, 0, 1) for s in named_source_best) × 5.0
  identity = min( round(reporter_points + sources_points), 20 )   (round of the sum, not scale)

edits:
  s = edit_signals (all zero when absent)
  factor = 0.75^s.forks × 0.75^s.time_conflicts × 0.5^s.reference_violations
  for e in edits:
      if not e.link_intact:        factor ×= 0.5
      if e.reason == retraction:   factor ×= 1.0
  edits = scale(factor)            (20 for a first version or an intact chain)

citations:
  if citations is empty: 0
  else:
    claims   = max( floor(body_words / 250), 1 )
    weighted = Σ_c  1.0 × (0.5 if c.self_citation) × (0.5 if c.target_resolved == false)
               (unchecked targets carry full weight; c.kind is NOT used in v1)
    citations = scale( (weighted / claims) / 1.5 )

aggregate = capture + storage + identity + edits + citations
```

Worked checks (from the reference tests):

| Input | Result |
|---|---|
| media 300 B primary verified; 100 B supporting undecided; 1000 B illustrative | capture = scale(300/400) = **15** |
| refs 3 of 4 | storage = **15** |
| all five layers 1.0; sources [1.0, 0.5] | identity = round(15 + 3.75) = **19** |
| intact correction + broken update | edits = scale(0.5) = **10** |
| 500 words (2 claims), 3 resolved citations | density 1.5 → **20** |
| 500 words, [self-cited resolved, unresolved] | (0.5+0.5)/2/1.5 → scale(0.333) = **7** |

### 7.4 Score object

```json
{ "capture": 15, "storage": 15, "identity": 19, "edits": 10, "citations": 7 }
```

`Pillar` names on the wire: `capture_provenance`, `storage_integrity`,
`identity_verification`, `edit_integrity`, `citation_density`; short labels
Capture · Storage · Identity · Edits · Citations. Rendering is the chain
rule (ADR-0006); out of scope except: never a verdict word, never
traffic-light colour, never a percentage sign.

## 8. Publication bundle — offline verification

Reference: `daylight_publish::bundle` (`export_bundle`, `verify_bundle`);
`packages/embed` reimplements the verifier in TypeScript against this
format. File extension by convention `.dly`.

```json
{
  "v": 1,
  "root": "<64 lowercase hex>",
  "records": [ { "record": {…}, "signature": {…} }, … ],
  "blobs":   { "<64 lowercase hex>": "<base64>", … }
}
```

| Member | Rule |
|---|---|
| `v` | `1`. Another value → not a bundle this verifier reads. |
| `root` | Content hash of the publication the bundle is about. MUST be the hash of one entry in `records`. |
| `records` | Signed records **as raw JSON**, any type `parse_any` accepts. No hash is stored beside a record; the verifier recomputes `BLAKE3(canonical(entry))`. Order irrelevant. The exporter includes: the root; every earlier version on its edit chain; every later version reachable by `supersedes` pointers; every Daylight publication it cites, one level deep; plus any extra records asked for (challenges, responses, resolutions, identity documents). |
| `blobs` | Bytes by BLAKE3 hex: media, manifests, cited assets, archived URL copies. Blobs the exporter could not fetch are absent. |
| other | Unknown top-level members are ignored (additive growth without a version bump). |

`verify_bundle` (`Err` only when the bytes are not a bundle at all;
everything else is reported):

1. Parse; `v == 1`; `root` parses.
2. Every blob: `BLAKE3(base64_decode(value)) == key`. Mismatches (or bad
   key/base64) are listed in `blobs_bad`, never used; they make `ok = false`.
3. Every record: `parse_any` (§4.8 + §5.13 binding for its type). Failures
   are listed (`RecordCheck{index, kind?, signature_valid: false, error}`)
   and the record is not used. The canonical bytes of each good record are
   entered into an in-memory store under its hash; every `{hash, address}`
   pair found anywhere in a good record aliases that address to the same
   bytes, so `ContentRef.address` values inside records resolve offline
   without meaning anything.
4. Discourse bindings: each Challenge / Response / ForecastResolution is
   re-checked with §6.7 / §6.8 against the bundle's own contents
   (`binding_valid`). Failures are listed and make `ok = false`.
5. `root_found` = a good Publication record hashes to `root`.
6. If found: run §6.2 on it against the bundle store with **no C2PA
   verifier** and **empty identity evidence**, and compute §7. Every
   reference resolves by **hash** against blobs ∪ records or not at all;
   nothing is fetched from a network.
7. `ok` = `root_found` ∧ no bad blobs ∧ every record verified ∧ no binding
   failed ∧ a report exists. A *missing* blob does not clear `ok` (it
   lowers the Score, visibly); a *wrong* one does.

The bundle is a transport, not a record: unsigned, no hash of its own; two
bundles with the same records are equivalent.

## 9. Pointer, key and topic namespaces — reference conventions, not protocol

The reference implementation keeps a mutable `PointerIndex`
(`namespace/key → ContentRef`) beside the immutable content store
(ADR-0005). Pointers are *discovery aids*: nothing a pointer says is trusted
until the record it names is fetched and verified.

| Pointer | Value | Set when | Trust only after |
|---|---|---|---|
| `thread/<root hash>` | newest version of the edit chain whose first version is `<root>` | every publish | walking `edit.previous` from the value reaches `<root>` |
| `supersedes/<version hash>` | the version that replaced `<version>` | every edit publish | value's `edit.previous.hash == <version>`; otherwise the walk stops with an error (`latest_version`). Last writer wins if two edits fork one version; the fork is visible in both records and is §6.9 `equivocation` material. |
| `drop/<reporter id hex>/<slot token hex>` | a sealed `IntakeEnvelope` (§5.15) | pre-allocated by the reporter (pointing at the blob `daylight.intake.slot-empty.v1`); written once by a source holding the invite (§5.17) | the envelope verifies and opens for the reporter. The token (32 random bytes, hex) is the only write guard on the dev seam; production is an owner-keyed Autonomi Pointer whose key travels in the invite. A slot is one-time: read or spoiled, never polled again. |

x0x KV store `daylight:directory/v1` (policy `self_keyed`: each agent may
write only under its own agent id): `<agent_id>` → the enrolling identity's
signed document; `<agent_id>/enrollment` → the signed enrollment. Every
read re-verifies: document self-certifying, enrollment signed by that
identity, enrollment names this agent, `agent_public_key` derives to the
agent id (§6.4). Source identities are never published here.

`daylight.civic/<publisher id hex>/index` → the archive's latest
`MeasureIndex` (§5.22), set by the operator fetcher on every list
change. Trust only after the index verifies and names the publisher you
expected.

Gossip topics `daylight.<kind>.v1` carry small JSON notices (a record's
`ContentRef`, its author, a timestamp; ≤ 2048 bytes; shape in
`daylight_x0x::notices`). Discovery only; every payload is re-fetched and
verified from content.

Autonomi backend (`daylight-storage`, feature `autonomi`): `address` is the
data map's XorName; a pointer is an owner-signed Autonomi Pointer at a BLS
key derived per `namespace/key` from a separate BLS owner key, targeting an
immutable chunk holding the `ContentRef` JSON. Binding that BLS key to a
Daylight identity is not yet a record field.

## 10. Out of scope, and change control

### 10.1 Deliberately not specified

- **Transport.** How records move (gossip, DMs, HTTP, a USB stick) is
  irrelevant to validity.
- **Storage backend.** `AutonomiAddress` is opaque; any store satisfying
  §6.1 works. Replication, payment and observed-time witnesses are
  backend concerns (the last one feeds §6.9 predicate 4 when it exists).
- **Key custody.** Keystores, wrapping keys, OS credential stores; the
  recovery kit is a convention (§3.6). A verifier sees only public keys.
- **UI and rendering.** The chain rule, chips, copy — `DESIGN_CONTRACT_*.md`.
- **C2PA internals.** Manifest bytes are opaque; `C2PA.verify` is whatever
  `c2pa-rs` says (S-3). Only how its three outcomes enter the report and
  the forgery predicate is specified.
- **Trust-propagation seeds and decay curves; escrow substrate** (S-9).
  Both sit behind interfaces with deterministic inputs from public records.
- **Tipping and x402.** `tip_split` is a signed statement of division; the
  rail is elsewhere. The platform fee is 0 by the absence of anywhere to
  put one.
- **The source plaintext format** beyond the reference `Submission`.

### 10.2 Known gaps in v1

Where a countersignature is carried (§5.14); attestation-forgery has no
publication member to reference (§6.9); `KeyRotation` equivocation has no
predicate (§6.9); revoked-key use needs an observed time no backend gives
(§6.9); peer/cross-platform decay shapes (§6.5); the 72-hour PANIC reversal
(§6.6); agent identities (§3.4). Detail in Appendix B.

### 10.3 Change control

- **New record type ⇒ new signing context** in `contexts::ALL`, and rows in
  §4.7, §5, §5.13 and §6 in the same change. No two types share a context.
- **Meaning change ⇒ `v` bump and new context** (§5.1); additive optional
  members do not.
- The five pillars, their order, and "no trust or money input to the
  Score" are locked by the North Star and ADR-0006; §7.2 constants change
  only by owner ratification (S-5).
- Accepted ADRs (0002, 0004, 0005, 0006) are immutable; contradicting one
  requires a superseding ADR first. ADRs 0007, 0009, 0010 are Proposed;
  §3.4 agents, §5.15/5.17 and §6.9 inherit that status.
- The code is the truth for shapes. A drift between this document and
  `crates/daylight-protocol` is a bug here; fix it in the change that
  touches the code. Cross-check every member name in §5 against
  `records.rs`, `discourse.rs`, `accountability.rs`, `signing.rs`, and the
  intake shapes against `crates/daylight-intake/src/{envelope,dropbox}.rs`.

---

## Appendix A — Test vectors

| What | Value |
|---|---|
| DST magic | `78 30 78 2e 65 78 74 65 72 6e 61 6c 2d 61 67 65 6e 74 2d 73 69 67 6e 2e 76 31` (26 bytes) |
| `signing_input("daylight.publication.v1", {"v":1})` | §4.1, 61 bytes |
| `BLAKE3("")` | `af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262` |
| `BLAKE3({"v":1})` | `a122c9c1c4a049739faab492b1836cad8d709d1215698427ba3592174b01743f` |
| `identity_id(0x01 × 1952)` | `142269de862f97f2be8747e53862d34d4e4f835cbeaab54d40afc8dcd7909123` → `1422 · 69de · 862f · 97f2`, `baku-carol-sustain-genre` |
| `identity_id(0x07 × 1952)` | `b33a43f99d037d66917524f389a6bd0db8a4a2c0d284e225005df2e903dbb226` → `b33a · 43f9 · 9d03 · 7d66`, `proceed-output-whatever-situate` |
| four words of `0x4f × 32` | `enormous-vincent-enormous-vincent` |
| Canonical JSON | the examples of §2.1 |

Signature vectors are not reproducible (hedged signing). The reference
ships a generator — `cargo run -p daylight-identity --example vectors` —
that emits, with fresh keys each run, canonicalization cases, hashes, the
DST bytes, real signed publication / attestation / challenge / identity
records with their canonical bytes and hashes, negative cases with the
expected error kind (`bad_signature`, `signer_mismatch`,
`context_mismatch`, `malformed_key_or_signature`, …), and a v1 bundle.
Foreign verifiers read every expectation from that file.

## Appendix B — Where the design contracts, the ADRs and the code disagree (as of this draft)

For implementers: what to expect from the reference versus what the design
documents say. Nothing here is resolved by this document.

1. **Four-word address is a 48-bit prefix.** `DESIGN_CONTRACT_VERIFICATION.md`
   says it "resolves … to the underlying PQC key"; the pinned encoder uses
   only the first 6 bytes (§3.3).
2. **`ForgedItem::attestation` has nothing to point at.** `Publication` has
   no attestation member, so "the attestation hash appears in the signed
   publication" (§6.9) can only hold for a future record version; ADR-0010's
   "a publication asserts an attestation" is unrepresentable in v1.
3. **`KeyRotation` equivocation is not a predicate.** `KeyRotation`'s doc
   says two rotations from one `from` are equivocation; `Offense::
   Equivocation` only accepts two publications or two identity documents,
   and the document form requires both to carry the accused's own `id`
   (§6.9). The retiring key's double-rotation is unpunishable today.
4. **Revoked-key use is unprovable today.** The predicate requires a
   storage-observed time; no `ContentStore` supplies one (§6.9).
5. **Seam numbering collision.** `daylight-accountability/predicates.rs`
   cites S-10 (no C2PA checker) and S-11 (recovery / rotation), while
   `docs/ARCHITECTURE.md` §7 uses S-10 and S-11 for the source-app shell
   and fixture backend. The C2PA seam is S-3; recovery is S-7.
6. **Duplicate invite context constant.** `daylight_intake::dropbox::
   INVITE_CONTEXT` still says it is "local to this crate until protocol next
   changes"; `daylight_protocol::contexts::INTAKE_INVITE` now exists with
   the same string. Harmless duplication; one should go.
7. **Peer issuer rule.** Contract: endorsers are "reporters with active
   credentials". Code: a `reporter` with **any** non-peer layer, including
   a self-attested domain (§6.5 step 6).
8. **Decay.** Contract names cross-platform TTL, press linear decay, peer
   half-life. Code: press linear only; one 7-day TTL for both off-network
   proofs; peer and outlet hold at 1.0 until expiry/revocation (§6.5).
9. **Score EDITS.** Contract: "logistic of (transparent − silent edits)";
   code: multiplicative 0.5 per broken link, retractions neutral (§7.3).
10. **Score STORAGE.** Contract: "binary 20/0, pinned to ≥ 3 nodes"; code:
    fraction of refs resolved (S-6). The Autonomi backend can now report a
    replication lower bound; the pillar does not consume it yet.
11. **Score CITATIONS.** `CitationCheck.kind` and the primary-source
    upgrade change the *report*, not the *number*; the contract's
    cross-check bonus is absent (§7.3).
12. **Score IDENTITY.** The 15/5 split and equal layer weights are code
    choices the contract leaves TBD (S-5).
13. **PANIC reversal.** Contract: reversible within 72 h by recovery
    countersignature. No record exists; v1 revocations are final (§6.6).
14. **Challenger kind and quote.** `kind ≠ source` is enforced at filing,
    not at verification; `quote` is never checked against the body (§6.7).
15. **`tip_split`** is validated on publish, not on verify (§5.2).
16. **`agent` identity kind** (ADR-0007) is not in `IdentityKind` (§3.4).
17. **Countersignature carriage** is unimplemented; `verify_countersign`
    does not check enrollment expiry/revocation or byline membership (§6.4).
18. ~~Kit id is not a content hash.~~ Resolved 2026-09-05: `kit_id` is now
    BLAKE3 of the canonical JSON of the sealed envelope.
19. **Contract copy** shows a hybrid key label and a four-word address with
    a digit (`silver-dawn-91-pinion`); both predate the pure-PQC decision
    and the 4096-word encoder. Stale copy, not shapes.
20. **`IdentityDocument.previous` without a rotation** is accepted by
    `verify_identity_document` (only `verify_key_rotation` checks the link);
    a directory or index that shows chains MUST call the latter (§6.3).
21. **Verifier coverage differs by implementation.** `packages/embed`
    (TypeScript) binds all fifteen contexts; `daylight_publish::signed::parse_any`
    (Rust) accepts six record kinds and refuses the rest as unsupported. On
    exported bundles the two agree byte-for-byte; a bundle carrying a bond,
    proof, rotation or intake record verifies in the browser but is refused by
    the Rust index until `parse_any` grows.
