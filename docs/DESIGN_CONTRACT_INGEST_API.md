# DESIGN_CONTRACT — Public Ingest API

> Contract for the public ingest API. Derives from `docs/northstar/NORTH_STAR.md` (Pillar 1 + "Not a CMS or editor") and `CLAUDE.md` phase D-4 + D-14. Conflict resolves to NORTH_STAR.

## What this API does

Accepts an article + manifest from a Daylight identity and publishes it to Autonomi with a verifiable provenance chain. **Daylight is not a CMS or editor.** Reporters author in Google Docs / Notion / Markdown CLI / their tool of choice and use this API to publish.

## What this API is NOT

- Not an editor. No collaborative drafting, no version control beyond the published edit history.
- Not a CMS. No content management interface, no scheduling, no preview environments.
- Not a media transcoder. Capture provenance comes in via C2PA on the source file; the API does not re-encode and does not strip manifests.
- Not an authentication broker. Authentication is identity signature via `daylight-identity` (saorsa-pqc ML-DSA-65). No password / JWT / OAuth flow.

## Reference integrations (P1)

- **Markdown CLI** — primary. `daylight publish article.md` from a terminal. Lowest-friction path for working reporters.
- **Google Docs** — export-as-Daylight add-on. Reads the doc + comments / suggestions, builds the publication envelope, calls the API.
- **Notion** — export-as-Daylight. Same pattern.

Reference integrations are documented separately. This contract defines the API itself — the wire surface that every reference integration calls.

## Endpoint shape

The endpoint is exposed by `daylight-ingest`, addressable via x0x service-bus (preferred) or HTTPS for non-x0x consumers (e.g., a static Google Docs add-on calling from the user's browser).

**No HTTPS protocol fallback for the x0x path.** The goal explicitly says `ant-quic` transport for x0x-to-x0x; HTTPS is only the fallback for the legacy-tooling reference integrations until those tools can call x0x natively.

## Publication envelope (structural — algorithmic details TBD)

```rust
pub struct PublicationEnvelope {
    pub identity:    DaylightIdentityRef,    // who is publishing
    pub article:     ArticleBundle,          // article content + media + manifests
    pub edit_basis:  Option<AutonomiAddress>, // previous version, if an edit
    pub timestamp:   chrono::DateTime<chrono::Utc>,
    pub signature:   Vec<u8>,                // ML-DSA-65 sig over the canonical-encoded envelope
}

pub struct ArticleBundle {
    pub title:      String,
    pub body:       ArticleBody,             // Markdown or structured JSON
    pub media:      Vec<MediaItem>,          // each carries its C2PA manifest
    pub citations:  Vec<Citation>,           // structured links to primary sources
    pub byline:     Vec<DaylightIdentityRef>, // co-bylines are explicit
    pub language:   LanguageTag,             // BCP-47
    pub translation_of: Option<AutonomiAddress>, // points to source-language article (D-11)
}

pub struct MediaItem {
    pub address:   AutonomiAddress,
    pub mime:      String,
    pub c2pa:      Option<C2paManifest>,     // None means no verified capture chain
    pub role:      MediaRole,                // primary photo, supporting, archival, etc.
}

pub struct Citation {
    pub claim:     String,                   // the factual claim being cited
    pub target:    CitationTarget,           // Daylight article, Autonomi address, external URL
    pub kind:      CitationKind,             // direct primary, archival, secondary, etc.
}
```

All these types live in `crates/daylight-protocol` (pure serde, no tokio).

## Verification on ingest

The ingest endpoint verifies before storing:

1. **Identity signature.** ML-DSA-65 over canonical-encoded envelope. Bad sig → reject.
2. **C2PA manifests** (where present). Cryptographic chain re-verified; manifest tampering → reject.
3. **Edit basis chain** (where `edit_basis` is set). Previous version must exist and must be by the same identity (or co-byline with an explicit signed delegation event). Broken chain → reject.
4. **Citation target existence.** Soft-check: existence is verified at publication time; later disappearance is captured in the citation graph but does not invalidate the article.

Verification failure modes are logged via `daylight-protocol::IngestError` with explicit categories. The reference integrations surface these as actionable copy.

## Storage

The verified envelope is stored in Autonomi:

- The envelope itself at one content-addressed location.
- Media items at their own content-addressed locations (referenced from the envelope).
- A signed publication event written to the publisher's identity stream — this is what the citation graph indexes.
- An edit-history append for the byline + article-thread.

**No `localStorage` / `sessionStorage` / `IndexedDB` / local `fs` writes outside the Autonomi adapter** — verifier invariant `no_browser_persistence_outside_autonomi`.

## Edit history

- Every edit re-runs ingest as a new envelope with `edit_basis` set.
- The previous version is **not overwritten**. Both versions remain content-addressable on Autonomi.
- The edit-history chain is the canonical record. The article's "current" rendering reflects the latest verified envelope; older versions remain visible via the diff viewer.
- Public scrubbable — readers can step through every edit.

## Translation provenance (D-11)

When `translation_of` is set, ingest verifies the source-language envelope exists and is itself a valid publication. Translator identity is treated as a byline; reader UI shows both manifests via the same attestation chip pattern.

## Rate limits and abuse

The public ingest API is rate-limited by `daylight-agent` at the consumer's local x0x agent — not server-side. Local-first means: no central rate limiter. Abuse signals propagate via the citation graph and `decaying web-of-trust` attestation system.

## Open items (owner sign-off required)

- [ ] Canonical encoding of the envelope for signature (CBOR vs. canonical-JSON vs. custom). Affects bytes-on-wire and ML-DSA-65 sig domain separation; **owner decides**.
- [ ] Edit-history retention policy. Default: forever (Autonomi is permanent storage). Confirm no exception cases.
- [ ] Maximum article body size (in bytes) before requiring chunked publication. Affects 2G-functional read goal; **owner decides** based on expected article length distribution.
- [ ] Citation `CitationKind` enum values. Provisional: `direct_primary`, `archival`, `secondary`, `quote_attribution`, `data_source`. Confirm or revise.
- [ ] Whether the ingest API publishes an OpenAPI doc at a well-known location. Pros: ecosystem-friendly. Cons: implies HTTP-first thinking and conflicts with the x0x-native posture. **Owner decides.**
