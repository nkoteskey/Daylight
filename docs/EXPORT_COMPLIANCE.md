# Export compliance — encryption declaration (Daylight)

Not legal advice; an engineering-side statement of facts and the questions counsel must answer. This file is the record, so the answer is on file before the first external tester (recommendation 4 below).

## The question
Both Daylight shells (Daylight Press and Daylight Source) ship with `ITSAppUsesNonExemptEncryption = false`, which tells Apple "this app uses only exempt encryption" and skips the export-compliance questionnaire per build. The apps ship post-quantum identity (ML-DSA-65 signatures, ML-KEM-768 key exchange via `saorsa-pqc`), an encrypted gossip mesh (x0x: ML-KEM + ChaCha20-Poly1305 sealed DMs, TreeKEM/MLS groups), and Autonomi self-encryption for stored content. Is `false` honest?

## What Apple's rule actually says (App Store Connect help, "Overview of export compliance", fetched 2026-09-12)
Exempt (no CCATS/ERN, no annual self-classification report per Apple's page):
1. "Standard encryption algorithms" adopted by recognized international standards bodies;
2. "Crypto functionality within Apple's operating system";
3. HTTPS/TLS-only use.

Non-exempt: "Proprietary or non-standard encryption algorithms. The US Government defines 'non-standard cryptography' as any implementation of 'cryptography' involving the incorporation or use of proprietary or unpublished cryptographic functionality, including encryption algorithms or protocols that have not been adopted or approved by a duly recognized international standards body (e.g., IEEE, IETF, ISO, ITU, ETSI, 3GPP, TIA, and GSMA) and haven't otherwise been published."

France: import/export of encryption apps distributed in France is separately controlled; the controlled categories are "Secure Storage, Secure Communications, and Security Anti-Virus applications"; banking and medical are exempt.

## Our algorithm inventory (engineering fact, to be confirmed against the pinned crates)
| Primitive | Where | Standard / publication | Proprietary? |
|---|---|---|---|
| ML-DSA-65 | app identity, x0x agent signatures, Daylight identity | NIST FIPS 204 (2024) | No |
| ML-KEM-768 | x0x DM/session key exchange, Daylight intake | NIST FIPS 203 (2024) | No |
| ChaCha20-Poly1305 | x0x sealed envelopes/DMs | IETF RFC 8439 | No |
| AES-256 (GCM/CBC via self_encryption + OS) | Autonomi self-encryption, Keychain-sealed keys | NIST FIPS 197 / SP 800-38D | No |
| BLAKE3 | hashing, content ids | published open spec (not a standards-body standard) | No |
| TLS 1.3 | HTTPS to Apple and any web resources a reader opens | IETF | No |
| TreeKEM / MLS group encryption (x0x) | groups, Daylight Home | IETF RFC 9420 (MLS) — the TreeKEM variant used is saorsa-mls, an implementation of the RFC | No |
| Autonomi self-encryption scheme | stored blobs | published open-source (MaidSafe/Autonomi), not a standards-body standard | No (published) |

Everything is either a standards-body algorithm (NIST FIPS, IETF RFC) or an openly published one; nothing is proprietary or unpublished. Under Apple's definition, "non-standard cryptography" requires BOTH not-adopted-by-a-body AND not-otherwise-published; our two non-body items (BLAKE3, self-encryption) are published.

## Engineering recommendation (for counsel to confirm or overrule)
1. **`ITSAppUsesNonExemptEncryption = false` is defensible for both apps** under Apple's exemption 1, provided the inventory above is accurate and kept accurate. It is not a "copied default" once this memo and inventory are on file.
2. **US BIS:** Apple's page states exempt apps need no annual self-classification report. Counsel should confirm whether the app publisher (the Daylight project or its fiscal sponsor) has any independent EAR obligation (e.g., the 740.17(b)(1) self-classification report for mass-market items) given the apps are distributed outside the App Store too (macOS DMGs, TestFlight) — App Store distribution under Apple's exemption does not automatically cover the founder's own DMG distribution.
3. **France:** Daylight's whole purpose (encrypted source intake, encrypted messaging) is squarely "Secure Communications". If either app ships on the French App Store, counsel should assess the ANSSI declaration requirement; the simplest engineering lever is App Store availability by territory until answered.
4. **Daylight specifically:** its app is marketed on encryption to journalists and sources. The same `false` is defensible on algorithm grounds, but the marketing posture makes it the app most likely to draw a compliance question; recommend the inventory be published in the Daylight repo (ADR or `docs/`) so the answer is on the record before the first external tester.
5. **Process:** the flag is set per build in `tauri.ios.conf.json` / `gen/apple/project.yml`. Add a one-line pointer to this memo next to each so the next engineer sees it is a decision, not a default.

## Owner decision (2026-12-04)
- **Keep `ITSAppUsesNonExemptEncryption = false`** for both apps, on the algorithm inventory above (recommendation 1). The pointer comment beside the flag in each `gen/apple/project.yml` names this memo.
- **France stays off** (App Store Connect availability by territory, and no French external testers) until counsel answers the ANSSI question.
- **Only the reader goes to external TestFlight** for now. Daylight Source stays internal until its scanner (S-27) and its public name (ADR-0008/0009) are settled.
- The counsel questions below stay open; an answer that overrules recommendation 1 flips the flag and is recorded here.

## What counsel must answer
- Is a NIST FIPS standard a "duly recognized international standards body" adoption for Apple's purposes? (NIST is national; the algorithms are also in ISO/IEC drafts and IETF work — cite if needed.)
- Does the founder's direct DMG/TestFlight distribution create an EAR filing duty independent of Apple?
- France declaration for the "Secure Communications" surfaces.
