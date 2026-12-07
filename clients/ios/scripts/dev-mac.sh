#!/bin/bash
# On the Mac: build OwnWing for Mac (Debug), launch it at each route and screenshot its window (decision 0018).
#   clients/ios/scripts/dev-mac.sh [--route ROUTE]... [--dark] [--shot-dir DIR]
# The routes, the dev servers' variables and the sample data are the iPhone simulator's (dev-sim.sh, dev-env.sh):
# hub, hub/search-<text>, settings/<page>, photos/home, files/recent, ui/<example>, ext/<id>, … The Debug build is
# signed ad hoc under its own bundle id (<id>.dev), so it needs no Apple account and never touches the installed
# app's settings or keychain. The app draws its own window into DIR/<route>[-dark].png (Mac/MacDevShot.swift) and
# quits, so no screen-recording permission is needed. OWNWING_DEV_LANG=fr launches it in that language.
set -euo pipefail
export PATH=/opt/homebrew/bin:/usr/local/bin:$PATH
unset SDKROOT LIBRARY_PATH LDFLAGS CPATH CFLAGS CPPFLAGS CC CXX
cd "$(dirname "$0")/.."
ROUTES=(); DARK=0; DIR=build/mac-shots
while [ $# -gt 0 ]; do
  case "$1" in
    --route) ROUTES+=("$2"); shift 2 ;;
    --dark) DARK=1; shift ;;
    --shot-dir) DIR=$2; shift 2 ;;
    *) echo "unknown $1"; exit 2 ;;
  esac
done
mkdir -p "$DIR"; DIR=$(cd "$DIR" && pwd)
scripts/extensions.sh >/dev/null
xcodegen generate --quiet
LOG=build/dev-mac-build.log
if ! xcodebuild build -project OwnWing.xcodeproj -scheme OwnWingMac -configuration Debug -destination "platform=macOS" \
    -derivedDataPath build/dev-mac OWNWING_BUNDLE_ID=app.ownwing.example.ownwing.dev \
    CODE_SIGN_STYLE=Manual CODE_SIGN_IDENTITY=- DEVELOPMENT_TEAM= CODE_SIGN_ENTITLEMENTS= > "$LOG" 2>&1; then
  grep -E "error:|\*\* BUILD FAILED" "$LOG" | sed -E 's#^.*/ios/##' | sort -u | head -40
  exit 1
fi
APP=$(pwd)/build/dev-mac/Build/Products/Debug/OwnWing.app
[ ${#ROUTES[@]} -eq 0 ] && ROUTES=("${OWNWING_DEV_ROUTE:-hub}")
. scripts/dev-env.sh
WAIT=${OWNWING_DEV_WAIT:-5}
for r in "${ROUTES[@]}"; do
  pkill -f "$APP/Contents/MacOS/OwnWing" 2>/dev/null || true
  f="$DIR/$(echo "$r" | tr '/' '-')$([ $DARK = 1 ] && echo -dark || true).png"
  rm -f "$f"
  dev_env "$r"
  args=()
  for kv in "${DEV_ENV[@]}"; do args+=(--env "$kv"); done
  args+=(--env "OWNWING_DEV_SHOT=$f" --env "OWNWING_DEV_WAIT=$WAIT")
  open -n "${args[@]}" "$APP" --args -ownwing.appearance $([ $DARK = 1 ] && echo dark || echo light) \
    ${OWNWING_DEV_LANG:+-AppleLanguages "($OWNWING_DEV_LANG)" -AppleLocale "$OWNWING_DEV_LANG"}
  for _ in $(seq 1 $((WAIT * 2 + 30))); do [ -f "$f" ] && break; sleep 0.5; done
  sleep 1
  pkill -f "$APP/Contents/MacOS/OwnWing" 2>/dev/null || true
  [ -f "$f" ] && echo "· $f" || echo "· $r: no screenshot (see Console for OwnWing)"
done
