#!/usr/bin/env python3
"""The agent docs are fresh: what they name exists.

    python3 tools/scripts/agent/docs-paths.py   # agent/, AGENTS.md, apps/*/AGENTS.md, extensions/*/AGENTS.md,
                                          # extensions/*/.agents/**/*.md, README.md, CONTRIBUTING.md, docs/,
                                          # .claude/skills/ownwing*/SKILL.md
1. Paths: every repo path named in backticks exists. Checked from the repo root, then from the doc's
   app or extension folder (apps/<app>/AGENTS.md names `server/src/...`; tools/agent/trees/<name>.md and
   tools/agent/memory/<name>.md the same for apps/<name> or extensions/<name>). Globs, placeholders
   (<app>, …) and URLs are skipped, and so is a line that says "(planned)" (a design naming what
   isn't built yet).
2. Skills: each ownwing* skill's frontmatter parses, with its folder's name and a description.
3. Check areas: every area a doc passes to tools/scripts/agent/checks.sh is one `checks.sh --list`
   prints, a bracketed list of them is complete, tools/agent/runbooks/checks.md covers each, and
   AGENTS.md says `checks.sh --list`.
4. Skill names: every `ownwing-*` named in backticks (and any ownwing-* in the router skill) is a
   folder in .claude/skills/.
5. Retired names: no doc but history (decisions/, tools/agent/design/names.md and an extension's
   .agents/design/names.md, which map them) names an old product (Luma, Arca, Home ID,
   HomeLab, NeverRent, OwnWing ID), in a heading or the text. Only a warning while STRICT_NAMES is False.
6. Guides: every app and extension has a guide with "## Common changes", and a CLAUDE.md that
   imports its AGENTS.md.
7. An extension's own agent material (extensions/<folder>/.agents/, ADR 0009): each skill's folder
   starts with its id (or folder name) and a dash, never "ownwing", and its frontmatter parses with
   that name and a description; an extension with an iPhone module ("ios" in its manifest) has
   .agents/parity.md (a warning while STRICT_CORE is False); a .agents/dev.json has its shape
   ({"simTunnels": [ports], "simEnv": [OWNWING_DEV_* names]}).
8. The core names no extension: committed core docs and skills (AGENTS.md, agent/ but decisions/
   and the generated tools/agent/extensions.md, .claude/skills/ownwing*/, docs/, CONTRIBUTING.md,
   README.md) don't name an extension's id or name from extensions/*/ownwing-extension.json. Pomodoro
   (extensions/pomodoro) ships with the core as the example and the generator's template and may be named; so may
   anything between the lines `<!-- example -->` and `<!-- /example -->` (an example, not a
   dependency). A warning, with a count per file, while STRICT_CORE is False.
Prints each finding with the doc and line; exit 1 on any of 1-4, 6, 7 (and 5 when strict, 7's
parity and 8 when STRICT_CORE).
"""
import glob, json, os, re, subprocess, sys

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
ROOTS = ("apps/", "extensions/", "clients/", "packages/", "tools/", "docs/", ".claude/", ".github/")
docs = glob.glob(os.path.join(REPO, "tools", "agent", "**", "*.md"), recursive=True)
docs += [os.path.join(REPO, "AGENTS.md")] + glob.glob(os.path.join(REPO, "apps", "*", "AGENTS.md"))
docs += glob.glob(os.path.join(REPO, "extensions", "*", "AGENTS.md"))
# each extension's own agent material: its skills, parity table, design, decisions, memory
docs += glob.glob(os.path.join(REPO, "extensions", "*", ".agents", "**", "*.md"), recursive=True)
docs += [os.path.join(REPO, f) for f in ("README.md", "CONTRIBUTING.md")] + glob.glob(os.path.join(REPO, "docs", "*.md"))
# OwnWing's own skills (the vendored ones in .claude/skills/ name paths of other projects)
docs += glob.glob(os.path.join(REPO, ".claude", "skills", "ownwing*", "SKILL.md"))
docs += glob.glob(os.path.join(REPO, ".claude", "skills", "ownwing*", "references", "*.md"))
tick = re.compile(r"`([^`\s]+)`")
RUNTIME = ("secrets/", "prefs/", "data/", "build/", ".data/", "backups/")


def bases_for(rel_doc):
    """Where a relative path in this doc may start: the repo, and for an app's docs its folders."""
    app = None
    m = re.match(r"(?:apps|extensions)/([\w-]+)/", rel_doc) or re.match(r"tools/agent/(?:trees|memory)/([\w-]+)", rel_doc)
    for top in ("apps", "extensions"):
        if m and app is None and os.path.isdir(os.path.join(REPO, top, m.group(1))):
            app = os.path.join(REPO, top, m.group(1))
    out = [REPO]
    if app:
        out += [app] + [os.path.join(app, d) for d in ("web/src", "server/src", "src", "server")]
    return out


def frontmatter(path):
    """A SKILL.md's frontmatter as a dict, None when it has none or it isn't YAML, or False with no PyYAML."""
    text = open(path, encoding="utf-8").read()
    m = re.match(r"^---\n(.*?)\n---\n", text, re.S)
    try:
        import yaml
    except ImportError:
        return False
    try:
        meta = yaml.safe_load(m.group(1)) if m else None
    except Exception as e:
        print(f"{os.path.relpath(path, REPO)}: frontmatter isn't valid YAML ({str(e).splitlines()[0]})")
        return None
    return meta if isinstance(meta, dict) else None


missing = 0
for doc in sorted(docs):
    rel_doc = os.path.relpath(doc, REPO)
    bases = bases_for(rel_doc)
    for n, line in enumerate(open(doc, encoding="utf-8"), 1):
        if "(planned)" in line:
            continue
        for p in tick.findall(line):
            p = p.rstrip(".,;:)").split("#")[0].split(":")[0]
            if any(c in p for c in "<>*{}…$=?|") or "..." in p or "://" in p or "/" not in p:
                continue
            if p.startswith(("/", "./", "../")) or p.startswith(RUNTIME) or "/build/" in p:
                continue
            first = p.split("/")[0] + "/"
            # the root .agents/ holds only skills/ (the link other agents read); any other .agents/…
            # is an extension's own folder, named without its extensions/<id>/
            if first == ".agents/" and not p.startswith(".agents/skills"):
                continue
            # only paths whose first folder exists somewhere we look (skips owner/repo, a.b/c, …)
            if not any(os.path.isdir(os.path.join(b, first)) for b in bases):
                continue
            if any(os.path.exists(os.path.join(b, p)) for b in bases):
                continue
            # a file the repo ignores on purpose (Config.xcconfig, local/…) is named, never committed
            if subprocess.run(["git", "-C", REPO, "check-ignore", "-q", p]).returncode == 0:
                continue
            print(f"{rel_doc}:{n}: {p}")
            missing += 1
print(f"{missing} missing" if missing else "every named path exists")

# every skill's frontmatter must parse as YAML with its folder's name and a description of at most
# 1024 characters, or the agent never loads it (a bare ": " in a description breaks it)
bad = 0
skills = os.path.join(REPO, ".claude", "skills")
for name in sorted(os.listdir(skills)) if os.path.isdir(skills) else []:
    path = os.path.join(skills, name, "SKILL.md")
    if not name.startswith("ownwing") or not os.path.isfile(path):
        continue
    text = open(path, encoding="utf-8").read()
    m = re.match(r"^---\n(.*?)\n---\n", text, re.S)
    try:
        import yaml
        meta = yaml.safe_load(m.group(1)) if m else None
    except ImportError:
        break  # no PyYAML here: skip this part
    except Exception as e:
        meta = None
        print(f".claude/skills/{name}/SKILL.md: frontmatter isn't valid YAML ({str(e).splitlines()[0]})")
    if meta is None or meta.get("name") != name or not meta.get("description") or len(meta["description"]) > 1024:
        if meta is not None:
            print(f".claude/skills/{name}/SKILL.md: needs name: {name} and a description of 1–1024 characters")
        bad += 1
if bad:
    print(f"{bad} skill(s) won't load")


def rel(doc):
    return os.path.relpath(doc, REPO)


def code_parts(doc):
    """(line number, text) for each piece of code in a doc: fenced lines and `spans`."""
    fence = False
    for n, line in enumerate(open(doc, encoding="utf-8"), 1):
        if line.lstrip().startswith(("```", "~~~")):
            fence = not fence
        elif fence:
            yield n, line
        else:
            for span in re.findall(r"`([^`]+)`", line):
                yield n, span


# 3. check areas: the one list is checks.sh's own (--list); docs name areas, never a copy that drifts
area_bad = 0
checks_sh = os.path.join(REPO, "tools", "scripts", "agent", "checks.sh")
out = subprocess.run(["bash", checks_sh, "--list"], capture_output=True, text=True).stdout
AREAS = [l.split()[0] for l in out.splitlines() if l.strip()]
m = re.search(r"^ALL=\((.*)\)", open(checks_sh, encoding="utf-8").read(), re.M)
# ALL is the core areas; checks.sh adds the extensions' it discovers after them (ALL+=…), --list prints them last too
static = [w for w in m.group(1).split() if not w.startswith('"$')] if m else []
if not AREAS or not m or AREAS[:len(static)] != static:
    print("tools/scripts/agent/checks.sh: --list must print one line per area in ALL, in the same order")
    area_bad += 1
for doc in sorted(docs):
    for n, code in code_parts(doc):
        for rest in re.findall(r"checks\.sh([^#;&)`,]*)", code):
            rest = rest.strip()
            words = [w for t in rest.split() for w in t.strip("[]").split("|") if w]
            words = [w for w in words if not w.startswith("-") and not any(c in w for c in "<>…")]
            for w in words:
                if w not in AREAS:
                    print(f"{rel(doc)}:{n}: checks.sh has no area '{w}' (`tools/scripts/agent/checks.sh --list`)")
                    area_bad += 1
            if rest.startswith("[") and rest.endswith("]") and not any(c in rest for c in "<>…") \
                    and set(words) <= set(AREAS) and set(words) != set(AREAS):
                gone = " ".join(a for a in AREAS if a not in words)
                print(f"{rel(doc)}:{n}: a copied list of check areas lacks {gone}; "
                      "point at `tools/scripts/agent/checks.sh --list` instead")
                area_bad += 1
if "checks.sh --list" not in open(os.path.join(REPO, "AGENTS.md"), encoding="utf-8").read():
    print("AGENTS.md: must say how to list the check areas (`tools/scripts/agent/checks.sh --list`)")
    area_bad += 1
runbook = open(os.path.join(REPO, "tools", "agent", "runbooks", "checks.md"), encoding="utf-8").read()
# an extension's own areas (its .agents/checks.sh, or its package.json; one made by `ext new` too) are
# covered by the `<extension folder>` row: what each runs is the extension's, in its --list line
ext_out = subprocess.run(["bash", checks_sh, "--extensions"], capture_output=True, text=True).stdout
EXT_AREAS = {l.split()[0] for l in ext_out.splitlines() if l.strip()}
for a in AREAS:
    covered = "`<extension folder>`" in runbook and a in EXT_AREAS
    if f"`{a}`" not in runbook and not covered:
        print(f"tools/agent/runbooks/checks.md: its table doesn't say what the `{a}` check runs")
        area_bad += 1

# 4. skill names: a doc that sends an agent to a skill that doesn't exist wastes its turn
NOT_SKILLS = {"ownwing-sdk",  # the Rust SDK crate (packages/sdk/rust)
              "ownwing-drive",  # OwnWing Drive's sign-in client (apps/auth, decision 0022)
              "ownwing-simulator-screens"}  # the iOS workflow's screenshot artifact; a memory (tools/agent/memory/<name>.md) is not a skill either
skill_bad = 0
in_ticks = re.compile(r"`(ownwing-[a-z]+(?:-[a-z]+)*)`")
bare = re.compile(r"(?<![\w/.`=-])(ownwing-[a-z]+(?:-[a-z]+)*)(?![\w-]|\.\w)")
for doc in sorted(docs):
    own = rel(doc) == ".claude/skills/ownwing/SKILL.md"  # the router: its names, bare or not
    for n, line in enumerate(open(doc, encoding="utf-8"), 1):
        for name in sorted(set(in_ticks.findall(line)) | (set(bare.findall(line)) if own else set())):
            if name not in NOT_SKILLS and not os.path.isfile(os.path.join(skills, name, "SKILL.md")) \
                    and not os.path.isfile(os.path.join(REPO, "tools", "agent", "memory", name + ".md")):
                print(f"{rel(doc)}:{n}: no skill named {name} in .claude/skills/")
                skill_bad += 1
if area_bad or skill_bad:
    print(f"{area_bad} check-area and {skill_bad} skill-name problem(s)")

# 5. retired product names, anywhere in a doc but history (tools/agent/design/names.md maps them)
STRICT_NAMES = True
OLD = re.compile(r"\b(Luma|Arca|HomeLab|Homelab|NeverRent|Home ID|OwnWing ID|luma|homelab|neverrent)\b")
# the Store is Community apps since 2026-12-07: in this repository's own docs (an extension added from elsewhere,
# git-ignored here, keeps its own words in its own repository)
STORE = re.compile(r"\b(OwnWing Store|[Tt]he Store|(?<!App )(?<!Play )Store (?:listings?|apps?))\b")
ours = set(subprocess.run(["git", "-C", REPO, "ls-files", "-co", "--exclude-standard"], capture_output=True, text=True).stdout.split())
titled = 0
for doc in sorted(docs):
    r = rel(doc)
    if "/decisions/" in r or r.startswith("tools/agent/decisions/") or r.endswith("design/names.md"):
        continue
    for n, line in enumerate(open(doc, encoding="utf-8"), 1):
        hit = OLD.search(line) or (STORE.search(line) if r in ours else None)
        if hit:
            print(f"{'' if STRICT_NAMES else 'warning: '}{r}:{n}: the retired name {hit.group(1)} "
                  f"(tools/agent/design/names.md has its new one): {line.strip()[:100]}")
            titled += 1
if titled:
    print(f"{titled} line(s) with a retired name" + ("" if STRICT_NAMES else " (a warning: STRICT_NAMES is False)"))

# 6. every app and extension has a guide that starts from Common changes, so the docs grow with the
#    code: core apps in tools/agent/trees/<app>.md, an extension in its own AGENTS.md (`./ownwing ext new`
#    writes one) or a tree; an AGENTS.md has a CLAUDE.md beside it that imports it
guides = 0
units = [(f"apps/{a}", [f"tools/agent/trees/{a}.md", f"apps/{a}/AGENTS.md"]) for a in sorted(os.listdir(os.path.join(REPO, "apps")))
         if os.path.isdir(os.path.join(REPO, "apps", a, "server")) or os.path.isdir(os.path.join(REPO, "apps", a, "src"))]
units += [(f"extensions/{e}", [f"extensions/{e}/AGENTS.md", f"tools/agent/trees/{e}.md"]) for e in sorted(os.listdir(os.path.join(REPO, "extensions")))
          if os.path.isfile(os.path.join(REPO, "extensions", e, "ownwing-extension.json"))]
for unit, places in units:
    if not any(os.path.isfile(os.path.join(REPO, f)) and "## Common changes" in open(os.path.join(REPO, f), encoding="utf-8").read() for f in places):
        print(f"{unit}: no guide with a '## Common changes' table ({' or '.join(places)})")
        guides += 1
    a = os.path.join(REPO, unit, "AGENTS.md")
    c = os.path.join(REPO, unit, "CLAUDE.md")
    if os.path.isfile(a) and not (os.path.isfile(c) and "@AGENTS.md" in open(c, encoding="utf-8").read()):
        print(f"{unit}/CLAUDE.md: missing or not importing @AGENTS.md (Claude Code reads CLAUDE.md)")
        guides += 1

# 7. an extension's own agent material (ADR 0009): tools/scripts/agent/sync-agents.sh links each skill
#    into .claude/skills/ by its folder's name, so the name must be the extension's own
STRICT_CORE = True  # the core names no extension; each iPhone module has its .agents/parity.md
ext_bad = ext_warn = 0
manifests = []
for mf in sorted(glob.glob(os.path.join(REPO, "extensions", "*", "ownwing-extension.json"))):
    try:
        manifests.append((os.path.dirname(mf), json.load(open(mf, encoding="utf-8"))))
    except (OSError, ValueError):
        pass
for folder, mf in manifests:
    f = os.path.basename(folder)
    ext_id = mf.get("id") or f
    for skill_md in sorted(glob.glob(os.path.join(folder, ".agents", "skills", "*", "SKILL.md"))):
        name = os.path.basename(os.path.dirname(skill_md))
        where = os.path.relpath(skill_md, REPO)
        if not name.startswith((ext_id + "-", f + "-")) or name.startswith("ownwing"):
            print(f"{where}: its folder must be named {ext_id}-<topic> (the extension's id first)")
            ext_bad += 1
        meta = frontmatter(skill_md)
        if meta is False:
            continue
        if not meta or meta.get("name") != name or not meta.get("description") or len(str(meta["description"])) > 1024:
            print(f"{where}: needs frontmatter with name: {name} and a description of 1–1024 characters")
            ext_bad += 1
    if mf.get("ios") and not os.path.isfile(os.path.join(folder, ".agents", "parity.md")):
        print(f"{'' if STRICT_CORE else 'warning: '}{os.path.relpath(folder, REPO)}: has an iPhone module but no "
              ".agents/parity.md (its web ↔ iPhone table)")
        ext_warn += 1
    # its iPhone dev servers (tools/scripts/agent/mac.sh sim): {"simTunnels": [ports], "simEnv": [OWNWING_DEV_*]}
    dev = os.path.join(folder, ".agents", "dev.json")
    if os.path.isfile(dev):
        try:
            d = json.load(open(dev, encoding="utf-8"))
        except ValueError:
            d = None
        t = d.get("simTunnels", []) if isinstance(d, dict) else None
        e = d.get("simEnv", []) if isinstance(d, dict) else None
        if not (isinstance(d, dict) and set(d) <= {"simTunnels", "simEnv"}
                and isinstance(t, list) and all(type(p) is int and 1024 <= p <= 65535 for p in t)
                and isinstance(e, list) and all(isinstance(v, str) and re.fullmatch(r"OWNWING_DEV_[A-Z0-9_]+", v) for v in e)):
            print(f"{os.path.relpath(dev, REPO)}: must be {{\"simTunnels\": [ports 1024-65535], "
                  "\"simEnv\": [OWNWING_DEV_* names]}} (tools/agent/design/extensions.md)")
            ext_bad += 1
if ext_bad:
    print(f"{ext_bad} problem(s) in extensions' .agents/")

# 8. the core names no extension: an extension grows on its own, carrying its docs; the core's
#    docs and skills stay generic. Pomodoro (extensions/pomodoro) is the example and the generator's template
#    and ships with the core; a block between <!-- example --> and <!-- /example --> is an example
names = set()
for folder, mf in manifests:
    if os.path.basename(folder) == "pomodoro":
        continue
    # its name as people see it, and its id where it is clearly the id (a path, a code span): the plain
    # word (an extension "Recipes" and "a list of recipes") isn't the extension
    if mf.get("name"):
        names.add(re.escape(mf["name"]))
    if mf.get("id"):
        i = re.escape(mf["id"])
        names |= {r"extensions/" + i, r"`" + i + r"[`/:.\-]"}
    names.add(r"extensions/" + re.escape(os.path.basename(folder)))
core_hits = {}
if names:
    pat = re.compile(r"(?<![\w])(" + "|".join(sorted(names, key=len, reverse=True)) + r")(?![\w])")
    listed = subprocess.run(["git", "-C", REPO, "ls-files", "-co", "--exclude-standard", "--", "AGENTS.md", "tools/agent",
                             ".claude/skills", ":(glob)docs/*.md", "CONTRIBUTING.md", "README.md"], capture_output=True, text=True).stdout
    for r in sorted(set(listed.splitlines())):
        if r.startswith(("tools/agent/decisions/", "tools/agent/extensions.md")):
            continue
        if r.startswith(".claude/skills/") and not r.startswith(".claude/skills/ownwing"):
            continue
        path = os.path.join(REPO, r)
        if not os.path.isfile(path) or os.path.islink(path):
            continue
        try:
            lines = open(path, encoding="utf-8").read().splitlines()
        except (UnicodeDecodeError, OSError):
            continue
        example = False
        for n, line in enumerate(lines, 1):
            mark = line.strip()
            if mark == "<!-- example -->":
                example = True
            elif mark == "<!-- /example -->":
                example = False
            elif not example and pat.search(line):
                core_hits.setdefault(r, []).append(n)
for r, ns in core_hits.items():
    print(f"{'' if STRICT_CORE else 'warning: '}{r}: names an extension on {len(ns)} line(s), "
          f"first {r}:{ns[0]} (move it to the extension's own docs, or mark an example)")
core_named = sum(len(ns) for ns in core_hits.values())
if core_named:
    print(f"{core_named} line(s) in {len(core_hits)} core file(s) name an extension"
          + ("" if STRICT_CORE else " (a warning: STRICT_CORE is False)"))

sys.exit(1 if missing or bad or area_bad or skill_bad or guides or ext_bad or (STRICT_NAMES and titled)
         or (STRICT_CORE and (core_named or ext_warn)) else 0)
