"""After choose.py: among each line's takes that are as accurate (WER ≤ max(0.1, the pick's)) and nearly as confident
(Whisper confidence within 0.03 of the pick), keep the SHORTEST, for the fast trailer pace the owner asked for (v3).
Run: python3 vo/fast_pick.py   (rewrites vo/force.json from vo/scores.json and vo/choice.json)"""
import json, re, pathlib
here = pathlib.Path(__file__).resolve().parent
sc = json.load(open(here / "scores.json")); ch = json.load(open(here / "choice.json"))
by = {}
for r in sc:
    m = re.search(r"([a-z]\d\d)-s(\d+)\.wav", r["file"]); by.setdefault(m.group(1), []).append((int(m.group(2)), r))
script = {l["id"]: l["text"] for l in json.load(open(here / "script.json"))["lines"]}
force = {}
for lid, c in ch.items():
    rows = by[lid]; cur = next(r for s, r in rows if s == c["seed"])
    ok = [(s, r) for s, r in rows if r["wer"] <= max(0.1, cur["wer"] + 0.001) and r["conf"] >= cur["conf"] - 0.03
          and (not r["question"] or script[lid].rstrip().endswith("?") or "?" in script[lid])]
    force[lid] = min(ok, key=lambda x: x[1]["speech"])[0]
json.dump(force, open(here / "force.json", "w"), indent=1)
print(force)
