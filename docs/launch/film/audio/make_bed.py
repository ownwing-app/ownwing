#!/usr/bin/env python3
"""Writes audio/bed.json for product-motion's music_bed.py from the placed narration (assets/js/plan.js):
"Inspired" from its bar 0 on the film's beat 0, then the track's own ending (its last bars and final hit) joined on a
bar line so the hit lands 5.5 s before the end, on the logo's wing beat (the last « OwnWing »). Nothing is stretched (120.0 BPM both)."""
import json, os, re
here = os.path.dirname(os.path.abspath(__file__))
plan = json.loads(re.search(r"window\.PLAN = (\{.*\});", open(os.path.join(here, "..", "assets", "js", "plan.js")).read()).group(1))
total, phase, beat = plan["total"], plan["beat"]["phase"], 60 / plan["beat"]["bpm"]
SRC, B0, HIT = "audio/music/sources/Inspired.mp3", 0.012, 271.02     # beatgrid.py analyse: beat 0, the final hit
end_from = B0 + 2 * round((HIT - 8 - B0) / 2)                         # a source bar line ≈ 8 s before the hit
want = total - 5.5 - (HIT - end_from)                                 # film time the ending segment should start
k = round((want - phase) / (4 * beat))                                # snapped to a film bar line
at = phase + k * 4 * beat
cfg = {"out": "audio/music/bed.wav", "sr": 48000, "total": total, "grid": {"bpm": 120, "phase": phase},
       "cues": [{"label": "main", "src": SRC, "src_beat0": B0, "from_bar": 0, "to_bar": k, "at_beat": 0, "pre": 0.0,
                 "shelf": {"f0": 8000, "db": -3}, "fade": 0.01},
                {"label": "final hit", "src": SRC, "src_from": end_from, "src_to": "end", "at": at, "fade": 0.004}]}
json.dump(cfg, open(os.path.join(here, "bed.json"), "w"), indent=1)
print("bed.json: main bars 0–%d, ending from %.3f s at %.3f s, hit at %.2f of %.2f" % (k, end_from, at, at + HIT - end_from, total))
