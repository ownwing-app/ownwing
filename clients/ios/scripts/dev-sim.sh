#!/bin/bash
# On the Mac: build OwnWing (Debug) for the simulator, install it, launch it, and screenshot.
#   clients/ios/scripts/dev-sim.sh [--route ROUTE]... [--dark] [--shot-dir DIR]
# Each --route launches the app fresh at that screen and saves DIR/<route>.png (light, or
# <route>-dark.png with --dark). Routes are read by Debug builds only (OWNWING_DEV_ROUTE):
#   server (the first launch's address screen) signin signin-face hub hub/search-<text> hub/at-<ms> stepup marks
#   settings settings/<profile|app-<id>|security|passkeys|two-step|devices|people|person-<sub>|groups|activity|
#   sso|appearance|server|certificate|about> settings/two-step/setup settings/groups/group-<id|first|new>
#   settings/sso/sso-app-<id> settings/sso/sso-site-<id> settings/sso/sso-app-<id>/sso-role-<id>
#   settings/end settings/at-<apps|security|people|general|server>
#   notifications (the inbox) notifications/app-<id> (an app's own place over its module) settings/notifications settings/health settings/health/ask
#   (OWNWING_DEV_ADMIN=1 shows the admin groups; OWNWING_DEV_BACKUP_DEMO=1 signs in to a demo Photos,
#   no server needed); <module>/entry-settings opens a module at its own settings
#   photos/home photos/library photos/memories photos/people photos/more photos/search photos/settings …
#   ui/<tasks|task|task-new|settings|overview|planner-month|planner-week|fitness-today|fitness-plan|fitness-progress|timer|document|table|table-wide|richtext|gradients|accessory|accessory-tabs|inputs|charts|actions|ambient|scanner>: an adaptive-UI example
#   (packages/contracts/ui/examples) drawn natively from a bundled fake extension; ext/<id>: an adaptive extension's
#   own dev server (OWNWING_DEV_EXT_URL, OWNWING_DEV_EXT_TOKEN, OWNWING_DEV_EXT_ENTRY, and its manifest's
#   OWNWING_DEV_EXT_COLOR, OWNWING_DEV_EXT_ACCESSORY and OWNWING_DEV_EXT_LIVE); live/preview: the Live Activity's
#   Lock Screen and Dynamic Island faces with sample data
# OWNWING_DEV_LANG=fr (or ar, zh-Hans-CN, …) launches the app in that language, as iOS's per-app Language does.
# OWNWING_DEV_RTL=1 mirrors it as a right-to-left language would, in English (no such language ships yet).
# OWNWING_DEV_ORIENTATION=landscape turns the app on its side once it has launched (the screenshot comes out
# rotated: simctl keeps the device's portrait frame).
# The bundle id comes from clients/ios/Config.xcconfig when it exists, else Base.xcconfig's generic one
# (the simulator needs no signing).
# Sign-in to a dev server without OwnWing: export OWNWING_DEV_PHOTOS_URL and OWNWING_DEV_PHOTOS_COOKIE
# (e.g. Photos' test server + apps/photos/scripts/dev-signin.mjs); OWNWING_DEV_FILES_URL/_TOKEN,
# OWNWING_DEV_CALENDAR_URL/_TOKEN, OWNWING_DEV_REMINDERS_URL/_TOKEN, OWNWING_DEV_CONTACTS_URL/_TOKEN and OWNWING_DEV_NOTES_URL/_TOKEN
# likewise, and an extension's own (OWNWING_DEV_<ID>_URL and a credential, listed in its
# .agents/dev.json): every OWNWING_DEV_* variable is passed on. Every route, read from the code: tools/scripts/agent/routes.sh.
# The simulator id is in
# ~/Developer/.ownwing-sim-id (made once with `xcrun simctl create`); OWNWING_SIM_ID picks another one, so two
# builders can take screenshots at the same time.
set -euo pipefail
export PATH=/opt/homebrew/bin:/usr/local/bin:$PATH
# a shell profile that points these at the macOS SDK breaks iOS builds
unset SDKROOT LIBRARY_PATH LDFLAGS CPATH CFLAGS CPPFLAGS CC CXX
cd "$(dirname "$0")/.."
SIM=${OWNWING_SIM_ID:-$(cat ~/Developer/.ownwing-sim-id)}
ROUTES=(); DARK=0; DIR=build/shots
while [ $# -gt 0 ]; do
  case "$1" in
    --route) ROUTES+=("$2"); shift 2 ;;
    --dark) DARK=1; shift ;;
    --shot-dir) DIR=$2; shift 2 ;;
    *) echo "unknown $1"; exit 2 ;;
  esac
done
mkdir -p "$DIR"; DIR=$(cd "$DIR" && pwd)  # simctl io wants an absolute path
xcrun simctl boot "$SIM" 2>/dev/null || true
scripts/extensions.sh >/dev/null
xcodegen generate --quiet
LOG=build/sim-build.log
if ! xcodebuild build -project OwnWing.xcodeproj -scheme OwnWing -configuration Debug -destination "id=$SIM" \
    -derivedDataPath build/sim CODE_SIGNING_ALLOWED=NO > "$LOG" 2>&1; then
  grep -E "error:|\*\* BUILD FAILED" "$LOG" | sed -E 's#^.*/ios/##' | sort -u | head -40
  exit 1
fi
grep -E "warning:" "$LOG" | grep -v -E "appintents|Metadata extraction|deprecated" | sed -E 's#^.*/ios/##' | sort -u | head -15 || true
APP=build/sim/Build/Products/Debug-iphonesimulator/OwnWing.app
BUNDLE=$(/usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$APP/Info.plist")
echo "$BUNDLE" > build/sim-bundle-id  # mac.sh quits the app by it afterwards
xcrun simctl install "$SIM" "$APP"
xcrun simctl ui "$SIM" appearance $([ $DARK = 1 ] && echo dark || echo light)
[ ${#ROUTES[@]} -eq 0 ] && ROUTES=("${OWNWING_DEV_ROUTE:-photos/home}")
# the variables each route launches with (dev-env.sh)
. scripts/dev-env.sh
for r in "${ROUTES[@]}"; do
  xcrun simctl terminate "$SIM" "$BUNDLE" 2>/dev/null || true
  dev_env "$r"
  child=()
  for kv in "${DEV_ENV[@]}"; do child+=("SIMCTL_CHILD_$kv"); done
  env "${child[@]}" xcrun simctl launch "$SIM" "$BUNDLE" ${OWNWING_DEV_LANG:+-AppleLanguages "($OWNWING_DEV_LANG)" -AppleLocale "$OWNWING_DEV_LANG"} \
    ${OWNWING_DEV_RTL:+-AppleTextDirection YES -NSForceRightToLeftWritingDirection YES} >/dev/null
  sleep "${OWNWING_DEV_WAIT:-5}"
  f="$DIR/$(echo "$r" | tr '/' '-')$([ $DARK = 1 ] && echo -dark || true).png"
  xcrun simctl io "$SIM" screenshot "$f" >/dev/null 2>&1 && echo "· $f"
done
