# Daylight Architecture

> Derives from [`northstar/NORTH_STAR.md`](northstar/NORTH_STAR.md); the North
> Star wins on conflict. Decisions are recorded in [`../adr/`](../adr/). This
> document is the current-state map: what exists, how the pieces fit, what is
> a stub, and what comes next. The plan to completion is
> [`PRODUCT_PLAN.md`](PRODUCT_PLAN.md); the record format a third party can
> implement from is [`spec/DAYLIGHT_RECORDS_V1.md`](spec/DAYLIGHT_RECORDS_V1.md).
> Rewritten 2026-09-05 after the honesty-first build.

## 1. The shape

Three programs and one library share one Rust workspace and one pnpm
workspace:

- **`apps/daylight`** — reader and reporter. Vite/React frontend on a
  `Backend` seam; Tauri 2 shell (desktop, iOS, Android) whose commands
  delegate to `daylight-app-core` (feed, article evidence, live preflight,
  publish, dead-drop inbox, attestation ladder, discourse, outlet console,
  recovery, rotation, PANIC, and the mobile daemon lifecycle). Embeds x0xd.
- **`apps/daylight-source`** — source intake. Mobile-first, calm by mandate,
  ephemeral identity only; commands delegate to `daylight-source-core`
  (invite parse, JPEG/PNG metadata stripping, seal, offline queue, duress).
- **`packages/embed`** — the browser verifier and chain-rule renderer for
  any website: RFC 8785, BLAKE3 and ML-DSA-65 in TypeScript, verifying the
  same publication bundle the CLI exports. No daemon, no identity.
- **`packages/ui`** — shared React components (chain rule, chips, evidence
  panel) and the design tokens.
- **`crates/daylight-hooks`** — platform hooks for the open verification
  toolkit (ADR-0016, ADR-0017 Proposed): the `daylight-mastodon-bot` reply
  bot and the `daylight-bsky-labeler` Bluesky labeler. Both run
  `daylight-verify` + `daylight-c2pa` over media. The labeler's secp256k1
  key is the only classical key in Daylight and signs public atproto labels
  only; the crate depends on no identity, publishing, storage or mesh
  crate (`tests/boundary.rs`).

```
 apps/daylight ──► daylight-app-core ──┐        apps/daylight-source ──► daylight-source-core
                                       │                                          │
        ┌──────────────┬───────────────┼──────────────┐                           │
        ▼              ▼               ▼              ▼                           ▼
 daylight-trust  daylight-publish  daylight-accountability  daylight-x0x    daylight-intake
   (evidence)     (chain, index,     (bonds, predicates,    (directory,     (dead-drop, queue,
        │          discourse,         MemoryEscrow)          notices,        duress)
        │          bundles)                 │                enrollment)          │
        │              │                    │                                     │
        └──────► daylight-score ◄───────────┘  (never reads trust or bonds)       │
                       │                                                          │
                 daylight-storage  (ContentStore + PointerIndex) ◄────────────────┘
                       ├─ MemoryStore · DevFsStore
                       └─ AutonomiStore   (feature `autonomi`)
                       │
                 daylight-identity (keys, keystore, enrollment, rotation, recovery)
                       │
                 daylight-protocol (records, RFC 8785, DST, hashes)   ◄── packages/embed (TS port)
```

`daylight-protocol` has no dependency on anything else and no I/O. Three
layers, kept apart on purpose (`PRODUCT_PLAN.md` §1): **provenance** (the
Score, deterministic), **trust** (attestation stacks and a public
propagation, evidence), **accountability** (bonds a proof can take,
enforced). The Score never reads the other two.

## 2. The chain, as records

| Pillar | Record | Verified by |
|---|---|---|
| Capture Provenance | `MediaItem.c2pa_manifest` | `daylight-publish::C2paVerifier` (c2pa-rs wrapper, F-4; S-3) |
| Storage Integrity | `ContentRef { hash, address }` on every blob | `daylight-storage::fetch_verified` |
| Identity Verification | `IdentityDocument`, `DeviceEnrollment`, `KeyRotation`, `Attestation`, `Revocation` | `daylight-identity::verify_*`, `daylight-trust::stack` |
| Edit Integrity | `Publication.edit → EditBasis`; `supersedes/<hash>` pointers | `daylight-publish::verify`, `latest_version` |
| Citation Density | `Citation { claim, target, kind }`; `PublicationKind::PrimarySource` | `daylight-publish::verify_with` (institution upgrade) |

Beside the chain, never inside the Score:

| Layer | Records | Crate |
|---|---|---|
| Discourse (ADR-0012) | `Challenge`, `Response`, `Forecast`, `ForecastResolution` | `daylight-publish::{discourse,index}` |
| Trust | `Attestation` × 5 layers, `Revocation` | `daylight-trust` (stack + EigenTrust, fixed-point, seeds public) |
| Accountability (ADR-0010) | `Bond`, `SlashProof` (5 offenses) | `daylight-accountability` |
| Intake (ADR-0009) | `Invite`, `IntakeEnvelope` | `daylight-intake` |

Every record is `SignedRecord<T>`; signature = ML-DSA-65 over
`DST("daylight.<type>.v1", JCS(record))`; content hash = BLAKE3 of
`JCS(SignedRecord)`. Fifteen contexts in `contexts::ALL`. See ADR-0004 and
the spec.

## 3. Identity

Two keys, one principal (ADR-0002). The **identity key** (ML-DSA-65 +
ML-KEM-768, sealed under a wrapping key) signs everything that is said;
the **device agent key** (x0xd) signs transport and countersigns via
`POST /agent/sign` under the same DST. Rotation is authenticated by the
retiring key (`KeyRotation`, ADR-0011); recovery is a Shamir kit over a
sealed copy (`RecoveryKit`, threshold-of-total, default 3-of-5). Sources
get a `kind: Source` identity that lives only in memory.

## 4. x0x

`daylight-x0x` (ADR-0003): embedded x0xd as instance `daylight` per app,
or an external `x0xd --name daylight` found by discovery. Verified live in
F-1 (`tests/embedded.rs`):

| Need | Primitive |
|---|---|
| Device enrollment + countersignatures | `GET /agent/card` (signing key), `POST /agent/sign`, `/agent/verify` |
| Directory | `self_keyed` store `daylight:directory/v1`: `<agent_id>` → identity document, `<agent_id>/enrollment`; foreign-prefix writes are 403; every read re-verified |
| Notices | pointer-only `Notice` (≤ 2 KiB) on `daylight.{publications,attestations,challenges,corrections,forecasts}.v1` |
| Source continuation channels | throwaway instances (`ThrowawayInstance`, fresh agent id, wiped after) + durable DMs (F-4) |
| Same-machine IPC | `local:` topics |

Article bytes never travel over gossip. Baseline: `.claude/skills/x0x/SKILL.md`.

## 5. Storage

`daylight-storage` (ADR-0005): `ContentStore` + `PointerIndex`. Backends:
`MemoryStore`, `DevFsStore`, and `AutonomiStore` behind feature `autonomi`
(`autonomi = 0.10.2`: `data_put_public`/`data_get_public`; pointers are
BLS-owned Autonomi Pointers whose child keys derive from
`blake3("namespace/key")`; reads need no wallet; writes take a `Payer`).
Live behaviour is exercised only by an ignored test with a peer list.

## 6. Publishing, scoring, discourse, accountability

`daylight-publish::publish` stores media and manifests, signs, stores,
moves `thread/<root>` and sets `supersedes/<previous>` so a correction is
discoverable from any earlier version. `verify_with` produces the
`VerificationReport`; `daylight-score::compute` maps it to five 0..20
pillars (constants provisional, S-5). `discourse` files and verifies
challenges, responses, forecasts and resolutions with their signer
bindings. `index::RecordIndex` is the per-device index of verified records
answering versions, challenges, responses, forecasts, coverage (who cited
this primary source) and a byline's track record as counts with links.
`bundle` exports and verifies a self-contained bundle offline.

`daylight-trust` evaluates an identity's five-layer stack from records
(issuer rules, revocation, decay, off-network proofs supplied by the
caller) and runs a deterministic fixed-point EigenTrust over endorsement
edges from public seeds, with `explain()` for "how is this computed".

`daylight-accountability` signs bonds and proofs, runs the five predicates
as pure functions that fail closed, and slashes on `MemoryEscrow` only.
`score_invariant.rs` asserts bonded, unbonded and slashed identities
score byte-identically.

`daylight-intake` is the dead-drop: reporter pre-allocates slots; the
invite (QR payload) carries the slot and the reporter's keys; the source
seals to the reporter's KEM key (AAD-bound header), writes to storage,
never contacts the reporter's agent; offline queue holds only ciphertext;
duress passcode wipes.

The `daylight` CLI exposes all of it: `identity init/show/export`,
`publish` (articles and `--kind primary-source`, `--cite`), `get`,
`verify`, `score`, `history`, `versions`, `challenge`, `respond`,
`forecast`, `resolve`, `record`, `coverage`, `bundle export/verify`,
`ingest`.

## 7. What is real and what is a seam

Every pre-production seam has a row here and a code comment pointing at it.
Renumbered 2026-09-05; the old S-10/S-11 collisions are gone.

| Row | Seam | Where | Production target | Trigger |
|---|---|---|---|---|
| S-1 | `DevFsStore` is the default backend; `AutonomiStore` is feature-gated and unverified on a network | `crates/daylight-storage` | apps enable `autonomi` and select by config; live-testnet CI lane | F-1 close-out |
| S-2 | `FileWrappingKey` for the identity wrapping key in the CLI and the core default. **2026-09-05:** both shells pass `Keystore::Os` (feature `os-keystore`) and build with it on macOS + iOS; identity creation through the OS keystore not yet exercised on a physical device | `daylight-cli`; `daylight-app-core` default | on-device identity creation + Keychain read-back confirmed by a tester | TestFlight round 1 |
| S-3 | **Narrowed 2026-09-26:** app-core verifies with `daylight_c2pa::C2paRsVerifier` (c2pa-rs, C2PA trust list, ADR-0014); `daylight_c2pa::C2paIntegrityCheck` exists for accountability but `evaluate_proof`'s default still uses `NoC2paCheck`, and the CLI and `verify_bundle` still pass `NoC2paVerifier` | `daylight-accountability`, `daylight-cli`, `daylight-publish::bundle` | pass the c2pa-rs checkers everywhere | F-4 |
| S-4 | Claim proxy: 250 words ≈ 1 claim | `daylight_score::constants::WORDS_PER_CLAIM_PROXY` | explicit claim annotations | F-5 |
| S-5 | Score, trust-stack and propagation constants provisional | `daylight_score::constants`, `daylight_trust::{stack,propagate}::constants` | owner-ratified values (ADR) | owner |
| S-6 | Storage pillar ignores replication depth; `AutonomiStore::replication_depth` is a one-read lower bound | `daylight_score::storage`, `autonomi_store.rs` | replica/storage-proof query | autonomi client |
| S-7 | Recovery shares are files the reporter hands over; no sealed distribution to guardians | `daylight-identity::recovery` | shares sealed to guardian KEM keys over DMs / Autonomi | F-3 |
| S-8 | **2026-09-05:** both shells build for `aarch64-apple-ios-sim` and `aarch64-apple-ios` (signed archives, team A96ETK5726) and a notarized macOS release; the embedded daemon boots on the iOS simulator (on-device log confirms x0xd 0.41.1 up). Still unverified: suspend → quiesce → resume → heal on a physical device, local-network permission behaviour, Android | `apps/*/src-tauri`, `daylight-x0x` | physical-device run through one background/resume cycle with the Settings diagnostics tail showing quiesce + heal | TestFlight round 1 |
| S-9 | Accountability escrow is `MemoryEscrow`; bond chips render only from example data | `daylight-accountability::escrow` | `AutonomiTdlEscrow` once TDL exposes stake/slash-on-proof (owner 2026-09-05: wait for TDL) | TDL |
| S-10 | `RevokedKeyUse` needs a storage-observed time no backend supplies → NotProven by default | `EvaluationOptions::observed_at` | Autonomi first-seen time read by the driver | F-1 |
| S-11 | Sybil / issuer-fraud intersection covers device and bond-funding records only | `daylight_accountability::predicates::intersection` | recovery-set records | F-3 |
| S-12 | `RecordIndex` is a per-device JSON cache; nothing rebuilds it from the mesh yet | `daylight-publish::index` | fill from gossip notices + Autonomi reads in `daylight-app-core` | F-1 close-out |
| S-13 | `supersedes/<hash>` is last-writer-wins on a fork | `daylight_publish::publish` | fork = equivocation proof (ADR-0010) | F-6 |
| S-14 | `verify_bundle` runs with no C2PA verifier and no attestation records | `daylight-publish::bundle` | S-3 + attestations carried in bundles | F-3, F-4 |
| S-15 | CLI `--cite <url>` archives nothing at publication | `daylight-cli` | archive-at-publish through storage | F-5 |
| S-16 | Metadata stripping: intake ships `NoopStripper`; source-core strips JPEG/PNG only | `daylight-intake::envelope`, `daylight-source-core` | full stripper (video, PDF, DOCX) | F-4 |
| S-17 | Slot write authority is token unguessability; `PointerIndex` has no per-key ownership | `daylight-intake::dropbox` | owner-keyed Autonomi pointer per slot, secret in the invite | F-1 close-out |
| S-18 | Duress hashes are fast keyed BLAKE3; secure delete is overwrite-then-unlink | `daylight-intake::duress`, `fsutil` | memory-hard KDF + OS secure element; FDE + key destruction | F-4 |
| S-19 | Directory lookups ignore revocations | `daylight-x0x::directory::is_current` | check F-3 revocation records | F-3 |
| S-20 | Agent-id derivation reproduced from ant-quic (`SHA-256("AUTONOMI_PEER_ID_V2:"‖pk)`) | `daylight-x0x::enroll` | an x0x route returning the signing key | every x0x bump |
| S-21 | Off-network proofs (domain `/.well-known/daylight`, cross-platform `rel=me`) are supplied by the caller, never fetched | `daylight-trust::ExternalProof` | fetchers in `daylight-app-core` with the one-TTL rule replaced by per-layer TTLs | F-3 |
| S-22 | BLS pointer-owner key is not bound to a Daylight identity | `daylight-storage::PointerOwnerKey` | an identity-document field signed by the ML-DSA key | F-1 close-out |
| S-23 | TypeScript mirrors of the Score math and the verifier | `packages/embed/src/score.ts`, `apps/daylight/src/lib/score.ts` | interop vectors in CI keep them honest; app preflight moves to the core | ongoing |
| S-24 | `FixtureBackend`s carry example data for both apps in the browser | `apps/*/src/backend/FixtureBackend.ts` | `TauriBackend` over the core crates (kept for tests) | F-2 |
| S-25 | Tipping returns an x402 intent (0% fee) and executes nothing | `daylight-app-core` | x402 client + USDC on Base; iOS external link | F-5 |
| S-26 | Endorsement/attestation *requests* have no protocol record; sent as DMs or shared JSON | `daylight-app-core` | a `Request` record type + context | F-3 |
| S-27 | Source core has no scanner; the shell supplies the invite payload (a ~9 KB QR needs structured-append or a link) | `daylight-source-core::scan_invite` | Tauri barcode plugin / desktop paste; a shorter invite via directory lookup + slot | F-4 |
| S-28 | Source app's default store is a DevFs directory on the source's own device, which no reporter can poll; with `autonomi` the source has no payer so every submit reports queued | `daylight-source-core::StorageConfig` | Autonomi per the invite's `store_hint` with reporter-pre-funded slots (S-17) | F-4 |
| S-29 | A passcode without a duress code stores a random placeholder duress hash | `daylight-source-core::set_passcodes` | optional-duress variant of `PasscodeHashes` | F-4 |
| S-30 | `resolve_ref` falls back to the hash as the address when no locator is known | `daylight-app-core::resolve_ref` + locator map | addresses carried by notices, citations and bundles | F-1 close-out |
| S-31 | PANIC's 72-hour reversal window is reported, not enforced; a document revocation is final | `daylight-app-core::identity::panic` | quorum-signed restoration record | F-3 |
| S-32 | RSS subscriptions are stored, never fetched | `daylight-app-core::feed` | feed fetcher | F-5 |
| S-33 | No continuation channels; `reply_channel` refuses (dead-drop is one-way) | `daylight-app-core::inbox` | throwaway-instance DMs (`ThrowawayInstance`) | F-4 |
| S-34 | Machine attestations cannot be labelled: no protocol marker for a machine issuer | `daylight-app-core::views::byline_stack` | an issuer marker per ADR-0007 (an `Agent` identity kind) | F-3 |
| S-35 | Shell has no `stage_media` command; drafts carry media metadata only. **2026-09-26:** raw-bytes `stage_media` command added and the Desk stages on attach (media, reference images, Apple credentials); not yet exercised in a built shell | `apps/daylight/src-tauri` | file-pick command calling `AppCore::stage_media` | F-2 |
| S-36 | Capture tier 2 vs 3 inferred from the declared C2PA source type (certificates don't mark capture hardware) | `daylight_c2pa::C2paReport::tier` | a signer-class signal from the C2PA trust program or device attestation | owner / F-4 |
| S-37 | Content claims are indexed only from records a client already holds; no registry shards are published or fetched. **2026-09-26:** claim batches built (`daylight_publish::claims_registry`, `NoticeKind::ClaimBatch`); shared and imported by ref from Settings; nothing fetches announced batches automatically until the notice consumer exists (S-12) | `daylight_verify::claims::ClaimIndex`, `daylight_publish::index::RecordIndex::content_claims` | fingerprint-prefix shards on Autonomi, announced over x0x gossip, downloaded whole so lookups stay local (ADR-0016) | F-3 |
| S-38 | No Apple Reference Image verifier exists: Apple has not documented the credential or published roots, so `UnavailableAppleVerifier` reports every credential as "verify on an Apple device" on every platform | `daylight_publish::capture::UnavailableAppleVerifier`, `daylight-app-core` `Inner.apple` | native iOS/macOS 27 adapter via `AppCore::set_apple_verifier`; an off-Apple verifier if Apple publishes roots (ADR-0018) | iOS/macOS 27 + Apple docs |
| S-39 | Revocation lists are only loaded when handed to the core; nothing fetches Apple's list or relays it over `NoticeKind::RevocationList`, and the refresh timer is not scheduled | `daylight_publish::capture::RevocationCache`, `AppCore::load_revocation_list` | a relay fetch every 6 h + gossip pointer; readers load the whole list | with S-38 |
| S-40 | Witness receipts are signed only by explicit command or the `on_publication_notice` hook, which nothing calls yet (no notice consumer, S-12); witness selection and tolerance are proposals (ADR-0019, Conflict 14) | `AppCore::{witness_publication, on_publication_notice}` | the notice consumer calls the hook; owner confirms Conflict 14 items 1, 2, 5 | F-1 close-out + owner |
| S-41 | Forks, witness times, ledger events and claim flags come from the records this device holds; claim flags on the ledger match exact bytes only (no PDQ without the media bytes) | `daylight-app-core::provenance`, `article::version_entries` | index fill from the mesh (S-12); PDQ keys stored beside media refs | F-1 close-out |
| S-42 | A withheld reference's commitment salt lives only in the reporter's local state; losing the device loses the ability to reveal | `daylight-app-core` `LocalState.reference_salts` | include salts in the sealed recovery kit | F-3 |
| S-43 | The source app does not yet ask whether to link the source's device (a calm-by-mandate surface; needs the calm-pass review). The desk records the choice per item and defaults to "don't link" | `apps/daylight-source`; `DraftMedia.source_links_device` | one calm question in source intake, carried in the submission | calm-pass + owner |
| S-44 | "Check this" share action untested on any device or simulator: the iOS `DaylightShare` extension (never compiled; the checked-in `.xcodeproj` predates it until `xcodegen generate`), the responder-chain `open(_:)` from a Share extension (undocumented by Apple, possible App Review question), whether Photos hands over the original HEIC/JPEG with C2PA intact, the `main.mm` → `DAYLIGHT_SHARE_INBOX` App Group hand-off, and the Android `ACTION_SEND` handler (not applied: no `gen/android`; EXIF location redaction may alter bytes). TestFlight builds sign the extension with its App Group, and `scripts/testflight-upload.sh` checks it in the IPA (2026-11-08) | `apps/daylight/src-tauri/{src/share.rs, gen/apple/DaylightShare, gen/apple/Sources/daylight-app/main.mm, mobile/android}` | device run of `docs/dev/mac-session.md` §2a "Check this" (signed fixture reads signed); Android applied after `cargo tauri android init` | F-2 |
| S-45 | Platform hooks are tested only against fake Mastodon / atproto APIs; `RestMastodon`, `HttpFetcher` and the labeler's PDS/PLC reads have never run against a live instance, and no relay or Bluesky client has consumed the labels | `daylight_hooks::{mastodon::RestMastodon, fetch::HttpFetcher, bluesky::Labeler}` | a run against a test Mastodon instance and a test labeler account, with a client subscribed to the labeler (ADR-0017) | owner accepts ADR-0017 / D-16 |
| S-46 | The labeler's label log is in memory only: a restart forgets every label and restarts `seq` at 1 | `daylight_hooks::bluesky::store::LabelStore` | an append-only on-disk log (public labels, not article data) with `seq` preserved across restarts | before the labeler is announced |
| S-47 | The hooks' SSRF guard refuses non-HTTPS URLs and literal private / loopback IPs only; a hostname that resolves to a private address (DNS rebinding) is not blocked | `daylight_hooks::fetch::check_url` | resolve-then-connect with the resolved IP checked (custom `reqwest` resolver) | before either hook runs on shared infrastructure |
| S-48 | The labeler checks only posts its operator submits to the loopback `/check` endpoint, by DID-form `at://` URI; no `com.atproto.moderation.createReport` intake (needs atproto service-auth JWT verification), no handle resolution, no firehose | `daylight_hooks::bluesky::{server::admin_router, parse_post_uri}` | report intake with service-auth verification, so readers can ask for a check from their Bluesky client | D-16 |
| S-49 | Both hook binaries run without claims: `Inspector::default()` has no `ClaimIndex`, so re-shared copies with stripped metadata always read "no provenance" | `daylight-hooks` binaries | load registry shards (S-37) into `Inspector::with_claims` | S-37 |
| S-50 | **Narrowed 2026-11-08 (ADR-0025):** no alert travels. Each device fetches bills from govinfo.gov and works alerts out from the record it held and the new one; they stay on the device. What is left: no civic follows yet, so every alert for a held bill shows (no `SubscriptionScope` filter), and no OS notifications | `daylight_app_core::civic_feed` | per-device civic follows (`daylight_civic::alerts::Subscription`) filtering `civic_alerts`, then OS notifications | owner: which follows to offer first (Conflict 22 item 3) |
| S-51 | **Narrowed 2026-11-08 (ADR-0025):** the core fetches bills from govinfo.gov (`civic_refresh`, hourly on resume and on demand), stores records and texts through `daylight-storage`, signs each text with this install's identity, and serves them from `bill(id)`, `bill_version_diff(id, index)` and `civic_list()`. What is left: US Congress only, House roll calls only through the URLs the status file names; the sample bill (placeholder texts, fictional ledger, self-attested stance) is still served on its own route; fetched bills carry no constituent counts or ledger rows; the held list is bookkeeping in `state.json`, not the record index; at most 40 bills per check and 250 held | `daylight_app_core::{civic, civic_feed}`, `daylight_civic::govinfo` | counts and ledger from signed stances and votes; more adapters (ADR-0023) each with its hosts in a new ADR; drop the sample | C-2 (pressure layer) |
| S-52 | Senate roll calls name members by LIS id; the bioguide crosswalk is a JSON file the operator supplies (`--lis-crosswalk`) | `daylight_civic::votes`, `daylight bill votes` | the unitedstates/congress legislators file, hashed and stored like a bill text | C-4 |
| S-53 | **Narrowed 2026-11-08 (ADR-0025):** keyed sources (Congress.gov API, FEC) and senate.gov are reached only from the CLI (`daylight bill fetch/sync/votes/fec`); readers fetch keyless govinfo.gov and clerk.house.gov themselves. Fixtures stand in for live responses in tests. Senate XML is WAF-blocked from this environment, and FEC and Congress.gov rate-limit `DEMO_KEY`. **2026-11-08:** the scheduled fetcher is built (`daylight bill sync`, `scripts/civic-sync/`). It signs with the Daylight Civic identity and writes records, an index and alerts to local files, and has only run against fixtures. | `crates/daylight-cli/src/{bill,bill_sync}.rs`, `daylight_civic::sync`, `crates/daylight-civic/tests/fixtures/` | the fetcher publishes its signed `BillVersionRecord`s and index to the mesh (ADR-0020 §5, S-50) | first live run on the owner's Mac; mesh delivery (S-50) |
| S-54 | Places with no Open Civic Data id yet may use a Daylight-namespaced division type (`daylight_*`) under the OCD grammar; none is used yet | `daylight_civic::measure::{DivisionId, DAYLIGHT_TYPE_PREFIX}` | an upstream OCD id for the place, then a mapping record from the Daylight id | first adapter for a place without OCD ids |
| S-55 | People are keyed by `person_ids` only on `Sponsor`; votes (`VoteRecord`, `PublicFigure`), funding links and `SubscriptionScope::Sponsor` still join people by bioguide id, so they work for the US Congress only | `daylight_civic::{response, votes, funding, alerts}` | `PersonIds` on each, joined by any shared scheme | second adapter (Open States / UK Parliament) |
| S-56 | The operator fetcher's archive witness (`MeasureSnapshot`, `MeasureIndex`, the `daylight.civic/<id>/index` pointer) is written to a DevFs folder on the owner's Mac only, and nothing yet compares it with what readers fetched | `daylight-cli` `bill sync` (`DevFsStore`); `daylight_civic::delivery` | the archive on Autonomi, and a check that flags a government text that changed after the archive first saw it | owner, after first live run |
| S-57 | Government PDF signatures (rung 1) are checked against one pinned root, DigiCert Assured ID Root CA, with no revocation check (CRL, OCSP, or the revocation data embedded in the PDF); the signer is named from its certificate, and only US federal bills are covered. Each new version's PDF is fetched and kept (a first check of about 40 bills stored about 14 MB on 2026-11-08) | `daylight_civic::official_pdf::{GPO_ROOTS, verify_pdf_signature}`; `daylight_app_core::civic_feed::official_copy` | revocation checked from the embedded data, roots per adapter in each source's ADR, a Wi-Fi-only or size limit for PDFs on mobile networks | next civic adapter; owner: mobile data limit (CIVIC_GLOBAL_PLAN open question) |
| S-58 | x0xd keeps its ML-DSA-65 / ML-KEM-768 agent keys and API token unencrypted under `Library/Application Support/x0x-daylight/`, which iOS includes in device backups (upstream behaviour, found 2026-09-05) | `apps/daylight/src-tauri/gen/apple/Sources/daylight-app/main.mm` marks both candidate `x0x-daylight` directories excluded from backup before Rust starts (2026-12-04; the source app runs no x0xd) | a physical device shows the directory excluded (`xattr`/Files backup size), or x0x seals the keys upstream | before the reader's first external TestFlight build |

## 8. Phases

Vertical slices; each ends with something a person can run. Reordered
2026-09-05 for the honesty-first plan (`PRODUCT_PLAN.md` §5): signed
primary sources, correction binding and source protection came first.

| Phase | State | Remaining |
|---|---|---|
| F-0 Foundation | done | — |
| F-1 Real substrate | substrate built (Autonomi feature, directory, notices, enrollment, bundles) | live-network run; index fill from mesh (S-12); slot ownership (S-17); pointer-key binding (S-22) |
| F-2 App shells | frontends + cores + Tauri scaffolds built | device builds on a Tauri host (S-8); OS keystore default (S-2) |
| F-3 Trust | records, stack, propagation, rotation, recovery, challenges built | share distribution (S-7), revocation-aware directory (S-19), proof fetchers (S-21), request record (S-26) |
| F-4 Capture + sources | dead-drop, queue, duress, JPEG/PNG stripping built | c2pa-rs (S-3), signed in-app capture, full stripper (S-16), hiding transport (owner) |
| F-5 Reader surface + economics | feed, filters, coverage, evidence panel, institution publishing built | claim annotations (S-4), archive-at-publish (S-15), x402 tipping (S-25), Docs/Notion add-ins |
| F-6 Accountability | records, predicates, memory escrow built | TDL escrow (S-9), observed time (S-10), recovery-set intersection (S-11) |
| F-7 Hardening | — | external audit, reproducible builds, store submissions, Daylight-run bootstrap peers |
| C-1..C-6 Civic layer (ADR-0020, parallel to F-*) | `daylight-civic`, CLI `bill`, core `bill`, reader `/bill/:id` built; 78 crate tests | civic follows (S-50), counts for fetched bills and more adapters (S-51), LIS crosswalk (S-52), first live run of the archive fetcher (S-53), archive on Autonomi (S-56); owner: Conflicts 17–19 |

## 9. Open questions

Owner decisions, all listed in `PRODUCT_PLAN.md` §8: ADR-0007, 0008,
0009 (transport order), 0010, 0011, 0012; S-5 constants; slashed-fund
destination; third-party bonding UI; default trust seeds. Spec Appendix B
lists twenty code-vs-contract divergences to close or ratify.
