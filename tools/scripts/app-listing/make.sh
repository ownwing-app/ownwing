#!/bin/bash
# An extension's listing pictures, end to end (the ownwing-app-listing skill):
#   tools/scripts/app-listing/make.sh <extension folder> [--from <step>]
# steps, in order: build (the extension, the web renderer), record (its answers on its demo data), web (Playwright),
# iphone (the simulator on the Mac, tools/scripts/agent/mac.sh), android (Paparazzi in Docker), compose (the
# pictures into store/), check (listing.py). --from <step> starts there, reusing the work folder's earlier steps.
# The work folder is ~/.cache/ownwing-agent/store/<id>/ (the recording, the raw shots, the composed pages).
set -euo pipefail
. "$(dirname "$0")/../agent/lib.sh"
eval "$(fnm env 2>/dev/null)" 2>/dev/null || true
HERE=$(cd "$(dirname "$0")" && pwd)
EXT=${1:?usage: make.sh <extension folder> [--from build|record|web|iphone|android|compose|check]}
EXT=$(cd "$EXT" && pwd); shift
FROM=build
while [ $# -gt 0 ]; do case $1 in --from) FROM=${2:?--from <step>}; shift 2 ;; *) echo "unknown $1" >&2; exit 2 ;; esac; done
STEPS=(build record web iphone android compose check)
[[ " ${STEPS[*]} " == *" $FROM "* ]] || { echo "--from: one of ${STEPS[*]}" >&2; exit 2; }
[ -f "$EXT/store/listing.json" ] || { echo "$EXT/store/listing.json is missing: write it first (the ownwing-app-listing skill)" >&2; exit 1; }
ID=$(jq -r .id "$EXT/ownwing-extension.json")
WORK="$CACHE/store/$ID"; mkdir -p "$WORK/raw"
on=0; want() { [ "$1" = "$FROM" ] && on=1; [ $on = 1 ]; }
has() { jq -e --arg p "$1" '[.screenshots[].platform] | index($p)' "$EXT/store/listing.json" >/dev/null; }

python3 "$HERE/listing.py" check "$EXT" --words

if want build; then
  echo "== build"
  ( cd "$REPO/packages/sdk/react" && { [ -d node_modules ] || npm ci --silent; } && npm run build --silent >/dev/null )
  if [ -f "$EXT/package.json" ]; then ( cd "$EXT" && npm ci --silent && npm run build --silent >/dev/null ); fi
fi
if want record; then echo "== record"; node "$HERE/record.mjs" "$EXT" "$WORK"; fi
if want web && has web; then echo "== web"; node "$HERE/web.mjs" "$EXT" "$WORK"; fi
if want iphone && has iphone; then
  echo "== iphone (the simulator on the Mac)"
  routes=(); for n in $(jq -r '.shots[] | select(.platform == "iphone") | .n' "$WORK/recording.json"); do routes+=(--route "listing/$((n - 1))"); done
  for theme in light dark; do
    sfx=; dark=; if [ $theme = dark ]; then sfx=-dark; dark=--dark; fi
    OWNWING_DEV_RECORDING_FILE="$WORK/recording.json" OWNWING_DEV_WAIT=${OWNWING_DEV_WAIT:-6} \
      "$REPO/tools/scripts/agent/mac.sh" sim "${routes[@]}" $dark > "$WORK/iphone-$theme.log" 2>&1 || true   # judged by its pictures
    for n in $(jq -r '.shots[] | select(.platform == "iphone") | .n' "$WORK/recording.json"); do
      f="$CACHE/shots/listing-$((n - 1))$sfx.png"
      [ -f "$f" ] || { tail -20 "$WORK/iphone-$theme.log" >&2; echo "the simulator took no picture for listing/$((n - 1)) ($theme) (log: $WORK/iphone-$theme.log)" >&2; exit 1; }
      cp "$f" "$WORK/raw/iphone-$n-$theme.png"; echo "$WORK/raw/iphone-$n-$theme.png"
    done
  done
fi
if want android && has android; then
  echo "== android (Paparazzi)"
  A="$REPO/clients/android/app"
  mkdir -p "$A/build/listing" && cp "$WORK/recording.json" "$A/build/listing/recording.json"
  rm -f "$A"/src/test/snapshots/images/app.ownwing.adaptive_Listing*
  "$REPO/tools/scripts/agent/android.sh" recordPaparazziDebug --tests 'app.ownwing.adaptive.ListingShotsTest' --tests 'app.ownwing.adaptive.ListingDarkShotsTest' > "$WORK/android.log" 2>&1 \
    || { tail -30 "$WORK/android.log" >&2; exit 1; }
  for f in "$A"/src/test/snapshots/images/app.ownwing.adaptive_Listing*_store_*.png; do
    [ -f "$f" ] || { echo "Paparazzi drew nothing (log: $WORK/android.log)" >&2; exit 1; }
    n=$(basename "$f" .png | sed -E 's/.*_store_([0-9]+)_(light|dark)$/\1-\2/')
    mv "$f" "$WORK/raw/android-$n.png"; echo "$WORK/raw/android-$n.png"
  done
  rm -f "$A/build/listing/recording.json"
fi
if want compose; then echo "== compose"; node "$HERE/compose.mjs" "$EXT" "$WORK"; fi
echo "== check"
python3 "$HERE/listing.py" check "$EXT"
