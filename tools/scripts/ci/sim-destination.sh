#!/bin/sh
# Prints an xcodebuild destination for the newest available iPhone simulator.
set -eu
id=$(xcrun simctl list devices available -j | python3 -c '
import json,sys
d=json.load(sys.stdin)["devices"]
best=None
for rt,devs in d.items():
    if "iOS" not in rt: continue
    ver=tuple(int(x) for x in rt.split("iOS-")[-1].split("-"))
    for dev in devs:
        if dev["name"].startswith("iPhone") and (best is None or ver>best[0]): best=(ver,dev["udid"])
print(best[1] if best else "")')
[ -n "$id" ] || { echo "no iPhone simulator" >&2; exit 1; }
echo "platform=iOS Simulator,id=$id"
