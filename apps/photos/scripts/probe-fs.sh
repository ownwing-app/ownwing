#!/bin/sh
# P0 probe: run inside the container as the library owner with /photos (library) and /appdata (trash and originals) mounted.
set -u
P=/photos; A=/appdata; T="$P/To review"
echo "id: $(id)"
echo "-- inotify root:";  timeout 2 inotifywait -q -t 1 "$P" >/dev/null 2>&1; echo "exit=$? (2=timeout ok, 1=denied)"
echo "-- inotify subfolder:"; timeout 2 inotifywait -q -t 1 "$P/Camera" >/dev/null 2>&1; echo "exit=$?"
f="$T/.probe-$$.bin"; head -c 20000000 /dev/urandom > "$f" && echo "-- write as: $(stat -c '%u:%g' "$f")"
mkdir -p "$A/probe"; start=$(date +%s%N); cp --reflink=always "$f" "$A/probe/x.bin" && echo "-- reflink across mounts OK in $(( ($(date +%s%N)-start)/1000000 )) ms" || echo "-- reflink FAILED"
python3 - "$f" "$T/.probe-$$-target.bin" <<'PY' 2>/dev/null || perl -e 'print "no python\n"'
PY
rm -f "$f" "$A/probe/x.bin"; rmdir "$A/probe"
