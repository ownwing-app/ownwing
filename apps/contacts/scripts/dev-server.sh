#!/bin/sh
# A local Contacts for development and browser checks, on 127.0.0.1:8100, against
# THROWAWAY folders (never people's real ones): <CONTACTS_DEV_HOME>/run/{users,data}. It trusts the
# DEV signing key of packages/contracts/auth/vectors.json (apps/files/scripts/dev-signin.mjs), never OwnWing
# ID's real one; CardDAV's app passwords are refused (no OwnWing behind it).
#   scripts/dev-server.sh                 build the server, serve web/dist (npm run build first)
#   CONTACTS_RESET=1 scripts/dev-server.sh   start from empty folders
#   scripts/dev-signin.sh [alex|sam]      a session cookie for the browser (contacts_session=…)
# Photos' faces and Calendar's birthdays need the stack: here there is no Photos (the link is hidden).
set -eu
cd "$(dirname "$0")/.."
HOME_DIR=${CONTACTS_DEV_HOME:-${XDG_CACHE_HOME:-$HOME/.cache}/ownwing/contacts-dev}
RUN=$HOME_DIR/run
[ "${CONTACTS_RESET:-0}" = 1 ] && rm -rf "$RUN"
mkdir -p "$RUN/users" "$RUN/data"
../../tools/scripts/agent/cargo.sh apps/contacts/server build --release
CACHE=${OWNWING_AGENT_CACHE:-$HOME/.cache/ownwing-agent}
# this checkout's Rust build folder, as tools/scripts/agent/lib.sh names it
TARGET=$CACHE/cargo-target/$(printf '%s' "$(cd ../.. && pwd)" | sha1sum | cut -c1-10)
BIN=$TARGET/apps-contacts-server/release/contacts
docker rm -f contacts-dev >/dev/null 2>&1 || true
exec docker run --rm --name contacts-dev --network host -u "$(id -u):$(id -g)" \
  -e RUST_LOG="${RUST_LOG:-info}" -e TZ="${TZ:-UTC}" \
  -e CONTACTS_BIND=127.0.0.1:8100 -e CONTACTS_DATA=/run/ctc/data -e CONTACTS_USERS_ROOT=/run/ctc/users \
  -e CONTACTS_WEB=/src/web/dist -e CONTACTS_LOCALES=/src/server/locales -e CONTACTS_INSECURE_COOKIES=1 \
  -e CONTACTS_PUBLIC_URL=http://127.0.0.1:8100 \
  -e OWNWING_ID_PUBLIC_KEY="$(node ../files/scripts/dev-signin.mjs --public-key)" -e OWNWING_ID_URL=http://127.0.0.1:8100/dev-no-ownwing-id \
  -e OWNWING_ID_APP_PASSWORDS_URL=http://127.0.0.1:1/none \
  -v "$PWD:/src:ro" -v "$RUN:/run/ctc" -v "$BIN:/usr/local/bin/contacts:ro" \
  rust:1.100.0-trixie contacts serve
