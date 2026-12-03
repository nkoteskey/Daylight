# C2PA trust list

`C2PA-TRUST-LIST.pem` is the C2PA conformance program's trust list: the root
and intermediate certificates of signers that passed C2PA conformance
(camera and phone makers, Adobe, Google, certificate authorities). A C2PA
signature that chains to one of these reads as **Signed by a known camera or app**
(engine verdict `verified_origin`); any other intact signature reads as
**Signed, but not by a known signer**.

- Source: https://github.com/c2pa-org/conformance-public/blob/main/trust-list/C2PA-TRUST-LIST.pem
- Fetched: 2026-09-26
- Certificates: 30
- SHA-256: `75cacc98b79ecac33713c7ecfb58d4a0ef383f3c1f886e7409f9e37e8664aea5`

Refresh with `scripts/update-c2pa-trust-list.sh`, review the diff (which
signers were added or removed), and update the fields above.

Planned (North Star §A3 / Conflict 16): distribute the list at runtime the
same way as the Apple revocation list, as a signed snapshot shared over x0x /
Autonomi, so readers pick up changes without an app update.
