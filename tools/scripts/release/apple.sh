#!/usr/bin/env bash
# The iPhone half of .github/workflows/release.yml, on a macOS runner: the app archived, signed and
# sent to App Store Connect. Every secret comes from the environment (GitHub Actions secrets,
# docs/releasing.md); nothing is written outside $RUNNER_TEMP.
#
#   tools/scripts/release/apple.sh setup
#       Xcode (the newest on the runner), XcodeGen, a throwaway keychain with the distribution
#       certificate when it is set (APPLE_DISTRIBUTION_P12_BASE64, APPLE_DISTRIBUTION_P12_PASSWORD),
#       the App Store Connect API key in $RUNNER_TEMP. Without a certificate, Xcode's cloud signing
#       does it through the API key (an Admin key).
#   tools/scripts/release/apple.sh build <folder with project.yml> <scheme> <out>
#       xcodegen, archive, export; uploads to App Store Connect (TestFlight) when PUBLISH is true.
#   tools/scripts/release/apple.sh cleanup
#
# Environment: VERSION (1.2.3), BUILD_NUMBER (feeds.py --version-code), APPLE_TEAM_ID,
# OWNWING_BUNDLE_PREFIX, APP_STORE_CONNECT_KEY_ID, APP_STORE_CONNECT_ISSUER_ID,
# APP_STORE_CONNECT_API_KEY_BASE64, PUBLISH (true: upload).
set -euo pipefail
T=${RUNNER_TEMP:?run me in GitHub Actions (RUNNER_TEMP)}
KC=$T/ownwing-release.keychain-db
KEY=$T/AuthKey_${APP_STORE_CONNECT_KEY_ID:-none}.p8

# written for bash 3.2 (the Mac's /bin/bash) too: no mapfile, no associative arrays

setup() {
  local xcode pw
  xcode=$(ls -d /Applications/Xcode_*.app | sort -V | tail -1)
  sudo xcode-select -s "$xcode"
  xcodebuild -version
  for tool in xcodegen xcbeautify; do command -v "$tool" >/dev/null || brew install "$tool"; done
  printf '%s' "${APP_STORE_CONNECT_API_KEY_BASE64:?}" | base64 --decode > "$KEY"
  chmod 600 "$KEY"
  pw=$(uuidgen)
  security create-keychain -p "$pw" "$KC"
  security set-keychain-settings -lut 21600 "$KC"
  security unlock-keychain -p "$pw" "$KC"
  if [ -n "${APPLE_DISTRIBUTION_P12_BASE64:-}" ]; then
    printf '%s' "$APPLE_DISTRIBUTION_P12_BASE64" | base64 --decode > "$T/distribution.p12"
    security import "$T/distribution.p12" -k "$KC" -P "${APPLE_DISTRIBUTION_P12_PASSWORD:-}" -f pkcs12 \
      -T /usr/bin/codesign -T /usr/bin/security
    rm -f "$T/distribution.p12"
    echo "imported the distribution certificate"
  fi
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$pw" "$KC" >/dev/null
  # shellcheck disable=SC2046 # the user's keychains, one word each
  security list-keychains -d user -s "$KC" $(security list-keychains -d user | tr -d '"')
}

build() {
  local dir=$1 scheme=$2 out=$3 archive plist project destination=export A
  [ "${PUBLISH:-false}" = true ] && destination=upload
  # the iPhone's extension list, written before XcodeGen
  (cd "$dir" && scripts/extensions.sh)
  (cd "$dir" && xcodegen generate)
  project=$(ls -d "$dir"/*.xcodeproj | head -1)
  archive=$T/$scheme.xcarchive
  A=(-allowProvisioningUpdates -authenticationKeyPath "$KEY"
     -authenticationKeyID "${APP_STORE_CONNECT_KEY_ID:?}" -authenticationKeyIssuerID "${APP_STORE_CONNECT_ISSUER_ID:?}")
  xcodebuild archive -project "$project" -scheme "$scheme" -configuration Release -destination 'generic/platform=iOS' \
    -archivePath "$archive" "${A[@]}" \
    MARKETING_VERSION="${VERSION:?}" CURRENT_PROJECT_VERSION="${BUILD_NUMBER:?}" \
    DEVELOPMENT_TEAM="${APPLE_TEAM_ID:?}" OWNWING_BUNDLE_PREFIX="${OWNWING_BUNDLE_PREFIX:?}" | xcbeautify
  plist=$T/export.plist
  cat > "$plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>method</key><string>app-store-connect</string>
  <key>destination</key><string>$destination</string>
  <key>teamID</key><string>$APPLE_TEAM_ID</string>
  <key>signingStyle</key><string>automatic</string>
  <key>manageAppVersionAndBuildNumber</key><false/>
  <key>uploadSymbols</key><true/>
</dict>
</plist>
EOF
  mkdir -p "$out"
  xcodebuild -exportArchive -archivePath "$archive" -exportOptionsPlist "$plist" -exportPath "$out" "${A[@]}" | xcbeautify
  [ "$destination" != upload ] || echo "uploaded $scheme $VERSION ($BUILD_NUMBER) to App Store Connect"
  ls -la "$out"
}

cleanup() {
  security delete-keychain "$KC" 2>/dev/null || true
  rm -f "$KEY" "$T"/*.p12
}

cmd=${1:?setup, build or cleanup}; shift
case $cmd in
  setup|build|cleanup) "$cmd" "$@" ;;
  *) echo "apple.sh: unknown command $cmd" >&2; exit 2 ;;
esac
