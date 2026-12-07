#!/bin/bash
# The iOS Core packages on Linux, in Docker: clients/ios/Packages/OwnWingCore (OwnWingCore, PhotosCore,
# FilesCore), then every extension's iPhone package (extensions/*/ios, each
# <Name>Core). The same swift command runs in each.
#   tools/scripts/agent/swift.sh test
#   tools/scripts/agent/swift.sh --package packages/sdk/swift test    # only that package (any folder in the repo)
# SwiftUI targets (…Feature, OwnWingUI, the app) only build on the Mac: tools/scripts/agent/mac.sh.
set -eu
. "$(dirname "$0")/lib.sh"
mkdir -p "$CACHE/swiftbuild"
run() {
  local pkg=$1 scratch=$2; shift 2
  echo "== $pkg"
  mkdir -p "$CACHE/$scratch"
  docker run --rm -v "$REPO":/repo -v "$CACHE/$scratch":/build -w "/repo/$pkg" \
    -u "$(id -u):$(id -g)" -e HOME=/tmp swift:6.2-noble swift "$@" --scratch-path /build
}
if [ "${1:-}" = "--package" ]; then
  pkg=${2:?a package folder, relative to the repo}; shift 2
  run "$pkg" "swiftbuild-$(echo "$pkg" | tr / -)" "$@"
  exit
fi
run clients/ios/Packages/OwnWingCore swiftbuild "$@"
for p in "$REPO"/extensions/*/ios; do
  [ -f "$p/Package.swift" ] || continue
  name=$(basename "$(dirname "$p")")
  run "extensions/$name/ios" "swiftbuild-ext-$name" "$@"
done
