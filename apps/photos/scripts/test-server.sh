#!/bin/sh
# Run the dev build against the scratch test library on http://127.0.0.1:8097 (foreground).
# TEST_ML=1: also use the live photos-ml service (analysis runs at once: PHOTOS_BACKFILL=1). Its
# thumbnails are the real library's (same files, same keys), read-only.
# Sign-in: OwnWing ID with the DEV key only (the vectors' test seed, 32 bytes of 0x07; never production):
# `node scripts/dev-signin.mjs` prints a session cookie, no OwnWing ID needed.
# Folders (scripts/env.sh): the test library and appdata in PHOTOS_TEST_ROOT, the catalogue in PHOTOS_DEV_HOME.
set -eu
cd "$(dirname "$0")/.."
. scripts/env.sh
DEV_OWNWING_ID_PUBLIC_KEY=6kpsY-KcUgq-9VB7Ey7F-ZVHdq6-vnuSQh7qaRRG0iw
[ -d "$PHOTOS_TEST_ROOT/test-library" ] || { echo "make the test library first: scripts/make-test-library.sh"; exit 1; }
mkdir -p "$PHOTOS_DEV_HOME/testdata" "$PHOTOS_TEST_ROOT/test-appdata"
docker rm -f photos-test >/dev/null 2>&1 || true
# shellcheck disable=SC2086 # GPU_ARGS is a list of arguments
exec docker run --rm --name photos-test -u "$DEV_USER" $GPU_ARGS \
  -e TZ="${TZ:-UTC}" -e RUST_LOG=info -e PHOTOS_INSECURE_COOKIES=1 -e PHOTOS_WORKERS=4 \
  -e OWNWING_ID_PUBLIC_KEY=$DEV_OWNWING_ID_PUBLIC_KEY -e PHOTOS_PUBLIC_URL=http://127.0.0.1:8097 \
  -e PHOTOS_ALLOW_NON_BTRFS="${PHOTOS_ALLOW_NON_BTRFS:-}" \
  ${TEST_ML:+--network photos_internal -e PHOTOS_ML_URL=http://photos-ml:8000 -e PHOTOS_BACKFILL=1} \
  -e PHOTOS_DATA=/data -e PHOTOS_LIBRARY=/photos -e PHOTOS_APPDATA=/appdata -e PHOTOS_WEB=/web \
  -v "$PHOTOS_DEV_HOME/target/release/photos:/usr/local/bin/photos:ro" \
  -v "$PHOTOS_DEV_HOME/testdata:/data" \
  -v "$PHOTOS_TEST_ROOT/test-library:/photos" \
  -v "$PHOTOS_TEST_ROOT/test-appdata:/appdata" \
  -v "$PWD/web/dist:/web:ro" \
  -p 127.0.0.1:8097:8080 photos-dev:1 photos serve
