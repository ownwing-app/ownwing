#!/bin/bash
# The Windows app, cross-compiled on Linux in Docker (the pinned Rust image + MinGW), no Windows needed:
#   clients/desktop/scripts/windows.sh                 # cargo build --release for x86_64-pc-windows-gnu
#   clients/desktop/scripts/windows.sh clippy          # any cargo command, for that target
# The image (ownwing-desktop-windows:1) is built once from the pinned rust image; the cargo caches
# are tools/scripts/agent/cargo.sh's. The .exe lands in this checkout's build folder ($TARGET in tools/scripts/agent/lib.sh)/desktop-windows/
# x86_64-pc-windows-gnu/release/OwnWing.exe. Testing it needs a Windows 10 1809+ PC (docs/windows.md).
set -eu
. "$(dirname "$0")/../../../tools/scripts/agent/lib.sh"
IMAGE=ownwing-desktop-windows:1
if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
  docker build -q -t "$IMAGE" - <<'DOCKERFILE' >/dev/null
FROM rust:1.100.0-trixie
RUN apt-get update && apt-get install -y --no-install-recommends gcc-mingw-w64-x86-64 && rm -rf /var/lib/apt/lists/* \
 && rustup target add x86_64-pc-windows-gnu
DOCKERFILE
fi
[ $# -eq 0 ] && set -- build --release
CMD=$1; shift
mkdir -p "$CACHE/cargo-home" "$TARGET"
exec docker run --rm -v "$REPO":/repo -v "$CACHE/cargo-home":/cargo -v "$TARGET":/target \
  -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target/desktop-windows -w /repo/clients/desktop \
  -u "$(id -u):$(id -g)" "$IMAGE" cargo "$CMD" --target x86_64-pc-windows-gnu -p ownwing-windows "$@"
