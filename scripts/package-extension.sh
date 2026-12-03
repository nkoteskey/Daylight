#!/usr/bin/env bash
# Package Daylight Verify for Chromium browsers and Firefox.
# Output: dist/daylight-verify-chromium.zip, dist/daylight-verify-firefox.zip
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
src="$root/apps/extension"
out="$root/dist"
[ -f "$src/engine/daylight_verify_wasm_bg.wasm" ] || "$root/scripts/build-verify-wasm.sh"
rm -rf "$out/chromium" "$out/firefox"
mkdir -p "$out"
for target in chromium firefox; do
  mkdir -p "$out/$target"
  cp -r "$src/engine" "$src"/*.js "$src"/*.css "$src"/*.html "$out/$target/"
  cp "$src/manifest.json" "$out/$target/manifest.json"
done
# Firefox MV3: event page instead of service worker, plus an add-on id.
node -e '
const fs = require("fs");
const p = process.argv[1];
const m = JSON.parse(fs.readFileSync(p, "utf8"));
m.background = { scripts: ["background.js"], type: "module" };
m.browser_specific_settings = { gecko: { id: "verify@daylight.invalid", strict_min_version: "128.0", data_collection_permissions: { required: ["none"] } } };
fs.writeFileSync(p, JSON.stringify(m, null, 2) + "\n");
' "$out/firefox/manifest.json"
for target in chromium firefox; do
  (cd "$out/$target" && rm -f "../daylight-verify-$target.zip" && zip -qr "../daylight-verify-$target.zip" .)
  echo "$out/daylight-verify-$target.zip"
done
