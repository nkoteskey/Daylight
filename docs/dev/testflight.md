# TestFlight lane (Daylight iOS)

Two apps, two App Store Connect records, one script:
`scripts/testflight-upload.sh <daylight|daylight-source>`. Ported from an
earlier project's TestFlight lane, with the same key layout and its own env
file so the two projects never share state.

## One-time setup

- [ ] ASC app records: `press.daylight.app` (Daylight) and
      `press.daylight.source` (Daylight, the source app; consider a
      distinct display name before public TestFlight, see ADR-0008/0009
      deniability note).
- [ ] ASC API key with Admin role for signing + upload at
      `~/.appstoreconnect/private_keys/AuthKey_<ID>.p8` (an existing
      signing key can be reused if both apps are on the same team).
- [ ] `~/.daylight/testflight.env` with `ASC_SIGNING_KEY_ID=`,
      `ASC_API_ISSUER_ID=`, `APPLE_TEAM_ID=`.
- [ ] Internal tester group per app with automatic distribution.
- [ ] `cargo tauri ios init` run once in each `apps/*` (generates
      `src-tauri/gen/apple`; commit it, it is the Xcode project).
- [ ] `gen/apple/project.yml` `deploymentTarget` = 15.0 (the ios conf sets
      `minimumSystemVersion`; verify after init).

## Per release

From a clean worktree at a pushed commit:

    scripts/testflight-upload.sh daylight
    scripts/testflight-upload.sh daylight-source

Each run stamps a UTC build number, builds with the app-store-connect
export, purges the stray static lib, checks the minimum OS, signs the
app extensions, exports to disk, inspects the IPA, uploads.

App extensions (the reader's `DaylightShare.appex`, behind "Check this"):
Tauri's `ios build` signs only the main app and leaves each extension
unsigned. The export then re-signs it with no entitlements, so it loses
the App Group it needs to hand the photo to the app. The script signs
each extension with its own `.entitlements` before the export, and fails
unless every bundle in the IPA carries the App Groups its `.entitlements`
file lists (S-44).

To check signing without uploading, from an existing archive:

    scripts/testflight-upload.sh daylight --skip-build --no-upload

It prints the IPA's path and keeps it.

Device installs over the local network (`devicectl`) stay the fast inner loop; TestFlight is the remote lane.
