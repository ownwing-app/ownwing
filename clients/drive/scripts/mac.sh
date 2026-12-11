#!/bin/bash
# OwnWing Drive for Mac, on a Mac with Xcode and XcodeGen (from Linux: tools/scripts/agent/mac.sh drive):
#   clients/drive/scripts/mac.sh            # build clients/drive/mac/.build/app/OwnWing Drive.app (Apple silicon and Intel)
#   clients/drive/scripts/mac.sh install    # … then put it in /Applications and open it (quits the running one)
#   clients/drive/scripts/mac.sh test       # DriveCore's tests
#   clients/drive/scripts/mac.sh zip        # … and OwnWing-Drive-<version>.zip beside it, for a release
# Signing: Xcode's automatic signing with your team (clients/drive/mac/Base.xcconfig), which makes the
# profiles the app group and keychain group need (-allowProvisioningUpdates); UNSIGNED=1 builds without
# (Finder's extension then can't get the session). VERSION and BUILD (a release's) replace project.yml's.
set -euo pipefail
export PATH=/opt/homebrew/bin:/usr/local/bin:$PATH
PKG="$(cd "$(dirname "$0")/../mac" && pwd)"
OUT="$PKG/.build/app"
APP="$OUT/OwnWing Drive.app"

cmd=${1:-build}
if [ "$cmd" = test ]; then exec swift test --package-path "$PKG"; fi

cd "$PKG"
xcodegen generate --quiet
args=(-project OwnWingDrive.xcodeproj -scheme OwnWingDrive -configuration Release -derivedDataPath "$PKG/.build/xcode"
      -destination 'generic/platform=macOS' ARCHS='arm64 x86_64' ONLY_ACTIVE_ARCH=NO)
[ -n "${VERSION:-}" ] && args+=(MARKETING_VERSION="$VERSION")
[ -n "${BUILD:-}" ] && args+=(CURRENT_PROJECT_VERSION="$BUILD")
if [ -n "${UNSIGNED:-}" ]; then
  args+=(CODE_SIGNING_ALLOWED=NO)
else
  args+=(-allowProvisioningUpdates)
fi
BUILT="$PKG/.build/xcode/Build/Products/Release/OwnWing Drive.app"
rm -rf "$BUILT"
mkdir -p "$PKG/.build"
if ! xcodebuild "${args[@]}" build > "$PKG/.build/xcodebuild.log" 2>&1 || [ ! -d "$BUILT" ]; then
  grep -E 'error:' "$PKG/.build/xcodebuild.log" | sort -u | head -20
  echo "· the build failed (clients/drive/mac/.build/xcodebuild.log)"
  exit 1
fi
rm -rf "$APP"
mkdir -p "$OUT"
ditto "$BUILT" "$APP"
PL=/usr/libexec/PlistBuddy
if [ -n "${UNSIGNED:-}" ]; then
  codesign --force --deep --sign - "$APP"
  echo "· built $APP (not signed: OwnWing in Finder needs a team build)"
else
  codesign --verify --strict --deep "$APP"
  echo "· built $APP (signed: $(codesign -dvv "$APP" 2>&1 | sed -n 's/^Authority=//p' | head -1))"
fi

case $cmd in
  build) ;;
  zip)
    v=$($PL -c "Print :CFBundleShortVersionString" "$APP/Contents/Info.plist")
    (cd "$OUT" && rm -f "OwnWing-Drive-$v.zip" && ditto -c -k --keepParent "OwnWing Drive.app" "OwnWing-Drive-$v.zip")
    echo "· $OUT/OwnWing-Drive-$v.zip" ;;
  install)
    id=$($PL -c "Print :CFBundleIdentifier" "$APP/Contents/Info.plist")
    osascript -e "tell application id \"$id\" to quit" >/dev/null 2>&1 || true
    pkill -x "OwnWing Drive" 2>/dev/null || true
    rm -rf "/Applications/OwnWing Drive.app"
    ditto "$APP" "/Applications/OwnWing Drive.app"
    open "/Applications/OwnWing Drive.app"
    echo "· installed /Applications/OwnWing Drive.app" ;;
  *) sed -n '2,9p' "$0"; exit 2 ;;
esac
