"""Context-primed takes: render the PREVIOUS line and the target line in one breath (a line "<id>c" in script.json whose
text is both sentences), then cut each take at the target's first word so the target inherits a natural run-in.
Short closing lines and brand names come out more native this way than alone.
Run: vo/run-gpu.sh build.py <voice> 1,2,3,4 <id>c   then   vo/run-gpu.sh cut_ctx.py <voice> <id> <first word>
Writes vo/takes/<voice>/<id>-s<100+seed>.wav + .json (the tail from 60 ms before the first word), ready for
score.py / langprob.py / choose.py alongside the isolated takes."""
import json, pathlib, re, sys
import soundfile as sf, librosa
import asr
from vocommon import HERE, script

voice, lid, first = sys.argv[1], sys.argv[2], sys.argv[3].lower()
T = HERE / "takes" / voice; text = script()[lid]["text"]
for f in sorted(T.glob(f"{lid}c-s*.wav")):
    seed = int(f.stem.split("-s")[1]); y, sr = sf.read(f, dtype="float32")
    w = asr.words(librosa.load(str(f), sr=16000, mono=True)[0])
    hit = [a for t, a, b in w if re.sub(r"[^\w]", "", t.lower()) == re.sub(r"[^\w]", "", first)]
    if not hit: print("no", first, "in", f.name, "|", " ".join(t for t, _, _ in w), file=sys.stderr); continue
    a = max(0.0, hit[-1] - 0.06); tail = y[int(a * sr):]
    dst = T / f"{lid}-s{100 + seed}.wav"; sf.write(dst, tail, sr)
    json.dump({"line": lid, "seed": 100 + seed, "voice": voice, "text": text, "dur": round(len(tail) / sr, 2), "cut_from": f.name, "cut_at": round(a, 3)},
              open(dst.with_suffix(".json"), "w"), ensure_ascii=False, indent=1)
    print("cut", f.name, "at", round(a, 3), "→", dst.name, file=sys.stderr, flush=True)
