#!/bin/sh
# Run a command in Files' pinned dev container: the repo's apps/files at /src, packages/contracts/ at
# /packages/contracts, packages/crates/ (the DAV layer) at /packages/crates, persistent cargo caches under FILES_DEV_HOME (scripts/env.sh). Never mounts people's
# real folders.
# Usage: scripts/dev.sh cargo test --release
set -eu
cd "$(dirname "$0")/.."
. scripts/env.sh
docker build -q -t files-dev:1 dev/ >/dev/null
mkdir -p "$FILES_DEV_HOME/cargo" "$FILES_DEV_HOME/target"
# shellcheck disable=SC2086 # DEV_ARGS is a list of arguments
exec docker run --rm -i ${DEV_TTY:-} -u "$DEV_USER" -e TZ="${TZ:-UTC}" -e RUST_LOG="${RUST_LOG:-info}" \
  -v "$PWD:/src" -v "$PWD/../../packages/contracts:/packages/contracts:ro" -v "$PWD/../../packages/crates:/packages/crates:ro" \
  -v "$FILES_DEV_HOME/cargo:/cargo" -v "$FILES_DEV_HOME/target:/target" \
  ${DEV_ARGS:-} -w /src/server files-dev:1 "$@"
