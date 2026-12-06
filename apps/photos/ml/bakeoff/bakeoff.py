#!/usr/bin/env python3
"""Smart-search model bake-off on the owner's own library (P0).

  bakeoff.py sample N            pick N random photos from the catalogue -> /out/sample.json
  bakeoff.py convert MODEL       export vision+text towers to OpenVINO IR (FP16) -> /models/ov/MODEL
  bakeoff.py embed MODEL DEVICE  image + query embeddings -> /out/MODEL.npz (timed)
  bakeoff.py sheets              one numbered contact sheet per concept, pooled top-10 of every
                                 model x language -> /out/sheets/NN.jpg + /out/pool.json
  bakeoff.py score               metrics from /out/labels.json (relevant sheet numbers per concept)

MODEL: siglip2 (google/siglip2-so400m-patch16-384), nllb (open_clip nllb-clip-large-siglip),
       jina (jinaai/jina-clip-v2, torch on CPU only; converted later only if it wins).
"""
import json, os, random, sqlite3, sys, time
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

OUT = Path('/out'); OUT.mkdir(exist_ok=True)
DATA = Path('/data')
CONCEPTS = json.load(open(Path(__file__).with_name('concepts.json')))
LANGS = ['en', 'fr', 'ar']
NLLB_LANG = {'en': 'eng_Latn', 'fr': 'fra_Latn', 'ar': 'arb_Arab'}


def thumb(key, size='l'):
    k = format(key & (2**64 - 1), '016x')
    return DATA / 'thumbs' / k[:2] / k[2:4] / f'{k}-{size}.webp'


def sample(n):
    db = sqlite3.connect('file:/data/catalog.db?mode=ro', uri=True)
    rows = db.execute("SELECT a.id, a.thumb_key, f.rel_path FROM asset a JOIN file f ON f.asset_id=a.id AND f.role='main' "
                      "WHERE a.status='present' AND a.kind IN ('photo','live') AND a.thumbs_ok=1").fetchall()
    random.Random(20261125).shuffle(rows)
    rows = rows[:n]
    json.dump([{'id': i, 'key': k, 'rel': r} for i, k, r in rows], open(OUT / 'sample.json', 'w'))
    print(f'{len(rows)} sampled')


# ---------- models ----------
def hf_siglip2():
    from transformers import AutoModel, AutoTokenizer
    name = 'google/siglip2-so400m-patch16-384'
    return AutoModel.from_pretrained(name).eval(), AutoTokenizer.from_pretrained(name)


def feats(x):
    import torch
    if isinstance(x, torch.Tensor):
        return x
    return x.pooler_output if getattr(x, 'pooler_output', None) is not None else x[0]


def convert(model):
    import torch, openvino as ov
    dst = Path('/models/ov') / model
    dst.mkdir(parents=True, exist_ok=True)
    if model == 'siglip2':
        m, tok = hf_siglip2()
        class V(torch.nn.Module):
            def __init__(s): super().__init__(); s.m = m
            def forward(s, pixel_values): return feats(s.m.get_image_features(pixel_values=pixel_values))
        class T(torch.nn.Module):
            def __init__(s): super().__init__(); s.m = m
            def forward(s, input_ids): return feats(s.m.get_text_features(input_ids=input_ids))
        vin = torch.zeros(1, 3, 384, 384)
        tin = torch.tensor(tok(['a photo'], padding='max_length', max_length=64, truncation=True)['input_ids'])
        tok.save_pretrained(dst / 'tokenizer')
    elif model == 'nllb':
        import open_clip
        m, _, pre = open_clip.create_model_and_transforms('nllb-clip-large-siglip', pretrained='v1')
        m.eval()
        tok = open_clip.get_tokenizer('nllb-clip-large-siglip')
        class V(torch.nn.Module):
            def __init__(s): super().__init__(); s.m = m
            def forward(s, pixel_values): return s.m.encode_image(pixel_values)
        class T(torch.nn.Module):
            def __init__(s): super().__init__(); s.m = m
            def forward(s, input_ids): return s.m.encode_text(input_ids)
        vin = torch.zeros(1, 3, 384, 384)
        tin = tok(['a photo'])
        tok.tokenizer.save_pretrained(dst / 'tokenizer')
    else:
        raise SystemExit('only siglip2 and nllb are converted')
    with torch.no_grad():
        for name, mod, inp in (('vision', V(), vin), ('text', T(), tin)):
            t0 = time.time()
            ovm = ov.convert_model(mod, example_input=inp)
            ov.save_model(ovm, dst / f'{name}.xml', compress_to_fp16=True)
            print(f'{model} {name}: converted in {time.time() - t0:.0f}s')


def preprocess(model, path):
    im = Image.open(path).convert('RGB')
    if model == 'siglip2':                      # HF processor: squash to 384x384, rescale, normalise 0.5/0.5
        im = im.resize((384, 384), Image.BICUBIC)
        a = (np.asarray(im, dtype=np.float32) / 255.0 - 0.5) / 0.5
    else:                                       # open_clip SigLIP transform: shortest side 384 + centre crop
        w, h = im.size; s = 384 / min(w, h)
        im = im.resize((max(384, round(w * s)), max(384, round(h * s))), Image.BICUBIC)
        w, h = im.size; l, t = (w - 384) // 2, (h - 384) // 2
        im = im.crop((l, t, l + 384, t + 384))
        a = (np.asarray(im, dtype=np.float32) / 255.0 - 0.5) / 0.5
    return a.transpose(2, 0, 1)


def norm(x):
    x = np.asarray(x, dtype=np.float32)
    return x / np.linalg.norm(x, axis=-1, keepdims=True)


def embed(model, device):
    items = json.load(open(OUT / 'sample.json'))
    queries = [(c['id'], l, c[l]) for c in CONCEPTS for l in LANGS]
    t_img = 0
    if model == 'jina':
        import torch
        from transformers import AutoModel
        torch.set_num_threads(12)
        m = AutoModel.from_pretrained('jinaai/jina-clip-v2', trust_remote_code=True, revision=os.environ.get('JINA_REV', 'main')).eval()
        img = []
        t0 = time.time()
        for i in range(0, len(items), 16):
            ims = [Image.open(thumb(x['key'])).convert('RGB') for x in items[i:i + 16]]
            with torch.no_grad():
                img.append(np.asarray(m.encode_image(ims, truncate_dim=1024)))
            if i % 320 == 0: print(f'  {i}/{len(items)} {time.time() - t0:.0f}s', flush=True)
        t_img = time.time() - t0
        with torch.no_grad():
            txt = np.asarray(m.encode_text([q for _, _, q in queries], truncate_dim=1024))
        img = np.concatenate(img)
    else:
        import openvino as ov
        core = ov.Core()
        core.set_property({'CACHE_DIR': '/models/ov-cache'})
        src = Path('/models/ov') / model
        vis = core.compile_model(core.read_model(src / 'vision.xml'), device, {'PERFORMANCE_HINT': 'THROUGHPUT'})
        txtm = core.compile_model(core.read_model(src / 'text.xml'), device)
        from concurrent.futures import ThreadPoolExecutor
        pool = ThreadPoolExecutor(6)
        queue = ov.AsyncInferQueue(vis, 0)
        img = [None] * len(items)
        def done(req, i): img[i] = req.get_output_tensor(0).data[0].copy()
        queue.set_callback(done)
        t0 = time.time()
        B = 64
        for s in range(0, len(items), B):
            batch = list(pool.map(lambda x: preprocess(model, thumb(x['key'])), items[s:s + B]))
            for j, a in enumerate(batch):
                queue.start_async({0: a[None]}, s + j)
            if s % 640 == 0: print(f'  {s}/{len(items)} {time.time() - t0:.0f}s', flush=True)
        queue.wait_all()
        t_img = time.time() - t0
        img = np.stack(img)
        if model == 'siglip2':
            from transformers import AutoTokenizer
            tok = AutoTokenizer.from_pretrained(src / 'tokenizer')
            ids = [tok([q.lower()], padding='max_length', max_length=64, truncation=True)['input_ids'] for _, _, q in queries]
        else:
            from transformers import AutoTokenizer
            tok = AutoTokenizer.from_pretrained(src / 'tokenizer')
            ids = []
            for _, l, q in queries:
                tok.src_lang = NLLB_LANG[l]
                ids.append(tok([q], padding='max_length', max_length=64, truncation=True)['input_ids'])
        txt = np.concatenate([txtm({0: np.asarray(i, dtype=np.int64)})[0] for i in ids])
    np.savez(OUT / f'{model}.npz', img=norm(img), txt=norm(txt), ids=np.array([x['id'] for x in items]),
             q=np.array([f'{c}|{l}' for c, l, _ in queries]))
    print(f'{model} on {device}: {len(items)} images in {t_img:.0f}s = {len(items) / max(t_img, 1e-9):.1f} img/s')


def ranked(model, k=10):
    z = np.load(OUT / f'{model}.npz')
    sims = z['txt'] @ z['img'].T
    out = {}
    for qi, q in enumerate(z['q']):
        out[str(q)] = [int(z['ids'][i]) for i in np.argsort(-sims[qi])[:k]]
    return out


def sheets():
    items = {x['id']: x for x in json.load(open(OUT / 'sample.json'))}
    models = [m for m in ('siglip2', 'nllb', 'jina') if (OUT / f'{m}.npz').exists()]
    ranks = {m: ranked(m) for m in models}
    (OUT / 'sheets').mkdir(exist_ok=True)
    pool = {}
    for c in CONCEPTS:
        ids = []
        for m in models:
            for l in LANGS:
                for i in ranks[m][f"{c['id']}|{l}"]:
                    if i not in ids: ids.append(i)
        pool[c['id']] = ids
        cols, tw = 8, 220
        rows = (len(ids) + cols - 1) // cols
        sheet = Image.new('RGB', (cols * tw, rows * tw + 40), 'white')
        d = ImageDraw.Draw(sheet)
        d.text((8, 8), f"{c['id']}. {c['en']}", fill='black', font_size=26)
        for n, i in enumerate(ids):
            im = Image.open(thumb(items[i]['key'], 'm')).convert('RGB'); im.thumbnail((tw - 6, tw - 30))
            x, y = (n % cols) * tw, 40 + (n // cols) * tw
            sheet.paste(im, (x + 3, y + 26))
            d.rectangle((x, y, x + 34, y + 24), fill='black'); d.text((x + 4, y + 2), str(n), fill='white', font_size=20)
        sheet.save(OUT / 'sheets' / f"{c['id']:02d}.jpg", quality=80)
    json.dump(pool, open(OUT / 'pool.json', 'w'))
    print(f'{len(CONCEPTS)} sheets, models: {models}')


def score():
    pool = {int(k): v for k, v in json.load(open(OUT / 'pool.json')).items()}
    labels = {int(k): set(v) for k, v in json.load(open(OUT / 'labels.json')).items()}
    rel = {c: {pool[c][n] for n in labels[c]} for c in labels}
    models = [m for m in ('siglip2', 'nllb', 'jina') if (OUT / f'{m}.npz').exists()]
    res = {}
    for m in models:
        r = ranked(m)
        for l in LANGS:
            p10 = [len(set(r[f'{c}|{l}']) & rel[c]) / 10 for c in rel]
            rec = [len(set(r[f'{c}|{l}']) & rel[c]) / max(1, min(10, len(rel[c]))) for c in rel if rel[c]]
            res[f'{m}/{l}'] = {'P@10': round(float(np.mean(p10)), 3), 'R@10': round(float(np.mean(rec)), 3)}
    print(json.dumps(res, indent=1))
    json.dump(res, open(OUT / 'scores.json', 'w'), indent=1)


if __name__ == '__main__':
    cmd = sys.argv[1]
    {'sample': lambda: sample(int(sys.argv[2])), 'convert': lambda: convert(sys.argv[2]),
     'embed': lambda: embed(sys.argv[2], sys.argv[3]), 'sheets': sheets, 'score': score}[cmd]()
