#!/usr/bin/env bash
# OwnWing's public history: one clean commit of the current tree, in a new repository of its own,
# after the secret and personal-data scans pass. The private history stays where it is; nothing
# here rewrites, pushes or publishes (tools/agent/design/ownwing.md § Public readiness).
#
#   tools/scripts/release/fresh-history.sh <new folder> [--rev <rev>] [--remote <url>] [--branch main]
#       [--patterns <file>] [--author "Name <email>"] [--message <text>]
#
# 1. Reads the committed tree of <rev> (default HEAD) with `git archive`: uncommitted and ignored
#    files never leave, and this checkout is never touched (no checkout, no orphan branch here).
# 2. Scans that copy and stops on any finding:
#    - paths that never go public: .env* (but .env.example), secrets/, local/, .data/, prefs/,
#      data/, users/, backups/
#    - secrets: gitleaks (Docker, tools/scripts/release/gitleaks.toml), else a built-in pattern scan
#    - personal data: every regular expression in --patterns (default local/release/personal-patterns.txt,
#      git-ignored: names, emails, hostnames, addresses, IPs of the owner's own install; one per line,
#      # for comments), plus email addresses outside the reserved example names (example.com/.org/.net,
#      .example, .invalid, .test, .localhost) and ownwing.app, tailnet
#      addresses (100.64.0.0/10 but its first /24, the examples) and *.ts.net names other than the docs' examples
# 3. Makes <new folder> a new git repository with one commit on --branch (default main), and adds
#    --remote as origin when given. Pushing is yours: the command is printed at the end.
#
# It refuses to run in the shared working tree (the main checkout while other worktrees use it),
# to write inside this repository, or into a folder that isn't empty.
set -euo pipefail

die() { printf 'fresh-history: %s\n' "$*" >&2; exit 1; }
say() { printf '· %s\n' "$*"; }

SRC=$(git rev-parse --show-toplevel 2>/dev/null) || die "run it from inside OwnWing's repository"
cd "$SRC"
DEST="" REV=HEAD REMOTE="" BRANCH=main PATTERNS="$SRC/local/release/personal-patterns.txt" AUTHOR="" MESSAGE="OwnWing"
while [ $# -gt 0 ]; do
  case $1 in
    --rev) REV=${2:?}; shift 2 ;;
    --remote) REMOTE=${2:?}; shift 2 ;;
    --branch) BRANCH=${2:?}; shift 2 ;;
    --patterns) PATTERNS=${2:?}; shift 2 ;;
    --author) AUTHOR=${2:?}; shift 2 ;;
    --message) MESSAGE=${2:?}; shift 2 ;;
    -h|--help) sed -n '2,24p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    -*) die "unknown option $1 (--help)" ;;
    *) [ -z "$DEST" ] || die "one folder only"; DEST=$1; shift ;;
  esac
done
[ -n "$DEST" ] || die "where should the new repository go? tools/scripts/release/fresh-history.sh <new folder> (--help)"

# --- guards: never the shared tree, never inside this repo, never over something ---------------------

main_tree=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
worktrees=$(git worktree list --porcelain | grep -c '^worktree ' || true)
if [ "$SRC" = "$main_tree" ] && [ "$worktrees" -gt 1 ]; then
  die "this is the shared working tree ($SRC), and $((worktrees - 1)) other worktree(s) use it. Run it from a clone of its own: git clone $SRC ~/ownwing-public-src && cd ~/ownwing-public-src && tools/scripts/release/fresh-history.sh <new folder>"
fi
git rev-parse --verify --quiet "$REV^{commit}" >/dev/null || die "no commit $REV"
mkdir -p "$DEST"
DEST=$(cd "$DEST" && pwd -P)
case "$DEST/" in "$(cd "$SRC" && pwd -P)/"*) die "$DEST is inside this repository: choose a folder outside it" ;; esac
[ -z "$(ls -A "$DEST")" ] || die "$DEST isn't empty"
[ -n "$(git status --porcelain)" ] && say "this checkout has uncommitted changes: they stay out (only $REV's tree goes)"

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
TREE=$WORK/tree
mkdir -p "$TREE"
git archive "$REV" | tar -x -C "$TREE"
say "the tree of $(git rev-parse --short "$REV"): $(find "$TREE" -type f | wc -l | tr -d ' ') files"

# --- scans -------------------------------------------------------------------------------------------

found=0
report() { # report <what> <lines>
  [ -n "$2" ] || return 0
  printf '\n%s:\n' "$1" >&2
  printf '%s\n' "$2" | sed "s#^$TREE/##; s#^#  #" | head -n 50 >&2
  found=1
}

report "paths that never go public" "$( (cd "$TREE" && find . \( \( -name '.env*' ! -name .env.example \) -o \
  \( -type d \( -name secrets -o -name local -o -name .data -o -name prefs \) \) \) -print) | sed 's#^\./##'
  for d in data users backups; do [ ! -e "$TREE/$d" ] || echo "$d/"; done )"

if command -v docker >/dev/null 2>&1 && docker info >/dev/null 2>&1; then
  say "secrets: gitleaks"
  if ! out=$(docker run --rm -v "$TREE:/src:ro" -v "$SRC/tools/scripts/release/gitleaks.toml:/gitleaks.toml:ro" \
      zricethezav/gitleaks:v8.21.2 detect --no-git --source /src --config /gitleaks.toml --redact --no-banner 2>&1); then
    report "secrets (gitleaks)" "$out"
  fi
else
  say "secrets: no Docker, so the built-in patterns (install Docker for gitleaks' full rules)"
  report "secrets (built-in patterns)" "$(grep -rInE --exclude-dir=contracts --exclude-dir=Tests --exclude-dir=tests --exclude-dir=testdata \
    -e '-----BEGIN ([A-Z]+ )?PRIVATE KEY-----' -e 'AKIA[0-9A-Z]{16}' -e 'gh[pousr]_[A-Za-z0-9]{36}' -e 'github_pat_[A-Za-z0-9_]{40,}' \
    -e 'npm_[A-Za-z0-9]{36}' -e 'xox[abprs]-[A-Za-z0-9-]{10,}' -e 'sk-[A-Za-z0-9_-]{32,}' -e 'tskey-[A-Za-z0-9-]{20,}' \
    "$TREE" || true)"
fi

say "personal data"
report "email addresses outside the examples" "$(grep -rIonE '[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}' "$TREE" \
  | grep -viE '@([a-z0-9-]+\.)?example\.(com|org|net)$|@([a-z0-9-]+\.)*(example|invalid|test|localhost)$|@ownwing\.app$|@users\.noreply\.github\.com$|noreply@|:git@[a-z0-9.-]+$|@[0-9.]+$|@2x\.|@3x\.' || true)"
report "tailnet addresses" "$(grep -rInE '(^|[^0-9.])100\.(6[4-9]|[7-9][0-9]|1[01][0-9]|12[0-7])\.[0-9]{1,3}\.[0-9]{1,3}([^0-9.]|$)' "$TREE" \
  | grep -vE '100\.64\.0\.[0-9]{1,3}|100\.100\.100\.100' || true)"
report "tailnet names" "$(grep -rIonE '[a-z0-9-]+\.[a-z0-9-]+\.ts\.net' "$TREE" | grep -viE '(example|tailnet-name|tail[0-9a-f]*x+)\.ts\.net' || true)"
if [ -f "$PATTERNS" ]; then
  pats=$(grep -vE '^[[:space:]]*(#|$)' "$PATTERNS" || true)
  [ -n "$pats" ] || die "$PATTERNS has no pattern"
  report "your own patterns ($PATTERNS)" "$( (grep -rIniE -f <(printf '%s\n' "$pats") "$TREE" || true; \
    cd "$TREE" || exit; find . | grep -iE -f <(printf '%s\n' "$pats") | sed 's#^\./#(a path) #' || true) )"
else
  die "no $PATTERNS: write the owner's own names, emails, domains, hostnames and IPs there (one regular expression per line; it's git-ignored), or pass --patterns <file>"
fi

if [ "$found" = 1 ]; then
  printf '\nfresh-history: nothing made. Fix these in the private repo, commit, and run it again.\n' >&2
  rmdir "$DEST" 2>/dev/null || true
  exit 1
fi
say "the scans are clean"

# --- the new repository -------------------------------------------------------------------------------

cp -R "$TREE/." "$DEST/"
cd "$DEST"
git init -q -b "$BRANCH"
git add -A   # a brand-new repository holding only the scanned tree
# keep the tree's executable bits: git add can't see them where core.filemode is off
git -C "$SRC" ls-tree -r -z "$REV" | while IFS= read -r -d '' entry; do
  case $entry in 100755\ *) git update-index --chmod=+x -- "${entry#*$'\t'}" ;; esac
done
if [ -n "$AUTHOR" ]; then
  name=${AUTHOR%% <*} mail=${AUTHOR##*<}; mail=${mail%>}
  GIT_AUTHOR_NAME=$name GIT_AUTHOR_EMAIL=$mail GIT_COMMITTER_NAME=$name GIT_COMMITTER_EMAIL=$mail git commit -q -m "$MESSAGE"
else
  git commit -q -m "$MESSAGE"
fi
[ -z "$REMOTE" ] || git remote add origin "$REMOTE"
say "made $DEST: one commit on $BRANCH ($(git rev-parse --short HEAD)), $(git ls-files | wc -l | tr -d ' ') files, author $(git log -1 --format='%an <%ae>')"
printf '\nLook it over, then publish it yourself:\n  cd %s\n' "$DEST"
[ -n "$REMOTE" ] && printf '  git push -u origin %s\n' "$BRANCH" || printf '  git remote add origin <the public repository> && git push -u origin %s\n' "$BRANCH"
