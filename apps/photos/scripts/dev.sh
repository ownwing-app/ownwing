#!/bin/sh
# Run a command in the pinned dev container with the repo at /src and persistent cargo caches.
# Usage: scripts/dev.sh cargo build --release
# The repo's packages/contracts/ is mounted at /packages/contracts (= server/../../../packages/contracts from /src/server) for the tests.
# Folders (scripts/env.sh): caches and /data under PHOTOS_DEV_HOME. /photos is an empty dev library,
# or PHOTOS_LIBRARY read-only when it is set (read-write only with PHOTOS_RW=1); /appdata is
# PHOTOS_DEV_HOME's, or PHOTOS_APPDATA when set.
set -eu
cd "$(dirname "$0")/.."
. scripts/env.sh
D=$PHOTOS_DEV_HOME
mkdir -p "$D/cargo" "$D/target" "$D/data" "$D/library" "$D/appdata"
RO=":ro"; [ "${PHOTOS_RW:-0}" = 1 ] && RO=""
LIB=${PHOTOS_LIBRARY:-$D/library}
APPDATA=${PHOTOS_APPDATA:-$D/appdata}
# shellcheck disable=SC2086 # DEV_ARGS is a list of arguments
exec docker run --rm -i ${DEV_TTY:-} -u "$DEV_USER" \
  -e TZ="${TZ:-UTC}" -e RUST_LOG="${RUST_LOG:-info}" -e PHOTOS_DATA=/data -e PHOTOS_LIBRARY=/photos -e PHOTOS_APPDATA=/appdata \
  -v "$PWD:/src" -v "$PWD/../../packages/contracts:/packages/contracts:ro" -v "$PWD/../../packages/crates:/packages/crates:ro" -v "$D/cargo:/cargo" -v "$D/target:/target" \
  -v "$D/data:/data" -v "$LIB:/photos$RO" -v "$APPDATA:/appdata" \
  ${DEV_ARGS:-} -w /src/server photos-dev:1 "$@"
