#!/bin/bash
# Attaches every extension's own agent material to this checkout (ADR 0009,
# tools/agent/design/extensions.md § An extension's agent material). An extension carries it in
# extensions/<folder>/.agents/ (skills/<id>-<topic>/, parity.md, i18n.json, checks.sh, design/, …);
# the core names none of it. This script writes, all git-ignored, so committed core files stay generic:
#   .claude/skills/<name>        a relative symlink to ../../extensions/<folder>/.agents/skills/<name>,
#                                one per extension skill (Claude Code loads skills from .claude/skills
#                                and follows a symlinked folder); a link whose skill is gone is removed
#   .claude/skills/.gitignore    those links, so git never sees them (itself ignored by the root .gitignore)
#   tools/agent/extensions.md          the index: per extension its name, guide, skills, parity table,
#                                design and decisions, translations and check areas
# A skill's folder must start with its extension's id (or folder name) and a dash, must not start
# with "ownwing" (the core's skills) and must not clash with a core skill or another extension's:
# such a skill is refused (not linked) and the script exits 1.
# Runs at every Claude Code session start (.claude/settings.json, SessionStart), from
# tools/scripts/agent/setup-hooks.sh, after `./ownwing ext new|add|remove`, in tools/scripts/agent/checks.sh and
# the pre-commit hook. Writes only inside this checkout, and only what changed.
#   tools/scripts/agent/sync-agents.sh [--check] [--quiet]   # --check: exit 1 if anything is stale, change nothing
set -euo pipefail
cd "$(dirname "$0")/../../.."
python3 - "$@" <<'PY'
import glob, json, os, subprocess, sys

args = sys.argv[1:]
check, quiet = "--check" in args, "--quiet" in args
for a in args:
    if a not in ("--check", "--quiet"):
        sys.exit(f"sync-agents.sh: unknown option {a} (--check, --quiet)")
REPO = os.getcwd()
SKILLS = os.path.join(".claude", "skills")
INDEX = os.path.join("tools", "agent", "extensions.md")
IGNORE = os.path.join(SKILLS, ".gitignore")
problems, stale = [], []


def inside(path):
    real = os.path.realpath(path)
    return real == REPO or real.startswith(REPO + os.sep)


for d in (SKILLS, os.path.join("tools", "agent")):
    if os.path.exists(d) and not inside(d):
        sys.exit(f"sync-agents.sh: {d} resolves outside this checkout; nothing written")


def tracked(path):
    return subprocess.run(["git", "ls-files", "--error-unmatch", path], capture_output=True).returncode == 0


# ── the extensions, from their manifests
exts = []
for manifest in sorted(glob.glob("extensions/*/ownwing-extension.json")):
    folder = os.path.dirname(manifest)
    try:
        m = json.load(open(manifest, encoding="utf-8"))
    except (OSError, ValueError) as e:
        problems.append(f"{manifest}: not readable JSON ({e})")
        continue
    ag = os.path.join(folder, ".agents")
    x = {"folder": folder, "id": m.get("id") or os.path.basename(folder), "name": m.get("name") or m.get("id"),
         "ios": bool(m.get("ios")), "skills": [], "areas": None, "i18n": []}
    for skill_md in sorted(glob.glob(os.path.join(ag, "skills", "*", "SKILL.md"))):
        x["skills"].append(os.path.basename(os.path.dirname(skill_md)))
    i18n = os.path.join(ag, "i18n.json")
    if os.path.isfile(i18n):
        try:
            x["i18n"] = [a.get("id", "?") for a in json.load(open(i18n, encoding="utf-8")).get("apps", [])]
        except (OSError, ValueError, AttributeError):
            problems.append(f"{i18n}: not {{\"apps\": [...]}} JSON")
    checks = os.path.join(ag, "checks.sh")
    if os.path.isfile(checks):
        # only a committed script is run here (this runs at every session start): one an `ext add`
        # cloned in is listed, not executed
        if os.access(checks, os.X_OK) and tracked(checks):
            try:
                r = subprocess.run([os.path.abspath(checks), "--list"], capture_output=True, text=True, timeout=20)
                x["areas"] = [l.split(None, 1) + [""] for l in r.stdout.splitlines() if l.strip()] if r.returncode == 0 else "fails"
            except (OSError, subprocess.TimeoutExpired):
                x["areas"] = "fails"
        else:
            x["areas"] = "not run"
    exts.append(x)

# ── the skill links
core = set()
have = {}  # name -> link target, for the links this script manages (into extensions/)
for name in sorted(os.listdir(SKILLS)) if os.path.isdir(SKILLS) else []:
    p = os.path.join(SKILLS, name)
    if os.path.islink(p):
        t = os.readlink(p)
        if t.startswith("../../extensions/"):
            have[name] = t
            continue
    if os.path.isdir(p):
        core.add(name)
want = {}
for x in exts:
    prefixes = {x["id"] + "-", os.path.basename(x["folder"]) + "-"}
    for name in list(x["skills"]):
        src = os.path.join(x["folder"], ".agents", "skills", name)
        why = None
        if not any(name.startswith(p) for p in prefixes):
            why = f"its folder must start with {x['id']}-"
        elif name.startswith("ownwing"):
            why = "ownwing* names are the core's skills"
        elif name in core:
            why = f"a core skill .claude/skills/{name} has that name"
        elif name in want:
            why = f"{want[name]} has a skill with that name too"
        if why:
            problems.append(f"{src}: not linked, {why}")
            x["skills"].remove(name)
            continue
        want[name] = os.path.join("..", "..", src)

for name in sorted(set(want) | set(have)):
    if want.get(name) == have.get(name):
        continue
    stale.append(os.path.join(SKILLS, name))
    if check:
        continue
    link = os.path.join(SKILLS, name)
    if name in have:
        os.remove(link)
    if name in want:
        os.makedirs(SKILLS, exist_ok=True)
        os.symlink(want[name], link)

ignore = ("# Generated by tools/scripts/agent/sync-agents.sh: the links to extensions' skills, never committed.\n"
          + "".join(f"/{n}\n" for n in sorted(want)))

# ── the index
def tick(s):
    return f"`{s}`"


out = ["# Extensions in this checkout", "",
       "Generated by `tools/scripts/agent/sync-agents.sh` from each `extensions/<folder>/` (its manifest and its",
       "`.agents/`) at every session start; git-ignored. Don't edit: change the extension's own files.",
       "Each extension's skills are linked into `.claude/skills/`, so they load like the core's.",
       "The layout an extension follows: `tools/agent/design/extensions.md` § An extension's agent material.", ""]
if not exts:
    out += ["No extensions here.", ""]
for x in exts:
    f, ag = x["folder"], os.path.join(x["folder"], ".agents")
    rows = [("Folder", tick(f + "/"))]
    guide = os.path.join(f, "AGENTS.md")
    rows.append(("Guide", tick(guide) if os.path.isfile(guide) else "none (add `AGENTS.md` with `## Common changes`)"))
    rows.append(("Skills", ", ".join(f"`{s}`" for s in x["skills"]) or "none"))
    parity = os.path.join(ag, "parity.md")
    rows.append(("Web ↔ iPhone", tick(parity) if os.path.isfile(parity)
                 else ("none yet (it has an iPhone module: add `.agents/parity.md`)" if x["ios"] else "none")))
    own = [tick(os.path.join(ag, d) + "/") for d in ("design", "decisions", "memory") if os.path.isdir(os.path.join(ag, d))]
    if own:
        rows.append(("Design, decisions, memory", ", ".join(own)))
    if x["i18n"]:
        rows.append(("Translations", tick(os.path.join(ag, "i18n.json")) + ": " + ", ".join(tick(i) for i in x["i18n"])))
    if os.path.isfile(os.path.join(ag, "glossary.tsv")):
        rows.append(("Kept terms", tick(os.path.join(ag, "glossary.tsv"))))
    if isinstance(x["areas"], list):
        rows.append(("Check areas", "; ".join(f"`{a[0]}` {a[1].strip()}".strip() for a in x["areas"]) or "none listed"))
    elif x["areas"]:
        rows.append(("Check areas", f"{tick(os.path.join(ag, 'checks.sh'))} (`--list` {'failed' if x['areas'] == 'fails' else 'not run: not committed or not executable'})"))
    elif os.path.isfile(os.path.join(f, "package.json")):
        rows.append(("Check areas", f"the folder's name, `{os.path.basename(f)}` (npm ci, tests, build)"))
    if x["ios"]:
        rows.append(("iPhone module", tick(os.path.join(f, "ios") + "/")))
    out += [f"## {x['name']} (`{x['id']}`)", "", "| | |", "|---|---|"] + [f"| {k} | {v} |" for k, v in rows] + [""]
index = "\n".join(out).rstrip("\n") + "\n"

for path, text in ((IGNORE, ignore), (INDEX, index)):
    old = open(path, encoding="utf-8").read() if os.path.exists(path) else None
    if old != text:
        stale.append(path)
        if not check:
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "w", encoding="utf-8") as fh:
                fh.write(text)

for p in problems:
    print(f"sync-agents: {p}", file=sys.stderr)
if check and stale:
    print("stale: " + ", ".join(stale) + " (run tools/scripts/agent/sync-agents.sh)", file=sys.stderr)
    sys.exit(1)
if not quiet and not check:
    print("agents: " + (", ".join(f"{x['id']} ({len(x['skills'])} skill{'s' if len(x['skills']) != 1 else ''})" for x in exts) or "no extensions")
          + f"; {INDEX}" + (f"; changed {len(stale)}" if stale else ""))
sys.exit(1 if problems else 0)
PY
