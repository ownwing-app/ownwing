"""Word timings for the picked takes (vo/final/*.wav), aligned back onto the SCRIPT's spelling, with onsets refined.
Run: vo/run-gpu.sh words.py [final dir, default vo/final]   → vo/words.json { id: { "dur": s, "words": [[w, start, end]…] } }
- Whisper's tokens are merged back into words (d + 'habitude, faut + -il), digits spelled as the script spells them, and
  spelled numbers merged into the digits the film shows (vo/numbers.json), so the stage's anchors (E.wf("r07", "96"))
  always exist with the script's spelling.
- Alignment: difflib on normalised keys; unmatched script words share the time of their replaced span by length.
- ONSET REFINEMENT: Whisper starts a word after a pause too early (inside the silence) and ends one before a pause too
  late (0.2–0.4 s observed). Every start inside a silence (ffmpeg silencedetect −40 dB, 80 ms) moves to the silence's
  end, every end inside one to its start. Without this, titles land visibly before the word.
mix_master.py turns these per-file times into absolute times in assets/js/plan.js."""
import difflib, json, pathlib, re, subprocess, sys, unicodedata
import librosa
import asr
from vocommon import HERE, LANG, script, numbers

TEXT = {k: v["text"] for k, v in script().items()}
NUM = sorted(numbers().items(), key=lambda kv: -len(kv[0]))
DIGIT_WORDS = {"fr": {"10": "dix", "7": "sept", "4": "quatre", "3": "trois", "2": "deux"}}.get(LANG, {})


def key(t):
    t = unicodedata.normalize("NFKD", t.lower()); t = "".join(c for c in t if not unicodedata.combining(c))
    return re.sub(r"[^\w'’-]", "", t).replace("’", "'").strip("-")


def canon(text):
    for a, b in NUM: text = text.replace(a, b)
    return re.sub(r"\s+([:;?!])", r"\1", text).split()


def whisper_tokens(ws):
    out = []
    for t, a, b in ws:
        if out and (t.startswith("'") or t.startswith("’") or t.startswith("-")): out[-1] = [out[-1][0] + t, out[-1][1], b]
        else: out.append([t, a, b])
    for o in out:   # small numbers the script spells out: keep them spelled
        k = re.sub(r"[^\d]", "", o[0])
        if k in DIGIT_WORDS and re.fullmatch(r"\d+[,.:;?!]?", o[0]): o[0] = DIGIT_WORDS[k] + o[0][len(k):]
    joined = []
    for o in out:   # spelled-out numbers Whisper kept as words: merge them like the script
        joined.append(o)
        for a, b in NUM:
            n = len(a.split())
            if len(joined) >= n and " ".join(key(x[0]) for x in joined[-n:]) == " ".join(key(w) for w in a.split()):
                joined[-n:] = [[b, joined[-n][1], joined[-1][2]]]
    return joined


def align(script_toks, wt):
    A, B = [key(t) for t in script_toks], [key(t) for t, _, _ in wt]; res = [None] * len(A)
    for op, i1, i2, j1, j2 in difflib.SequenceMatcher(None, A, B, autojunk=False).get_opcodes():
        if op == "equal":
            for k in range(i2 - i1): res[i1 + k] = (wt[j1 + k][1], wt[j1 + k][2])
        elif op == "replace" or (op == "delete" and j1 > 0):
            a = wt[j1][1] if j2 > j1 else wt[j1 - 1][2]; b = wt[j2 - 1][2] if j2 > j1 else a
            L = [max(1, len(x)) for x in A[i1:i2]]; c = a
            for k, l in enumerate(L): d = (b - a) * l / sum(L); res[i1 + k] = (c, c + d); c += d
    for k in range(len(res)):
        if res[k] is None: res[k] = (res[k - 1][1], res[k - 1][1]) if k else (0.0, 0.0)
    return [[t, round(a, 3), round(b, 3)] for t, (a, b) in zip(script_toks, res)]


def silences(path):
    err = subprocess.run(["ffmpeg", "-hide_banner", "-i", str(path), "-af", "silencedetect=noise=-40dB:d=0.08", "-f", "null", "-"], capture_output=True, text=True).stderr
    s = [float(x) for x in re.findall(r"silence_start: ([\d.]+)", err)]; e = [float(x) for x in re.findall(r"silence_end: ([\d.]+)", err)]
    return list(zip(s, e))


def fix(words, sil):
    for w in words:
        for a, b in sil:
            if a - 0.01 <= w[1] < b: w[1] = round(b, 3)
            if a < w[2] <= b + 0.01 and w[2] - a > 0: w[2] = round(max(a, w[1] + 0.05), 3)
        w[2] = max(w[2], round(w[1] + 0.05, 3))
    return words


final = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "final"
out = {}
for f in sorted(final.glob("*.wav")):
    if f.stem not in TEXT: continue
    y = librosa.load(str(f), sr=16000, mono=True)[0]
    ws = fix(align(canon(TEXT[f.stem]), whisper_tokens(asr.words(y))), silences(f))
    out[f.stem] = {"dur": round(len(y) / 16000, 3), "words": ws}
    print(f.stem, " ".join(f"{t}@{a:.2f}" for t, a, _ in ws), file=sys.stderr, flush=True)
json.dump(out, open(HERE / "words.json", "w"), ensure_ascii=False, indent=1)
