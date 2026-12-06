#!/bin/bash
# The Mac app, built on the Mac over SSH (the host tools/scripts/agent/mac.sh finds), from this checkout's
# clients/desktop/ copied to ~/Developer/ownwing-desktop/ there (never the Mac's own checkout):
#   clients/desktop/scripts/mac.sh          # engine (universal static lib), xcodegen, xcodebuild unsigned
# Signed builds and the App Store / notarized download: docs/mac.md § Building it yourself.
set -euo pipefail
. "$(dirname "$0")/../../../tools/scripts/agent/lib.sh"
KEY=(-i "${MAC_KEY:-$HOME/.ssh/id_ed25519_mac}" -o IdentitiesOnly=yes -o BatchMode=yes -o ConnectTimeout=8)
M=$("$REPO/tools/scripts/agent/mac.sh" host)
exec 9>"$CACHE/mac.lock"; flock 9
rsync -az --delete -e "ssh ${KEY[*]}" --exclude target --exclude 'mac/Engine' --exclude '*.xcodeproj' --exclude build --exclude Config.xcconfig "$REPO/clients/desktop/" "$M:Developer/ownwing-desktop/desktop/"
ssh "${KEY[@]}" "$M" 'export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"; set -e
  cd ~/Developer/ownwing-desktop/desktop/mac
  CARGO_TARGET_DIR=$HOME/Developer/ownwing-desktop/target scripts/build-engine.sh
  xcodegen generate --quiet
  xcodebuild -project OwnWingMac.xcodeproj -scheme OwnWingMac -configuration Debug -derivedDataPath build \
    CODE_SIGNING_ALLOWED=NO CODE_SIGN_IDENTITY="" build -quiet 2>&1 | grep -E "error|warning: unre|BUILD" || true
  test -d build/Build/Products/Debug/OwnWing.app/Contents/PlugIns/OwnWingFiles.appex && echo "BUILD OK: OwnWing.app with its File Provider"'
