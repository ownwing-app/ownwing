#!/bin/bash
# Rust checks in the pinned toolchain image, from any folder.
#   tools/scripts/agent/cargo.sh apps/auth/server test
#   tools/scripts/agent/cargo.sh packages/sdk/rust test --all-targets       # any crate folder, an extension's server too
# Photos and Files have their own dev image with libvips/ffmpeg: use `scripts/dev.sh cargo …` in
# apps/photos and apps/files instead.
set -eu
. "$(dirname "$0")/lib.sh"
D=${1:?crate folder, relative to the repo}; shift
mkdir -p "$CACHE/cargo-home" "$CACHE/cargo-target"
exec docker run --rm -v "$REPO":/repo -v "$CACHE/cargo-home":/cargo -v "$CACHE/cargo-target":/target \
  -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR="/target/$(echo "$D" | tr / -)" -w "/repo/$D" \
  -u "$(id -u):$(id -g)" rust:1.100.0-trixie cargo "$@"
