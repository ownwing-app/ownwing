#!/usr/bin/env python3
"""The core's code names no extension (ADR 0009; docs-paths.py § 8 does the same for docs).

    python3 tools/scripts/agent/core-generic.py     # exit 1 and file:line for each hit; well under a second

Scans the core's code and config, committed or new (git ls-files -co --exclude-standard): apps/,
clients/ios/, packages/contracts/, packages/sdk/, scripts/, docs/brand/, tools/templates/, tools/i18n/ (but tools/i18n/tm/, translation memory is
data), .github/, .githooks/, compose*.yaml, Caddyfile, .env.example, ownwing. Every extension in
extensions/*/ownwing-extension.json is looked for, but Pomodoro (extensions/pomodoro), which ships
with the core as the example and the generator's template. Tests use a fictional extension (Sample Notes,
apps/auth/server/testdata/sample-notes) instead.

An extension counts as named when a file has (case matters, so the plain English word isn't
one: for an extension "Recipes" with the id recipes, "a list of recipes" is fine):
  - its name as a name or the start of a type: `Recipes`, `RecipesCore` (not `Recipesbook`);
  - its id in upper case as a variable part: `RECIPES_URL`, `OWNWING_HOST_RECIPES`;
  - its id as code: quoted ("recipes", 'recipes', `recipes`), a path (`/recipes/`,
    extensions/<its folder>), a dotted or colon id (`recipes.admin`, `recipes:3000`,
    `recipes.example.com`), an identifier (`recipes_folder`, `recipes(`), a hyphenated
    name it starts (`recipes-ios`); not "my-recipes", where it is part of another word.

Skipped: binary files and symlinks (the iPhone wiring's generated files, clients/ios/Extensions.yml and the
like, are git-ignored, so never scanned).
"""
import glob, json, os, re, subprocess, sys

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
ROOTS = ["apps", "clients/ios", "packages/contracts", "packages/sdk", "tools/scripts", "docs/brand", "tools/templates", "tools/i18n", ".github", ".githooks",
         "Caddyfile", ".env.example", "ownwing"] + sorted(os.path.basename(p) for p in glob.glob(os.path.join(REPO, "compose*.yaml")))
SKIP = ("tools/i18n/tm/",)
TEMPLATE = "pomodoro"  # Pomodoro: the example and the generator's template, part of the core


def patterns():
    """(extension folder, compiled pattern) for each extension but the template."""
    out = []
    for mf in sorted(glob.glob(os.path.join(REPO, "extensions", "*", "ownwing-extension.json"))):
        folder = os.path.basename(os.path.dirname(mf))
        if folder == TEMPLATE:
            continue
        try:
            m = json.load(open(mf, encoding="utf-8"))
        except (OSError, ValueError):
            print(f"extensions/{folder}/ownwing-extension.json: doesn't read; skipped", file=sys.stderr)
            continue
        alts = [r"extensions/" + re.escape(folder) + r"(?![\w-])"]
        name = m.get("name") or ""
        for n in {name, re.sub(r"[\s-]+", "", name)} - {""}:
            alts.append(r"(?<![A-Za-z0-9_])" + re.escape(n) + r"(?![a-z0-9])")
        i = m.get("id") or folder
        e = re.escape(i)
        alts += [
            r"(?<![A-Z0-9])" + re.escape(i.upper().replace("-", "_")) + r"(?![A-Z0-9])",
            r"(?<=[\"'`/])" + e + r"(?=[\"'`/])",                 # "id", 'id', `id`, /id/
            r"(?<![\w.-])" + e + r"(?=[.:][A-Za-z0-9_]|[(_]|-[a-z])",  # id.x id:3000 id( id_x id-ios
        ]
        # a file without these words in any case can't name it: skipped without a line scan
        keys = {i.lower(), name.lower(), folder.lower()} - {""}
        out.append((folder, re.compile("|".join(alts)), keys))
    return out


def files():
    listed = subprocess.run(["git", "-C", REPO, "ls-files", "-co", "--exclude-standard", "--", *ROOTS],
                            capture_output=True, text=True, check=True).stdout
    for r in sorted(set(listed.splitlines())):
        if r.startswith(SKIP):
            continue
        path = os.path.join(REPO, r)
        if os.path.islink(path) or not os.path.isfile(path):
            continue
        yield r, path


def main():
    pats = patterns()
    hits = 0
    if not pats:
        print("no extension but the template: nothing to look for")
        return 0
    for r, path in files():
        try:
            text = open(path, encoding="utf-8").read()
        except (UnicodeDecodeError, OSError):
            continue
        low = text.lower()
        here = [(f, p) for f, p, keys in pats if any(k in low for k in keys)]
        if not here:
            continue
        for n, line in enumerate(text.splitlines(), 1):
            for folder, p in here:
                m = p.search(line)
                if m:
                    print(f"{r}:{n}: names extensions/{folder} ({m.group(0)!r}): {line.strip()[:120]}")
                    hits += 1
    if hits:
        print(f"{hits} line(s) of core code name an extension: say it generically, use the tests' fictional "
              "extension (Sample Notes, apps/auth/server/testdata/sample-notes), or discover it from extensions/*/ "
              "(tools/agent/design/extensions.md)")
        return 1
    print("the core's code names no extension")
    return 0


if __name__ == "__main__":
    sys.exit(main())
