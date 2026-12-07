"""Shared helpers for the product-motion VO pipeline (imported by the other vo/*.py scripts; not run directly).

Project layout (copy scripts/vo/* into <project>/vo/):
  vo/script.json        { "lines": [ { "id": "n01", "text": "…", "act": "problem"|"solution", "by": 7.0 } ] }
                        ("fr" is accepted instead of "text"; "by" = the line's max duration window in seconds, optional)
  vo/numbers.json       optional { "deux cent cinquante-sept": "257", … }: spelled numbers → the digits the film shows
  vo/voices/<voice>.wav + .json { "text": "<what the reference says>", "instruct": "<voice design prompt>" }
  vo/takes/<voice>/<id>-s<seed>.wav + .json   generated takes;  vo/final/<id>.wav   picked, trimmed, levelled takes
Language: VO_LANG env (default fr) → the TTS language name and Whisper's language.
"""
import json, os, pathlib, re, unicodedata

HERE = pathlib.Path(__file__).resolve().parent
LANG = os.environ.get("VO_LANG", "fr")
TTS_LANG = {"fr": "French", "en": "English", "es": "Spanish", "de": "German", "it": "Italian", "pt": "Portuguese", "zh": "Chinese", "ja": "Japanese", "ko": "Korean"}.get(LANG, "French")
ASR_LANG = {"fr": "french", "en": "english", "es": "spanish", "de": "german", "it": "italian", "pt": "portuguese", "zh": "chinese", "ja": "japanese", "ko": "korean"}.get(LANG, "french")


def script(path=None):
    """{id: line dict} with line["text"] always set."""
    d = json.load(open(path or HERE / "script.json"))
    out = {}
    for l in d["lines"]:
        l["text"] = l.get("text") or l.get("fr") or l.get("en") or ""
        out[l["id"]] = l
    return out


def numbers():
    p = HERE / "numbers.json"
    return json.load(open(p)) if p.exists() else {}


def norm_words(s):
    """lower-case, accent-free word list with spelled numbers turned into digits (for WER)."""
    s = s.lower()
    for words, num in sorted(numbers().items(), key=lambda kv: -len(kv[0])):
        s = s.replace(words.lower(), num)
    s = unicodedata.normalize("NFKD", s); s = "".join(c for c in s if not unicodedata.combining(c))
    s = re.sub(r"(\d)[\s  ](\d{3})", r"\1\2", s)
    return re.findall(r"[a-z0-9]+", s)


def wer(ref, hyp):
    r, h = norm_words(ref), norm_words(hyp)
    import numpy as np
    d = np.zeros((len(r) + 1, len(h) + 1), int); d[:, 0] = range(len(r) + 1); d[0, :] = range(len(h) + 1)
    for i in range(1, len(r) + 1):
        for j in range(1, len(h) + 1):
            d[i, j] = min(d[i - 1, j] + 1, d[i, j - 1] + 1, d[i - 1, j - 1] + (r[i - 1] != h[j - 1]))
    return d[-1, -1] / max(1, len(r))


def take_id(path):
    """'n01-s7.wav' → ('n01', 7)"""
    stem = pathlib.Path(path).stem; lid, seed = stem.rsplit("-s", 1)
    return lid, int(seed)


def jdump(obj, path):
    json.dump(obj, open(path, "w"), ensure_ascii=False, indent=1, default=lambda o: o.item() if hasattr(o, "item") else str(o))
