#!/bin/bash
# OwnWing Drive for Mac, on a Mac with Xcode (from Linux: tools/scripts/agent/mac.sh drive):
#   clients/drive/scripts/mac.sh            # build clients/drive/mac/.build/app/OwnWing Drive.app (Apple silicon and Intel)
#   clients/drive/scripts/mac.sh install    # … then put it in /Applications and open it (quits the running one)
#   clients/drive/scripts/mac.sh test       # DriveCore's tests
#   clients/drive/scripts/mac.sh zip        # … and OwnWing-Drive-<version>.zip beside it, for a release
# Signing: $DRIVE_SIGN_IDENTITY, else this Mac's first "Developer ID Application" identity, else its
# "Apple Development" one, else ad hoc. VERSION and BUILD (a release's) replace Info.plist's.
set -euo pipefail
PKG="$(cd "$(dirname "$0")/../mac" && pwd)"
OUT="$PKG/.build/app"
APP="$OUT/OwnWing Drive.app"

cmd=${1:-build}
if [ "$cmd" = test ]; then exec swift test --package-path "$PKG"; fi

swift build -c release --package-path "$PKG" --arch arm64 --arch x86_64
BIN="$(swift build -c release --package-path "$PKG" --arch arm64 --arch x86_64 --show-bin-path)/OwnWingDrive"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/OwnWingDrive"
cp "$PKG/Resources/Info.plist" "$APP/Contents/Info.plist"
cp "$PKG/Resources/AppIcon.icns" "$PKG/Resources/MenuBar.png" "$PKG/Resources/MenuBar@2x.png" "$APP/Contents/Resources/"
PL=/usr/libexec/PlistBuddy
# the catalogs, and the languages macOS may pick for it (pt_BR.json → pt-BR)
if [ -d "$PKG/Resources/Locales" ]; then
  cp -R "$PKG/Resources/Locales" "$APP/Contents/Resources/"
  $PL -c "Add :CFBundleLocalizations array" "$APP/Contents/Info.plist"
  i=0
  for f in "$PKG"/Resources/Locales/*.json; do
    $PL -c "Add :CFBundleLocalizations:$i string $(basename "$f" .json | tr _ -)" "$APP/Contents/Info.plist"
    i=$((i + 1))
  done
fi
[ -n "${VERSION:-}" ] && $PL -c "Set :CFBundleShortVersionString $VERSION" "$APP/Contents/Info.plist"
[ -n "${BUILD:-}" ] && $PL -c "Set :CFBundleVersion $BUILD" "$APP/Contents/Info.plist"

ID=${DRIVE_SIGN_IDENTITY:-}
if [ -z "$ID" ]; then
  ids=$(security find-identity -v -p codesigning 2>/dev/null || true)
  ID=$(echo "$ids" | sed -n 's/.*"\(Developer ID Application[^"]*\)".*/\1/p' | head -1)
  [ -z "$ID" ] && ID=$(echo "$ids" | sed -n 's/.*"\(Apple Development[^"]*\)".*/\1/p' | head -1)
fi
codesign --force --options runtime --sign "${ID:--}" "$APP"
codesign --verify --strict "$APP"
echo "· built $APP (signed: ${ID:-ad hoc})"

case $cmd in
  build) ;;
  zip)
    v=$($PL -c "Print :CFBundleShortVersionString" "$APP/Contents/Info.plist")
    (cd "$OUT" && rm -f "OwnWing-Drive-$v.zip" && ditto -c -k --keepParent "OwnWing Drive.app" "OwnWing-Drive-$v.zip")
    echo "· $OUT/OwnWing-Drive-$v.zip" ;;
  install)
    osascript -e 'tell application id "app.ownwing.drive" to quit' >/dev/null 2>&1 || true
    pkill -x OwnWingDrive 2>/dev/null || true
    rm -rf "/Applications/OwnWing Drive.app"
    ditto "$APP" "/Applications/OwnWing Drive.app"
    open "/Applications/OwnWing Drive.app"
    echo "· installed /Applications/OwnWing Drive.app" ;;
  *) sed -n '2,8p' "$0"; exit 2 ;;
esac
