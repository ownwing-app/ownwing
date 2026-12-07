"""Write the picked take of every line to vo/final/<id>.wav: trimmed at −40 dB, 40 ms padding each side, high-passed at
70 Hz and loudness-normalised (−16 LUFS, −2 dBTP, LRA 7), 48 kHz mono. Never time-stretched unless TEMPO_MAX > 1
(the « élan » film used none: NOTEMPO behaviour is the default; a line that runs long is re-generated or re-written).
Run: vo/run-gpu.sh pick.py <takes dir e.g. vo/takes/presenter> [vo/force.json]
Lines without a forced seed fall back to: lowest WER, then median pitch closest to the voice's median, then shortest
(needs vo/scores.json)."""
import json, os, pathlib, subprocess, sys
import numpy as np, soundfile as sf, librosa
from vocommon import HERE, script, take_id

takes = pathlib.Path(sys.argv[1]); force = json.load(open(sys.argv[2] if len(sys.argv) > 2 else HERE / "force.json"))
TEMPO_MAX = float(os.environ.get("TEMPO_MAX", "1.0"))
scores = json.load(open(HERE / "scores.json")) if (HERE / "scores.json").exists() else []
out = HERE / "final"; out.mkdir(parents=True, exist_ok=True); report = []
for lid, line in script().items():
    if lid in force: src = takes / f"{lid}-s{force[lid]}.wav"
    else:
        c = [r for r in scores if take_id(r["file"])[0] == lid]
        if not c: print("missing", lid); continue
        f0s = [r["f0_median"] for r in scores if r["f0_median"]]; g = float(np.median(f0s)) if f0s else 0
        src = pathlib.Path(sorted(c, key=lambda r: (round(r["wer"], 2), abs((r["f0_median"] or g) - g) > 15, r["speech"]))[0]["file"])
    if not src.exists(): src = HERE.parent / src
    y, sr = sf.read(src, dtype="float32"); y = y.mean(1) if y.ndim > 1 else y
    y, _ = librosa.effects.trim(y, top_db=40); pad = np.zeros(int(sr * 0.04), np.float32); y = np.concatenate([pad, y, pad])
    window = line.get("by"); tempo = 1.0
    if window and TEMPO_MAX > 1: tempo = min(TEMPO_MAX, max(1.0, (len(y) / sr) / window))
    tmp = out / f"{lid}-raw.wav"; sf.write(tmp, y, sr)
    af = (f"atempo={tempo:.4f}," if tempo > 1.0005 else "") + "highpass=f=70,loudnorm=I=-16:TP=-2:LRA=7,aresample=48000"
    dst = out / f"{lid}.wav"
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(tmp), "-af", af, "-ac", "1", "-c:a", "pcm_s16le", str(dst)], check=True); tmp.unlink()
    dur = float(subprocess.check_output(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", str(dst)]))
    over = round(max(0, dur - window), 2) if window else 0
    report.append({"id": lid, "src": src.name, "tempo": round(tempo, 3), "dur": round(dur, 2), "window": window, "over": over})
    print(f"{lid} ← {src.name} {dur:.2f}s" + (f"  OVER window by {over}s" if over else ""))
json.dump({"lines": report}, open(out / "lines.json", "w"), ensure_ascii=False, indent=1)
