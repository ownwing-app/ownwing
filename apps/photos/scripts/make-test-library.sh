#!/bin/sh
# Build a scratch library of ~300 real files as Btrfs reflinks (no extra space, zero risk to the
# real files) for testing file operations: <PHOTOS_TEST_ROOT>/test-library, copied from PHOTOS_LIBRARY
# (scripts/env.sh). PHOTOS_TEST_ROOT must be on the library's filesystem for reflinks.
set -eu
cd "$(dirname "$0")/.."
. scripts/env.sh
SRC=${PHOTOS_LIBRARY:?set PHOTOS_LIBRARY to the library to copy from}
DST="$PHOTOS_TEST_ROOT/test-library"
[ -e "$DST" ] && { echo "$DST exists; remove it first"; exit 1; }
mkdir -p "$DST"
cd "$SRC"
pick() { find "$@" -type f 2>/dev/null | sort | awk 'NR % 7 == 1' | head -n "$N"; }
{
  N=120 pick Camera/2024 Camera/2025 -iname '*.jpg'
  N=25 pick Camera -iname '*.heic'
  N=15 pick Camera -iname '*.dng'
  N=30 pick Camera "Memes & graphics" -iname '*.mp4'
  N=20 pick Screenshots -iname '*.png'
  N=40 pick "Photos without camera info" "Memes & graphics" "Documents & receipts" -iname '*.jp*g'
  # Live Photo pairs: HEIC with a MOV of the same name
  find Camera -iname '*.heic' | sort | while read -r h; do m="${h%.*}.mov"; [ -f "$m" ] && printf '%s\n%s\n' "$h" "$m"; done | head -n 20
  find . -iname '*.aae' | sed 's#^\./##'
} | sort -u | while read -r f; do
  mkdir -p "$DST/$(dirname "$f")"
  cp --reflink=auto -p "$f" "$DST/$f"
done
echo "test library: $(find "$DST" -type f | wc -l) files in $DST"
