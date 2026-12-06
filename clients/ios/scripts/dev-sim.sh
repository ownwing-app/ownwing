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
#   (OWNWING_DEV_ADMIN=1 shows the admin groups; OWNWING_DEV_BACKUP_DEMO=1 signs in to a demo Photos,
#   no server needed); <module>/entry-settings opens a module at its own settings
#   photos/home photos/library photos/memories photos/people photos/more photos/search photos/settings …
#   ui/<tasks|task|task-new|settings|overview|planner-month|planner-week|fitness-today|fitness-plan|fitness-progress|timer|document|table|table-wide|richtext|gradients|accessory|accessory-tabs|inputs|charts|actions|ambient>: an adaptive-UI example
#   (packages/contracts/ui/examples) drawn natively from a bundled fake extension; ext/<id>: an adaptive extension's
#   own dev server (OWNWING_DEV_EXT_URL, OWNWING_DEV_EXT_TOKEN, OWNWING_DEV_EXT_ENTRY, and its manifest's
#   OWNWING_DEV_EXT_COLOR and OWNWING_DEV_EXT_ACCESSORY); live/preview: the Live Activity's
#   Lock Screen and Dynamic Island faces with sample data
# OWNWING_DEV_LANG=fr (or ar, zh-Hans-CN, …) launches the app in that language, as iOS's per-app Language does.
# OWNWING_DEV_ORIENTATION=landscape turns the app on its side once it has launched (the screenshot comes out
# rotated: simctl keeps the device's portrait frame).
# The bundle id comes from clients/ios/Config.xcconfig when it exists, else Base.xcconfig's generic one
# (the simulator needs no signing).
# Sign-in to a dev server without OwnWing ID: export OWNWING_DEV_PHOTOS_URL and OWNWING_DEV_PHOTOS_COOKIE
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
# every OWNWING_DEV_* set here reaches the app (a module's dev server, an extension's own variables)
for v in $(compgen -v | grep '^OWNWING_DEV_' || true); do export "SIMCTL_CHILD_$v=${!v}"; done
# the adaptive UI's examples as one JSON object, for the ui/<example> routes (a fake extension serves them)
ui_examples() {
  local out="{" first=1 f
  for f in ../../packages/contracts/ui/examples/*.json; do
    [ $first = 1 ] || out+=","
    first=0
    out+="\"$(basename "$f" .json)\":$(tr -d '\n' < "$f")"
  done
  echo "$out}"
}
# Home (the hub routes) drawn on the same data as the web's and Android's screenshots: Alice Martin,
# Monday 2026-12-07 09:00 UTC, every app ready, OwnWing's six then Pomodoro with its mark
# (packages/contracts/auth/pomodoro-mark.png); OWNWING_DEV_NOW and OWNWING_DEV_TZ change the moment.
home_apps() {
  local a='' id name
  for id in photos:Photos files:Files notes:Notes calendar:Calendar reminders:Reminders contacts:Contacts; do
    name=${id#*:}; id=${id%%:*}
    a+="{\"id\":\"$id\",\"name\":\"$name\",\"url\":\"https://$id.example.com\",\"core\":true},"
  done
  echo "{\"apps\":[$a{\"id\":\"pomodoro\",\"name\":\"Pomodoro\",\"url\":\"https://pomodoro.example.com\",\"color\":\"#EE5596\",\"core\":false,\"mark\":\"file://$(cd ../../packages/contracts/auth && pwd)/pomodoro-mark.png\"}]}"
}
for r in "${ROUTES[@]}"; do
  xcrun simctl terminate "$SIM" "$BUNDLE" 2>/dev/null || true
  home=()
  case "$r" in
    hub|hub/*) home=(SIMCTL_CHILD_OWNWING_DEV_HOME=1 SIMCTL_CHILD_TZ="${OWNWING_DEV_TZ:-UTC}"
      SIMCTL_CHILD_OWNWING_DEV_NOW="${OWNWING_DEV_NOW:-2026-12-07T09:00:00Z}"
      SIMCTL_CHILD_OWNWING_DEV_PERSON='{"sub":"owner","username":"alice","name":"Alice Martin","kind":"admin"}'
      SIMCTL_CHILD_OWNWING_DEV_APPS="$(home_apps)") ;;
  esac
  SIMCTL_CHILD_OWNWING_DEV_ACCOUNT="$(tr -d '\n' < ../../packages/contracts/auth/account.json)" \
  SIMCTL_CHILD_OWNWING_DEV_PEOPLE="$(tr -d '\n' < ../../packages/contracts/auth/people.json)" \
  SIMCTL_CHILD_OWNWING_DEV_CATALOG="$(tr -d '\n' < ../../packages/contracts/auth/catalog.json)" \
  SIMCTL_CHILD_OWNWING_DEV_ACTIVITY="$(tr -d '\n' < ../../packages/contracts/auth/activity.json)" \
  SIMCTL_CHILD_OWNWING_DEV_GROUPS="$(tr -d '\n' < ../../packages/contracts/auth/groups.json)" \
  SIMCTL_CHILD_OWNWING_DEV_SSO="$(tr -d '\n' < ../../packages/contracts/auth/applications.json)" \
  SIMCTL_CHILD_OWNWING_DEV_TOTP="$(tr -d '\n' < ../../packages/contracts/auth/totp.json)" \
  SIMCTL_CHILD_OWNWING_DEV_APPS="$(tr -d '\n' < ../../packages/contracts/auth/apps.json)" \
  SIMCTL_CHILD_OWNWING_DEV_UI="$(ui_examples)" \
  SIMCTL_CHILD_OWNWING_DEV_APP_PASSWORDS="$(tr -d '\n' < ../../packages/contracts/auth/app-passwords.json)" \
  SIMCTL_CHILD_OWNWING_DEV_AGENTS="$(tr -d '\n' < ../../packages/contracts/auth/agents.json)" \
  SIMCTL_CHILD_OWNWING_DEV_STORAGE="$(tr -d '\n' < ../../packages/contracts/auth/storage.json)" \
  SIMCTL_CHILD_OWNWING_DEV_ERASE="$(tr -d '\n' < ../../packages/contracts/auth/erase.json)" \
  SIMCTL_CHILD_OWNWING_DEV_HUB="$(tr -d '\n' < ../../packages/contracts/auth/hub.json)" \
  SIMCTL_CHILD_OWNWING_DEV_SEARCH="$(tr -d '\n' < ../../packages/contracts/auth/search.json)" \
  SIMCTL_CHILD_OWNWING_DEV_OPEN="${r%%/*}" SIMCTL_CHILD_OWNWING_DEV_ROUTE="$r" \
    env ${home[@]+"${home[@]}"} xcrun simctl launch "$SIM" "$BUNDLE" ${OWNWING_DEV_LANG:+-AppleLanguages "($OWNWING_DEV_LANG)" -AppleLocale "$OWNWING_DEV_LANG"} >/dev/null
  sleep "${OWNWING_DEV_WAIT:-5}"
  f="$DIR/$(echo "$r" | tr '/' '-')$([ $DARK = 1 ] && echo -dark || true).png"
  xcrun simctl io "$SIM" screenshot "$f" >/dev/null 2>&1 && echo "· $f"
done
