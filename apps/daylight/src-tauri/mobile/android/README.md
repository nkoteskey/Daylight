# "Check this" on Android

The share-sheet action from NORTH_STAR §A11 item 4: a reader shares an image
from Photos, Messages or any app to Daylight and sees the same check as the
in-app Check screen. There is no generated Android project in this repository
yet (`gen/android` does not exist), so the pieces live here to be applied
after `cargo tauri android init`.

**Untested.** Nothing here has been compiled. Seam S-44 in
`docs/ARCHITECTURE.md` §7.

## How it works

1. `ACTION_SEND` with `image/*` lands on `MainActivity`.
2. `ShareIntake.handle` copies the **original bytes** from the content
   resolver (a byte-for-byte stream copy, never a `Bitmap`, never a
   re-encode, capped at 50 MB) into `<filesDir>/share-inbox/<uuid>.<ext>`,
   then writes `<uuid>.json` (`{"mime","name","ext"}`) last.
3. `ShareIntake.exportInboxPath` sets `DAYLIGHT_SHARE_INBOX` with
   `android.system.Os.setenv`, so the Rust side
   (`src-tauri/src/share.rs::inbox_dir`) reads the same directory.
4. The webview asks `pending_shared_media` on start and on every
   `daylight://resumed`, routes to `/check?shared=<uuid>`, and
   `take_shared_media` returns the bytes and deletes both files. There is no
   URL on Android; the inbox is the hand-off.

## Apply after `cargo tauri android init`

From `apps/daylight`:

1. `cargo tauri android init` (creates `src-tauri/gen/android`).
2. Copy `ShareIntake.kt` to
   `src-tauri/gen/android/app/src/main/java/press/daylight/app/`.
3. Merge `MainActivity.kt` into the generated `MainActivity.kt` in the same
   directory: `exportInboxPath` and `handle` before `super.onCreate`, and the
   `onNewIntent` override.
4. In `src-tauri/gen/android/app/src/main/AndroidManifest.xml`, add the
   `<intent-filter>` from `AndroidManifest.share.xml` to the MainActivity
   `<activity>` and set `android:launchMode="singleTask"` on it.
5. `cargo tauri android dev`, then from the emulator's Photos app share the
   C2PA fixture (`crates/daylight-c2pa/tests/fixtures/c2pa-signed-sample.jpg`,
   pushed with `adb push … /sdcard/Pictures/` and a media rescan).
   **Critical check:** the result reads "Signed, but not by a known signer" (test
   certificate). "No record of how it was made" means the bytes were converted
   on the way.

## Known risk: location redaction

On Android 10+ the media provider redacts EXIF GPS from photos unless the
reader holds `ACCESS_MEDIA_LOCATION` and the caller uses
`MediaStore.setRequireOriginal`. Redaction rewrites bytes inside the file,
which would make a signed photo read "provenance broken", not "no
provenance". Whether a sender's `EXTRA_STREAM` URI is redacted depends on the
sending app (Google Photos serves its own provider). Test on a device with a
GPS-tagged signed photo before shipping, and record the result against S-44.
