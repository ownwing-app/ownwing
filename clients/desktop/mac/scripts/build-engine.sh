#!/bin/bash
# On the Mac: the engine as one universal static library for the Xcode project.
#   clients/desktop/mac/scripts/build-engine.sh      → clients/desktop/mac/Engine/libownwing_sync.a (arm64 + x86_64)
# Needs rustup (https://rustup.rs); adds the two Apple targets the first time.
set -euo pipefail
cd "$(dirname "$0")/../../engine"
export MACOSX_DEPLOYMENT_TARGET=14.0
for t in aarch64-apple-darwin x86_64-apple-darwin; do
  rustup target list --installed | grep -qx "$t" || rustup target add "$t"
  cargo build --release --lib --target "$t"
done
OUT=../mac/Engine
mkdir -p "$OUT"
T=${CARGO_TARGET_DIR:-../target}
lipo -create "$T/aarch64-apple-darwin/release/libownwing_sync.a" "$T/x86_64-apple-darwin/release/libownwing_sync.a" -output "$OUT/libownwing_sync.a"
echo "$OUT/libownwing_sync.a"
