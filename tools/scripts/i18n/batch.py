#!/usr/bin/env python3
"""Batch files for translator subagents: several languages share one file, so a subagent's fixed
cost (~52k tokens before it reads a word) is paid once for 3 languages, not once each.

    python3 tools/scripts/i18n/batch.py OUT_DIR [--lines 600] [--group 3] [--app ID] lang [lang ...]   # the languages somebody asked for

Each group of GROUP languages gets files OUT_DIR/bNNN.tsv: one `# == code: Language ==` section of
`todo` guidance per language, then the union of the lines they lack (`id<TAB>English`), at most
LINES per file (a small tail joins the file before it). OUT_DIR/jobs.json lists batch -> languages.
A translator subagent follows tools/i18n/translator-prompt.md and writes OUT_DIR/out/done-<code>-<batch>.tsv;
then `tools/scripts/i18n/i18n apply <code> < that file` (Serbian: tools/scripts/i18n/sr_cyrillic.py first if it
came back in Latin letters).
"""
import argparse, json, os, subprocess, sys

REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", ".."))
ap = argparse.ArgumentParser()
ap.add_argument("out")
ap.add_argument("--lines", type=int, default=600)
ap.add_argument("--group", type=int, default=3)
ap.add_argument("--app", help="one app's strings only (tools/i18n/apps.json, an extension's .agents/i18n.json)")
ap.add_argument("langs", nargs="+")
a = ap.parse_intermixed_args()
locales = json.load(open(os.path.join(REPO, "tools", "i18n", "locales.json")))["locales"]
names = {l["code"]: l["english"] for l in locales}
langs = a.langs
todo = {}
for code in langs:
    t = subprocess.run([os.path.join(REPO, "tools/scripts/i18n/i18n"), "todo", code, "--limit", "1000000", *(["--app", a.app] if a.app else [])],
                       capture_output=True, text=True, cwd=REPO, check=True).stdout
    todo[code] = ([l for l in t.splitlines() if l.startswith("#")], [l for l in t.splitlines() if l and not l.startswith("#")])
codes = [c for c in langs if todo[c][1]]
os.makedirs(os.path.join(a.out, "out"), exist_ok=True)
jobs, n = [], 0
for gi in range(0, len(codes), a.group):
    g = codes[gi:gi + a.group]
    seen, lines = set(), []
    for c in g:
        for l in todo[c][1]:
            if l.split("\t")[0] not in seen:
                seen.add(l.split("\t")[0]); lines.append(l)
    cuts = list(range(0, len(lines), a.lines))
    if len(cuts) > 1 and len(lines) - cuts[-1] < a.lines // 3:
        cuts.pop()
    for k, start in enumerate(cuts):
        part = lines[start:cuts[k + 1] if k + 1 < len(cuts) else len(lines)]
        n += 1
        name = f"b{n:03d}"
        with open(os.path.join(a.out, name + ".tsv"), "w", encoding="utf-8") as f:
            for c in g:
                f.write(f"# == {c}: {names[c]} ==\n" + "".join(x + "\n" for x in todo[c][0]))
            f.write("".join(x + "\n" for x in part))
        jobs.append({"batch": name, "langs": g, "lines": len(part)})
json.dump(jobs, open(os.path.join(a.out, "jobs.json"), "w"), indent=1)
print(f"{len(jobs)} batches for {len(codes)} languages in {a.out}", file=sys.stderr)
