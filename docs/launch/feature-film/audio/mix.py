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
CUES = [("pop", 0.02, -17), ("pop", 0.52, -17), ("pop", 1.02, -17), ("click", 1.62, -15),
        ("whoosh-short", 3.44, -18), ("click", 3.5, -10), ("click-soft", 3.86, -11), ("impact-bass-1", 4.0, -9), ("whoosh", 4.02, -17),
        ("whoosh-short", 5.95, -17), ("whoosh", 6.82, -17), ("whoosh-short", 8.03, -19), ("whoosh-short", 9.0, -20), ("whoosh", 9.82, -18),
        ("whoosh-short", 11.0, -20), ("pop", 11.52, -18), ("pop", 11.77, -18), ("pop", 12.02, -18), ("whoosh", 12.82, -18),
        ("pop", 12.95, -21), ("pop", 13.08, -21), ("pop", 13.2, -21), ("pop", 13.33, -21), ("whoosh-short", 13.58, -19), ("whoosh-short", 14.65, -20),
        ("whoosh-short", 15.65, -20), ("pop", 16.69, -15), ("click", 17.0, -10), ("click-soft", 17.25, -9), ("click-soft", 17.5, -9), ("click-soft", 17.75, -9), ("click", 18.0, -9),
        ("pop", 18.04, -14), ("whoosh-short", 18.35, -20), ("whoosh", 18.55, -18), ("whoosh", 19.05, -16), ("whoosh-short", 20.3, -19),
        ("pop", 20.54, -16), ("pop", 20.79, -16), ("whoosh", 21.82, -17), ("whoosh-short", 22.8, -18)]
CUES += [("pop", 22.87 + i * 0.07 / BAR, -23 + (i % 2)) for i in range(8)]
CUES += [("whoosh", 24.03, -17), ("pop", 24.14, -17), ("pop", 25.74, -13)]
TYPED = "Build me a focus timer"
CUES += [("key-press", 15.85 + (i + 1) * 0.9 / len(TYPED), -24 - 2 * (i % 3)) for i, c in enumerate(TYPED) if c != " "]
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
