#!/bin/sh
# A local Notes for development and browser checks, on 127.0.0.1:8098, against a THROWAWAY data
# folder (never a real install's): ~/.cache/ownwing/notes-dev/run (NOTES_RESET=1 starts empty).
# It trusts the DEV signing key (scripts/dev-signin.mjs), never OwnWing ID's real one.
#   scripts/dev-server.sh          build the server, serve web/dist (cd web && npm run build first)
#   node scripts/dev-signin.mjs http://127.0.0.1:8098    prints a cookie (notes_session=…)
set -eu
cd "$(dirname "$0")/.."
HOME_DEV=${NOTES_DEV_HOME:-${XDG_CACHE_HOME:-$HOME/.cache}/ownwing/notes-dev}
RUN=$HOME_DEV/run
[ "${NOTES_RESET:-0}" = 1 ] && rm -rf "$RUN"
mkdir -p "$RUN" "$HOME_DEV/cargo" "$HOME_DEV/target"
docker run --rm -u "$(id -u):$(id -g)" -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target \
  -v "$PWD:/src" -v "$HOME_DEV/cargo:/cargo" -v "$HOME_DEV/target:/target" -w /src/server \
  rust:1.100.0-trixie cargo build --release
docker rm -f notes-dev >/dev/null 2>&1 || true
exec docker run --rm --name notes-dev --network host -u "$(id -u):$(id -g)" \
  -e RUST_LOG="${RUST_LOG:-info}" -e TZ="${TZ:-UTC}" \
  -e NOTES_BIND=127.0.0.1:8098 -e NOTES_DATA=/notes-run -e NOTES_WEB=/src/web/dist -e NOTES_LOCALES=/src/server/locales \
  -e NOTES_PUBLIC_URL=http://127.0.0.1:8098 -e NOTES_INSECURE_COOKIES=1 \
  -e OWNWING_ID_PUBLIC_KEY="$(node scripts/dev-signin.mjs --public-key)" -e OWNWING_ID_URL=http://127.0.0.1:8098/dev-no-ownwing-id \
  -v "$PWD:/src:ro" -v "$RUN:/notes-run" -v "$HOME_DEV/target:/target:ro" \
  rust:1.100.0-trixie /target/release/notes serve
