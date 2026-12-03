#!/usr/bin/env bash
# Refresh the bundled C2PA conformance trust list and show what changed.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
dest="$root/crates/daylight-c2pa/trust/C2PA-TRUST-LIST.pem"
url="https://raw.githubusercontent.com/c2pa-org/conformance-public/main/trust-list/C2PA-TRUST-LIST.pem"
tmp="$(mktemp)"
curl -fsS "$url" -o "$tmp"
subjects() { grep -h "^Subject" "$1" | sort; }
echo "certificates: $(grep -c 'BEGIN CERTIFICATE' "$dest") -> $(grep -c 'BEGIN CERTIFICATE' "$tmp")"
diff <(subjects "$dest") <(subjects "$tmp") || true
mv "$tmp" "$dest"
echo "sha256: $(sha256sum "$dest" | cut -d' ' -f1)"
echo "Update crates/daylight-c2pa/trust/README.md with the date, count and hash."
