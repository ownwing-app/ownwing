#!/bin/bash
# A Mac with Xcode, over SSH: simulator screenshots and installs on the iPhone (CI only builds unsigned).
#   tools/scripts/agent/mac.sh host                       # which address answers
#   tools/scripts/agent/mac.sh sim [--route R]… [--dark]  # sync clients/ios/, packages/contracts/ and each extension's
#                                                   # manifest, clients/ios/ and contract/, build for the
#                                                   # simulator, screenshot each route
#   tools/scripts/agent/mac.sh install                    # pull main on the Mac, build, sign, install on
#                                                   # the iPhone, wait for the result
#   tools/scripts/agent/mac.sh install-mac                # sync this tree, build OwnWing for Mac (Release),
#                                                   # sign, put it in /Applications, open it
#   tools/scripts/agent/mac.sh mac-shot [--route R]… [--dark]  # sync, build the Mac app (Debug), screenshot
#                                                   # its window at each route (same routes as sim)
#   tools/scripts/agent/mac.sh run '<command>'            # anything else, in ~/Developer/ownwing
#   tools/scripts/agent/mac.sh tunnels                    # the ports sim tunnels, each extension's variables
# Every step holds ~/.cache/ownwing-agent/mac.lock: parallel sessions share one Mac and simulator.
#
# Reaching it: MAC_HOST=user@host, or the addresses listed in local/scripts/mac-hosts (an install's
# own local/ repo, git-ignored), tried in order. SSH key ~/.ssh/id_ed25519_mac. Code-signing errors on install = the Mac's login keychain is locked:
# ask for it to be unlocked, then run install again. "failed to launch … could not be unlocked" after
# "· done" only means the iPhone was locked: the install worked.
#
# sim: dev servers on this machine reach the simulator through SSH reverse tunnels: the core's (8095 Calendar and Reminders, 8098 Notes, 8097
# Photos' test server, 8099 Files dev) and each extension's own, from its
# extensions/<folder>/.agents/dev.json ({"simTunnels": [ports], "simEnv": [OWNWING_DEV_* names]};
# tools/agent/design/extensions.md). Set OWNWING_DEV_* variables yourself to sign the app in to them: every
# one set is passed on (clients/ios/scripts/dev-sim.sh lists the core's, `mac.sh tunnels` each extension's).
# A running Photos test server (photos-test) signs in by itself. OWNWING_DEV_RECORDING_FILE=<recording.json> (an
# extension's answers, recorded by tools/scripts/store-listing/) is copied over for the store/<n> routes. Routes: OWNWING_DEV_ROUTE values (hub,
# hub/search-lease, signin, photos/home, files/recent, <extension id>/<screen>, …). Screenshots land in
# ~/.cache/ownwing-agent/shots/.
set -uo pipefail
. "$(dirname "$0")/lib.sh"
KEY=(-i "${MAC_KEY:-$HOME/.ssh/id_ed25519_mac}" -o IdentitiesOnly=yes -o BatchMode=yes -o ConnectTimeout=8)
host() {
  if [ -n "${MAC_HOST:-}" ]; then echo "$MAC_HOST"; return; fi
  local list="$REPO/local/scripts/mac-hosts"
  [ -f "$list" ] || { echo "Set MAC_HOST=user@mac, or list your Mac's addresses in local/scripts/mac-hosts." >&2; return 1; }
  for h in $(grep -v '^#' "$list"); do
    ssh "${KEY[@]}" -o ConnectTimeout=5 "$h" true 2>/dev/null && { echo "$h"; return; }
  done
  echo "The Mac doesn't answer (asleep, or not reachable at any address in local/scripts/mac-hosts)." >&2; return 1
}
lock() { exec 9>"$CACHE/mac.lock"; flock 9; }
# The simulator's tunnels: the core's dev ports, then each extension's (its .agents/dev.json).
CORE_TUNNELS=(8095 8097 8098 8099 8100)
# one line per extension with a dev.json: "<folder> <port,port|-> <VAR,VAR|->"; a bad file or entry
# is reported and skipped
ext_dev() {
  python3 - "$REPO/extensions" <<'PY'
import glob, json, os, re, sys
for f in sorted(glob.glob(os.path.join(sys.argv[1], "*", ".agents", "dev.json"))):
    where = os.path.relpath(f, os.path.dirname(sys.argv[1]))
    try:
        d = json.load(open(f, encoding="utf-8"))
        assert isinstance(d, dict)
    except (OSError, ValueError, AssertionError):
        print(f"{where}: not a JSON object; skipped", file=sys.stderr)
        continue
    t, e = d.get("simTunnels", []), d.get("simEnv", [])
    ports = [p for p in t if type(p) is int and 1024 <= p <= 65535] if isinstance(t, list) else []
    env = [v for v in e if isinstance(v, str) and re.fullmatch(r"OWNWING_DEV_[A-Z0-9_]+", v)] if isinstance(e, list) else []
    if ports != t or env != e:
        print(f"{where}: simTunnels takes ports 1024-65535, simEnv OWNWING_DEV_* names; the rest is skipped", file=sys.stderr)
    print(f.split(os.sep)[-3], ",".join(map(str, ports)) or "-", ",".join(env) or "-")
PY
}
# the -R arguments: each core and extension port once (a port claimed twice: the first keeps it)
tunnel_args() {
  local seen=" ${CORE_TUNNELS[*]} " p f ports _
  for p in "${CORE_TUNNELS[@]}"; do printf -- '-R %s:127.0.0.1:%s ' "$p" "$p"; done
  while read -r f ports _; do
    [ "$ports" = - ] && continue
    for p in ${ports//,/ }; do
      if [[ "$seen" == *" $p "* ]]; then echo "extensions/$f/.agents/dev.json: port $p is taken; not tunnelled" >&2; continue; fi
      seen+="$p "; printf -- '-R %s:127.0.0.1:%s ' "$p" "$p"
    done
  done < <(ext_dev)
}
# This install's build settings (bundle id prefix, Apple team) from local/ios/Config.xcconfig, so
# the Mac builds the same app the phone already has (without it: Config.example's defaults).
config() {
  local f="$REPO/local/ios/Config.xcconfig"
  [ -f "$f" ] && scp -q "${KEY[@]}" "$f" "$1:Developer/ownwing/clients/ios/Config.xcconfig"
  return 0
}
# the extensions this checkout has, their iPhone packages (clients/ios/scripts/extensions.sh reads their
# manifests there) and contracts, onto the Mac: an extension is git-ignored, so the Mac's checkout
# has only what this sends. -k: an extension linked in from elsewhere arrives as a folder; no -p,
# so a tracked one (Pomodoro) keeps the modes git gave it there
ext_sync() {
  rsync -rltzk --delete -e "ssh ${KEY[*]}" --exclude '.build' --include '/*/' --include '/*/ownwing-extension.json' \
    --include '/*/ios/***' --include '/*/contract/***' --exclude '*' "$REPO/extensions/" "$1:Developer/ownwing/extensions/"
}

# clients/ios, packages/contracts, the extensions and this install's build settings onto the Mac's checkout
sync_tree() {
  ssh "${KEY[@]}" "$1" 'mkdir -p ~/Developer/ownwing/clients ~/Developer/ownwing/packages' || return 1
  rsync -az --delete -e "ssh ${KEY[*]}" --exclude build --exclude '*.xcodeproj' --exclude '.build' --exclude 'OwnWing/Info.plist' --exclude 'Mac/Info.plist' --exclude 'Mac/FileProvider-Info.plist' --exclude Config.xcconfig "$REPO/clients/ios/" "$1:Developer/ownwing/clients/ios/" || return 1
  rsync -az --delete -e "ssh ${KEY[*]}" "$REPO/packages/contracts/" "$1:Developer/ownwing/packages/contracts/" || return 1
  ext_sync "$1" || return 1
  config "$1"
}

cmd=${1:-}; shift || true

case $cmd in
  host) host ;;
  tunnels)
    echo "core: ${CORE_TUNNELS[*]}"
    ext_dev | while read -r f ports env; do echo "extensions/$f: ports ${ports//,/ }; variables ${env//,/ }"; done ;;
  run)
    M=$(host) || exit 1; lock
    ssh "${KEY[@]}" "$M" "cd ~/Developer/ownwing && $*" ;;
  sim)
    M=$(host) || exit 1; lock
    sync_tree "$M" || exit 1
    if [ -z "${OWNWING_DEV_PHOTOS_COOKIE:-}" ] && docker ps --format '{{.Names}}' | grep -q '^photos-test$'; then
      eval "$(fnm env 2>/dev/null)" 2>/dev/null || true
      OWNWING_DEV_PHOTOS_URL=http://localhost:8097
      OWNWING_DEV_PHOTOS_COOKIE=$(cd "$REPO/apps/photos" && PHOTOS_URL=http://127.0.0.1:8097 node scripts/dev-signin.mjs 2>/dev/null | tail -1)
    fi
    # OWNWING_DEV_RECORDING_FILE: a recording on this machine (tools/scripts/store-listing/), copied beside the build
    if [ -n "${OWNWING_DEV_RECORDING_FILE:-}" ]; then
      ssh "${KEY[@]}" "$M" 'mkdir -p ~/Developer/ownwing/clients/ios/build' && scp -q "${KEY[@]}" "$OWNWING_DEV_RECORDING_FILE" "$M:Developer/ownwing/clients/ios/build/recording.json" || exit 1
      OWNWING_DEV_RECORDING_FILE=build/recording.json
    fi
    ENVS=""
    for v in $(compgen -v | grep '^OWNWING_DEV_'); do ENVS+="$v='${!v}' "; done
    read -ra TUNNELS <<<"$(tunnel_args)"
    ssh "${KEY[@]}" "${TUNNELS[@]}" "$M" \
      "rm -rf ~/Developer/ownwing/clients/ios/build/shots; cd ~/Developer/ownwing && $ENVS OWNWING_DEV_WAIT=\${OWNWING_DEV_WAIT:-5} clients/ios/scripts/dev-sim.sh $*; rc=\$?; xcrun simctl terminate \$(cat ~/Developer/.ownwing-sim-id) \$(cat clients/ios/build/sim-bundle-id 2>/dev/null) 2>/dev/null; exit \$rc"
    rc=$?
    mkdir -p "$CACHE/shots"; rm -f "$CACHE/shots"/*.png
    rsync -az -e "ssh ${KEY[*]}" "$M:Developer/ownwing/clients/ios/build/shots/" "$CACHE/shots/" 2>/dev/null
    ls "$CACHE/shots" 2>/dev/null | sed "s|^|$CACHE/shots/|"
    exit $rc ;;
  install)
    M=$(host) || exit 1; lock
    ssh "${KEY[@]}" "$M" 'cd ~/Developer/ownwing && git stash push --include-untracked -q -m "before install $(date +%s)" 2>/dev/null; git checkout -q main && git pull -q --ff-only && git log --oneline -1' || exit 1
    ext_sync "$M" || exit 1
    config "$M"
    ssh "${KEY[@]}" "$M" 'cd ~/Developer/ownwing && rm -f clients/ios/build/install.log && open -a Terminal clients/ios/scripts/install-on-iphone.sh' || exit 1
    for _ in $(seq 1 90); do
      sleep 10
      out=$(ssh "${KEY[@]}" "$M" 'grep -E "^·|ERROR|BUILD FAILED|error:|Permission denied|command not found|No such file" ~/Developer/ownwing/clients/ios/build/install.log 2>/dev/null | tail -n 4')
      echo "$out" | grep -qE "· done|BUILD FAILED|Permission denied|command not found|No such file" && break
    done
    echo "$out"
    echo "$out" | grep -q "· done" ;;
  install-mac)
    # this tree, not main: the Mac app is built from what you have here (CONFIG=Debug for a Debug build).
    # Signing needs the Mac's login session (its keychain and Xcode's account), so the script runs in Terminal there.
    M=$(host) || exit 1; lock
    sync_tree "$M" || exit 1
    ssh "${KEY[@]}" "$M" "cd ~/Developer/ownwing && rm -f clients/ios/build/install-mac.log && printf '#!/bin/bash\ncd ~/Developer/ownwing && CONFIG=${CONFIG:-Release} clients/ios/scripts/install-on-mac.sh\n' > clients/ios/build/install-mac.command && chmod +x clients/ios/build/install-mac.command && open -a Terminal clients/ios/build/install-mac.command" || exit 1
    for _ in $(seq 1 90); do
      sleep 10
      out=$(ssh "${KEY[@]}" "$M" 'grep -E "^·|ERROR|BUILD FAILED|error:|Permission denied|command not found|No such file" ~/Developer/ownwing/clients/ios/build/install-mac.log 2>/dev/null | tail -n 6')
      echo "$out" | grep -qE "· done|BUILD FAILED|error:|Permission denied|command not found|No such file" && break
    done
    echo "$out"
    echo "$out" | grep -q "· done" ;;
  mac-shot)
    M=$(host) || exit 1; lock
    sync_tree "$M" || exit 1
    ENVS=""
    for v in $(compgen -v | grep '^OWNWING_DEV_'); do ENVS+="$v='${!v}' "; done
    read -ra TUNNELS <<<"$(tunnel_args)"
    ssh "${KEY[@]}" "${TUNNELS[@]}" "$M" \
      "rm -rf ~/Developer/ownwing/clients/ios/build/mac-shots; cd ~/Developer/ownwing && $ENVS clients/ios/scripts/dev-mac.sh $*"
    rc=$?
    mkdir -p "$CACHE/mac-shots"; rm -f "$CACHE/mac-shots"/*.png
    rsync -az -e "ssh ${KEY[*]}" "$M:Developer/ownwing/clients/ios/build/mac-shots/" "$CACHE/mac-shots/" 2>/dev/null
    ls "$CACHE/mac-shots" 2>/dev/null | sed "s|^|$CACHE/mac-shots/|"
    exit $rc ;;
  *) sed -n '2,15p' "$0"; exit 2 ;;
esac
