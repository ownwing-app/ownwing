#!/bin/bash
# Build OwnWing for Mac (decision 0018), sign it with your Apple ID, put it in /Applications and open it.
# Run on the Mac (tools/scripts/agent/mac.sh install-mac does it over SSH):
#   clients/ios/scripts/install-on-mac.sh               # team found automatically, a Release build
#   CONFIG=Debug clients/ios/scripts/install-on-mac.sh  # a Debug build (reads OWNWING_DEV_* at launch)
#   BUILD_ONLY=1 clients/ios/scripts/install-on-mac.sh  # build and sign, install nothing
#   OPEN_ENV="OWNWING_DEV_ROUTE=hub …" …               # variables for the launch (Debug builds read them)
#   SIGNING=team|local                                  # default: team when Xcode has an Apple account, else local
# team: Xcode's automatic signing with your team (provisioning profiles): everything, OwnWing in Finder included.
# local: your Apple Development certificate and no profile (Xcode has no account): runs on this Mac, but without the
# shared keychain group and app group only a profile allows, so OwnWing in Finder, Sign in with Touch ID and the
# Touch ID step-up key wait for a team build (Entitlements/OwnWingMacLocal.entitlements).
# Your bundle id and team come from clients/ios/Config.xcconfig (copy Config.example.xcconfig), as for the
# iPhone. Needs Xcode with your Apple ID added (Xcode › Settings › Accounts) and `brew install xcodegen`.
set -euo pipefail
export PATH=/opt/homebrew/bin:/usr/local/bin:$PATH
# a shell profile's compiler variables would leak into Xcode's build
unset SDKROOT LIBRARY_PATH LDFLAGS CPATH CFLAGS CPPFLAGS CC CXX
cd "$(dirname "$0")/.."
LOG=${LOG:-build/install-mac.log}
CONFIG=${CONFIG:-Release}
mkdir -p build
exec > >(tee "$LOG") 2>&1

SETTINGS=()
if [ -f Config.xcconfig ]; then
  echo "· bundle id and team from Config.xcconfig"
  [ -n "${TEAM:-}" ] && SETTINGS+=(DEVELOPMENT_TEAM="$TEAM")
  [ -n "${PREFIX:-}" ] && SETTINGS+=(OWNWING_BUNDLE_PREFIX="$PREFIX")
else
  TEAM=${TEAM:-$(security find-certificate -a -c "Apple Development" -p 2>/dev/null | openssl x509 -noout -subject 2>/dev/null | sed -n 's/.*OU=\([A-Z0-9]*\).*/\1/p' | head -1)}
  [ -n "$TEAM" ] || { echo "No Apple Development certificate: add your Apple ID in Xcode › Settings › Accounts, or fill in clients/ios/Config.xcconfig."; exit 1; }
  PREFIX=${PREFIX:-app.ownwing.$(echo "$TEAM" | tr '[:upper:]' '[:lower:]')}
  echo "· no Config.xcconfig: team $TEAM, bundle id $PREFIX.ownwing"
  SETTINGS+=(DEVELOPMENT_TEAM="$TEAM" OWNWING_BUNDLE_PREFIX="$PREFIX")
fi

if [ -z "${SIGNING:-}" ]; then
  # an account Xcode knows is an entry (its identifier) in this list; none: an empty list
  if defaults read com.apple.dt.Xcode DVTDeveloperAccountManagerAppleIDLists 2>/dev/null | grep -q 'identifier'; then SIGNING=team; else SIGNING=local; fi
fi
if [ "$SIGNING" = local ]; then
  echo "· Xcode has no Apple account (Xcode › Settings › Accounts): signing for this Mac only with your Apple Development"
  echo "  certificate; OwnWing in Finder and Touch ID's keychain items need a team build (add the account, run this again)"
  SETTINGS+=(CODE_SIGN_STYLE=Manual "CODE_SIGN_IDENTITY=Apple Development" PROVISIONING_PROFILE_SPECIFIER=
    CODE_SIGN_ENTITLEMENTS=Entitlements/OwnWingMacLocal.entitlements)
else
  SETTINGS+=(CODE_SIGN_STYLE=Automatic -allowProvisioningUpdates -allowProvisioningDeviceRegistration)
fi

echo "· generating the project"
scripts/extensions.sh
xcodegen generate --quiet

echo "· building and signing ($CONFIG, $SIGNING; Xcode may ask to use your keychain: choose Always Allow)"
xcodebuild build -project OwnWing.xcodeproj -scheme OwnWingMac -configuration "$CONFIG" \
  -destination "platform=macOS" -derivedDataPath build/mac \
  ${SETTINGS[@]+"${SETTINGS[@]}"} -quiet
APP=build/mac/Build/Products/$CONFIG/OwnWing.app
codesign --verify --deep --strict "$APP"
[ -n "${BUILD_ONLY:-}" ] && { echo "· built $APP"; echo "· done"; exit 0; }

echo "· installing in /Applications"
BUNDLE=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$APP/Contents/Info.plist")
osascript -e "tell application id \"$BUNDLE\" to quit" >/dev/null 2>&1 || true
for _ in 1 2 3 4 5; do pgrep -f "/Applications/OwnWing.app/Contents/MacOS/OwnWing" >/dev/null || break; sleep 1; done
pkill -f "/Applications/OwnWing.app/Contents/MacOS/OwnWing" 2>/dev/null || true
rm -rf /Applications/OwnWing.app
ditto "$APP" /Applications/OwnWing.app
# Finder's File Provider is the app's extension: registering the app makes it known at once
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f /Applications/OwnWing.app

echo "· opening OwnWing"
ENVS=()
for v in ${OPEN_ENV:-}; do ENVS+=(--env "$v"); done
open ${ENVS[@]+"${ENVS[@]}"} /Applications/OwnWing.app
echo "· done"
