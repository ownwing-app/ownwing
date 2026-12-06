#!/bin/bash
# Every iPhone dev route, read from the Swift code that matches it (so it never goes stale):
#   tools/scripts/agent/routes.sh            routes by module, then the OWNWING_DEV_* variables
# Routes are OWNWING_DEV_ROUTE values, read by Debug builds only. Use them with
# `tools/scripts/agent/mac.sh sim --route <route>` (tools/agent/runbooks/iphone.md); the first segment opens
# the module (OWNWING_DEV_OPEN: photos = Photos, files = Files, an extension's id).
# For each module it prints the matchers' file:line and the literal names they accept: `x…` is a
# prefix, `…x` a suffix, `<Enum>` the raw values of that enum. Read the handler for the details.
# An extension whose routes need more than its matchers say (names built at run time) ships
# extensions/<folder>/.agents/routes.sh, run from the repo root; its output follows its matchers.
set -euo pipefail
cd "$(dirname "$0")/../../.."

# the Swift files that read OWNWING_DEV_ROUTE or define a dev router (tests excluded)
files() {
  local d
  for d in clients/ios/OwnWing clients/ios/Packages/OwnWingCore/Sources extensions/*/ios/Sources; do
    grep -rlE 'OWNWING_DEV_ROUTE|func (devRoute|applyDevRoute)|static func dev\(' --include='*.swift' "$d" 2>/dev/null | sort || true
  done
}

module() {
  case "$1" in
    clients/ios/OwnWing/*) echo "app: sign-in, hub, Settings (no prefix)" ;;
    *PhotosFeature*) echo "Photos: photos/…" ;;
    *FilesFeature*) echo "Files: files/…" ;;
    *NotesFeature*) echo "Notes: notes/…" ;;
    extensions/*) id=${1#extensions/}; echo "${id%%/*} (extension): ${id%%/*}/…" ;;
    *) echo "other" ;;
  esac
}

# literal names a line matches: case "a", "b" / hasPrefix("x") / hasSuffix("x") / == "x" / contains("x")
literals() {
  perl -ne '
    while (/\bcase\s+((?:"[^"]*"\s*,?\s*)+)(?=[:,]|\s*where|$)/g) { my $c = $1; print "$1\n" while $c =~ /"([^"]*)"/g }
    print "$1…\n" while /hasPrefix\("([^"]+)"\)/g;
    print "…$1\n" while /hasSuffix\("([^"]+)"\)/g;
    print "…$1…\n" while /contains\("([^"]+)"\)/g;
    print "$1\n" while /==\s*"([^"]+)"/g;
    print "<$1>\n" while /\b([A-Z]\w+)\(rawValue:/g;
  '
}

# a block from the line matching $2 to its closing brace
block() {
  awk -v re="$2" '
    !on && $0 ~ re { on = 1; depth = 0; start = NR }
    on { print NR ":" $0; n = gsub(/{/, "{"); m = gsub(/}/, "}"); depth += n - m; if (NR > start && depth <= 0) exit; if (NR == start && n > 0 && depth == 0) exit }
  ' "$1"
}

# the raw values of an enum named $1 (its `case a, b, c` lines)
enum_cases() {
  local f
  f=$(grep -rlE "enum $1[^A-Za-z]" --include='*.swift' clients/ios/Packages/OwnWingCore/Sources clients/ios/OwnWing extensions/*/ios/Sources 2>/dev/null | head -1)
  [ -n "$f" ] || return 0
  block "$f" "enum $1[^A-Za-z]" | grep -E '^[0-9]+:\s+case [a-z`]' | sed -E 's/^[0-9]+:\s+case //; s/`//g' | tr -d ' ' | tr ',' '\n' | grep -v '(' | paste -sd' ' -
}

last=""
for f in $(files); do
  m=$(module "$f")
  [ "$m" = "$last" ] || { printf '\n## %s\n' "$m"; last=$m; }
  # dev routers: every literal in their body
  while IFS= read -r start; do
    sig=$(sed -n "${start}p" "$f" | sed -E 's/^\s+//; s/\s*\{\s*$//')
    names=$(sed -n "${start},\$p" "$f" | awk 'BEGIN{d=0} {print; n=gsub(/{/,"{"); c=gsub(/}/,"}"); d+=n-c; if (NR>1 && d<=0) exit}' | literals | awk '!s[$0]++' | paste -sd' ' -)
    printf '  %s:%s  %s\n      %s\n' "$f" "$start" "$sig" "$names"
  done < <(grep -nE 'func (devRoute|applyDevRoute)\(|static func dev\(' "$f" | cut -d: -f1)
  # single matchers on OWNWING_DEV_ROUTE lines (outside the routers above)
  while IFS= read -r hit; do
    n=${hit%%:*}; line=${hit#*:}
    if [[ $line =~ ^[[:space:]]*/// ]]; then
      printf '  %s:%s  says: %s\n' "$f" "$n" "$(echo "$line" | sed -E 's#^\s*///\s*##')"
      continue
    fi
    # `let r = …OWNWING_DEV_ROUTE…`: the matchers are on the lines after it
    if [[ $line =~ (let|var)\ r\ = ]]; then text=$(sed -n "${n},$((n + 8))p" "$f" | grep -E '\br(\.|\s*==)|^\s*case "' || true); else text=$line; fi
    names=$(echo "$text" | literals | grep -v '^<' | awk '!s[$0]++' | paste -sd' ' - || true)
    if [ -n "$names" ]; then printf '  %s:%s  %s\n' "$f" "$n" "$names"; fi
  done < <(grep -nE 'OWNWING_DEV_ROUTE' "$f" || true)
  # enums whose raw values are routes (Photos' tabs and collections)
  for e in $(grep -E 'rawValue: (name|first)\b' "$f" | grep -oE '\b[A-Z][A-Za-z]+\(rawValue:' | sed 's/(rawValue://' | sort -u || true); do
    printf '      <%s> = %s\n' "$e" "$(enum_cases "$e")"
  done
done

# what each extension adds about its routes itself (its .agents/routes.sh)
for r in extensions/*/.agents/routes.sh; do
  [ -f "$r" ] || continue
  f=${r#extensions/}; printf '\n## %s (extension), from %s\n' "${f%%/*}" "$r"
  bash "$r" | sed 's/^/  /'
done

printf '\n## OWNWING_DEV_* variables (who reads them)\n'
grep -rhoE 'OWNWING_DEV_[A-Z_]+' --include='*.swift' --include='*.sh' clients/ios extensions/*/ios tools/scripts/agent 2>/dev/null | sort -u | while read -r v; do
  where=$(grep -rlE "\b$v\b" --include='*.swift' --include='*.sh' clients/ios extensions/*/ios tools/scripts/agent 2>/dev/null | grep -vE 'Tests/|UITests/|routes.sh' | sed -E 's#^.*/##' | sort -u | paste -sd' ' - || true)
  printf '  %-30s %s\n' "$v" "${where:-tests only}"
done
printf '\nSign-in per module, the dev servers and the tunnels: tools/agent/trees/ios.md § See it, clients/ios/scripts/dev-sim.sh.\n'
