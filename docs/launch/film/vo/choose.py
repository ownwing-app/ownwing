"""Choose one take per line from score.py + langprob.py (+ optional prosody.py for a mood). Host Python (stdlib).
Run: python3 vo/choose.py vo/scores.json vo/langprob.json [--prosody vo/prosody.json --mood-by-act] [--wps 3.1]
Writes vo/choice.json (the pick and why, per line) and vo/force.json ({id: seed}) for pick.py.

The rule, in order (the one that produced the « élan » narration):
  1. drop takes Whisper punctuated as a question when the line is a statement (rising intonation);
  2. drop takes whose transcript differs beyond homophones (WER > 0.1 after normalisation);
  3. score = confidence + 10·(p_lang − 0.998)            Whisper's confidence + the accent proxy
            + 0.006 if the last 0.6 s falls by more than 1 semitone   (a settled, declarative ending)
            − 0.01·|words per second − wps_target|       (the presenter's natural, unhurried pace; 3.1 for French)
  4. --mood-by-act (lines with "act" in script.json): add a prosody term so the problem act picks the calmer take
     (lower mean F0, narrower F0 range, lower RMS, slower) and the solution act the brighter one (the opposite),
     weighted small enough that rules 1–3 still dominate:  ±0.004·z(f0_st) ±0.004·z(f0_range) ±0.003·z(rms_db).
Keep the best. A human still listens: report the top two per line when the scores are within 0.005."""
import argparse, collections, json, pathlib, statistics, sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from vocommon import HERE, script, take_id

ap = argparse.ArgumentParser(); ap.add_argument("scores"); ap.add_argument("langprob"); ap.add_argument("--prosody"); ap.add_argument("--mood-by-act", action="store_true")
ap.add_argument("--wps", type=float, default=3.1); a = ap.parse_args()
rows = json.load(open(a.scores)); lp = json.load(open(a.langprob)); pros = json.load(open(a.prosody)) if a.prosody else {}
lines = script(); by = collections.defaultdict(list)
for r in rows:
    n = pathlib.Path(r["file"]).name; lid, seed = take_id(n); r["seed"] = seed; r["name"] = n
    r["p_lang"] = lp.get(n, {}).get("p_lang", lp.get(n, {}).get("p_fr", 0.0)); by[lid].append(r)
z = lambda v, xs: (v - statistics.mean(xs)) / (statistics.pstdev(xs) or 1.0)
force, why = {}, {}
for lid, rs in sorted(by.items()):
    if lid not in lines: continue
    q = lines[lid]["text"].rstrip().endswith("?")
    ok = [r for r in rs if (q or not r["question"]) and r["wer"] <= 0.1] or sorted(rs, key=lambda r: r["wer"])[:1]
    def score(r):
        s = r["conf"] + 10 * (r["p_lang"] - 0.998) + (0.006 if (r["end_rise"] is not None and r["end_rise"] < -1) else 0) - 0.01 * abs(r["wps"] - a.wps)
        if a.mood_by_act and pros and r["name"] in pros and lines[lid].get("act"):
            P = [pros[x["name"]] for x in ok if x["name"] in pros]; p = pros[r["name"]]; sign = -1 if lines[lid]["act"] == "problem" else 1
            s += sign * (0.004 * z(p["f0_st"], [x["f0_st"] for x in P]) + 0.004 * z(p["f0_range"], [x["f0_range"] for x in P]) + 0.003 * z(p["rms_db"], [x["rms_db"] for x in P]))
        return s
    ranked = sorted(ok, key=score, reverse=True); best = ranked[0]; force[lid] = best["seed"]
    why[lid] = {"seed": best["seed"], "score": round(score(best), 4), "conf": best["conf"], "p_lang": best["p_lang"], "end_rise": best["end_rise"], "wps": best["wps"],
                "asr": best["asr"], "kept": len(ok), "of": len(rs), "runner_up": [ranked[1]["seed"], round(score(ranked[1]), 4)] if len(ranked) > 1 else None,
                "dropped_question": [r["seed"] for r in rs if r["question"] and not q]}
    close = " (close: listen to both)" if why[lid]["runner_up"] and why[lid]["score"] - why[lid]["runner_up"][1] < 0.005 else ""
    print(lid, "seed", best["seed"], why[lid]["score"], "| kept", len(ok), "of", len(rs), close)
json.dump(force, open(HERE / "force.json", "w"), indent=1)
json.dump(why, open(HERE / "choice.json", "w"), ensure_ascii=False, indent=1)
