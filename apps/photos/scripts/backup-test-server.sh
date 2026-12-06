#!/bin/sh
# A throwaway Photos for the phone-backup e2e (scripts/e2e-backup.py) on http://127.0.0.1:8096:
# its own reflink copy of the test library (no extra space), its own catalogue and its own copy of
# the binary, so it never disturbs scripts/test-server.sh (:8097) or the real library.
# Small chunks (64 KiB) so even a short video goes up in several pieces.
#   scripts/backup-test-server.sh        start (fresh copy each time), in the background
#   scripts/backup-test-server.sh gateway  the same behind `photos gateway` (one library per person,
#                                         ADR 0006 multi-user): others' libraries in backup-test-users/
#   scripts/backup-test-server.sh stop   stop and remove the copy
# Folders (scripts/env.sh): copies in PHOTOS_TEST_ROOT, the catalogue in PHOTOS_DEV_HOME.
set -eu
cd "$(dirname "$0")/.."
. scripts/env.sh
BASE=$PHOTOS_TEST_ROOT
LIB="$BASE/backup-test-library"
APP="$BASE/backup-test-appdata"
USERS="$BASE/backup-test-users"
DATA=$PHOTOS_DEV_HOME/backup-testdata
docker rm -f photos-backup-test >/dev/null 2>&1 || true
rm -rf "$LIB" "$APP" "$DATA" "$USERS"
[ "${1:-}" = stop ] && exit 0
[ -d "$BASE/test-library" ] || { echo "make the test library first: scripts/make-test-library.sh"; exit 1; }
cp -a --reflink=auto "$BASE/test-library" "$LIB"
mkdir -p "$APP" "$DATA" "$USERS"
cp "$PHOTOS_DEV_HOME/target/release/photos" "$DATA/photos"
# the web app only when it is built (a missing folder would be created by Docker, as root)
WEB=""; [ -d web/dist ] && WEB="-v $PWD/web/dist:/web:ro"
DEV_OWNWING_ID_PUBLIC_KEY=6kpsY-KcUgq-9VB7Ey7F-ZVHdq6-vnuSQh7qaRRG0iw
# shellcheck disable=SC2086 # GPU_ARGS and WEB are lists of arguments
docker run -d --rm --name photos-backup-test -u "$DEV_USER" $GPU_ARGS \
  -e TZ="${TZ:-UTC}" -e RUST_LOG=info -e PHOTOS_INSECURE_COOKIES=1 -e PHOTOS_WORKERS=2 \
  -e PHOTOS_BACKUP_CHUNK=65536 -e PHOTOS_ALLOW_NON_BTRFS="${PHOTOS_ALLOW_NON_BTRFS:-}" \
  -e OWNWING_ID_PUBLIC_KEY=$DEV_OWNWING_ID_PUBLIC_KEY -e PHOTOS_PUBLIC_URL=http://127.0.0.1:8096 \
  -e PHOTOS_DATA=/data -e PHOTOS_LIBRARY=/photos -e PHOTOS_APPDATA=/appdata -e PHOTOS_WEB=/web \
  -e PHOTOS_GATEWAY_HOME=/data/gateway -e PHOTOS_USERS_ROOT=/users -e PHOTOS_PEOPLE_DATA=/data/libraries \
  -e PHOTOS_PEOPLE_APPDATA=/appdata/libraries -e PHOTOS_USERS_LABEL="$USERS" \
  -v "$DATA:/data" -v "$LIB:/photos" -v "$APP:/appdata" -v "$USERS:/users" $WEB \
  -p 127.0.0.1:8096:8080 photos-dev:1 /data/photos "$([ "${1:-}" = gateway ] && echo gateway || echo serve)" >/dev/null
echo "backup test server on http://127.0.0.1:8096 (library copy: $LIB)"
