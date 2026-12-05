#!/bin/sh
# A read-only review instance on real data: catalogue copy, library mounted read-only, no background
# work, its own sign-in. http://127.0.0.1:8098   (refresh the copy: rm the review catalog and rerun)
# Sign-in: OwnWing ID with the DEV key only (the vectors' test seed, 32 bytes of 0x07; never production):
# `node scripts/dev-signin.mjs http://127.0.0.1:8098` prints a session cookie.
# Folders (scripts/env.sh): the deployed Photos' PHOTOS_DATA, PHOTOS_LIBRARY and PHOTOS_MODELS, read-only;
# the review catalogue in PHOTOS_DEV_HOME, the appdata of the test library in PHOTOS_TEST_ROOT.
set -eu
cd "$(dirname "$0")/.."
. scripts/env.sh
DATA=${PHOTOS_DATA:?set PHOTOS_DATA to the data folder of the deployed Photos}
LIB=${PHOTOS_LIBRARY:?set PHOTOS_LIBRARY to the photo folder of the owner}
MODELS=${PHOTOS_MODELS:?set PHOTOS_MODELS to the models folder of the deployed Photos}
DEV_OWNWING_ID_PUBLIC_KEY=6kpsY-KcUgq-9VB7Ey7F-ZVHdq6-vnuSQh7qaRRG0iw
R=$PHOTOS_DEV_HOME/review
mkdir -p "$R" "$PHOTOS_TEST_ROOT/test-appdata"
[ -f "$R/catalog.db" ] || sqlite3 "$DATA/catalog.db" ".backup $R/catalog.db"
docker rm -f photos-review >/dev/null 2>&1 || true
exec docker run --rm --name photos-review --network photos_internal -u "$DEV_USER" \
  -e TZ="${TZ:-UTC}" -e PHOTOS_REVIEW=1 -e PHOTOS_INSECURE_COOKIES=1 -e PHOTOS_ML_URL=http://photos-ml:8000 \
  -e OWNWING_ID_PUBLIC_KEY=$DEV_OWNWING_ID_PUBLIC_KEY -e PHOTOS_PUBLIC_URL=http://127.0.0.1:8098 \
  -e PHOTOS_CATALOG=/review/catalog.db -e PHOTOS_DATA=/data -e PHOTOS_LIBRARY=/photos -e PHOTOS_APPDATA=/appdata -e PHOTOS_WEB=/web \
  -e PHOTOS_PLACES=/geo/places.tsv -e PHOTOS_ALLOW_NON_BTRFS="${PHOTOS_ALLOW_NON_BTRFS:-}" \
  -v "$PHOTOS_DEV_HOME/target/release/photos:/usr/local/bin/photos:ro" -v "$R:/review" \
  -v "$DATA:/data:ro" -v "$LIB:/photos:ro" -v "$PHOTOS_TEST_ROOT/test-appdata:/appdata" \
  -v "$MODELS/geo:/geo:ro" -v "$MODELS/map:/map:ro" -v "$PWD/web/dist:/web:ro" \
  -p 127.0.0.1:8098:8080 ownwing-photos:0.1.0 photos serve
