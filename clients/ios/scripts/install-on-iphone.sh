#!/bin/bash
# Build OwnWing, sign it with your Apple ID, install it on the connected iPhone and open it.
# Run on the Mac from a normal Terminal window (signing needs your unlocked login keychain):
#   clients/ios/scripts/install-on-iphone.sh            # team and iPhone found automatically
#   TEAM=ABCDE12345 DEVICE=<udid> clients/ios/scripts/install-on-iphone.sh
# Your bundle id and team come from clients/ios/Config.xcconfig (copy Config.example.xcconfig). Without it,
# the team is the Apple Development certificate in your keychain and the bundle id
# app.ownwing.<team>.ownwing (PREFIX=com.you overrides the prefix).
# Needs Xcode with your Apple ID added (Xcode › Settings › Accounts) and `brew install xcodegen`.
# A free Apple ID's installs stop opening after 7 days: run this again to renew.
set -euo pipefail
export PATH=/opt/homebrew/bin:/usr/local/bin:$PATH
# a shell profile that points these at the macOS SDK breaks iOS builds (macOS libraries get linked)
unset SDKROOT LIBRARY_PATH LDFLAGS CPATH CFLAGS CPPFLAGS CC CXX
cd "$(dirname "$0")/.."
LOG=${LOG:-build/install.log}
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
DEVICE=${DEVICE:-$(xcrun xctrace list devices 2>/dev/null | grep -v -i simulator | sed -n 's/^.*iPhone.*(\([0-9A-F-]\{20,\}\))$/\1/p' | head -1)}
[ -n "$DEVICE" ] || { echo "No iPhone found: connect it (cable or same Wi-Fi), unlock it and trust this Mac."; exit 1; }
echo "· iPhone $DEVICE"

echo "· generating the project"
scripts/extensions.sh
xcodegen generate --quiet

echo "· building and signing (Xcode may ask to use your keychain: choose Always Allow)"
xcodebuild build -project OwnWing.xcodeproj -scheme OwnWing -configuration Debug \
  -destination "platform=iOS,id=$DEVICE" -derivedDataPath build/device \
  -allowProvisioningUpdates -allowProvisioningDeviceRegistration \
  ${SETTINGS[@]+"${SETTINGS[@]}"} CODE_SIGN_STYLE=Automatic -quiet
APP=build/device/Build/Products/Debug-iphoneos/OwnWing.app
BUNDLE=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$APP/Info.plist")

echo "· installing on the iPhone ($BUNDLE)"
xcrun devicectl device install app --device "$DEVICE" "$APP" >/dev/null
echo "· opening OwnWing"
xcrun devicectl device process launch --device "$DEVICE" "$BUNDLE" >/dev/null || \
  echo "  Installed. If iOS blocks it: Settings › General › VPN & Device Management › trust your Apple ID, then open OwnWing."
echo "· done"
