"""Is the INT8-weight SigLIP2 as good as the FP16 one on this library?
- image side: cosine between the stored FP16 embedding and the INT8 one, on 2,000 photos
- search side: for the 25 bake-off concepts in EN/FR/AR, overlap of the top 10 among those photos
  (FP16 image + FP16 text vs INT8 image + INT8 text), plus the time per image on the iGPU.
Accept when the mean image cosine >= 0.99 and the mean top-10 overlap >= 0.9."""
import json, sqlite3, sys, time
from pathlib import Path

import numpy as np
import openvino as ov
from PIL import Image
from transformers import AutoTokenizer

N = 2000
db = sqlite3.connect("file:/review/catalog.db?mode=ro", uri=True)
rows = db.execute(
    "SELECT a.id, printf('%016x', a.thumb_key), e.vec FROM asset a JOIN embedding e ON e.asset_id=a.id "
    "WHERE a.status='present' AND a.thumbs_ok=1 ORDER BY a.id LIMIT ?", (N,)).fetchall()
paths = [Path(f"/data/thumbs/{k[:2]}/{k[2:4]}/{k}-l.webp") for _, k, _ in rows]
fp_img = np.stack([np.frombuffer(v, dtype=np.float16).astype(np.float32) for _, _, v in rows])
core = ov.Core()


def pre(p):
    a = (np.asarray(Image.open(p).convert("RGB").resize((384, 384), Image.BICUBIC), dtype=np.float32) / 255.0 - 0.5) / 0.5
    return a.transpose(2, 0, 1)


def norm(v):
    return v / np.linalg.norm(v, axis=-1, keepdims=True)


def embed_images(d):
    vis = core.compile_model(core.read_model(d / "vision.xml"), "GPU", {"PERFORMANCE_HINT": "THROUGHPUT", "PERFORMANCE_HINT_NUM_REQUESTS": "4"})
    out = np.zeros((len(paths), 1152), dtype=np.float32)
    q = ov.AsyncInferQueue(vis, 4)
    q.set_callback(lambda req, i: out.__setitem__(i, req.get_output_tensor(0).data[0]))
    t = time.time()
    for i, p in enumerate(paths):
        q.start_async({0: pre(p)[None]}, i)
    q.wait_all()
    return norm(out), (time.time() - t) / len(paths)


def text_vecs(d, texts):
    txt = core.compile_model(core.read_model(d / "text.xml"), "CPU")
    tok = AutoTokenizer.from_pretrained(d / "tokenizer")
    out = []
    for t in texts:
        ids = tok([t.lower()], padding="max_length", max_length=64, truncation=True)["input_ids"]
        out.append(txt({0: np.asarray(ids, dtype=np.int64)})[0][0])
    return norm(np.stack(out))


fp, q8 = Path("/models/ov/siglip2"), Path(__import__("os").environ.get("INT8_DIR", "/models/ov/siglip2-int8"))
concepts = json.load(open("/work/bakeoff/concepts.json"))
texts = [c[l] for c in concepts for l in ("en", "fr", "ar")]
i8_img, s_per = embed_images(q8)
cos = (norm(fp_img) * i8_img).sum(1)
fp_txt, i8_txt = text_vecs(fp, texts), text_vecs(q8, texts)
overlap = []
for a, b in zip(fp_txt, i8_txt):
    top_fp = set(np.argsort(-(norm(fp_img) @ a))[:10])
    top_i8 = set(np.argsort(-(i8_img @ b))[:10])
    overlap.append(len(top_fp & top_i8) / 10)
res = {"images": len(paths), "img_cos_mean": round(float(cos.mean()), 4), "img_cos_p01": round(float(np.percentile(cos, 1)), 4),
       "text_cos_mean": round(float((fp_txt * i8_txt).sum(1).mean()), 4), "top10_overlap_mean": round(float(np.mean(overlap)), 3),
       "top10_overlap_min": round(float(np.min(overlap)), 2), "int8_ms_per_image": round(s_per * 1000, 1)}
res["accept"] = res["img_cos_mean"] >= 0.99 and res["top10_overlap_mean"] >= 0.9
print(json.dumps(res, indent=1))
