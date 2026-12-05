#!/usr/bin/env python3
"""Puts a keyed word on the music's beat: for each (line, word) below, delays that line (and so every later one) by the
least amount that lands the word's onset on the 120 BPM grid (beat 0 at 0.156 s), by writing vo/anchors.json for
mix_master.py. The wing beats on these words (E.wing), with the SFX hit, so the hit, the voice and the wing agree.
Run after the first `FAST=1 mix_master.py` and re-run mix_master.py after it (it repeats both passes itself)."""
import json, math, os, re, subprocess, sys
here = os.path.dirname(os.path.abspath(__file__)); root = os.path.join(here, "..")
PM = os.path.expanduser("~/.claude/skills/product-motion/scripts/audio/mix_master.py")
PY = [os.path.expanduser("~/projects/forage/.venv/bin/python"), "-I"]
KEYS = [("m03", "ownwing", 0), ("m21", "ownwing", 0)]   # (line, word, extra beats of lead); the hit of the music lands on odd seconds + 0.156
PHASE, BEAT = 0.156, 0.5
norm = lambda s: re.sub(r"[^\w'’-]", "", s.lower())
anch_path = os.path.join(root, "vo", "anchors.json")
anch = {}
json.dump(anch, open(anch_path, "w"))
for line, word, extra in KEYS:
    subprocess.run(PY + [PM, "audio/mix.json"], cwd=root, env={**os.environ, "FAST": "1"}, check=True, stdout=subprocess.DEVNULL)
    plan = json.loads(re.search(r"window\.PLAN = (\{.*\});", open(os.path.join(root, "assets/js/plan.js")).read()).group(1))
    ws = plan["vo"][line]["words"]
    tw = next(a for w, a, b in ws if norm(w) == word)
    target = PHASE + BEAT * (math.ceil((tw - PHASE) / BEAT - 1e-6) + extra)
    anch[line] = round(ws[0][1] + (target - tw), 3)
    json.dump(anch, open(anch_path, "w"), indent=1)
    print(f"{line} '{word}' {tw:.3f} → beat {target:.3f} (+{target - tw:.3f} s)")
subprocess.run(PY + [PM, "audio/mix.json"], cwd=root, env={**os.environ, "FAST": "1"}, check=True, stdout=subprocess.DEVNULL)
