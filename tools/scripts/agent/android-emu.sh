#!/bin/bash
# An Android emulator in Docker (image ownwing-android-emu:latest: SDK in /opt/android-sdk, an x86_64
# image, an AVD named `t`), headless, with KVM. The host's 127.0.0.1 is 10.0.2.2 inside it.
#   tools/scripts/agent/android-emu.sh start               # boot (waits for sys.boot_completed)
#   tools/scripts/agent/android-emu.sh install [apk]       # adb install -r (default: the debug APK)
#   tools/scripts/agent/android-emu.sh screenshot <file> [--dark|--light]   # PNG of the screen
#   tools/scripts/agent/android-emu.sh dev [--route R] [--dark|--light] [--ui <example>]   sign in to the dev servers (below) and open at R
#   tools/scripts/agent/android-emu.sh adb <args>          # any adb command in the container
#   tools/scripts/agent/android-emu.sh logcat [-d]         # the log (crashes: `logcat -d | grep -E 'FATAL|ANR'`)
#   tools/scripts/agent/android-emu.sh stop
#
# `dev` needs no real OwnWing ID: it starts clients/android/dev/fake-servers.py (OwnWing ID's and an adaptive extension's answers
# from packages/contracts/) and writes a debug-only dev.json into the app (DevSeed.kt), pointing each module at its dev server
# on the host (10.0.2.2 from the emulator): Files :8099 (apps/files/scripts/dev-server.sh), Photos :8097
# (apps/photos/scripts/test-server.sh), Notes :8098, Calendar and Reminders :8095, Contacts :8100 (each apps/<app>/scripts/dev-server.sh).
# --ui picks the packages/contracts/ui/examples/ screen the fake extension opens on (tasks, overview, planner-month, …).
# A server that isn't up is left out of the hub's apps. Routes: hub, settings[/<page>], module/<id>, adaptive/sample-notes
# (settings pages: profile devices appearance language ownwing-id about sync two-step app-passwords agents storage people groups
# accounts applications passcode activity passkeys audit app-<module>).
set -eu
. "$(dirname "$0")/lib.sh"
NAME=${OWNWING_EMU_NAME:-ownwing-emu}
IMAGE=${OWNWING_EMU_IMAGE:-ownwing-android-emu:latest}
SDK=/opt/android-sdk
adb() { docker exec "$NAME" "$SDK/platform-tools/adb" "$@"; }
cmd=${1:-}; shift || true
case "$cmd" in
  start)
    if ! docker ps --format '{{.Names}}' | grep -qx "$NAME"; then
      docker rm -f "$NAME" >/dev/null 2>&1 || true
      docker run -d --name "$NAME" --device /dev/kvm --network host -v "$REPO":/repo:ro \
        --entrypoint "" "$IMAGE" \
        bash -c "$SDK/emulator/emulator -avd t -no-window -no-audio -no-snapshot -gpu swiftshader_indirect -no-boot-anim" >/dev/null
    fi
    echo "== waiting for the emulator"
    for _ in $(seq 1 120); do
      [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && { echo "== booted"; exit 0; }
      sleep 5
    done
    echo "the emulator did not boot" >&2; exit 1 ;;
  install)
    apk=${1:-$REPO/clients/android/app/build/outputs/apk/debug/app-debug.apk}
    docker cp "$apk" "$NAME":/tmp/app.apk
    # each Gradle container makes its own debug key: an APK from another build replaces the old one only after an uninstall
    adb install -r -g /tmp/app.apk || { adb uninstall app.ownwing >/dev/null; adb install -g /tmp/app.apk; } ;;
  screenshot)
    out=${1:?usage: screenshot <file> [--dark|--light]}; shift || true
    case "${1:-}" in
      --dark) adb shell cmd uimode night yes >/dev/null; sleep 2 ;;
      --light) adb shell cmd uimode night no >/dev/null; sleep 2 ;;
    esac
    mkdir -p "$(dirname "$out")"
    docker exec "$NAME" "$SDK/platform-tools/adb" exec-out screencap -p > "$out" ;;
  dev)
    route=hub; theme=system; ui=tasks
    while [ $# -gt 0 ]; do
      case "$1" in
        --route) route=$2; shift 2 ;;
        --dark) theme=dark; shift ;;
        --light) theme=light; shift ;;
        --ui) ui=$2; shift 2 ;;
        *) echo "unknown $1" >&2; exit 2 ;;
      esac
    done
    PKG=app.ownwing
    echo "$ui" > "$CACHE/android-emu-ui"
    pkill -f "fake-servers.py ext" || true
    for mode in id ext; do
      port=$([ $mode = id ] && echo 8110 || echo 8111)
      if ! curl -fsS -o /dev/null "http://127.0.0.1:$port/api/apps" 2>/dev/null && ! curl -s -o /dev/null "http://127.0.0.1:$port/"; then
        FAKE_APPS=$CACHE/android-emu-apps.json FAKE_UI=$CACHE/android-emu-ui FAKE_THEME=$theme nohup python3 "$REPO/clients/android/dev/fake-servers.py" $mode $port >"$CACHE/android-fake-$mode.log" 2>&1 &
      fi
    done
    . "$REPO/tools/scripts/agent/lib.sh"; eval "$(fnm env 2>/dev/null)" || true
    up() { curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$1/"; }
    cred() { sed -E 's/^[a-z_]+=//' ; }
    mods=""; apps='{"ext": "http://10.0.2.2:8111"'
    add() {  # module port credential
      mods="$mods${mods:+,}\"$1\": {\"url\": \"http://10.0.2.2:$2\", \"credential\": \"$3\"}"
      apps="$apps, \"$1\": \"http://10.0.2.2:$2\""
    }
    up 8099 && add files 8099 "$(node "$REPO/apps/files/scripts/dev-signin.mjs" http://127.0.0.1:8099 | cred)"
    up 8097 && add photos 8097 "$(cd "$REPO/apps/photos" && node scripts/dev-signin.mjs http://127.0.0.1:8097 | cred)"
    up 8098 && add notes 8098 "$(node "$REPO/apps/notes/scripts/dev-signin.mjs" http://127.0.0.1:8098 | cred)"
    if up 8095; then
      c=$(sh "$REPO/apps/calendar/scripts/dev-signin.sh" | cred)
      add calendar 8095 "$c"; add reminders 8095 "$c"
    fi
    up 8100 && add contacts 8100 "$(BASE=http://127.0.0.1:8100 sh "$REPO/apps/contacts/scripts/dev-signin.sh" | cred)"
    echo "$apps}" > "$CACHE/android-emu-apps.json"
    pkill -f "fake-servers.py id" || true
    FAKE_APPS=$CACHE/android-emu-apps.json FAKE_UI=$CACHE/android-emu-ui FAKE_THEME=$theme nohup python3 "$REPO/clients/android/dev/fake-servers.py" id 8110 >"$CACHE/android-fake-id.log" 2>&1 &
    sleep 1
    tmp=$(mktemp)
    printf '{"id": "http://10.0.2.2:8110", "appearance": "%s", "modules": {%s}}\n' "$theme" "$mods" > "$tmp"
    docker cp "$tmp" "$NAME":/tmp/dev.json; rm -f "$tmp"
    adb shell "mkdir -p /sdcard/Android/data/$PKG/files"
    adb push /tmp/dev.json /sdcard/Android/data/$PKG/files/dev.json >/dev/null
    adb shell cmd uimode night $([ $theme = dark ] && echo yes || echo no) >/dev/null
    adb shell am start -S -n $PKG/app.ownwing.app.MainActivity --es route "$route" >/dev/null
    echo "== opened $route ($theme)" ;;
  adb) adb "$@" ;;
  logcat) adb logcat "$@" ;;
  stop) docker rm -f "$NAME" >/dev/null 2>&1 || true; pkill -f "clients/android/dev/fake-servers.py" || true ;;
  *) sed -n 2,10p "$0"; exit 2 ;;
esac
