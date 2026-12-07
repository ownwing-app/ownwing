"""The listen-check nobody can do by ear: Whisper on the FINAL mix (voice + ducked music), line by line.
Run: cp assets/js/plan.js vo/plan-check.js && VO_LANG=en vo/run-gpu.sh mix_wer.py vo/mix-check.wav vo/plan-check.js
(a 16 kHz mono export of the delivered film's audio; the container only mounts vo/)
Cuts each placed line out of the mix (assets/js/plan.js times, ±0.15 s), transcribes it, and prints the WER per
line and for the whole script (vocommon.wer after norm_words, numbers.json applied)."""
import json, re, sys
import numpy as np, soundfile as sf
from asr import transcribe
from vocommon import HERE, script, wer

y, sr = sf.read(sys.argv[1]); y = y if y.ndim == 1 else y.mean(1)
assert sr == 16000, "export the mix at 16 kHz mono"
plan = json.loads(re.search(r"window\.PLAN = (\{.*\});", open(sys.argv[2]).read()).group(1))
lines, refs, hyps, out = script(), [], [], {}
for lid, v in plan["vo"].items():
    a, b = max(0, int((v["at"] - 0.15) * sr)), int((v["end"] + 0.15) * sr)
    hyp = transcribe(y[a:b]); ref = lines[lid]["text"]
    out[lid] = {"wer": round(wer(ref, hyp), 3), "asr": hyp}
    refs.append(ref); hyps.append(hyp)
    print(f"{lid} WER {out[lid]['wer']:.3f}  {hyp}", flush=True)
total = wer(" ".join(refs), " ".join(hyps))
out["_total"] = round(total, 4)
json.dump(out, open(HERE / "mix-wer.json", "w"), ensure_ascii=False, indent=1)
print(f"TOTAL WER {total:.4f}")
