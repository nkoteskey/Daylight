# Daylight Verify — browser extension

Labels images on any web page by where they came from. Checks run on your
device with Daylight's verification engine compiled to WebAssembly; nothing
about what you view is sent anywhere.

| Label | Meaning |
|---|---|
| **Signed by a known camera or app** | Valid signature from a signer on a trust list |
| **The file says AI made it** | The file says it was generated or AI-edited (C2PA or IPTC metadata) |
| **Camera capture, then an AI edit** | A verified capture with a declared AI edit |
| **Signed, but not by a known signer** | Signature intact, but the signer isn't on a trust list (anyone can self-sign) |
| **Its record does not match the file** | Provenance present but fails validation (tampered or corrupted) |
| **No record of how it was made** | Unknown, not fake. Most sites strip these records. Hidden unless you turn it on |

The wording matches the reader's Check screen; `docs/PLAIN_WORDS.md` lists
each label next to the engine verdict it stands for.

Options (toolbar popup): turn labels on or off, blur images that declare
themselves AI, show "No record of how it was made" labels. Settings last until the browser
closes (`chrome.storage.session`, memory only).

## Build and load

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.120 --locked
./scripts/build-verify-wasm.sh        # writes apps/extension/engine/
```

Chrome / Edge / Brave: `chrome://extensions` → Developer mode → Load unpacked
→ select `apps/extension/`.

## What it checks today

- **C2PA** (full signature validation via `c2pa-rs`): cameras and phones that
  sign captures, Adobe Content Credentials, and generators that attach
  credentials. Declared AI source types anywhere in the manifest, including
  ingredients.
- **IPTC digital source type** in XMP metadata.
- **Fingerprints** (exact + PDQ perceptual) are computed for every image,
  ready for the claims registry.

## Not yet

- Trust lists: without them nothing reaches "Verified origin". Loading the
  C2PA trust list and camera makers' roots is next.
- Claims registry lookups (needs registry shards on Autonomi, D-16).
- Video and audio, open watermark decoders, Firefox and Safari packages.

Tested: Chromium via Playwright against a C2PA-signed JPEG, the same JPEG
tampered, stripped of C2PA, and with an AI declaration added. All four got
the right label.
