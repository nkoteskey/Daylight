#!/bin/zsh
# testflight-upload.sh — build one Daylight iOS app and upload it to TestFlight.
#
# Ported 2026-09-05 from an earlier project's TestFlight script, which
# encodes every step that failed a real upload there (stale staged
# resources, the stray libapp.a, cloud signing via the Admin API key,
# MinimumOSVersion >= 15, duplicate CFBundleVersion). Daylight has no
# bundled model resources and no URL-scheme aliases, so those pre-flights
# are dropped; everything else is kept on purpose.
#
# One-time state (per app, see docs/dev/testflight.md):
#   ASC app record (press.daylight.app / press.daylight.source) · internal
#   tester group with auto-distribution · keys in
#   ~/.appstoreconnect/private_keys · ids in ~/.daylight/testflight.env
#     ASC_SIGNING_KEY_ID  (Admin — signing + upload)
#     ASC_API_ISSUER_ID
#     APPLE_TEAM_ID
#
# Usage: scripts/testflight-upload.sh <daylight|daylight-source> [--skip-build] [--no-upload]
#   --skip-build  sign, export and upload the existing archive
#   --no-upload   stop after the IPA checks; the IPA is kept and its path printed
set -euo pipefail

APP_NAME="${1:?usage: testflight-upload.sh <daylight|daylight-source> [--skip-build] [--no-upload]}"
SKIP_BUILD=0; NO_UPLOAD=0
for opt in "${@:2}"; do
  case "$opt" in
    --skip-build) SKIP_BUILD=1 ;;
    --no-upload)  NO_UPLOAD=1 ;;
    *) echo "unknown option: $opt" >&2; exit 2 ;;
  esac
done
# PROJECT is the Xcode project name `cargo tauri ios init` derived from the
# crate name (apps/daylight's crate is `daylight-app`), which names the archive.
case "$APP_NAME" in
  daylight)        PRODUCT="Daylight"; PROJECT="daylight-app" ;;
  daylight-source) PRODUCT="Daylight"; PROJECT="daylight-source" ;;   # both shells are titled Daylight; identifiers differ
  *) echo "unknown app: $APP_NAME" >&2; exit 2 ;;
esac

REPO="$(cd "$(dirname "$0")/.." && pwd)"
APP_DIR="$REPO/apps/$APP_NAME"
APPLE="$APP_DIR/src-tauri/gen/apple"
ARCHIVE="$APPLE/build/${PROJECT}_iOS.xcarchive"
APP="$ARCHIVE/Products/Applications/${PRODUCT}.app"
WORK="$(mktemp -d /tmp/tf-upload.XXXXXX)"

source "$HOME/.daylight/testflight.env"
: "${ASC_SIGNING_KEY_ID:?}" ; : "${ASC_API_ISSUER_ID:?}" ; : "${APPLE_TEAM_ID:?}"
SIGN_KEY="$HOME/.appstoreconnect/private_keys/AuthKey_${ASC_SIGNING_KEY_ID}.p8"
[[ -f "$SIGN_KEY" ]] || { echo "missing $SIGN_KEY" >&2; exit 1; }
[[ -d "$APPLE" ]] || { echo "no gen/apple — run 'cargo tauri ios init' in $APP_DIR first" >&2; exit 1; }

if [[ $SKIP_BUILD == 0 ]]; then
  echo "== purge stale externals and regenerate the Xcode project"
  # Leftover libapp.a from another profile becomes a second copy rule in
  # the generated pbxproj ("Multiple commands produce libapp.a",
  # 2026-08-29/30). Start empty; xcodegen wants the dir to exist.
  rm -rf "$APPLE/Externals"; mkdir -p "$APPLE/Externals"
  ( cd "$APPLE" && xcodegen generate )
  echo "== build (cd matters: beforeBuildCommand uses relative paths)"
  ( cd "$APP_DIR" && caffeinate -i cargo tauri ios build --config src-tauri/tauri.ios.conf.json )
fi

echo "== purge forbidden files from the archive"
# A simulator-only build leaves an EMPTY archive (Products/Applications/ with
# no .app); without this check the find below matches nothing, the gate
# passes, and the MinimumOSVersion check blames xcodegen.
[[ -d "$APP" ]] || { echo "FAIL: $APP missing — the archive is empty (no device build); run without --skip-build" >&2; exit 1; }
rm -f "$APP/libapp.a"
LEFT=$(find "$APP" \( -name '*.a' -o -name '*.app' -mindepth 1 \) | wc -l | tr -d ' ')
[[ "$LEFT" == "0" ]] || { echo "FAIL: $LEFT forbidden artifacts remain in archive" >&2; exit 1; }

echo "== archive pre-flight"
[[ "$(plutil -extract MinimumOSVersion raw "$APP/Info.plist")" == 15.* ]] \
  || { echo "FAIL: MinimumOSVersion < 15 — run xcodegen in gen/apple and rebuild" >&2; exit 1; }

BUILD_NO="$(date -u +%Y%m%d%H%M)"
echo "== stamp CFBundleVersion=$BUILD_NO (export re-signs, seal stays valid)"
plutil -replace CFBundleVersion -string "$BUILD_NO" "$APP/Info.plist"

# The App Groups a bundle's signature carries, or that an .entitlements
# file asks for, sorted on one line ("none" when there are none). Not
# `plutil -extract`: it reads the dots in the key as nested keys, finds
# nothing on both sides, and the check would always pass.
groups_of_plist() {
  python3 -I -c 'import plistlib, sys
try:
    d = plistlib.loads(open(sys.argv[1], "rb").read() or b"<plist><dict/></plist>")
except Exception:
    d = {}
print(",".join(sorted(d.get("com.apple.security.application-groups", []))) or "none")' "$1"
}
groups_of_sig() {
  codesign -d --entitlements :- "$1" > "$WORK/sig-ent.plist" 2>/dev/null || { echo unsigned; return; }
  groups_of_plist "$WORK/sig-ent.plist"
}
# FAIL unless bundle $1 is signed with the App Groups its entitlements file $2 lists.
check_groups() {
  [[ -f "$2" ]] || { echo "FAIL: missing entitlements file $2" >&2; exit 1; }
  local want got
  want="$(groups_of_plist "$2")"; got="$(groups_of_sig "$1")"
  [[ "$want" == "$got" ]] || { echo "FAIL: ${1:t} App Groups: signed $got, entitlements ask $want" >&2; exit 1; }
  echo "   ${1:t}: App Groups $got"
}
APP_ENT="$APPLE/${PROJECT}_iOS/${PROJECT}_iOS.entitlements"

echo "== sign app extensions with their entitlements (S-44)"
# Tauri 2.12.1's `ios build` signs only the main app in the archive and leaves
# PlugIns/*.appex unsigned. The export re-signs each bundle with the
# entitlements its current signature carries. An unsigned DaylightShare.appex
# would get none, so it would lose the App Group, and "Check this" could not
# hand the photo to the app. Ad-hoc sign each extension with its checked-in
# .entitlements (nested bundles first), then re-seal the app keeping its own.
# The export swaps the ad-hoc signatures for distribution ones.
for APPEX in "$APP"/PlugIns/*.appex(N); do
  NAME="${APPEX:t:r}"
  plutil -replace CFBundleVersion -string "$BUILD_NO" "$APPEX/Info.plist"
  codesign --force --sign - --timestamp=none --entitlements "$APPLE/$NAME/$NAME.entitlements" "$APPEX"
  check_groups "$APPEX" "$APPLE/$NAME/$NAME.entitlements"
done
codesign --force --sign - --timestamp=none --preserve-metadata=entitlements "$APP"
check_groups "$APP" "$APP_ENT"

echo "== export (cloud signing via Admin key)"
cat > "$WORK/opts.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>method</key><string>app-store-connect</string>
  <key>destination</key><string>export</string>
  <key>signingStyle</key><string>automatic</string>
  <key>teamID</key><string>${APPLE_TEAM_ID}</string>
  <key>stripSwiftSymbols</key><true/>
</dict></plist>
PLIST
xcodebuild -exportArchive -archivePath "$ARCHIVE" -exportPath "$WORK/out" \
  -exportOptionsPlist "$WORK/opts.plist" -allowProvisioningUpdates \
  -authenticationKeyPath "$SIGN_KEY" \
  -authenticationKeyID "$ASC_SIGNING_KEY_ID" \
  -authenticationKeyIssuerID "$ASC_API_ISSUER_ID"

IPA="$WORK/out/${PRODUCT}.ipa"
echo "== inspect the ACTUAL IPA (never trust the cache)"
BAD=$(unzip -l "$IPA" | grep -cE '\.a$' || true)
[[ "$BAD" == "0" ]] || { echo "FAIL: static libraries inside IPA" >&2; exit 1; }
echo "== every bundle in the IPA kept its App Groups (S-44)"
unzip -q "$IPA" -d "$WORK/ipa"
IPA_APP="$WORK/ipa/Payload/${PRODUCT}.app"
check_groups "$IPA_APP" "$APP_ENT"
for APPEX in "$IPA_APP"/PlugIns/*.appex(N); do
  check_groups "$APPEX" "$APPLE/${APPEX:t:r}/${APPEX:t:r}.entitlements"
done

if [[ $NO_UPLOAD == 1 ]]; then
  echo "== --no-upload: stopping before the upload. IPA: $IPA"
  exit 0
fi

echo "== upload"
xcrun altool --upload-app -f "$IPA" -t ios \
  --apiKey "$ASC_SIGNING_KEY_ID" --apiIssuer "$ASC_API_ISSUER_ID"

rm -rf "$WORK"
echo "== done. Apple processes ~5-15 min, then the internal group gets it."
echo "   Watch: https://appstoreconnect.apple.com/apps"
