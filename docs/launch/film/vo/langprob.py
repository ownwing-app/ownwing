"""Accent proxy: Whisper's own language-ID probability that a take is in VO_LANG (softmax over Whisper's language
tokens at the first decoder step). A take that sounds less native loses probability to other languages.
It measures; it does not listen. Run: vo/run-gpu.sh langprob.py vo/takes/<voice> [...] > vo/langprob.json
Output: { "<file name>": { "p_lang": 0.9991, "top": [["fr", 0.9991], ["en", 0.0004], …] } }"""
import json, sys, pathlib
import numpy as np, torch, librosa
import asr
from vocommon import LANG

p = asr.pipe(); m, fe, tok = p.model, p.feature_extractor, p.tokenizer
langs = [t for t in tok.additional_special_tokens if len(t) in (6, 7) and t.startswith("<|") and t.endswith("|>") and t[2:-2].isalpha() and t[2:-2].islower()]
ids = torch.tensor([tok.convert_tokens_to_ids(t) for t in langs]); sot = tok.convert_tokens_to_ids("<|startoftranscript|>")
files = []
for a in sys.argv[1:]:
    q = pathlib.Path(a); files += sorted(q.glob("*.wav")) if q.is_dir() else [q]
out = {}
for f in files:
    y = librosa.load(str(f), sr=16000, mono=True)[0]
    feats = fe(y, sampling_rate=16000, return_tensors="pt").input_features.to(m.device, m.dtype)
    with torch.no_grad():
        logits = m(input_features=feats, decoder_input_ids=torch.tensor([[sot]], device=m.device)).logits[0, -1].float().cpu()
    pr = torch.softmax(logits[ids], 0).numpy(); order = np.argsort(pr)[::-1][:3]
    out[f.name] = {"p_lang": round(float(pr[langs.index(f"<|{LANG}|>")]), 5), "top": [(langs[i][2:-2], round(float(pr[i]), 4)) for i in order]}
    print(f.name, out[f.name], file=sys.stderr, flush=True)
print(json.dumps(out, indent=1))
