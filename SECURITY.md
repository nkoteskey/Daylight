# Security policy

Daylight's job is to make provenance claims checkable, so a flaw that lets
someone forge, hide or misreport that evidence is a security issue even if
nothing crashes.

## Reporting a vulnerability

**Do not open a public issue.** Report privately through GitHub Security
Advisories: open the repository's **Security** tab and choose **Report a
vulnerability**. Include what you found, how to reproduce it, and the
commit you tested.

You will get an acknowledgement as soon as the maintainers see the report.
We will agree a fix and a disclosure date with you, and credit you in the
advisory unless you would rather not be named.

## Scope

In scope, with the highest priority:

- **Cryptography and identity:** `crates/daylight-identity` (ML-DSA-65 /
  ML-KEM-768 via `saorsa-pqc`, keystore, device enrollment, key rotation,
  Shamir recovery) and the signing input in `crates/daylight-protocol`
  (RFC 8785 canonical JSON, domain-separated signatures, hashes).
- **Provenance and verification:** `crates/daylight-publish` (chains, edit
  history, witnesses, forks), `crates/daylight-verify`,
  `crates/daylight-verify-wasm`, `crates/daylight-c2pa`, `crates/daylight-score`
  and the browser verifier in `packages/embed`. Examples: a record that
  verifies when it should not, a signature accepted for the wrong signer or
  context, an edit that rewrites history without detection, a Score that
  can be inflated without the underlying evidence.
- **Source safety:** `crates/daylight-intake` (sealed envelopes, invites,
  duress wipe), where a flaw could expose a source.

Also in scope: the other crates, apps and packages in this repository.

Out of scope:

- Vulnerabilities in upstream dependencies (`x0x`, `saorsa-pqc`, Autonomi,
  `c2pa-rs`, Tauri). Report those to their projects; tell us too if Daylight
  is affected.
- The throwaway test CA in `crates/daylight-c2pa/tests/fixtures/test-ca/`
  (see its README).
- Findings that need a compromised device or a malicious build of Daylight.

## Supported versions

Daylight is pre-release. Fixes land on `main`; there are no maintained
release branches yet.
