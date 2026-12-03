# First Mac session: builds, simulator, devices, TestFlight

What this repository could not do from the cloud container (no webkit2gtk,
no Xcode, no Android SDK), in the order to do it on the laptop. Every step
has a check; stop at the first one that fails and fix it there.

## 0. Prerequisites

- Rust toolchain per `rust-toolchain.toml` (1.95.0); `rustup target add
  aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios aarch64-apple-darwin`.
- `cargo install tauri-cli --version "^2"`; Xcode with command-line tools;
  `xcodegen` (brew); `pnpm` 10; Node 22.
- Gates from `CLAUDE.md` pass on the Mac before touching shells:
  `cargo test --workspace`, `pnpm -r test`.

## 1. Desktop shells (first compile of any shell)

    cd apps/daylight && cargo tauri dev
    cd apps/daylight-source && cargo tauri dev

Expect compile errors in `src-tauri/src/{lib,commands}.rs` of the kind the
container could not catch: Tauri 2 API details (`RunEvent`, `Emitter`,
`app.path()`), the `[workspace]` table in `src-tauri/Cargo.toml` versus path
deps on `../../../crates/*`, plugin capability files. Fix, then confirm:

- Daylight opens on the Onboarding screen; "Publish" creates an identity
  and the Settings screen shows four words and a fingerprint.
- `~/Library/Application Support/press.daylight.app/` holds `index/`,
  `store/`, `identity.sealed.json`; the keystore uses the macOS Keychain
  (seam S-2 flips when the shell passes `Keystore::Os`).
- The embedded x0xd boots (`whoami` shows mesh connected) and quiesces on
  window close.

## 2. iOS simulator

    cd apps/daylight && cargo tauri ios init && cargo tauri ios dev

Check `gen/apple/project.yml` deploymentTarget 15.0. Confirm the mobile
layout (evidence panel under the byline, sheet), the daemon lifecycle
(`daylight://resumed` after backgrounding), and that `Keystore::Os` maps
to the iOS Keychain. Then the same for `apps/daylight-source`; confirm
the calm timing rules (no spinner under one second) and that "Delete
everything" leaves nothing under the app container.

## 2a. Verification checks on the simulator (queued 2026-09-26)

Added from a cloud session on `claude/daylight-arch-verification`
(ADR-0014..0016); compiled and unit-tested on Linux, never on iOS. The
likeliest iOS build suspects are `c2pa` (pinned `=0.85.0`, pure-Rust
crypto) and `pdqhash`'s image decoding; both build for `wasm32`.

Drag onto the simulator window to add to Photos:
`crates/daylight-c2pa/tests/fixtures/c2pa-signed-sample.jpg`, plus the
AI-declared and tampered variants `apps/extension/tests/e2e.mjs` makes.

- [ ] **Check** (nav link, `/check`) opens; choosing an image opens Photos.
- [ ] **Critical:** the signed sample reads as signed (test certificate,
      so not on the C2PA trust list). If it reads "no provenance", the
      iOS picker handed back a converted copy and stripped C2PA. The fix
      is a native picker (PHPicker with
      `preferredAssetRepresentationMode = .current`) as a small Tauri
      plugin; log a seam row and hold the screen from testers until then.
- [ ] AI-declared image → declared AI, refused as evidence.
- [ ] Tampered image → provenance broken.
- [ ] Desk: "Sign and publish" stays disabled until the no-generated-content
      declaration is ticked; same on Institution.

Provenance on the Desk and in the reader (ADR-0018/0019, first run in a
built shell; `stage_media` closes S-35):

- [ ] Desk → attach a photo → "Reference image and signatures" → attach a
      reference. Default is *withhold*. Switch to *publish*: the reference
      shows at full size and "Sign and publish" fails until the separate
      "safe to publish permanently" box is ticked.
- [ ] Publish with the reference withheld; the article's Dawnline shows
      "Reference image withheld for source safety"; Compare explains it.
      Edit the article, choose *reveal* with the same reference: accepted.
- [ ] Settings → "Provenance on this device" reads "can't be checked on
      iOS yet" (no Apple adapter until iOS 27, S-38). Witness mode is off
      by default.
- [ ] A byline name opens its ledger (`/ledger/<id>`): counts and events,
      newest first, no ranking.
- [ ] Check → "Sign a claim about this file" (with an identity); the
      result then shows one signed claim, weight 0 for a fresh identity.

Optional, strong — the browser extension as a Safari Web Extension:

    ./scripts/package-extension.sh
    xcrun safari-web-extension-converter dist/chromium --app-name "Daylight Verify" \
      --bundle-identifier press.daylight.verify --ios-only --no-open

Run it on a simulator, enable it under Settings → Safari → Extensions,
and repeat the four labels from `apps/extension/tests/e2e.mjs` on a page
served from the Mac. Note the ~10 MB WebAssembly engine's start time.

### "Check this" share action (seam S-44)

Built from the cloud container, never compiled for iOS. Pieces: the
`DaylightShare` Share Extension (`gen/apple/DaylightShare/`, target in
`gen/apple/project.yml`), the App Group `group.press.daylight.app` on both
targets, the `daylight` URL scheme (`CFBundleURLTypes`), `main.mm` exporting
the App Group inbox path as `DAYLIGHT_SHARE_INBOX`, and the shell's
`take_shared_media` / `pending_shared_media` commands (`src-tauri/src/share.rs`).
The URL arrives as `RunEvent::Opened` from tao's app delegate; there is no
deep-link plugin.

Setup, once:

1. developer.apple.com → Identifiers: register the App Group
   `group.press.daylight.app`; enable App Groups on `press.daylight.app` and
   register `press.daylight.app.share` with it too. (Automatic signing in
   Xcode can do this when the team allows it.)
2. `cd apps/daylight/src-tauri/gen/apple && xcodegen generate` — the
   checked-in `.xcodeproj` predates the extension target. Confirm the
   `DaylightShare` target exists and that `daylight-app_iOS` embeds it
   (Build Phases → Embed Foundation Extensions).
3. `cd apps/daylight && cargo tauri ios dev`. If `cargo tauri ios init` is
   ever re-run, re-apply the `main.mm` block and the project.yml changes.

Likely build suspects: `app.open(url, …)` in `ShareViewController.swift`
may be refused as "unavailable in application extensions" — if so, keep only
the `openURL:` selector path, or drop opening the app and rely on the inbox
pickup below; the Swift `UTType` / `loadFileRepresentation` APIs need iOS 14+
(the target is 15.0).

Checks on the simulator, then a device:

- [ ] Photos → the signed sample → Share → **Check with Daylight**. The
      extension shows "Opening in Daylight…", closes, and Daylight opens
      on Check with the file name and a result.
- [ ] **Critical:** the signed sample reads as signed (test certificate,
      so the label is "Signed, but not by a known signer", with C2PA evidence lines). This proves the
      original bytes arrived. "No record of how it was made" means the system handed the
      extension a converted copy: check which type identifier
      `firstImage()` chose (log `provider.registeredTypeIdentifiers`) and
      whether Photos' share-sheet **Options → Format** is set to "Most
      Compatible"; hold the action from testers until it reads signed.
- [ ] Repeat with a HEIC photo taken on the device: the result shows a
      `blake3` that matches `b3sum` of the file exported from Photos
      unmodified (Files → Save, AirDrop to the Mac) — byte-identical.
- [ ] AI-declared and tampered variants → declared AI / provenance broken.
- [ ] Share while Daylight is already open (backgrounded): it comes to the
      front on Check with the new result.
- [ ] Kill Daylight, then share: cold start lands on Check (the URL, or
      the inbox pickup if the URL raced the webview).
- [ ] If the app does not open (Apple changed the responder-chain path):
      the extension says "Saved for checking. Open Daylight…"; opening
      Daylight by hand lands on Check with the result.
- [ ] Afterwards the App Group inbox is empty (Xcode → Devices → Daylight
      container, or `xcrun simctl get_app_container booted
      press.daylight.app groups` → `group.press.daylight.app/Shared/inbox`).
- [ ] A 60 MB image → "larger than 50 MB" in the extension; nothing left
      in the inbox.
- [ ] Share something that is not an image (a link): "Check with Daylight"
      is not offered (activation rule: one image).

Android: the handler and manifest snippet are in
`apps/daylight/src-tauri/mobile/android/` with their own README, to apply
after `cargo tauri android init`.

## 3. Devices over the local network

`devicectl` install. This is the inner loop for
the camera (`stage_media`, S-35) and for the source app's scanner (S-27),
neither of which exists yet; both are shell work that needs a real device.

## 4. TestFlight

`docs/dev/testflight.md`. First upload of each app mints the distribution
certificate. The source app's public display name is a product decision
to make before the first external tester.

## 5. What to log back into the repo

- Every compile fix in the shell glue: commit as its own change.
- Seam rows to flip: S-2 (OS keystore), S-8 (device builds), S-27
  (scanner), S-35 (stage_media).
- Anything the skill in `.claude/skills/x0x/SKILL.md` §3 got wrong about
  the mobile lifecycle, dated inline.
