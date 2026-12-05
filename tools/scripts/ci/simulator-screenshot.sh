#!/bin/sh
# Builds OwnWing for the simulator, launches it and saves a screenshot (signed-out first run), so CI
# shows what the app looks like. Run from clients/ios/ after `xcodegen generate`.
set -eu
DEST=$(../../tools/scripts/ci/sim-destination.sh)
UDID=${DEST##*id=}
mkdir -p build/screens
xcodebuild build -project OwnWing.xcodeproj -scheme OwnWing -configuration Debug -destination "$DEST" \
  -derivedDataPath build/dd CODE_SIGNING_ALLOWED=NO -quiet
APP=$(find build/dd/Build/Products -name 'OwnWing.app' -maxdepth 3 | head -1)
xcrun simctl boot "$UDID" 2>/dev/null || true
xcrun simctl bootstatus "$UDID" -b
xcrun simctl status_bar "$UDID" override --time 9:41 --batteryState charged --batteryLevel 100 || true
xcrun simctl install "$UDID" "$APP"
# the bundle id comes from Config.xcconfig (or Config.example's default): read it from the build
BUNDLE_ID=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$APP/Info.plist")
xcrun simctl launch "$UDID" "$BUNDLE_ID"
sleep 6
xcrun simctl io "$UDID" screenshot build/screens/ownwing-hub.png
xcrun simctl ui "$UDID" appearance dark
sleep 2
xcrun simctl io "$UDID" screenshot build/screens/ownwing-hub-dark.png
echo "screens in clients/ios/build/screens"
