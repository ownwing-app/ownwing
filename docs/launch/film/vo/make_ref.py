"""Join takes of the cloned voice into a MOOD reference for build_mood.py: each take trimmed at −40 dB, 0.3 s of
silence between them, levels kept (the level is part of the delivery).
Pick the takes by measured prosody (prosody.py): calm = lowest mean F0, narrowest F0 range, lowest RMS, slowest words/s;
bright = widest F0 range, higher F0 and RMS, quicker words/s. 2–4 takes, 8–15 s in total.
Run: vo/run-gpu.sh make_ref.py <voice>-<mood> <take.wav> [...]   → vo/voices/<voice>-<mood>.wav + .json"""
import json, sys, pathlib
import numpy as np, soundfile as sf, librosa
from vocommon import HERE

name, takes = sys.argv[1], [pathlib.Path(p) for p in sys.argv[2:]]
parts, texts, sr0 = [], [], None
for t in takes:
    y, sr = sf.read(t, dtype="float32"); sr0 = sr0 or sr
    assert sr == sr0, "all takes must share one sample rate"
    if y.ndim > 1: y = y.mean(1)
    parts += [librosa.effects.trim(y, top_db=40)[0], np.zeros(int(0.3 * sr), np.float32)]
    texts.append(json.load(open(t.with_suffix(".json")))["text"])
y = np.concatenate([np.zeros(int(0.1 * sr0), np.float32)] + parts[:-1] + [np.zeros(int(0.1 * sr0), np.float32)])
dst = HERE / "voices" / f"{name}.wav"; sf.write(dst, y, sr0)
json.dump({"name": name, "sr": sr0, "dur": round(len(y) / sr0, 2), "takes": [t.name for t in takes], "text": " ".join(texts)},
          open(dst.with_suffix(".json"), "w"), ensure_ascii=False, indent=1)
print(dst.name, round(len(y) / sr0, 2), "s |", " ".join(texts))
