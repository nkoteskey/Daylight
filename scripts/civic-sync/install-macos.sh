#!/usr/bin/env bash
# Install the scheduled civic fetcher (S-53) as a launchd agent on macOS.
#
# Runs `daylight bill sync` every hour while the Mac is awake (launchd runs a
# missed interval once on wake). Signs with the dedicated "Daylight Civic"
# identity in its own data dir, never the owner's own identity.
#
#   scripts/civic-sync/install-macos.sh            # install or update
#   scripts/civic-sync/install-macos.sh --remove   # stop and remove
#
# Needs: the `daylight` CLI on PATH (cargo install --path crates/daylight-cli),
# and CONGRESS_GOV_API_KEY=… in an env file: $DAYLIGHT_CONGRESS_ENV if set,
# else ~/.daylight/congress.env. The key is read by the CLI at run time; this
# script only checks the line is present and never prints it.
set -euo pipefail

LABEL="org.daylight.civic-sync"
PLIST="$HOME/Library/LaunchAgents/$LABEL.plist"
DATA_DIR="${DAYLIGHT_CIVIC_DIR:-$HOME/.daylight/civic}"
INTERVAL="${DAYLIGHT_CIVIC_INTERVAL:-3600}"
ENV_FILE="${DAYLIGHT_CONGRESS_ENV:-$HOME/.daylight/congress.env}"

if [[ "$(uname)" != "Darwin" ]]; then
  echo "This installs a macOS launchd agent; on other systems run 'daylight --data-dir $DATA_DIR bill sync' from cron." >&2
  exit 1
fi

if [[ "${1:-}" == "--remove" ]]; then
  launchctl bootout "gui/$(id -u)/$LABEL" 2>/dev/null || true
  rm -f "$PLIST"
  echo "Removed $LABEL."
  exit 0
fi

BIN="$(command -v daylight || true)"
if [[ -z "$BIN" ]]; then
  echo "daylight CLI not found on PATH. Install it: cargo install --path crates/daylight-cli" >&2
  exit 1
fi
if [[ ! -s "$ENV_FILE" ]] || ! grep -q '^\(export \)\{0,1\}CONGRESS_GOV_API_KEY=.' "$ENV_FILE"; then
  echo "Put CONGRESS_GOV_API_KEY=<your key> in $ENV_FILE first (or set DAYLIGHT_CONGRESS_ENV to your env file)." >&2
  exit 1
fi
chmod 600 "$ENV_FILE"

mkdir -p "$DATA_DIR"
if ! "$BIN" --data-dir "$DATA_DIR" identity show >/dev/null 2>&1; then
  echo "Creating the Daylight Civic signing identity in $DATA_DIR"
  "$BIN" --data-dir "$DATA_DIR" identity init --name "Daylight Civic" --kind institution
fi

mkdir -p "$(dirname "$PLIST")"
sed -e "s#__BIN__#$BIN#g" -e "s#__DATA_DIR__#$DATA_DIR#g" -e "s#__INTERVAL__#$INTERVAL#g" \
  -e "s#__ENV_FILE__#$ENV_FILE#g" \
  "$(dirname "$0")/org.daylight.civic-sync.plist.template" > "$PLIST"

launchctl bootout "gui/$(id -u)/$LABEL" 2>/dev/null || true
launchctl bootstrap "gui/$(id -u)" "$PLIST"
echo "Installed $LABEL: every ${INTERVAL}s, log at $DATA_DIR/sync.log, output in $DATA_DIR/civic/."
echo "Run once now:  launchctl kickstart gui/$(id -u)/$LABEL"
