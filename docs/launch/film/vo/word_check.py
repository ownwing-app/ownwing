"""Measure ONE target word (a brand name, the closing « Forage ») in every candidate take, for the "quick and strong"
check. Run: vo/run-gpu.sh word_check.py <word> <takes dir> [scores.json] [langprob.json] > vo/word-check.json
Per take: the ASR spelling of the word, its voiced duration (energy within −28 dB of its peak), its level over the rest
of the line (dB), its two halves' level/pitch difference, and where its energy peaks (0 = start, 1 = end; French
stresses the final syllable, so ≥ 0.45 is wanted).
PASS = ASR reads exactly <word> (p_lang ≥ 0.998, WER ≤ 0.1, not a question) AND duration ≤ 0.55 s AND level ≥ +2 dB AND
peak ≥ 0.45. Among passing takes the choose.py score wins.
Lessons from « élan » (references/narration.md): the clone stressed « Fo- » in all 32 takes; splicing the word from
another line kept the previous word's consonant ([k] of « avec » → « Cforage »). So: prefer a whole take (the best
duration/level one), give the name its own sentence (« Forage. Votre collaborateur de recherche. »), and if it is still
weak, tell the user and offer a different voice for that one word instead of splicing."""
import json, pathlib, re, sys
import numpy as np, soundfile as sf, librosa
import asr

word = sys.argv[1].lower(); takes = pathlib.Path(sys.argv[2])
scores = {pathlib.Path(r["file"]).name: r for r in json.load(open(sys.argv[3]))} if len(sys.argv) > 3 else {}
lp = json.load(open(sys.argv[4])) if len(sys.argv) > 4 else {}
norm = lambda t: re.sub(r"[^\w]", "", t.lower())
db = lambda x: 20 * np.log10(np.sqrt(np.mean(np.square(x))) + 1e-9)
rows = []
for f in sorted(takes.glob("*.wav")):
    y, sr = sf.read(f, dtype="float32"); y = y.mean(1) if y.ndim > 1 else y
    ws = asr.words(librosa.load(str(f), sr=16000, mono=True)[0])
    hit = [(t, a, b) for t, a, b in ws if norm(t) == norm(word)]
    if not hit: rows.append({"take": f.name, "pass": False, "fail": "word not transcribed", "asr": " ".join(t for t, _, _ in ws)}); continue
    t, a, b = hit[0]; seg = y[int(a * sr):int(b * sr)]
    fr = librosa.feature.rms(y=seg, frame_length=512, hop_length=128)[0]
    on = np.where(20 * np.log10(fr + 1e-9) > 20 * np.log10(fr.max() + 1e-9) - 28)[0]
    a2 = a + on[0] * 128 / sr; b2 = a + (on[-1] + 4) * 128 / sr; seg = y[int(a2 * sr):int(b2 * sr)]
    rest = np.concatenate([y[:int(a * sr)], y[int(b * sr):]])
    rf = librosa.feature.rms(y=rest, frame_length=1024, hop_length=256)[0] if len(rest) > 2048 else np.array([1e-9])
    voiced = rf[20 * np.log10(rf + 1e-9) > 20 * np.log10(rf.max() + 1e-9) - 25]
    we = librosa.feature.rms(y=seg, frame_length=512, hop_length=128)[0]; peak = float(np.argmax(we) / max(1, len(we) - 1))
    h = len(seg) // 2
    r = {"take": f.name, "asr_word": t, "dur": round(b2 - a2, 3), "level_db": round(float(db(seg) - 20 * np.log10(np.sqrt(np.mean(voiced ** 2)) + 1e-9)), 2),
         "halves_db": round(float(db(seg[h:]) - db(seg[:h])), 2), "peak": round(peak, 3)}
    sc, pl = scores.get(f.name, {}), lp.get(f.name, {}).get("p_lang", 1.0)
    r["pass"] = bool(norm(t) == norm(word) and pl >= 0.998 and sc.get("wer", 0) <= 0.1 and not sc.get("question", False)
                     and r["dur"] <= 0.55 and r["level_db"] >= 2.0 and peak >= 0.45)
    rows.append(r); print(f.name, "PASS" if r["pass"] else "    ", r, file=sys.stderr, flush=True)
print(json.dumps(rows, ensure_ascii=False, indent=1))
