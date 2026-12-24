#!/usr/bin/env python3
"""The film's sound: "Werq" cut on its bar lines, and effects on what moves. Needs numpy, scipy and ffmpeg:
  python3 audio/mix.py <folder with HyperFrames' sfx>        writes assets/audio/mix.wav (48 kHz, -14 LUFS)
Times are in bars of the film, as in assets/js/film.js; an effect's loudest moment lands on its time."""
import json, subprocess, sys
from pathlib import Path
import numpy as np
from scipy.ndimage import minimum_filter1d, uniform_filter1d
SR, BAR, BEAT0, LEN = 48000, 240 / 125.003, 0.013, 55.6
HERE = Path(__file__).resolve().parent
SFX = Path(sys.argv[1])

def load(f):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(f), "-ac", "2", "-ar", str(SR), "-f", "f32le", "-"], capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.float32).reshape(-1, 2).astype(np.float64)

n = int(LEN * SR); bed = np.zeros((n, 2)); track = load(HERE / "music/Werq.mp3")
# bars of the track, and the bar of the film they start on: the quiet part, its return on bar 4, one 8-bar phrase left out, the end
for a, b, at in [(45, 65, 0), (73, 84, 20)]:
    s0, s1 = int((BEAT0 + a * BAR) * SR), min(len(track), int((BEAT0 + b * BAR) * SR)); d = int(at * BAR * SR)
    seg = track[s0:s1][: n - d].copy(); f = int(0.006 * SR)
    seg[:f] *= np.linspace(0, 1, f)[:, None]
    if at == 0: seg[-f:] *= np.linspace(1, 0, f)[:, None]
    bed[d:d + len(seg)] += seg
bed[-int(0.4 * SR):] *= np.linspace(1, 0, int(0.4 * SR))[:, None]
bed *= 10 ** (-3 / 20)

# (effect, bar, dB) ; db is the effect's peak against full scale
CUES = [("whoosh-short", 2.75, -23), ("click", 3.04, -12), ("whoosh-short", 3.86, -18), ("impact-bass-1", 4.0, -9), ("whoosh", 4.03, -17), ("whoosh-short", 4.68, -20),
        ("whoosh", 6.22, -15), ("click", 7.98, -9), ("whoosh-short", 8.06, -17), ("whoosh", 9.33, -18), ("whoosh-short", 10.33, -19),
        ("pop", 10.54, -14), ("pop", 10.76, -18), ("click", 11.88, -9), ("whoosh", 12.12, -18), ("whoosh-short", 12.42, -21), ("whoosh-short", 12.86, -22), ("chime", 12.97, -19),
        ("click", 14.36, -9), ("whoosh", 14.48, -18), ("pop", 14.88, -15), ("whoosh-short", 15.08, -20), ("click-soft", 15.24, -8), ("chime", 15.29, -20),
        ("click", 16.38, -9), ("whoosh", 16.5, -18), ("pop", 16.76, -15), ("pop", 16.845, -14), ("pop", 16.93, -13), ("pop", 17.015, -12), ("chime", 17.05, -20), ("whoosh-short", 17.56, -19),
        ("click", 18.92, -9), ("whoosh-short", 19.08, -18), ("pop", 19.66, -13), ("impact-bass-1", 20.0, -13), ("whoosh", 20.05, -17), ("whoosh-short", 21.08, -19), ("whoosh-short", 21.2, -21),
        ("whoosh-short", 22.06, -18), ("whoosh-short", 22.28, -19), ("pop", 22.5, -12), ("whoosh", 23.74, -15), ("whoosh-short", 24.14, -20),
        ("click-soft", 24.5, -10), ("click-soft", 24.75, -10), ("click-soft", 25.0, -10), ("pop", 25.52, -14)]
CUES += [("pop", 6.42 + (i * 0.055 + 0.08) / BAR, -22 + (i % 2)) for i in range(7)] + [("pop", 8.2 + i * 0.075, -24) for i in range(6)] + [("pop", 9.38 + i * 0.075, -25) for i in range(5)]
# every sentence that is typed, key by key: (words, from, to)
for text, a, z in [("re did I put that?", 0.04, 0.74), ("x" * 7, 1.4, 1.54), ("Look in somebody else's cloud.", 1.6, 2.28), ("Ask your own", 3.1, 3.42), ("What size are the kitchen shelves?", 10.9, 11.62), ("Move the design review to Friday", 13.72, 14.26),
                   ("Make reminders from my meeting notes", 15.74, 16.28), ("Build me a focus timer", 17.98, 18.62)]:
    CUES += [("key-press", a + (i + 1) * (z - a) / len(text), -21 - 2 * (i * 7 % 3)) for i, c in enumerate(text) if c != " "]
fx = np.zeros((n, 2)); got = {}
for name, bar, db in CUES:
    if name not in got:
        w = load(SFX / f"{name}.mp3"); p = int(np.abs(w).max(1).argmax()); w = w[max(0, p - int(0.35 * SR)):p + int(1.2 * SR)]; got[name] = (w / np.abs(w).max(), min(p, int(0.35 * SR)))
    w, p = got[name]; s = int(bar * BAR * SR) + int(SR / 60) - p; a = max(0, -s); e = min(n, s + len(w)); fx[s + a:e] += w[a:e - s] * 10 ** (db / 20)
mix = bed + fx

def lufs(x):
    f = HERE.parent / "assets/audio/_m.wav"; save(x, f)
    out = subprocess.run(["ffmpeg", "-hide_banner", "-i", str(f), "-af", "ebur128=peak=true", "-f", "null", "-"], capture_output=True, text=True).stderr.split("Summary:")[1]; f.unlink()
    return float(out.split("I:")[1].split()[0]), float(out.split("Peak:")[1].split()[0])
def save(x, f):
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(SR), "-ac", "2", "-i", "-", "-c:a", "pcm_s16le", str(f)], input=x.astype(np.float32).tobytes(), check=True)
def limit(x, top=10 ** (-1.5 / 20), look=int(0.004 * SR)):
    g = np.minimum(1, top / np.maximum(np.abs(x).max(1), 1e-9)); g = uniform_filter1d(minimum_filter1d(g, 2 * look + 1), 2 * look + 1); return x * g[:, None]
gain = 1.0
for _ in range(4):
    out = limit(mix * gain); i, peak = lufs(out); gain *= 10 ** ((-14 - i) / 20)
save(out, HERE.parent / "assets/audio/mix.wav")
rms = lambda x, a, b: round(20 * np.log10(np.sqrt((x[int(a * BAR * SR):int(b * BAR * SR)] ** 2).mean()) + 1e-9), 1)
report = {"lufs": i, "true_peak_db": peak, "seconds": LEN, "quiet_part_db": rms(out, 0, 3.9), "after_the_drop_db": rms(out, 4, 12), "effects": len(CUES)}
(HERE / "mix-report.json").write_text(json.dumps(report, indent=1) + "\n"); print(report)
