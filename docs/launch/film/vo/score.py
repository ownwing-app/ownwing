"""Score speech takes: Whisper transcript vs the intended text (WER after normalisation, spelled numbers → digits via
vo/numbers.json), Whisper's confidence (mean token probability), speaking rate, median pitch and spread, leading/trailing
silence, peak, a question flag (Whisper punctuated a statement with "?": rising intonation) and the end rise (semitones
over the last voiced 0.6 s vs the 0.6 s before; > +1.5 reads as a question). It measures; it does not listen.
Run: vo/run-gpu.sh score.py vo/takes/<voice> [more dirs or wavs] > vo/scores.json     (ASR=xpu inside the container)"""
import json, sys, pathlib
import numpy as np, soundfile as sf, librosa
import asr
from vocommon import wer, norm_words


def end_rise(y, sr):
    f0, vf, _ = librosa.pyin(librosa.resample(y, orig_sr=sr, target_sr=16000), fmin=60, fmax=400, sr=16000, frame_length=1024)
    v = np.where(vf)[0]
    if len(v) < 20: return None
    hop = 256 / 16000; last = v[-1]; idx = np.arange(len(f0))
    a = f0[(idx > last - 0.6 / hop) & vf]; b = f0[(idx <= last - 0.6 / hop) & (idx > last - 1.2 / hop) & vf]
    if len(a) < 4 or len(b) < 4: return None
    return round(float(12 * np.log2(np.median(a) / np.median(b))), 2)


def measure(path, text):
    y, sr = sf.read(path, dtype="float32")
    if y.ndim > 1: y = y.mean(1)
    yt, idx = librosa.effects.trim(y, top_db=40)
    f0, vf, _ = librosa.pyin(librosa.resample(yt, orig_sr=sr, target_sr=16000), fmin=60, fmax=400, sr=16000, frame_length=1024)
    f0v = f0[vf] if vf is not None else np.array([])
    hyp, conf = asr.transcribe_conf(librosa.load(str(path), sr=16000, mono=True)[0])
    speech = len(yt) / sr
    return {"file": str(path), "dur": round(len(y) / sr, 2), "speech": round(speech, 2), "lead": round(idx[0] / sr, 2), "tail": round((len(y) - idx[1]) / sr, 2),
            "wps": round(len(norm_words(text)) / max(speech, 0.1), 2), "f0_median": round(float(np.median(f0v)), 1) if len(f0v) else None,
            "f0_iqr": round(float(np.percentile(f0v, 75) - np.percentile(f0v, 25)), 1) if len(f0v) else None,
            "peak_db": round(float(20 * np.log10(np.abs(y).max() + 1e-9)), 1), "wer": round(wer(text, hyp), 3), "asr": hyp, "conf": round(conf, 4),
            "question": hyp.rstrip().endswith("?") and not text.rstrip().endswith("?"), "end_rise": end_rise(yt, sr)}


if __name__ == "__main__":
    files = []
    for a in sys.argv[1:]:
        p = pathlib.Path(a); files += sorted(p.glob("*.wav")) if p.is_dir() else [p]
    out = []
    for f in files:
        meta = f.with_suffix(".json"); text = json.load(open(meta))["text"] if meta.exists() else ""
        r = measure(f, text); out.append(r)
        print(f"{f.name}: wer={r['wer']} conf={r['conf']} wps={r['wps']} f0={r['f0_median']} rise={r['end_rise']} | {r['asr']}", file=sys.stderr, flush=True)
    print(json.dumps(out, ensure_ascii=False, indent=1))
