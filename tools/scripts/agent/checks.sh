#!/bin/bash
# Every check, in parallel, with one log per check: the gate before a commit (GitHub Actions runs
# too, after the push, but slower). ALL below is the one list of areas: docs point here, never copy it.
#   tools/scripts/agent/checks.sh                 # all
#   tools/scripts/agent/checks.sh photos files    # some
#   tools/scripts/agent/checks.sh --list          # the areas, one per line, with what each covers
#   tools/scripts/agent/checks.sh --extensions    # only the extensions' areas (CI's matrix)
# Logs: ~/.cache/ownwing-agent/checks/<name>.log; the summary is printed at the end.
set -u
# Extensions bring their own areas, found here (a new extension needs no edit to this file):
# extensions/<folder>/.agents/checks.sh, when it has one, lists them (`--list`: "area what" lines) and
# runs each (`<it> <area>`, from any folder); otherwise a Node extension (a package.json: Pomodoro, and
# what `./ownwing ext new` makes) is one area named after its folder: npm ci, tests, build.
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
ALL=(auth photos files notes calendar contacts dav mcp swift android drive sdk ui-web stack i18n ext-new website)
EXT=(); EXT_RUN=(); EXT_WHAT=()   # per extension area, in step: the script that runs it ("" = npm), what it covers
for d in "$ROOT"/extensions/*/; do
  d=${d%/}; f=$(basename "$d")
  if [ -x "$d/.agents/checks.sh" ]; then
    while read -r area what; do
      [ -n "$area" ] || continue
      if [[ " ${ALL[*]} ${EXT[*]} " == *" $area "* ]]; then
        echo "extensions/$f/.agents/checks.sh: area '$area' is taken; name it $f or $f-<what>" >&2; continue
      fi
      EXT+=("$area"); EXT_RUN+=("$d/.agents/checks.sh"); EXT_WHAT+=("$what")
    done < <("$d/.agents/checks.sh" --list)
  elif [ -f "$d/package.json" ]; then
    EXT+=("$f"); EXT_RUN+=(""); EXT_WHAT+=("the extension extensions/$f: npm ci, tests, build, its listing")
  fi
done
ALL+=("${EXT[@]}")
ext_at() { local i; for i in "${!EXT[@]}"; do [ "${EXT[$i]}" = "$1" ] && { echo "$i"; return 0; }; done; return 1; }
list_ext() { local i; for i in "${!EXT[@]}"; do printf '%-10s %s\n' "${EXT[$i]}" "${EXT_WHAT[$i]}"; done; }
if [ "${1:-}" = --list ]; then
  # keep one line per name in ALL (tools/scripts/agent/docs-paths.py checks they match)
  cat <<'LIST'
auth       OwnWing (apps/auth): server tests, web lint and build
photos     Photos (apps/photos): server tests, web lint and build
files      Files (apps/files): server tests, web lint and build
notes      Notes (apps/notes): server tests, web lint and build
calendar   Calendar and Reminders (apps/calendar): server tests, web lint and build
contacts   Contacts (apps/contacts): server tests, web lint and build
dav        the DAV layer (packages/crates/dav): its tests with iOS-style requests
mcp        the MCP gateway (apps/mcp): server tests against fake apps and a fake OwnWing
swift      the Swift Core packages (clients/ios/Packages, extensions/*/ios), on Linux in Docker
android    the Android app (clients/android/): the APK, the JVM tests (packages/contracts/ fixtures included) and lint, in Docker
drive      OwnWing Drive (clients/drive/): the Windows app's tests, its .exe cross-compiled (MinGW, Docker) and clippy; the Mac app's tests on a Mac (tools/scripts/agent/mac.sh drive)
sdk        packages/sdk/typescript, packages/sdk/rust, packages/sdk/swift (and packages/contracts/auth/vectors.json; packages/contracts/ui: schema, vectors, examples)
ui-web     the adaptive UI's web renderer (packages/sdk/react): lint, vitest (the shared vectors, blocks, actions, gestures, preview), build, and the browser tests against a fake extension (Chromium)
stack      the stack's trust crate's tests (packages/crates/stack: X-Real-IP from the proxy only, the internal keys), ./ownwing parses, its Community apps commands (a fake index and git source: test-community-apps.sh), the npx installer's tests (and its MCP bridge's), docs/configuration.md, the core names no extension, extensions' agent material, compose configs (each extension's too), the Caddyfile
i18n       tools/scripts/i18n/i18n check and the pipeline's tests
ext-new    ./ownwing ext new --ios, generated and checked in a copy of the repo (Swift needs Docker)
website    the site ownwing.app (docs/site/): npm ci and the build, which renders docs/
LIST
  list_ext; exit 0
fi
if [ "${1:-}" = --extensions ]; then list_ext; exit 0; fi
. "$(dirname "$0")/lib.sh"
eval "$(fnm env 2>/dev/null)" 2>/dev/null || true
OUT="$CACHE/checks"; mkdir -p "$OUT"; : > "$OUT/summary"
A="$(dirname "$0")"
SEL=("$@"); [ ${#SEL[@]} -eq 0 ] && SEL=("${ALL[@]}")
run() { local n=$1; shift; ( "$@" ) > "$OUT/$n.log" 2>&1; echo "$n $([ $? -eq 0 ] && echo ok || echo FAILED)" >> "$OUT/summary"; }
cd "$REPO"
for s in "${SEL[@]}"; do
  case $s in
    auth)      run auth-server "$A/cargo.sh" apps/auth/server test --all-targets &
               run auth-web sh -c 'cd apps/auth/web && npm ci --silent && npm run lint && npm run build' & ;;
    photos)    run photos-server sh -c 'cd apps/photos && scripts/dev.sh cargo test --release' &
               run photos-web sh -c 'cd apps/photos/web && npm ci --silent && npm run lint && npm run build' & ;;
    files)     run files-server sh -c 'cd apps/files && scripts/dev.sh cargo test --release' &
               run files-web sh -c 'cd apps/files/web && npm ci --silent && npm run lint && npm run build' & ;;
    notes)     run notes-server "$A/cargo.sh" apps/notes/server test &
               run notes-web sh -c 'cd apps/notes/web && npm ci --silent && npm run lint && npm run build' & ;;
    mcp)       run mcp-server "$A/cargo.sh" apps/mcp/server test --all-targets & ;;
    calendar)  run calendar-server "$A/cargo.sh" apps/calendar/server test &
               run calendar-web sh -c 'cd apps/calendar/web && npm ci --silent && npm run lint && npm run build' & ;;
    contacts)  run contacts-server "$A/cargo.sh" apps/contacts/server test &
               run contacts-web sh -c 'cd apps/contacts/web && npm ci --silent && npm run lint && npm run build' & ;;
    dav)       run dav "$A/cargo.sh" packages/crates/dav test & ;;
    swift)     run swift "$A/swift.sh" test & ;;
    android)   run android "$A/android.sh" assembleDebug testDebugUnitTest lintDebug & ;;
    drive)     run drive-tests "$A/cargo.sh" clients/drive/windows test &
               run drive-windows "$REPO/clients/drive/scripts/windows.sh" &
               run drive-clippy "$REPO/clients/drive/scripts/windows.sh" clippy -- -D warnings & ;;
    sdk)       run sdk-typescript flock "$CACHE/sdk-typescript.lock" sh -c 'python3 packages/contracts/ui/schema.py --check && cd packages/sdk/typescript && npm ci --silent && npm test' &
               run sdk-rust "$A/cargo.sh" packages/sdk/rust test --all-features &
               run sdk-swift "$A/swift.sh" --package packages/sdk/swift test & ;;
    # the adaptive UI's web renderer: it stands on packages/sdk/typescript/src/ui (imported from source) and draws packages/contracts/ui
    ui-web)    run ui-web sh -c 'cd packages/sdk/react && npm ci --silent && npm run lint && npm run build && npm test && npm run e2e' & ;;
    # the stack: the CLI parses, docs/configuration.md lists every .env.example variable, the core's code
    # names no extension (core-generic.py), compose.yaml
    # (with compose.proxy.yaml, and each extension's compose.yaml) load with .env.example, and Caddy accepts the Caddyfile
    stack)     run stack-crate "$A/cargo.sh" packages/crates/stack test &
               run stack sh -c 'bash -n ownwing && tools/scripts/agent/test-community-apps.sh && (cd clients/installer && node --test) && python3 tools/scripts/agent/config-docs.py && python3 tools/scripts/agent/core-generic.py && tools/scripts/agent/sync-agents.sh --quiet \
                 && docker compose --env-file .env.example -f compose.yaml config --quiet \
                 && OWNWING_PROXY_NETWORK=check docker compose --env-file .env.example -f compose.yaml -f compose.proxy.yaml config --quiet \
                 && for f in extensions/*/compose.yaml; do [ -f "$f" ] || continue; echo "$f"; \
                      OWNWING_ID_PUBLIC_KEY=check docker compose --env-file .env.example -f "$f" config --quiet || exit 1; done \
                 && docker run --rm -e OWNWING_TLS=internal -e OWNWING_DOMAIN=ownwing.localhost \
                      -e OWNWING_HOST_ID=ownwing.ownwing.localhost -e OWNWING_HOST_PHOTOS=photos.ownwing.localhost \
                      -e OWNWING_HOST_FILES=files.ownwing.localhost -e OWNWING_HOST_NOTES=notes.ownwing.localhost -e OWNWING_HOST_MCP=mcp.ownwing.localhost \
                      -e OWNWING_HOST_CALENDAR=calendar.ownwing.localhost -e OWNWING_HOST_REMINDERS=reminders.ownwing.localhost \
                      -e OWNWING_HOST_CONTACTS=contacts.ownwing.localhost \
                      -v "$PWD/Caddyfile:/etc/caddy/Caddyfile:ro" caddy:2.11.7-alpine caddy validate --config /etc/caddy/Caddyfile' & ;;
    # strings: en.json matches the code, every translation there is valid (placeholders, ICU, plural forms,
    # scripts, bidi; one missing is fine, decision 0024), no orphan or stale file, runtime copies and locale tables in step; the pipeline's tests
    i18n)      run i18n sh -c 'python3 tools/scripts/i18n/i18n.py check && python3 -m unittest discover -s tools/scripts/i18n/tests -q' & ;;
    # `./ownwing ext new` makes an extension that passes every check (in a copy of the repo; Docker for Swift)
    ext-new)   run ext-new "$A/test-ext-new.sh" & ;;
    # the site renders docs/ as it is: a doc that breaks the build breaks ownwing.app
    website)   run website sh -c 'cd docs/site && npm ci --silent && npm run build' & ;;
    # an extension's own area: its .agents/checks.sh runs it
    *) if [ -n "$s" ] && i=$(ext_at "$s") && [[ "${EXT_WHAT[$i]}" == *"[macos]" ]] && [ "$(uname)" != Darwin ]; then
         echo "$s skipped (needs macOS; CI runs it on a Mac)" >> "$OUT/summary"
       elif [ -n "$s" ] && i=$(ext_at "$s") && [ -n "${EXT_RUN[$i]}" ]; then
         run "$s" "${EXT_RUN[$i]}" "$s" &
       # a Node extension's tests: every npm ci builds packages/sdk/typescript (their preinstall), so one at a time
       elif [ -n "$s" ] && ext_at "$s" >/dev/null; then
         run "$s" flock "$CACHE/sdk-typescript.lock" sh -c "cd extensions/$s && npm ci --silent && npm test && npm run build" &
       else echo "unknown check: $s (one of: ${ALL[*]})"; exit 2; fi
       # an extension's area also checks its listing (store/: present, valid, current; ownwing-app-listing)
       if [ -f "extensions/$s/ownwing-extension.json" ]; then run "$s-listing" python3 "$A/../app-listing/listing.py" check "extensions/$s" & fi ;;
  esac
done
wait
sort "$OUT/summary"; echo "logs: $OUT/"
! grep -q FAILED "$OUT/summary"
