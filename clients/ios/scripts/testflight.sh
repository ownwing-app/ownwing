#!/bin/bash
# Archive OwnWing for the App Store and upload it to App Store Connect (TestFlight), from a Mac whose
# Xcode is signed in to your Apple Developer account. No API key: Xcode's own account signs and
# uploads. The release workflow does the same in CI with an API key (docs/releasing.md).
# Run on the Mac from a normal Terminal window (signing needs your unlocked login keychain):
#   TEAM=ABCDE12345 PREFIX=com.you clients/ios/scripts/testflight.sh archive   # registers the bundle ids
#   TEAM=ABCDE12345 PREFIX=com.you clients/ios/scripts/testflight.sh upload    # once the app exists in App Store Connect
# The bundle id is <PREFIX>.ownwing; the version and build number are project.yml's.
set -euo pipefail
export PATH=/opt/homebrew/bin:/usr/local/bin:$PATH
unset SDKROOT LIBRARY_PATH LDFLAGS CPATH CFLAGS CPPFLAGS CC CXX
cd "$(dirname "$0")/.."
: "${TEAM:?set TEAM to your Apple Developer team id}" "${PREFIX:?set PREFIX to the bundle id prefix}"
ARCHIVE=build/OwnWing.xcarchive
LOG=${LOG:-build/testflight.log}
mkdir -p build
exec > >(tee "$LOG") 2>&1

case ${1:-} in
  archive)
    echo "· generating the project"
    scripts/extensions.sh
    xcodegen generate --quiet
    echo "· archiving $PREFIX.ownwing (Xcode may ask to use your keychain: choose Always Allow)"
    rm -rf "$ARCHIVE"
    xcodebuild archive -project OwnWing.xcodeproj -scheme OwnWing -configuration Release \
      -destination generic/platform=iOS -archivePath "$ARCHIVE" -allowProvisioningUpdates \
      DEVELOPMENT_TEAM="$TEAM" OWNWING_BUNDLE_PREFIX="$PREFIX" CODE_SIGN_STYLE=Automatic -quiet
    echo "· archived" ;;
  upload)
    [ -d "$ARCHIVE" ] || { echo "No archive: run '$0 archive' first."; exit 1; }
    cat > build/ExportOptions.plist <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>method</key><string>app-store-connect</string>
  <key>destination</key><string>upload</string>
  <key>teamID</key><string>$TEAM</string>
  <key>signingStyle</key><string>automatic</string>
  <key>manageAppVersionAndBuildNumber</key><false/>
</dict></plist>
EOF
    echo "· uploading to App Store Connect"
    # the system's rsync: Xcode's export fails on Homebrew's (rsync 3.x, "Copy failed")
    PATH=/usr/bin:/bin:/usr/sbin:/sbin xcodebuild -exportArchive -archivePath "$ARCHIVE" -exportOptionsPlist build/ExportOptions.plist \
      -exportPath build/export -allowProvisioningUpdates
    echo "· uploaded: it appears in TestFlight once Apple has processed it" ;;
  *) sed -n '2,8p' "$0"; exit 2 ;;
esac
echo "· done"
