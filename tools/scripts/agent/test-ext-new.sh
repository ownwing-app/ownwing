#!/bin/bash
# Proves `./ownwing ext new` makes an extension that passes every check, without touching this
# checkout: it copies the repo (tracked and new files, not node_modules) to $CACHE/ext-new/repo,
# generates `demo-notes` there (an adaptive extension: screens as data, no web UI code, no iPhone
# package) and runs what a new extension must pass: its npm ci / test (which validates every screen
# with the SDK's validator) / build, the web renderer's build into its ./web and a smoke run of its
# server, `./ownwing ext check`, its compose file and Dockerfile, the i18n check. Then `demo-native
# --ios` (a compiled module for what screens can't express): the iPhone wiring (extensions.sh
# --check) and its Swift Core tests (Linux, Docker). Their agent material is their own (.agents/:
# parity, i18n, a skill linked by tools/scripts/agent/sync-agents.sh) and no core doc or catalog list is
# edited. Also: a second run, a bad id and a taken id are refused with nothing changed. The
# `ext-new` checks area.
#   tools/scripts/agent/test-ext-new.sh [--no-swift]     # --no-swift: skip the Swift tests (CI without Docker)
set -euo pipefail
. "$(dirname "$0")/lib.sh"
eval "$(fnm env 2>/dev/null)" 2>/dev/null || true
SWIFT=1; [ "${1:-}" = "--no-swift" ] && SWIFT=
COPY=$CACHE/ext-new/repo
ID=demo-notes
NATIVE=demo-native
step() { printf '\n== %s\n' "$*"; }

step "copy the repo to $COPY"
mkdir -p "$COPY"
rm -rf "$COPY/extensions/$ID" "$COPY/extensions/$NATIVE"
# what git knows (tracked and new, not ignored), so node_modules and build caches stay in the copy
# between runs; a file deleted here goes there too
( cd "$REPO" && git ls-files -co --exclude-standard -z | sort -z ) > "$CACHE/ext-new/files"
rsync -a --from0 --files-from="$CACHE/ext-new/files" "$REPO/" "$COPY/"
cd "$COPY"
[ -d .git ] || git init -q   # docs-paths.py asks git what is ignored
git ls-files -co --exclude-standard -z | sort -z | comm -z -23 - "$CACHE/ext-new/files" | xargs -0 -r rm -f
# an extension folder the repo's git ignores (an install's own) is never copied: drop one an earlier
# run left; then the iPhone wiring every checkout generates for itself (git-ignored)
for d in extensions/*/; do d=${d%/}; grep -qz "^$d/" "$CACHE/ext-new/files" || rm -rf "$d"; done
clients/ios/scripts/extensions.sh >/dev/null

step "refusals change nothing"
before=$(cat tools/i18n/apps.json tools/i18n/glossary.tsv clients/ios/Extensions.yml | sha256sum)
for bad in "Bad_Id" "x" "photos" "pomodoro" "a--b" "ends-" "ownwing-x"; do
  if ./ownwing ext new "$bad" >/dev/null 2>&1; then echo "accepted a bad id: $bad"; exit 1; fi
done
if ./ownwing ext new okay --color red >/dev/null 2>&1; then echo "accepted a bad colour"; exit 1; fi
if ./ownwing ext new okay --name 'Bad "name"' >/dev/null 2>&1; then echo "accepted a bad name"; exit 1; fi
[ "$(cat tools/i18n/apps.json tools/i18n/glossary.tsv clients/ios/Extensions.yml | sha256sum)" = "$before" ] || { echo "a refusal changed files"; exit 1; }
[ ! -e extensions/okay ] || { echo "a refusal left extensions/okay"; exit 1; }

core_before=$(cat tools/i18n/apps.json tools/i18n/glossary.tsv tools/agent/parity.md | sha256sum)
step "./ownwing ext new $ID --name 'Demo Notes'"
./ownwing ext new "$ID" --name "Demo Notes" --color "#13A898"
if ./ownwing ext new "$ID" >/dev/null 2>&1; then echo "made $ID twice"; exit 1; fi

step "it is adaptive: screens as data, no web UI code, no iPhone package"
jq -e '.ui.entry == "/api/ui/home"' "extensions/$ID/ownwing-extension.json" >/dev/null
[ -f "extensions/$ID/src/screens.ts" ] || { echo "no src/screens.ts"; exit 1; }
grep -q 'serve(' "extensions/$ID/src/app.ts"
grep -q 'webRenderer' "extensions/$ID/src/app.ts"
grep -q 'ownwing/sdk/ui' "extensions/$ID/src/screens.ts"
[ ! -e "extensions/$ID/ios" ] || { echo "an adaptive extension has no iPhone package"; exit 1; }
jq -e 'has("ios") | not' "extensions/$ID/ownwing-extension.json" >/dev/null
[ -z "$(find "extensions/$ID" \( -name node_modules -o -name web \) -prune -o \( -name '*.tsx' -o -name '*.jsx' \) -print)" ] || { echo "web UI code in extensions/$ID"; exit 1; }
jq -e '((.dependencies // {}) + (.devDependencies // {})) | has("react") or has("vite") | not' "extensions/$ID/package.json" >/dev/null || { echo "a front-end dependency in extensions/$ID"; exit 1; }
if grep -q '<html\|<body' "extensions/$ID/src/app.ts"; then echo "HTML pages in src/app.ts"; exit 1; fi
! grep -q 'DemoNotesModule' clients/ios/OwnWing/App/Extensions.swift

step "nothing of Pomodoro's identity is left"
# what remains is the timer's own data (the new app replaces it), never Pomodoro's id: lowercase
# "pomodoro" as code (src/pomodoro.ts, the service object), the `Pomodoro` class, a person's
# pomodoro.json, "pomodoros" as a count; its README and AGENTS.md say where it came from
left=$(grep -rnI -e 'POMODORO' -e 'extensions/pomodoro' -e 'pomodoro_session' -e '"pomodoro"' -e '[`"'"'"']pomodoro\.[a-z0-9_]*\.[a-z0-9_]' \
     -e 'https://pomodoro\.' -e 'ownwing://pomodoro/' -e 'pomodoro:3000' -e 'ownwing-pomodoro' -e '\[pomodoro\]' \
     --exclude-dir=node_modules --exclude-dir=dist --exclude-dir=locales "extensions/$ID" | grep -v -e "^extensions/$ID/README.md:" -e "^extensions/$ID/AGENTS.md:" || true)
# "Pomodoro" as its name; kept only as the class (class/new/import/a type) and a finished round's word
named=$(grep -rnIw 'Pomodoro' --exclude-dir=node_modules --exclude-dir=dist --exclude-dir=locales "extensions/$ID" \
     | grep -v -e "^extensions/$ID/README.md:" -e "^extensions/$ID/AGENTS.md:" \
     | grep -v -E 'class Pomodoro\b|new Pomodoro\(|import \{ Pomodoro,|: Pomodoro[,)]|\.history\.done", "Pomodoro"' || true)
left=$(printf '%s\n%s\n' "$left" "$named" | sed '/^$/d')
[ -z "$left" ] || { printf '%s\n' "$left"; echo "Pomodoro's names left in extensions/$ID (above)"; exit 1; }
jq -e '.name == "Demo Notes" and .storage.perPerson == "Demo Notes" and .host == "demo-notes" and .service == "demo-notes:3000"' "extensions/$ID/ownwing-extension.json" >/dev/null
jq -e '.name == "ownwing-demo-notes" and (.description | startswith("Demo Notes:"))' "extensions/$ID/package.json" >/dev/null
[ -f "extensions/$ID/contract/$ID.json" ] && [ ! -e "extensions/$ID/contract/pomodoro.json" ]
# its MCP server (for coding agents) is Pomodoro's own, renamed: the manifest says where, its resource is its own
jq -e '.mcp.path == "/mcp"' "extensions/$ID/ownwing-extension.json" >/dev/null
grep -q 'APP = "demo-notes"' "extensions/$ID/src/mcp.ts"
grep -q 'ownwing://demo-notes/task/' "extensions/$ID/test/mcp.test.ts"
# its idle screen, accessory and live activity come along
jq -e '.ui.accessory == "/api/ui/accessory" and .ui.live == "/api/live"' "extensions/$ID/ownwing-extension.json" >/dev/null

step "its agent material is its own (extensions/$ID/.agents), no core file edited"
# the core's catalog list, glossary and parity table name no extension: the extension carries them
[ "$(cat tools/i18n/apps.json tools/i18n/glossary.tsv tools/agent/parity.md | sha256sum)" = "$core_before" ] \
  || { echo "ext new edited tools/i18n/apps.json, tools/i18n/glossary.tsv or tools/agent/parity.md"; exit 1; }
grep -q '^## Common changes' "extensions/$ID/AGENTS.md"
grep -qx '@AGENTS.md' "extensions/$ID/CLAUDE.md"
grep -q '^| Feature | Web | iOS | Notes |' "extensions/$ID/.agents/parity.md"
# its catalogs, relative to its folder (`tools/scripts/i18n/i18n extract` discovers extensions/*/.agents/i18n.json)
jq -e '.apps == [{"id": "demo-notes", "name": "Demo Notes (extension)", "catalog": "src/locales", "code": ["src"]}]' "extensions/$ID/.agents/i18n.json" >/dev/null
for a in $(jq -r '.apps[] | .catalog, .code[]' "extensions/$ID/.agents/i18n.json"); do
  [ -d "extensions/$ID/$a" ] || { echo "extensions/$ID/.agents/i18n.json names $a, which isn't a folder"; exit 1; }
done
grep -qx "name: $ID-dev" "extensions/$ID/.agents/skills/$ID-dev/SKILL.md"
# attached: the skill linked into .claude/skills/, the extension in tools/agent/extensions.md, nothing stale
[ "$(readlink ".claude/skills/$ID-dev")" = "../../extensions/$ID/.agents/skills/$ID-dev" ] \
  || { echo ".claude/skills/$ID-dev isn't linked to its skill"; exit 1; }
[ -f ".claude/skills/$ID-dev/SKILL.md" ]
grep -q "^## Demo Notes (\`$ID\`)" tools/agent/extensions.md
grep -q "\`$ID-dev\`" tools/agent/extensions.md
tools/scripts/agent/sync-agents.sh --check
for f in ".claude/skills/$ID-dev" tools/agent/extensions.md; do
  git check-ignore -q "$f" || { echo "$f isn't git-ignored (core files name no extension)"; exit 1; }
done

step "its Store listing: not Pomodoro's; missing until the app makes its own (ownwing-store-listing)"
[ ! -e "extensions/$ID/store" ] || { echo "ext new copied Pomodoro's Store listing"; exit 1; }
out=$(python3 tools/scripts/store-listing/listing.py check "extensions/$ID" 2>&1) && { echo "the listing check passed with no listing"; exit 1; }
case $out in *"no Store listing"*) ;; *) echo "the listing check didn't report a missing listing: $out"; exit 1 ;; esac
grep -q "ownwing-store-listing" "extensions/$ID/.agents/skills/$ID-dev/SKILL.md" || { echo "the starter skill doesn't make the listing part of finishing"; exit 1; }

step "the manifest and its compose file"
./ownwing ext check "extensions/$ID"
docker compose --env-file .env.example -f "extensions/$ID/compose.yaml" config --quiet

step "npm ci, test (every screen validates), build, the web renderer, a smoke run"
( cd "extensions/$ID" && npm ci --silent --no-audit --no-fund && npm test && npm run build && npm run web )
[ -f "extensions/$ID/web/index.html" ] || { echo "npm run web didn't make web/index.html"; exit 1; }
port=$((20000 + RANDOM % 20000))
( cd "extensions/$ID" && PORT=$port DEMO_NOTES_DATA=$(mktemp -d) DEMO_NOTES_USERS=$(mktemp -d) DEMO_NOTES_WEB=web node dist/server.js >"$CACHE/ext-new/server.log" 2>&1 & echo $! >"$CACHE/ext-new/server.pid" )
trap 'kill "$(cat "$CACHE/ext-new/server.pid" 2>/dev/null)" 2>/dev/null || true' EXIT
for _ in $(seq 1 30); do curl -fsS "http://127.0.0.1:$port/healthz" >/dev/null 2>&1 && break; sleep 0.3; done
curl -fsS "http://127.0.0.1:$port/healthz" | grep -qx ok || { cat "$CACHE/ext-new/server.log"; echo "the generated server didn't start"; exit 1; }
# signed out: the page and the screens need a sign-in (a redirect, and 401 JSON)
[ "$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$port/")" = 302 ]
[ "$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$port/api/ui/home")" = 401 ]
kill "$(cat "$CACHE/ext-new/server.pid")" 2>/dev/null || true; trap - EXIT

step "the Docker image's files: the web stage and the build contexts"
grep -q 'AS web' "extensions/$ID/Dockerfile"
grep -q 'sdk: ../../packages/sdk$' "extensions/$ID/compose.yaml"

step "a compiled iPhone module, for what screens can't express: ./ownwing ext new $NATIVE --ios"
./ownwing ext new "$NATIVE" --name "Demo Native" --color "#8E5BE8" --ios
jq -e '.ui.entry == "/api/ui/home" and .ios.module == "DemoNativeModule"' "extensions/$NATIVE/ownwing-extension.json" >/dev/null
grep -q 'DemoNativeModule' clients/ios/OwnWing/App/Extensions.swift
jq -e '.apps | map(.id) == ["demo-native", "demo-native-ios"]' "extensions/$NATIVE/.agents/i18n.json" >/dev/null
./ownwing ext check "extensions/$NATIVE"

step "translations and the iPhone wiring"
python3 tools/scripts/i18n/i18n.py check
clients/ios/scripts/extensions.sh
# Xcode knows a local package by its folder's name: each module is wired through its own
# clients/ExtensionPackages/<id> link (every extension's folder is "ios"), and OwnWingCore resolves from it:
# the new one and each module already in the repo
pkgs=$(sed -n 's/^    path: //p' clients/ios/Extensions.yml)
for m in extensions/*/ownwing-extension.json; do
  id=$(python3 -c 'import json, sys; m = json.load(open(sys.argv[1])); print(m["id"] if m.get("ios") else "")' "$m")
  [ -z "$id" ] || grep -qx "../ExtensionPackages/$id" <<<"$pkgs" || { echo "clients/ios/Extensions.yml lacks ../ExtensionPackages/$id"; exit 1; }
done
grep -qx "../ExtensionPackages/$NATIVE" <<<"$pkgs"
! grep -qx "../ExtensionPackages/$ID" <<<"$pkgs"
[ -z "$(sed 's#.*/##' <<<"$pkgs" | sort | uniq -d)" ] || { echo "two packages share a name in clients/ios/Extensions.yml"; exit 1; }
for p in $pkgs; do [ -f "clients/ios/$p/Package.swift" ] && [ -d "clients/ios/$p/../../../clients/ios/Packages/OwnWingCore" ] || { echo "clients/ios/$p: no package, or OwnWingCore not at ../../../clients/ios/Packages"; exit 1; }; done
python3 tools/scripts/agent/docs-paths.py >/dev/null

step "the compiled module's npm ci, test, build"
( cd "extensions/$NATIVE" && npm ci --silent --no-audit --no-fund && npm test && npm run build )

if [ -n "$SWIFT" ]; then
  step "Swift: DemoNativeCore decodes the contract"
  tools/scripts/agent/swift.sh --package "extensions/$NATIVE/ios" test
fi

printf '\next new: %s and %s generated and every check passed (in %s)\n' "$ID" "$NATIVE" "$COPY"
