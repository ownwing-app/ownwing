#!/usr/bin/env python3
"""Calibrate the built-in sorter against the owner's already-sorted folders (ground truth agreed
2026-11-25). Only files the rules do not decide (no camera Make, not a screenshot name, not a camera
video name) reach the model, so only those are scored. Reads the catalogue read-only.

Prompts are copied from server/src/sorter.rs (themselves from photo_sort.py). Output: accuracy per
(temperature, min_conf), the confusion matrix for the chosen pair, and the false-meme rate for real
photos (the weak spot the old sorter was tuned for: 0.4%)."""
import json, re, sqlite3, sys
from pathlib import Path
import numpy as np
import openvino as ov
from transformers import AutoTokenizer

sys.path.insert(0, str(Path(__file__).parent))
_p = Path(__file__).resolve()
SRC = (_p.parents[2] / "server/src/sorter.rs") if len(_p.parents) > 2 else Path("/src/sorter.rs")
rs = SRC.read_text() if SRC.exists() else open("/src/sorter.rs").read()

def consts(name):
    m = re.search(rf"const {name}: &\[&str\] = &\[(.*?)\];", rs, re.S)
    return re.findall(r'"([^"]+)"', m.group(1))

PHOTO, MEME, SCREENSHOT, DOCUMENT, EXTRA = (consts(n) for n in ("PHOTO", "MEME", "SCREENSHOT", "DOCUMENT", "MEME_EXTRA"))
core = ov.Core()
src = Path("/models/ov/siglip2")
txt = core.compile_model(core.read_model(src / "text.xml"), "CPU")
tok = AutoTokenizer.from_pretrained(src / "tokenizer")

def emb(t):
    ids = tok([t.lower()], padding="max_length", max_length=64, truncation=True)["input_ids"]
    v = txt({0: np.asarray(ids, dtype=np.int64)})[0][0]
    return v / np.linalg.norm(v)

S1 = [(ci, emb(t)) for ci, s in enumerate([PHOTO, MEME, SCREENSHOT, DOCUMENT]) for t in s]
S2 = [(ci, emb(t)) for ci, s in [(1, MEME + EXTRA), (2, SCREENSHOT), (3, DOCUMENT)] for t in s]
P1, C1 = np.stack([v for _, v in S1]), np.array([c for c, _ in S1])
P2, C2 = np.stack([v for _, v in S2]), np.array([c for c, _ in S2])

SCREEN = re.compile(r"screenshot|screen[ _-]?recording|^screen_\d", re.I)
CAMVID = re.compile(r"^(vid_\d{8}|pxl_\d{8}|\d{8}_\d{6}|img_\d{4}|mvimg_|video_\d{8})", re.I)
WA = re.compile(r"(^|[-_ ])wa\d{3,}|whatsapp", re.I)
TRUTH = {"Photos without camera info": "received", "Memes & graphics": "meme", "Screenshots": "screenshot", "Documents & receipts": "document", "To review": "unsure"}

db = sqlite3.connect("file:/data/catalog.db?mode=ro", uri=True)
rows = db.execute("""SELECT f.rel_path, f.folder, a.make, a.mime, e.vec FROM asset a JOIN file f ON f.asset_id=a.id AND f.role='main'
                     JOIN embedding e ON e.asset_id=a.id WHERE a.status='present'""").fetchall()
X, Y, names = [], [], []
for rel, folder, make, mime, vec in rows:
    top = folder.split("/")[0]
    name = rel.rsplit("/", 1)[-1]
    if top not in TRUTH or make or SCREEN.search(name) or (mime.startswith("video/") and CAMVID.search(name) and not WA.search(name)):
        continue
    X.append(np.frombuffer(vec, dtype=np.float16).astype(np.float32)); Y.append(TRUTH[top]); names.append(rel)
X = np.stack(X); Y = np.array(Y)
print(f"{len(Y)} files decided by the model; truth: {dict(zip(*np.unique(Y, return_counts=True)))}")

def run(temp, min_conf):
    def soft(P, C, k):
        l = temp * (X @ P.T); l -= l.max(1, keepdims=True); e = np.exp(l); e /= e.sum(1, keepdims=True)
        out = np.zeros((len(X), k));
        for c in range(k): out[:, c] = e[:, C == c].sum(1)
        return out
    s1 = soft(P1, C1, 4); best = s1.argmax(1); conf = s1.max(1)
    s2 = soft(P2, C2, 4); sub = s2[:, 1:].argmax(1) + 1
    pred = np.where(conf < min_conf, "unsure", np.where(best == 0, "received", np.array(["received", "meme", "screenshot", "document"])[sub]))
    return pred

res = []
for temp in (10, 20, 30, 50, 80, 100):
    for mc in (0.35, 0.4, 0.45, 0.5, 0.55, 0.6):
        p = run(temp, mc)
        decided = Y != "unsure"
        acc = (p[decided] == Y[decided]).mean()
        to_review = (p[decided] == "unsure").mean()
        false_meme = ((Y == "received") & (p == "meme")).sum() / max(1, (Y == "received").sum())
        res.append((temp, mc, round(acc, 3), round(to_review, 3), round(false_meme, 4)))
res.sort(key=lambda r: (-r[2] + r[3] * 0.5 + r[4] * 5))
print("temp min_conf accuracy(sorted folders) sent_to_review photo_called_meme")
for r in res[:10]:
    print(*r)
t, mc = res[0][0], res[0][1]
p = run(t, mc)
labels = ["received", "meme", "screenshot", "document", "unsure"]
print(f"\nconfusion at temp={t} min_conf={mc} (rows = your folder, columns = sorter)")
print("            " + " ".join(f"{l[:9]:>9}" for l in labels))
for a in labels:
    print(f"{a[:11]:>11} " + " ".join(f"{((Y == a) & (p == b)).sum():9d}" for b in labels))
json.dump({"temperature": t, "min_conf": mc, "top": res[:10]}, open("/out/sorter-calibration.json", "w"), indent=1)

# --- optional: learn from the owner's own folders (class centroids), 5-fold cross-validated ---
rng = np.random.default_rng(1)
idx = np.arange(len(Y)); rng.shuffle(idx)
folds = np.array_split(idx, 5)
classes = ["received", "meme", "screenshot", "document"]
correct = total = 0
pm_false = pm_n = 0
for k in range(5):
    test = folds[k]; train = np.concatenate([folds[j] for j in range(5) if j != k])
    tr = train[Y[train] != "unsure"]
    C = np.stack([X[tr][Y[tr] == c].mean(0) for c in classes]); C /= np.linalg.norm(C, axis=1, keepdims=True)
    te = test[Y[test] != "unsure"]
    pred = np.array(classes)[(X[te] @ C.T).argmax(1)]
    correct += (pred == Y[te]).sum(); total += len(te)
    pm_false += ((Y[te] == "received") & (pred == "meme")).sum(); pm_n += (Y[te] == "received").sum()
print(f"\nlearned from your folders (centroids, 5-fold): accuracy {correct / total:.3f}, photo called meme {pm_false / pm_n:.4f}")
