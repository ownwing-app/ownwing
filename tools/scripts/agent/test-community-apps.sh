#!/bin/bash
# Proves the Community apps commands of `./ownwing ext` (search, info, add <id>, update, publish)
# against a fake Community apps index: a local index (file:// URL) listing apps whose source is a local git
# repository, in a throwaway install (a copy of the script, its own .env and folders; Docker is only
# asked to read the apps' compose files). `gh` is a fake that records what it was asked. The `stack`
# checks area.
#   tools/scripts/agent/test-community-apps.sh
set -euo pipefail
REPO=$(cd "$(dirname "$0")/../../.." && pwd)
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.com GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.com
export GIT_CONFIG_GLOBAL=/dev/null GIT_TERMINAL_PROMPT=0
step() { printf '\n== %s\n' "$*"; }
fail() { printf 'FAIL: %s\n' "$*"; exit 1; }
has() { grep -qF -- "$2" <<<"$1" || fail "expected \"$2\" in:
$1"; }
hasnt() { ! grep -qF -- "$2" <<<"$1" || fail "didn't expect \"$2\" in:
$1"; }
run() { printf '$ ./ownwing %s\n' "$*" >&2; ./ownwing "$@" 2>&1; }

# --- the app's source: one repository, the extension in src/notesy ------------------------------
mkapp() { # mkapp <dir> <id> <version>
  mkdir -p "$1"
  cat > "$1/ownwing-extension.json" <<JSON
{"id":"$2","name":"Notesy $2","version":"$3","ownwing":">=1.0","description":"Small notes for the family.\nSecond line.","host":"$2",
 "service":"$2:3000","auth":{"redirect":"/auth/callback","roles":{"member":{"label":"Member"}}},"launcher":{"color":"#336699"}}
JSON
  cat > "$1/compose.yaml" <<YML
services:
  $2:
    image: example/$2:1
    read_only: true
YML
  echo "notes $3" > "$1/README.md"
}
# mklisting <dir>: a complete, current listing (store/listing.json and its pictures: WebP headers of the right sizes)
mklisting() {
  python3 - "$1" "$REPO/tools/scripts/app-listing/listing.py" <<'PY'
import json, struct, subprocess, sys
from pathlib import Path
d, tool = Path(sys.argv[1]), sys.argv[2]
s = d / "store"; s.mkdir(exist_ok=True)
def webp(name, w, h):
    body = b"VP8X" + struct.pack("<I", 10) + bytes(4) + (w - 1).to_bytes(3, "little") + (h - 1).to_bytes(3, "little")
    (s / name).write_bytes(b"RIFF" + struct.pack("<I", 4 + len(body)) + b"WEBP" + body)
shots = [("web", "/api/ui/home"), ("iphone", "/api/ui/home"), ("android", "/api/ui/home"), ("web", "/api/ui/home?tab=b")]
version = json.loads((d / "ownwing-extension.json").read_text())["version"]
l = {"summary": "Small notes for the family.", "description": "Notes for everyone at home.", "whatsNew": "The first version.", "version": version,
     "categories": ["family"], "feature": {"headline": "Notes together"},
     "screenshots": [{"platform": p, "screen": sc, "headline": f"Shot {i}"} for i, (p, sc) in enumerate(shots, 1)]}
(s / "listing.json").write_text(json.dumps(l))
sizes = {"web": (1920, 1200), "iphone": (1080, 1920), "android": (1080, 1920)}
for t in ("light", "dark"):
    webp(f"feature-{t}.webp", 1024, 500)
    for i, (p, _) in enumerate(shots, 1):
        webp(f"shot-{i}-{t}.webp", *sizes[p])
l["generated"] = {"digest": subprocess.check_output(["python3", tool, "digest", str(d)], text=True).strip()}
(s / "listing.json").write_text(json.dumps(l))
PY
}
SRC=$W/source; mkdir -p "$SRC"; git -C "$SRC" init -q -b main
mkapp "$SRC/src/notesy" notesy 1.0.0
git -C "$SRC" add -A; git -C "$SRC" commit -q -m "first version"
A=$(git -C "$SRC" rev-parse HEAD)
mkapp "$SRC/src/notesy" notesy 1.1.0
git -C "$SRC" add -A; git -C "$SRC" commit -q -m "second version: a better README"
B=$(git -C "$SRC" rev-parse HEAD)
index() { # index <ref>: the fake Community apps index
  cat > "$W/index.json" <<JSON
{"version":1,"generated":"2026-12-04T00:00:00Z","apps":[
 {"id":"notesy","name":"Notesy","summary":"Small notes for the family","description":"Notes.","repo":"$SRC","ref":"$1","commit":"$1","path":"src/notesy",
  "author":{"name":"Alice","github":"alice"},"license":"MIT","categories":["family"],"needs":[],"version":"1.0.0","scopes":["notes:read"],"roles":{"member":"Member"},
  "platforms":["web","ios"],"requests":["notesy: image example/notesy","mounts nothing"]},
 {"id":"dockerish","name":"Dockerish","summary":"Manages containers","description":"x","repo":"$SRC","ref":"$1","path":"src/notesy","author":{"name":"Bob"},
  "license":"ISC","categories":["developer"],"needs":["docker-socket"]}]}
JSON
}
index "$A"

# --- a throwaway install ------------------------------------------------------------------------
I=$W/install; mkdir -p "$I/extensions"
cp "$REPO/ownwing" "$REPO/.env.example" "$I/"
mkdir -p "$I/tools/scripts/app-listing"; cp "$REPO/tools/scripts/app-listing/listing.py" "$I/tools/scripts/app-listing/"
printf 'OWNWING_DATA=%s/data\nOWNWING_USERS=%s/users\nOWNWING_OWNER=alice\n' "$I" "$I" > "$I/.env"
cd "$I"
export OWNWING_COMMUNITY_APPS_URL="file://$W/index.json"

step "search"
out=$(run ext search); has "$out" notesy; has "$out" "Small notes for the family"; has "$out" "asks for: docker-socket"
out=$(run ext search family); has "$out" notesy; hasnt "$out" dockerish
out=$(run ext search NOTES alice); has "$out" notesy
if out=$(run ext search nothing-like-this); then fail "an empty search succeeded"; fi; has "$out" "no app in Community apps matches"

step "info"
out=$(run ext info notesy)
has "$out" "Notesy  (notesy)"; has "$out" "licence:     MIT"; has "$out" "${A:0:12}"; has "$out" "in src/notesy"; has "$out" "mounts nothing"; has "$out" "ext add notesy"
out=$(run ext info dockerish); has "$out" "<< the Docker socket"
if out=$(run ext info nope); then fail "info of an unknown app succeeded"; fi; has "$out" "no app 'nope'"

step "the index is cached, and used offline"
[ -f data/community-apps/index.json ] || fail "no cached index"
mv "$W/index.json" "$W/index.gone"
out=$(run ext search); has "$out" notesy          # fresh cache: no fetch at all
out=$(run ext search --refresh); has "$out" "using the list saved"; has "$out" notesy   # unreachable: the cache
mv "$W/index.gone" "$W/index.json"
rm -rf data/community-apps
if out=$(OWNWING_COMMUNITY_APPS_URL=file:///nonexistent/index.json run ext search); then fail "no cache and no index succeeded"; fi; has "$out" "couldn't read Community apps"
printf '{"nope":1}' > "$W/bad.json"
if out=$(OWNWING_COMMUNITY_APPS_URL="file://$W/bad.json" run ext search); then fail "a bad index was accepted"; fi; has "$out" "isn't a Community apps index"

step "add <id> clones the exact commit, honours path, records the source"
out=$(run ext add notesy --yes); has "$out" "from Community apps"; has "$out" "What it asks of this machine"; has "$out" "added notesy"
[ -f extensions/notesy/ownwing-extension.json ] && [ ! -e extensions/notesy/src ] && [ ! -e extensions/notesy/.git ] || fail "wrong files in extensions/notesy"
grep -q 'notes 1.0.0' extensions/notesy/README.md || fail "not the pinned commit"
jq -e --arg ref "$A" '.id == "notesy" and .repo == "'"$SRC"'" and .ref == $ref and .path == "src/notesy" and (.installed_at | length > 0)' extensions/notesy/.ownwing-store.json >/dev/null || fail "bad record"
grep -q 'extensions/notesy/compose.yaml' compose.extensions.yaml || fail "not in compose.extensions.yaml"
[ -f data/id/extensions/notesy/ownwing-extension.json ] || fail "manifest not handed to OwnWing"
if out=$(run ext add notesy --yes); then fail "added twice"; fi
if out=$(run ext add no-such-app --yes); then fail "added an unlisted app"; fi; has "$out" "no app 'no-such-app'"
[ -z "$(ls -A extensions | grep incoming || true)" ] || fail "a half-made folder is left"

step "list shows the source; update is up to date"
out=$(run ext list); has "$out" notesy; has "$out" community; hasnt "$out" "update"
out=$(run ext update --yes); has "$out" "notesy is up to date"

step "a newer ref: list says so (cache only), update shows the change"
index "$B"
out=$(run ext list); hasnt "$out" "community, update"     # the cached index is still the old one
run ext search --refresh >/dev/null
out=$(run ext list); has "$out" "community, update"
echo local > extensions/notesy/LOCAL.md
out=$(run ext update notesy --yes) && fail "update overwrote local changes"; has "$out" "has local changes"; has "$out" "LOCAL.md"
[ -f extensions/notesy/LOCAL.md ] && grep -q 'notes 1.0.0' extensions/notesy/README.md || fail "a refused update changed files"
jq -e --arg ref "$A" '.ref == $ref' extensions/notesy/.ownwing-store.json >/dev/null || fail "a refused update moved the record"
rm extensions/notesy/LOCAL.md
out=$(run ext update notesy --yes)
has "$out" "1.0.0 (${A:0:7}) -> 1.1.0 (${B:0:7})"; has "$out" "second version: a better README"; has "$out" "what it asks of this machine: unchanged"; has "$out" "notesy is now at ${B:0:7}"
grep -q 'notes 1.1.0' extensions/notesy/README.md || fail "not updated"
jq -e --arg ref "$B" '.ref == $ref' extensions/notesy/.ownwing-store.json >/dev/null || fail "record not moved"
out=$(run ext update --yes); has "$out" "up to date"

step "what the app asks of the machine changes: shown; --force over local edits"
git -C "$SRC" rm -q -r --cached . >/dev/null; git -C "$SRC" add -A
cat >> "$SRC/src/notesy/compose.yaml" <<'YML'
    volumes:
      - /srv/photos:/photos:ro
YML
git -C "$SRC" add -A; git -C "$SRC" commit -q -m "mounts /srv/photos"
C=$(git -C "$SRC" rev-parse HEAD); index "$C"
echo edit >> extensions/notesy/README.md
out=$(run ext update notesy --yes --refresh) && fail "forced nothing but updated"; has "$out" "has local changes"
out=$(run ext update notesy --yes --force --refresh)
has "$out" "What it asks of this machine changed"; has "$out" "+     mounts /srv/photos"; has "$out" "will be overwritten"; has "$out" "mounts /srv/photos"
! grep -q edit extensions/notesy/README.md || fail "--force kept the local edit"

step "a git address: added by cloning, updated to the branch head"
GA=$W/gitapp.git; mkdir -p "$GA"; git -C "$GA" init -q -b main; mkapp "$GA" gitapp 0.1.0; git -C "$GA" add -A; git -C "$GA" commit -q -m "gitapp 0.1.0"
run ext add "$GA" --yes >/dev/null
[ -d extensions/gitapp/.git ] || fail "not cloned"
mkapp "$GA" gitapp 0.2.0; git -C "$GA" add -A; git -C "$GA" commit -q -m "gitapp 0.2.0"
echo mine > extensions/gitapp/MINE.md
out=$(run ext update gitapp --yes) && fail "pulled over local changes"; has "$out" "has local changes"
rm extensions/gitapp/MINE.md
out=$(run ext update gitapp --yes); has "$out" "gitapp 0.2.0"; has "$out" "gitapp is now at"
grep -q 'notes 0.2.0' extensions/gitapp/README.md || fail "git app not updated"
out=$(run ext list); has "$out" "git"

step "a build context outside its folder: read from the app's own folder, before and after an update"
SN=$W/sample-notes.git; mkdir -p "$SN"; git -C "$SN" init -q -b main; mkapp "$SN" sample-notes 0.1.0
sn_compose() { # sn_compose <extra context lines>
  cat > "$SN/compose.yaml" <<YML
services:
  sample-notes:
    build:
      context: .
      additional_contexts:
        sdk: ../../packages/sdk
$1
YML
}
sn_compose ""; git -C "$SN" add -A; git -C "$SN" commit -q -m "sample-notes 0.1.0"
out=$(run ext add "$SN" --yes); has "$out" "builds with $I/packages/sdk (outside its folder)"
mkapp "$SN" sample-notes 0.2.0; sn_compose ""; git -C "$SN" add -A; git -C "$SN" commit -q -m "sample-notes 0.2.0"
out=$(run ext update sample-notes --yes); has "$out" "what it asks of this machine: unchanged"; hasnt "$out" "extensions/packages"
mkapp "$SN" sample-notes 0.3.0; sn_compose "        contracts: ../../packages/contracts"; git -C "$SN" add -A; git -C "$SN" commit -q -m "sample-notes 0.3.0"
out=$(run ext update sample-notes --yes)
has "$out" "What it asks of this machine changed"; has "$out" "+     builds with $I/packages/contracts (outside its folder)"
hasnt "$out" "-     builds with"; hasnt "$out" "extensions/packages"

step "a folder of your own: nothing to update"
cp -R extensions/gitapp "$W/own" && rm -rf "$W/own/.git" && sed -i.bak 's/gitapp/ownapp/g' "$W/own/ownwing-extension.json" "$W/own/compose.yaml" && rm "$W/own/"*.bak
run ext add "$W/own" --yes >/dev/null
out=$(run ext update ownapp --yes); has "$out" "nothing to update"

step "with several apps, one that isn't the last is known too: its manifest is handed over, it can't be added twice"
[ "$(grep -c 'path: extensions/' compose.extensions.yaml)" -ge 3 ] && [ "$(sed -n 's#^  - path: extensions/\(.*\)/compose.yaml$#\1#p' compose.extensions.yaml | tail -1)" != gitapp ] || fail "this test needs apps after gitapp"
mkapp "$GA" gitapp 0.3.0; git -C "$GA" add -A; git -C "$GA" commit -q -m "gitapp 0.3.0"
for _ in 1 2 3; do run ext update gitapp --yes >/dev/null; done
[ "$(jq -r .version data/id/extensions/gitapp/ownwing-extension.json)" = 0.3.0 ] || fail "gitapp's new manifest didn't reach OwnWing"
if out=$(run ext add "$GA" --yes); then fail "gitapp was added twice"; fi

mkdir -p "$W/bin"
step "a changed icon or manifest reaches a running OwnWing on every up, with no Caddy (your own proxy): once, then nothing"
# a docker that says OwnWing runs and Caddy doesn't, and records what it was asked to do
cat > "$W/bin/docker" <<SH
#!/bin/bash
case "\$*" in
  *"ps -q id") echo running ;;
  *"ps -q"*|*" ps -a "*) ;;
  *" config"*|"compose version"*) exec "$(command -v docker)" "\$@" ;;
  *"rm -sf id") echo restarted >> "$W/docker.log" ;;
esac
SH
chmod +x "$W/bin/docker"
mkdir -p users data/secrets/id; echo key > data/secrets/id/signing_key; sed -i.bak '/^OWNWING_ID_PUBLIC_KEY=/d;/^OWNWING_PROXY_/d' .env; rm .env.bak
printf 'OWNWING_ID_PUBLIC_KEY=x\nOWNWING_PROXY_NETWORK=proxy\nOWNWING_PROXY_HOST=proxy\n' >> .env
up() { : > "$W/docker.log"; PATH=$W/bin:$PATH OWNWING_WAIT=2 run up || true; }
up >/dev/null
echo '<svg/>' > extensions/ownapp/icon.svg
out=$(up); has "$out" "ownapp: its manifest or icon changed"; [ "$(cat "$W/docker.log")" = restarted ] || fail "OwnWing wasn't restarted to read it"
cmp -s extensions/ownapp/icon.svg data/id/extensions/ownapp/icon.svg || fail "the new icon didn't reach OwnWing"
out=$(up); hasnt "$out" "icon changed"; [ ! -s "$W/docker.log" ] || fail "OwnWing was restarted for nothing"
rm "$W/bin/docker"

cat > "$W/bin/gh" <<SH
#!/bin/bash
echo "gh \$*" >> "$W/gh.log"
case "\$1 \$2" in
  "auth status") exit 0 ;;
  "api user") echo alice ;;
  "repo fork"|"repo sync") exit 0 ;;
  "repo clone") git clone -q "$W/store.git" "\$4" ;;
  "pr create") echo https://github.com/ownwing-app/ownwing-store/pull/1 ;;
  *) echo "unexpected gh \$*" >&2; exit 1 ;;
esac
SH
chmod +x "$W/bin/gh"
export PATH="$W/bin:$PATH"
step "publish: the listing from the manifest, its store/listing.json and git (--print), and the pull request (a fake gh)"
P=$W/mine; mkapp "$P" notesy 2.0.0
cp "$REPO/LICENSE" "$P/LICENSE"
git -C "$P" init -q -b main; git -C "$P" remote add origin git@github.com:alice/notesy.git
git -C "$P" add -A; git -C "$P" commit -q -m "mine"; git -C "$P" update-ref refs/remotes/origin/main HEAD
out=$("$I/ownwing" ext publish "$P" --print 2>&1) && fail "published without a listing"; has "$out" "no listing"
out=$("$I/ownwing" ext check "$P" 2>&1) || fail "ext check refused an app without a listing: $out"; has "$out" "no listing"
mklisting "$P"
git -C "$P" add -A; git -C "$P" commit -q -m "its listing"; git -C "$P" update-ref refs/remotes/origin/main HEAD
out=$("$I/ownwing" ext check "$P" 2>&1); case $out in *"no listing"*|*stale*) fail "ext check warned about a current listing: $out" ;; esac
echo "<b>new</b>" >> "$P/README.md"; jq '.version = "2.0.1"' "$P/ownwing-extension.json" > "$W/m.json" && mv "$W/m.json" "$P/ownwing-extension.json"
git -C "$P" add -A; git -C "$P" commit -q -m "2.0.1"; git -C "$P" update-ref refs/remotes/origin/main HEAD
out=$("$I/ownwing" ext publish "$P" --print 2>&1) && fail "published a stale listing"; has "$out" "whatsNew is for version"
jq '.version = "2.0.0"' "$P/ownwing-extension.json" > "$W/m.json" && mv "$W/m.json" "$P/ownwing-extension.json"
echo '<svg xmlns="http://www.w3.org/2000/svg"/>' > "$P/icon.svg"
git -C "$P" add -A; git -C "$P" commit -q -m "an icon"; git -C "$P" update-ref refs/remotes/origin/main HEAD
out=$("$I/ownwing" ext publish "$P" --print 2>&1) && fail "published pictures older than the icon"; has "$out" "stale"
git -C "$P" rm -q icon.svg; git -C "$P" commit -q -m "no icon"; git -C "$P" update-ref refs/remotes/origin/main HEAD
M=$(git -C "$P" rev-parse HEAD)
out=$(cd "$P" && "$I/ownwing" ext publish --print 2>&1)
has "$out" "author: { name: \"alice\", github: alice }"; has "$out" "id: notesy"; has "$out" "repo: https://github.com/alice/notesy"; has "$out" "ref: $M"; has "$out" "path: ."
has "$out" "license: MIT"; has "$out" "categories: [family]"; has "$out" 'summary: "Small notes for the family."'; has "$out" "To list it (by hand)"
out=$("$I/ownwing" ext publish "$P" --print --license Nope 2>&1) && fail "a bad licence passed"; has "$out" "isn't an OSI-approved"
echo dirty >> "$P/README.md"
out=$("$I/ownwing" ext publish "$P" --print 2>&1) && fail "published uncommitted work"; has "$out" "uncommitted changes"
git -C "$P" checkout -q -- README.md
git -C "$P" update-ref -d refs/remotes/origin/main
out=$("$I/ownwing" ext publish "$P" --print 2>&1) && fail "published an unpushed commit"; has "$out" "isn't pushed"
git -C "$P" update-ref refs/remotes/origin/main HEAD
rm "$P/LICENSE"; git -C "$P" add -A; git -C "$P" commit -q -m "no licence"; git -C "$P" update-ref refs/remotes/origin/main HEAD
out=$("$I/ownwing" ext publish "$P" --print 2>&1) && fail "published without a licence"; has "$out" "no open-source licence"
# the pull request: gh forks, clones the fork (here a local bare repo), and opens it
git init -q --bare -b main "$W/store.git"; git clone -q "$W/store.git" "$W/seed" 2>/dev/null; mkdir -p "$W/seed/apps"; : > "$W/seed/apps/.keep"
git -C "$W/seed" add -A; git -C "$W/seed" commit -q -m seed; git -C "$W/seed" push -q origin main
cp "$REPO/LICENSE" "$P/LICENSE"; git -C "$P" add -A; git -C "$P" commit -q -m "licence"; git -C "$P" update-ref refs/remotes/origin/main HEAD
M=$(git -C "$P" rev-parse HEAD)
out=$(cd "$P" && "$I/ownwing" ext publish --yes 2>&1); has "$out" "pull request opened"
grep -q 'pr create --repo ownwing-app/ownwing-store --head alice:' "$W/gh.log" || fail "no pull request was opened: $(cat "$W/gh.log")"
b=$(git -C "$W/store.git" for-each-ref --format='%(refname:short)' refs/heads | grep '^update-notesy-' || true)   # notesy is already listed in the fake index
[ -n "$b" ] || fail "no branch pushed: $(git -C "$W/store.git" branch -a)"
git -C "$W/store.git" show "$b:apps/notesy/app.yml" | grep -q "ref: $M" || fail "the pushed listing has another ref"

printf '\ncommunity apps: every check passed\n'
