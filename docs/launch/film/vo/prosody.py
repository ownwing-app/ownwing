"""Prosody of speech takes, for picking a delivery by MOOD (problem act calm, solution act bright). It measures; it does
not listen.
  f0_mean / f0_st  mean F0 of voiced frames (Hz; semitones re 100 Hz)
  f0_range         10th–90th percentile spread of voiced F0, in semitones
  rms_db           active-speech level: mean power of the 25 ms frames within 35 dB of the loudest one (dBFS)
  wps              script words per second of speech (silence trimmed at −40 dB)
  tilt_db          energy 2–5 kHz vs 100 Hz–1 kHz: vocal effort / brightness
Run: vo/run-gpu.sh prosody.py <wav | dir | manifest.json> [...] > vo/prosody.json
A manifest is [{"key", "file", "text", "a"?, "b"?, "trimmed"?}] (a/b: a segment in seconds; trimmed: a/b are times in a
picked take that pick.py trimmed and padded by 40 ms). A wav takes its text from its .json sidecar.
Targets used for « élan »: problem act lower and narrower pitch, slightly slower, softer; solution act wider pitch,
slightly quicker, brighter. DSP nudges only if seeds cannot get there: problem ≤ −0.5 st and ≤ 0.97×, darker EQ;
solution ≤ +0.3 st and ≤ 1.03×, presence lift."""
import json, sys, pathlib, re
import numpy as np, soundfile as sf, librosa


def nwords(text):
    return len([w for w in re.split(r"[\s'’-]+", re.sub(r"[^\w\s'’-]", " ", text)) if w])


def measure(path, text, a=None, b=None, trimmed=False):
    y, sr = sf.read(path, dtype="float32")
    if y.ndim > 1: y = y.mean(1)
    if trimmed:
        pad = np.zeros(int(0.04 * sr), np.float32); y = np.concatenate([pad, librosa.effects.trim(y, top_db=40)[0], pad])
    if a is not None: y = y[int(a * sr): int(b * sr) if b else len(y)]
    yt, _ = librosa.effects.trim(y, top_db=40); y16 = librosa.resample(yt, orig_sr=sr, target_sr=16000)
    f0, vf, _ = librosa.pyin(y16, fmin=70, fmax=420, sr=16000, frame_length=1024); f0v = f0[vf & np.isfinite(f0)]
    st = 12 * np.log2(f0v / 100.0); fl = int(0.025 * 16000)
    fr = librosa.util.frame(np.pad(y16, (0, fl)), frame_length=fl, hop_length=fl // 2); p = (fr ** 2).mean(0) + 1e-12
    act = p[10 * np.log10(p) > 10 * np.log10(p.max()) - 35]
    S = np.abs(librosa.stft(y16, n_fft=1024, hop_length=256)) ** 2; fq = librosa.fft_frequencies(sr=16000, n_fft=1024)
    hi, lo = S[(fq >= 2000) & (fq < 5000)].sum(), S[(fq >= 100) & (fq < 1000)].sum(); speech = len(yt) / sr
    return {"f0_mean": round(float(f0v.mean()), 1), "f0_st": round(float(st.mean()), 2), "f0_range": round(float(np.percentile(st, 90) - np.percentile(st, 10)), 2),
            "rms_db": round(float(10 * np.log10(act.mean())), 2), "wps": round(nwords(text) / max(speech, 0.1), 3), "tilt_db": round(float(10 * np.log10(hi / lo)), 2),
            "speech": round(speech, 3), "words": nwords(text)}


if __name__ == "__main__":
    items = []
    for arg in sys.argv[1:]:
        q = pathlib.Path(arg)
        if q.suffix == ".json": items += json.load(open(q)); continue
        for f in (sorted(q.glob("*.wav")) if q.is_dir() else [q]):
            meta = f.with_suffix(".json"); items.append({"key": f.name, "file": str(f), "text": json.load(open(meta))["text"] if meta.exists() else ""})
    out = {}
    for it in items:
        out[it["key"]] = r = measure(it["file"], it["text"], it.get("a"), it.get("b"), it.get("trimmed", False))
        print(it["key"], r, file=sys.stderr, flush=True)
    print(json.dumps(out, ensure_ascii=False, indent=1))
