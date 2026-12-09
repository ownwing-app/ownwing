#!/bin/bash
# OwnWing Drive for Windows, cross-compiled on Linux in Docker (the pinned Rust image + MinGW), no Windows needed:
#   clients/drive/scripts/windows.sh                          # cargo build --release for x86_64-pc-windows-gnu
#   clients/drive/scripts/windows.sh clippy -- -D warnings    # any cargo command, for that target
# The image (ownwing-drive-windows:1) is built once from the pinned rust image; the cargo caches
# are tools/scripts/agent/cargo.sh's. The .exe lands in this checkout's build folder ($TARGET in tools/scripts/agent/lib.sh)/drive-windows/
# x86_64-pc-windows-gnu/release/OwnWingDrive.exe. The pure logic's tests run on Linux:
# tools/scripts/agent/cargo.sh clients/drive/windows test. Trying the .exe needs a Windows 10/11 PC (clients/drive/windows/README.md).
set -eu
. "$(dirname "$0")/../../../tools/scripts/agent/lib.sh"
IMAGE=ownwing-drive-windows:1
if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
  docker build -q -t "$IMAGE" - <<'DOCKERFILE' >/dev/null
FROM rust:1.100.0-trixie
RUN apt-get update && apt-get install -y --no-install-recommends gcc-mingw-w64-x86-64 binutils-mingw-w64-x86-64 && rm -rf /var/lib/apt/lists/* \
 && rustup component add clippy && rustup target add x86_64-pc-windows-gnu
DOCKERFILE
fi
[ $# -eq 0 ] && set -- build --release
CMD=$1; shift
mkdir -p "$CACHE/cargo-home" "$TARGET"
exec docker run --rm -v "$REPO":/repo -v "$CACHE/cargo-home":/cargo -v "$TARGET":/target \
  -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target/drive-windows -w /repo/clients/drive/windows \
  -u "$(id -u):$(id -g)" "$IMAGE" cargo "$CMD" --target x86_64-pc-windows-gnu "$@"
