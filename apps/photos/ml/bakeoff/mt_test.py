# Does translating FR/AR queries to English (local Marian MT) improve SigLIP2 search?
import json, numpy as np, openvino as ov, time
from transformers import AutoTokenizer, MarianMTModel
import bakeoff as B
C = B.CONCEPTS
tr = {}
for lang, name in (('fr', 'Helsinki-NLP/opus-mt-fr-en'), ('ar', 'Helsinki-NLP/opus-mt-ar-en')):
    tok = AutoTokenizer.from_pretrained(name); m = MarianMTModel.from_pretrained(name).eval()
    t0 = time.time()
    out = m.generate(**tok([c[lang] for c in C], return_tensors='pt', padding=True), max_new_tokens=40)
    tr[lang] = tok.batch_decode(out, skip_special_tokens=True)
    print(lang, f'{(time.time()-t0)/len(C)*1000:.0f} ms/query', tr[lang][:6])
core = ov.Core(); src = B.Path('/models/ov/siglip2')
txtm = core.compile_model(core.read_model(src / 'text.xml'), 'CPU')
tok = AutoTokenizer.from_pretrained(src / 'tokenizer')
def emb(q):
    ids = tok([q.lower()], padding='max_length', max_length=64, truncation=True)['input_ids']
    v = txtm({0: np.asarray(ids, dtype=np.int64)})[0][0]; return v / np.linalg.norm(v)
z = np.load(B.OUT / 'siglip2.npz'); img, ids = z['img'], z['ids']
pool = {int(k): v for k, v in json.load(open(B.OUT / 'pool.json')).items()}
labels = {int(k): set(v) for k, v in json.load(open(B.OUT / 'labels.json')).items()}
rel = {c: {pool[c][n] for n in labels[c]} for c in labels}
def p10(vecs):
    s = []
    for c, v in zip(C, vecs):
        top = [int(ids[i]) for i in np.argsort(-(img @ v))[:10]]
        s.append(len(set(top) & rel[c['id']]) / 10)
    return round(float(np.mean(s)), 3)
for lang in ('fr', 'ar'):
    orig = [emb(c[lang]) for c in C]; en = [emb(t) for t in tr[lang]]
    both = [(a + b) / np.linalg.norm(a + b) for a, b in zip(orig, en)]
    print(lang, 'original', p10(orig), 'translated', p10(en), 'both', p10(both))
