#!/bin/sh
# A local Calendar and Reminders for development and browser checks, on 127.0.0.1:8095, against
# THROWAWAY folders (never people's real ones): <CALENDAR_DEV_HOME>/run/{users,data}. It trusts the
# DEV signing key of packages/contracts/auth/vectors.json (apps/files/scripts/dev-signin.mjs), never OwnWing
# ID's real one; CalDAV's app passwords are refused (no OwnWing behind it).
#   scripts/dev-server.sh                 build the server, serve web/dist (npm run build first)
#   CALENDAR_RESET=1 scripts/dev-server.sh   start from empty folders
#   scripts/dev-signin.sh [alex|sam]      a session cookie for the browser (calendar_session=…)
# Reminders: the same server; open http://127.0.0.1:8095/?app=reminders.
set -eu
cd "$(dirname "$0")/.."
HOME_DIR=${CALENDAR_DEV_HOME:-${XDG_CACHE_HOME:-$HOME/.cache}/ownwing/calendar-dev}
RUN=$HOME_DIR/run
[ "${CALENDAR_RESET:-0}" = 1 ] && rm -rf "$RUN"
mkdir -p "$RUN/users" "$RUN/data"
../../tools/scripts/agent/cargo.sh apps/calendar/server build --release
CACHE=${OWNWING_AGENT_CACHE:-$HOME/.cache/ownwing-agent}
# this checkout's Rust build folder, as tools/scripts/agent/lib.sh names it
TARGET=$CACHE/cargo-target/$(printf '%s' "$(cd ../.. && pwd)" | sha1sum | cut -c1-10)
BIN=$TARGET/apps-calendar-server/release/calendar
docker rm -f calendar-dev >/dev/null 2>&1 || true
exec docker run --rm --name calendar-dev --network host -u "$(id -u):$(id -g)" \
  -e RUST_LOG="${RUST_LOG:-info}" -e TZ="${TZ:-UTC}" \
  -e CALENDAR_BIND=127.0.0.1:8095 -e CALENDAR_DATA=/run/cal/data -e CALENDAR_USERS_ROOT=/run/cal/users \
  -e CALENDAR_WEB=/src/web/dist -e CALENDAR_LOCALES=/src/server/locales -e CALENDAR_INSECURE_COOKIES=1 \
  -e CALENDAR_PUBLIC_URL=http://127.0.0.1:8095 -e REMINDERS_PUBLIC_URL=http://reminders.localhost:8095 \
  -e OWNWING_ID_PUBLIC_KEY="$(node ../files/scripts/dev-signin.mjs --public-key)" -e OWNWING_ID_URL=http://127.0.0.1:8095/dev-no-ownwing-id \
  -e OWNWING_ID_APP_PASSWORDS_URL=http://127.0.0.1:1/none \
  -v "$PWD:/src:ro" -v "$RUN:/run/cal" -v "$BIN:/usr/local/bin/calendar:ro" \
  rust:1.100.0-trixie calendar serve
