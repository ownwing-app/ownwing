#!/usr/bin/env bash
# The Apple half of .github/workflows/release.yml, on a macOS runner: one script so the iPhone, the
# Mac App Store and the Mac's GitHub download sign the same way. Every secret comes from the
# environment (GitHub Actions secrets, docs/releasing.md); nothing is written outside $RUNNER_TEMP.
#
#   tools/scripts/release/apple.sh setup
#       Xcode (the newest on the runner), XcodeGen, a throwaway keychain with the certificates that
#       are set (APPLE_DEVELOPER_ID_P12_BASE64, APPLE_DISTRIBUTION_P12_BASE64, each with its
#       _PASSWORD), the App Store Connect API key in $RUNNER_TEMP. Without a certificate, Xcode's
#       cloud signing does it through the API key (an Admin key).
#   tools/scripts/release/apple.sh build <folder with project.yml> <scheme> <ios|macos> <app-store-connect|developer-id> <out>
#       xcodegen, archive, export. app-store-connect uploads to App Store Connect (TestFlight) when
#       PUBLISH is true; developer-id leaves the signed .app in <out>.
#   tools/scripts/release/apple.sh dmg <OwnWing.app> <out.dmg>
#       a .dmg, signed with the Developer ID, notarized (notarytool, the API key) and stapled.
#   tools/scripts/release/apple.sh sparkle <out.dmg> <out signature file>
#       the EdDSA signature Sparkle checks (SPARKLE_PRIVATE_KEY, sign_update of SPARKLE_VERSION).
#   tools/scripts/release/apple.sh cleanup
#
# Environment: VERSION (1.2.3), BUILD_NUMBER (feeds.py --version-code), APPLE_TEAM_ID,
# OWNWING_BUNDLE_PREFIX, APP_STORE_CONNECT_KEY_ID, APP_STORE_CONNECT_ISSUER_ID,
# APP_STORE_CONNECT_API_KEY_BASE64, PUBLISH (true: upload), OWNWING_UPDATE_FEED (the Mac's appcast).
set -euo pipefail
T=${RUNNER_TEMP:?run me in GitHub Actions (RUNNER_TEMP)}
KC=$T/ownwing-release.keychain-db
KEY=$T/AuthKey_${APP_STORE_CONNECT_KEY_ID:-none}.p8
SPARKLE_VERSION=${SPARKLE_VERSION:-2.7.1}

# written for bash 3.2 (the Mac's /bin/bash) too: no mapfile, no associative arrays

setup() {
  local xcode pw pair b64 pass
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
  for pair in DEVELOPER_ID DISTRIBUTION; do
    b64=APPLE_${pair}_P12_BASE64 pass=APPLE_${pair}_P12_PASSWORD
    [ -n "${!b64:-}" ] || continue
    printf '%s' "${!b64}" | base64 --decode > "$T/$pair.p12"
    security import "$T/$pair.p12" -k "$KC" -P "${!pass:-}" -f pkcs12 \
      -T /usr/bin/codesign -T /usr/bin/security -T /usr/bin/productbuild -T /usr/bin/productsign
    rm -f "$T/$pair.p12"
    echo "imported the $pair certificate"
  done
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$pw" "$KC" >/dev/null
  # shellcheck disable=SC2046 # the user's keychains, one word each
  security list-keychains -d user -s "$KC" $(security list-keychains -d user | tr -d '"')
}

build() {
  local dir=$1 scheme=$2 platform=$3 method=$4 out=$5 dest archive plist project destination=export A
  case $platform in ios) dest='generic/platform=iOS' ;; macos) dest='generic/platform=macOS' ;; *) echo "platform: ios or macos" >&2; exit 2 ;; esac
  [ "$method" = app-store-connect ] && [ "${PUBLISH:-false}" = true ] && destination=upload
  # what the folder generates before XcodeGen: the iPhone's extension list, a Rust engine, …
  [ ! -x "$dir/scripts/extensions.sh" ] || (cd "$dir" && scripts/extensions.sh)
  [ ! -x "$dir/scripts/ci-prebuild.sh" ] || (cd "$dir" && scripts/ci-prebuild.sh "$method")
  (cd "$dir" && xcodegen generate)
  project=$(ls -d "$dir"/*.xcodeproj | head -1)
  archive=$T/$scheme-$platform-$method.xcarchive
  A=(-allowProvisioningUpdates -authenticationKeyPath "$KEY"
     -authenticationKeyID "${APP_STORE_CONNECT_KEY_ID:?}" -authenticationKeyIssuerID "${APP_STORE_CONNECT_ISSUER_ID:?}")
  xcodebuild archive -project "$project" -scheme "$scheme" -configuration Release -destination "$dest" \
    -archivePath "$archive" "${A[@]}" \
    MARKETING_VERSION="${VERSION:?}" CURRENT_PROJECT_VERSION="${BUILD_NUMBER:?}" \
    DEVELOPMENT_TEAM="${APPLE_TEAM_ID:?}" OWNWING_BUNDLE_PREFIX="${OWNWING_BUNDLE_PREFIX:?}" \
    OWNWING_DISTRIBUTION="$method" OWNWING_UPDATE_FEED="${OWNWING_UPDATE_FEED:-}" | xcbeautify
  plist=$T/export-$platform-$method.plist
  cat > "$plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>method</key><string>$method</string>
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
  [ "$destination" != upload ] || echo "uploaded $scheme ($platform) $VERSION ($BUILD_NUMBER) to App Store Connect"
  ls -la "$out"
}

dmg() {
  local app=$1 out=$2 stage
  stage=$T/dmg-stage
  rm -rf "$stage" && mkdir -p "$stage" "$(dirname "$out")"
  cp -R "$app" "$stage/"
  ln -s /Applications "$stage/Applications"
  hdiutil create -volname OwnWing -srcfolder "$stage" -ov -format UDZO "$out"
  codesign --sign "Developer ID Application" --keychain "$KC" --timestamp "$out"
  xcrun notarytool submit "$out" --key "$KEY" --key-id "${APP_STORE_CONNECT_KEY_ID:?}" \
    --issuer "${APP_STORE_CONNECT_ISSUER_ID:?}" --wait --timeout 30m
  xcrun stapler staple "$out"
  xcrun stapler validate "$out"
  spctl --assess --type open --context context:primary-signature --verbose "$out"
}

sparkle() {
  local dmg=$1 out=$2 dir=$T/sparkle
  mkdir -p "$dir"
  curl -fsSL "https://github.com/sparkle-project/Sparkle/releases/download/$SPARKLE_VERSION/Sparkle-$SPARKLE_VERSION.tar.xz" | tar -xJ -C "$dir"
  printf '%s' "${SPARKLE_PRIVATE_KEY:?}" > "$T/sparkle_key"
  chmod 600 "$T/sparkle_key"
  "$dir/bin/sign_update" --ed-key-file "$T/sparkle_key" "$dmg" > "$out"
  rm -f "$T/sparkle_key"
  cat "$out"
}

cleanup() {
  security delete-keychain "$KC" 2>/dev/null || true
  rm -f "$KEY" "$T/sparkle_key" "$T"/*.p12
}

cmd=${1:?setup, build, dmg, sparkle or cleanup}; shift
case $cmd in
  setup|build|dmg|sparkle|cleanup) "$cmd" "$@" ;;
  *) echo "apple.sh: unknown command $cmd" >&2; exit 2 ;;
esac
