"""Measures voice-design auditions so a voice can be picked without an ear: Whisper WER against the audition text,
median pitch and its spread (a deep voice = low F0), speaking rate (words/s), loudness variation (energy).
Run: VO_LANG=en vo/run-gpu.sh voice_measure.py vo/voices/<voice>-design-s*.wav   → prints one line per take."""
import json, sys, pathlib
import numpy as np, librosa
from asr import transcribe
from vocommon import wer
for p in sys.argv[1:]:
    p = pathlib.Path(p); meta = json.load(open(p.with_suffix(".json")))
    y, sr = librosa.load(p, sr=16000)
    f0, _, _ = librosa.pyin(y, fmin=55, fmax=400, sr=sr); f0 = f0[~np.isnan(f0)]
    rms = 20 * np.log10(librosa.feature.rms(y=y)[0] + 1e-5)
    hyp = transcribe(y); n = len(meta["text"].split())
    print(f"{p.name} dur={len(y)/sr:.1f}s wps={n/(len(y)/sr):.2f} f0={np.median(f0):.0f}Hz range={12*np.log2(np.percentile(f0,90)/np.percentile(f0,10)):.1f}st energy_sd={np.std(rms[rms>-40]):.1f}dB wer={wer(meta['text'], hyp):.3f}", flush=True)
