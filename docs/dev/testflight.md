# TestFlight lane (Daylight iOS)

Two apps, two App Store Connect records, one script:
`scripts/testflight-upload.sh <daylight|daylight-source>`. Ported from an
earlier project's TestFlight lane, with the same key layout and its own env
file so the two projects never share state.

## Public link: the reader first (owner decision, 2026-12-04)

Only the Daylight reader gets an external tester group and a public link.
Daylight Source stays internal-only until its scanner (S-27) works and its
public name is chosen (ADR-0008/0009). The encryption flag stays `false`
on the inventory in `docs/EXPORT_COMPLIANCE.md`; France stays off until
counsel answers.

State on 2026-12-04: both App Store Connect records exist. Each app has a
"Founder" internal group and a "Public preview" external group with the
public link turned on (reader build 8, Source build 6). Nothing has been
submitted for Beta App Review. App availability by territory has never
been set.

On the Mac, in order:

1. Merge this branch, then build the reader from `main` (it carries the
   backup exclusion for the x0x keys, S-58). Build 8 predates it and must
   not go to external testers.
2. Install the new build from the internal group on a physical iPhone and
   run one background/resume cycle; read Settings → Diagnostics (flips
   S-8). Check that the `x0x-daylight` folder is excluded from backup (S-58).
3. App Store Connect: Pricing and Availability, leave France out. Apple's
   help does not say whether this also limits public-link TestFlight
   testers; treat it as unconfirmed.
4. Reader "Public preview" group: swap build 8 for the new build, fill in
   Test Information (what to test, review contact, feedback email, privacy
   policy URL) and submit for Beta App Review. Do not submit Source's
   group; turn its public link off until Source is ready.
5. Once approved: the reader group's Public Link
   (`testflight.apple.com/join/…`) is the one to share.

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
