#!/bin/sh
# A local Files for development and browser checks, on 127.0.0.1:8099, against THROWAWAY folders
# (never people's real folders): <FILES_DEV_HOME>/run/{users,data} (scripts/env.sh). It trusts the
# DEV signing key (scripts/dev-signin.mjs), never OwnWing ID's real one.
#   scripts/dev-server.sh          build the server, serve web/dist (npm run build first)
#   FILES_RESET=1 scripts/dev-server.sh   start from empty folders
#   FILES_ML_URL=fake scripts/dev-server.sh   the AI's stand-in models without a GPU (default fake-gpu:
#                                         deterministic vectors and answers; or a real photos-ml's address)
set -eu
cd "$(dirname "$0")/.."
. scripts/env.sh
RUN=$FILES_DEV_HOME/run
[ "${FILES_RESET:-0}" = 1 ] && rm -rf "$RUN"
mkdir -p "$RUN/users" "$RUN/data"
scripts/dev.sh cargo build --release
docker rm -f files-dev >/dev/null 2>&1 || true
exec docker run --rm --name files-dev --network host -u "$DEV_USER" \
  -e RUST_LOG="${RUST_LOG:-info}" -e TZ="${TZ:-UTC}" \
  -e FILES_BIND=127.0.0.1:8099 -e FILES_DATA=/files-run/data -e FILES_USERS_ROOT=/files-run/users -e FILES_USERS_LABEL=/users \
  -e FILES_WEB=/src/web/dist -e FILES_LOCALES=/src/server/locales -e FILES_PUBLIC_URL=http://127.0.0.1:8099 -e FILES_INSECURE_COOKIES=1 \
  -e FILES_ML_URL="${FILES_ML_URL:-fake-gpu}" \
  -e OWNWING_ID_PUBLIC_KEY="$(node scripts/dev-signin.mjs --public-key)" -e OWNWING_ID_URL=http://127.0.0.1:8099/dev-no-ownwing-id \
  -v "$PWD:/src:ro" -v "$RUN:/files-run" -v "$FILES_DEV_HOME/target:/target:ro" \
  files-dev:1 /target/release/files serve
