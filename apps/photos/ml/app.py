"""photos-ml: the models behind Photos, on the Intel Arc iGPU through OpenVINO (CPU fallback).

Internal HTTP service (never exposed). Reads thumbnails directly from the shared, read-only /data.
  POST /embed/images {"paths": [...]}          -> {"vectors": [b64 f16 | null], "model": ...}
  POST /embed/text   {"text": "...", "lang"?}   -> {"vector": b64 f16, "lang": "...", "translated": "..."}
  POST /faces        {"paths": [...]}           -> {"faces": [[{box, score, landmarks, vector}]...]}
  POST /analyze      {"items": [{"path", "stages": ["embed","faces",...]}]}
                                                -> {"results": [{"embed": b64|null, "faces": [...]|null}]}
  GET  /health
Files' AI (apps/files/server/src/ai/, tools/agent/design/drive.md § AI as built) sends bytes and text, never paths:
  POST /files/embed    {"texts": [...], "kind": "passage"|"query"} -> {"vectors": [[f32...]], "model"}
  POST /files/query    {"text"}                  -> {"doc": [f32...], "img": [f32...]|null}  (e5 + SigLIP2's text tower)
  POST /files/picture  {"image": b64, "stages"}  -> {"img": [f32...]|null, "text": "..."}     (SigLIP2, PP-OCRv5)
  POST /files/generate {"system", "prompt", "max_tokens"} -> {"text"}   (GPU only: Qwen3-4B INT4, OpenVINO GenAI)
/analyze decodes each picture once and feeds every model asked for from that one decode (a JPEG is
decoded at a reduced scale straight from its DCT, just large enough for the biggest model input).
Two processes. This one answers searches with the small CPU models (query text tower, translation),
kept IDLE_CPU seconds after their last use. Pictures (/analyze, /embed/images, /faces) go to a worker
process that holds the GPU models and OCR: it starts on the first batch and exits IDLE_GPU seconds
after the last one, which is the only way to give the GPU driver's memory pool back (it lives as long
as its process), and a stuck GPU call costs only the worker, never the search side.
See docs/decisions/0001-search-model.md for the model choice.
"""
import base64, ctypes, gc, multiprocessing as mp, os, re, threading, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
import openvino as ov
from fastapi import FastAPI, HTTPException
from PIL import Image
from pydantic import BaseModel

MODELS = Path(os.environ.get("MODELS", "/models"))
DATA = Path(os.environ.get("DATA", "/data"))
DEVICE = os.environ.get("DEVICE", "GPU")
IDLE_GPU = int(os.environ.get("IDLE_GPU_SECONDS", os.environ.get("IDLE_SECONDS", "300")))
IDLE_CPU = int(os.environ.get("IDLE_CPU_SECONDS", "3600"))
CLIP_MODEL = "siglip2-so400m-patch16-384"
# the image tower stays FP16 (INT8 weights moved search results: 81% top-10 overlap, docs/perf);
# the text tower, loaded for an hour at a time, uses its INT8-weight copy when present (identical
# query vectors, cosine 0.9997, half the memory)
CLIP_DIR = MODELS / "ov" / "siglip2"
TEXT_DIR = next((MODELS / "ov" / d for d in ("siglip2-int8", "siglip2") if (MODELS / "ov" / d / "text.xml").exists()), CLIP_DIR)

core = ov.Core()
core.set_property({"CACHE_DIR": str(MODELS / "ov-cache")})
pool = ThreadPoolExecutor(6)
lock = threading.Lock()
# All GPU work (compiling and running models) happens one request at a time: compiling one model
# while another runs async inference deadlocked the OpenVINO GPU plugin (seen 2026-11-26).
gpu = threading.Lock()
state = {"busy_since": None}
ROLE = os.environ.get("ML_ROLE", "server")  # "worker" in the picture process
loaded: dict = {}
used: dict = {}  # model name -> last use (unix seconds)
WATCHDOG = int(os.environ.get("WATCHDOG_SECONDS", "150"))


def device():
    return DEVICE if DEVICE in core.available_devices else "CPU"


def get(name, loader):
    with lock:
        used[name] = time.time()
        if name not in loaded:
            t0 = time.time()
            loaded[name] = loader()
            print(f"loaded {name} in {time.time() - t0:.1f}s", flush=True)
        return loaded[name]


def reaper():
    """Server side: unload the search models after IDLE_CPU, stop the picture worker after IDLE_GPU."""
    while True:
        time.sleep(10)
        with lock:
            now = time.time()
            gone = [n for n in loaded if now - used.get(n, 0) > IDLE_CPU]
            for n in gone:
                del loaded[n]
        if gone:
            release_memory()
            print(f"idle: unloaded {', '.join(gone)}", flush=True)
        worker.stop_if_idle()


_libc = ctypes.CDLL("libc.so.6")


def release_memory():
    """Give freed memory back to the system: Python's garbage, then glibc's free lists."""
    gc.collect()
    try:
        _libc.malloc_trim(0)
    except Exception:
        pass


class gpu_work:
    def __enter__(self):
        gpu.acquire()
        state["busy_since"] = time.time()

    def __exit__(self, *a):
        state["busy_since"] = None
        gpu.release()




def b64f16(v):
    return base64.b64encode(np.asarray(v, dtype=np.float16).tobytes()).decode()


def norm(v):
    v = np.asarray(v, dtype=np.float32)
    return v / max(np.linalg.norm(v), 1e-9)


def safe_path(p):
    q = (DATA / p).resolve()
    if not str(q).startswith(str(DATA.resolve()) + "/"):
        raise HTTPException(400, "path outside data")
    return q


# ---------------- SigLIP2 ----------------
# the image tower (big, GPU) and the text tower (CPU, used by every search) load and unload apart
def load_clip_vision():
    return core.compile_model(core.read_model(CLIP_DIR / "vision.xml"), device(), {"PERFORMANCE_HINT": "THROUGHPUT", "PERFORMANCE_HINT_NUM_REQUESTS": "4"})


def load_clip_text():
    from transformers import AutoTokenizer
    txt = core.compile_model(core.read_model(TEXT_DIR / "text.xml"), "CPU", {"PERFORMANCE_HINT": "LATENCY"})
    return txt, AutoTokenizer.from_pretrained(TEXT_DIR / "tokenizer")


def clip_input(im):
    """A decoded RGB picture -> the 384 x 384 tensor SigLIP2 expects."""
    a = (np.asarray(im.resize((384, 384), Image.BICUBIC), dtype=np.float32) / 255.0 - 0.5) / 0.5
    return a.transpose(2, 0, 1)


def open_rgb(path, need):
    """Decode a picture just large enough for `need` pixels on its long side (JPEG: straight from the
    DCT at 1/2, 1/4 or 1/8 scale, much cheaper than a full decode followed by a resize)."""
    im = Image.open(path)
    if im.format == "JPEG":
        im.draft("RGB", (need, need))
    return im.convert("RGB")


# a compiled model called directly shares one inference request: two searches (or a search and the
# server warming its prompts) at the same moment must take turns (38 ms each)
text_lock = threading.Lock()


def text_vec(text):
    txt, tok = get("clip-text", load_clip_text)
    ids = tok([text.lower()], padding="max_length", max_length=64, truncation=True)["input_ids"]
    with text_lock:
        return norm(txt({0: np.asarray(ids, dtype=np.int64)})[0][0])


# ---------------- query translation (local Marian MT) ----------------
AR = re.compile(r"[؀-ۿ]")
FR_HINT = re.compile(r"[éèêëàâîïôûùüçœ]|\b(le|la|les|des|une|un|du|de|au|aux|et|avec|sur|dans|chez|nuit|plage|neige|mer|chat|chien|fête|gâteau|voiture|montagne|soleil|coucher|enfant|mariage|ville|photo|sous)\b", re.I)
EN_HINT = re.compile(r"\b(the|a|an|of|with|at|on|in|and|my|photo|picture|night|beach|snow|cat|dog|car)\b", re.I)


def detect_lang(text):
    if AR.search(text):
        return "ar"
    fr, en = len(FR_HINT.findall(text)), len(EN_HINT.findall(text))
    return "fr" if fr > en else "en"


def load_mt(lang):
    def f():
        from transformers import AutoTokenizer, MarianMTModel
        import torch
        torch.set_num_threads(4)
        name = f"Helsinki-NLP/opus-mt-{lang}-en"
        return AutoTokenizer.from_pretrained(name), MarianMTModel.from_pretrained(name).eval()
    return f


_mt_cache: dict = {}


def translate(text, lang):
    key = (lang, text)
    if key in _mt_cache:
        return _mt_cache[key]
    import torch
    tok, m = get(f"mt-{lang}", load_mt(lang))
    with text_lock, torch.no_grad():
        out = m.generate(**tok([text], return_tensors="pt"), max_new_tokens=48)
    t = tok.batch_decode(out, skip_special_tokens=True)[0]
    if len(_mt_cache) > 2000:
        _mt_cache.clear()
    _mt_cache[key] = t
    return t


# ---------------- faces: SCRFD-10G + ArcFace (InsightFace buffalo_l) ----------------
DET_SIZE = 960
ARC_REF = np.array([[38.2946, 51.6963], [73.5318, 51.5014], [56.0252, 71.7366], [41.5493, 92.3655], [70.7299, 92.2041]], dtype=np.float32)


def load_faces():
    src = MODELS / "faces"
    dm = core.read_model(src / "det_10g.onnx")
    dm.reshape([1, 3, DET_SIZE, DET_SIZE])
    rm = core.read_model(src / "w600k_r50.onnx")
    rm.reshape([1, 3, 112, 112])
    det = core.compile_model(dm, device())
    rec = core.compile_model(rm, device())
    return det, rec


def nms(boxes, scores, thr=0.4):
    order = scores.argsort()[::-1]
    keep = []
    while order.size:
        i = order[0]
        keep.append(i)
        xx1 = np.maximum(boxes[i, 0], boxes[order[1:], 0]); yy1 = np.maximum(boxes[i, 1], boxes[order[1:], 1])
        xx2 = np.minimum(boxes[i, 2], boxes[order[1:], 2]); yy2 = np.minimum(boxes[i, 3], boxes[order[1:], 3])
        inter = np.maximum(0, xx2 - xx1) * np.maximum(0, yy2 - yy1)
        a = (boxes[i, 2] - boxes[i, 0]) * (boxes[i, 3] - boxes[i, 1])
        b = (boxes[order[1:], 2] - boxes[order[1:], 0]) * (boxes[order[1:], 3] - boxes[order[1:], 1])
        order = order[1:][inter / (a + b - inter + 1e-9) <= thr]
    return keep


def detect(det, im):
    w, h = im.size
    s = DET_SIZE / max(w, h)
    nw, nh = int(round(w * s)), int(round(h * s))
    canvas = np.zeros((DET_SIZE, DET_SIZE, 3), dtype=np.float32)
    canvas[:nh, :nw] = np.asarray(im.resize((nw, nh), Image.BILINEAR), dtype=np.float32)
    blob = ((canvas - 127.5) / 128.0).transpose(2, 0, 1)[None]
    outs = det({0: blob})
    outs = [outs[o] for o in det.outputs]
    boxes_all, scores_all, kps_all = [], [], []
    for k, stride in enumerate((8, 16, 32)):
        scores = outs[k].reshape(-1)
        bbox = outs[k + 3].reshape(-1, 4) * stride
        kps = outs[k + 6].reshape(-1, 10) * stride
        fh, fw = DET_SIZE // stride, DET_SIZE // stride
        centers = np.stack(np.mgrid[:fh, :fw][::-1], axis=-1).reshape(-1, 2).astype(np.float32) * stride
        centers = np.repeat(centers, 2, axis=0)
        ok = scores >= 0.5
        if not ok.any():
            continue
        c = centers[ok]
        b = np.concatenate([c - bbox[ok, :2], c + bbox[ok, 2:]], axis=1)
        kp = (c[:, None, :] + kps[ok].reshape(-1, 5, 2))
        boxes_all.append(b); scores_all.append(scores[ok]); kps_all.append(kp)
    if not boxes_all:
        return []
    boxes = np.concatenate(boxes_all) / s; scores = np.concatenate(scores_all); kps = np.concatenate(kps_all) / s
    keep = nms(boxes, scores)
    return [(boxes[i], float(scores[i]), kps[i]) for i in keep]


def similarity(src, dst):
    # Umeyama: least-squares similarity transform mapping src points onto dst
    mu_s, mu_d = src.mean(0), dst.mean(0)
    s, d = src - mu_s, dst - mu_d
    cov = d.T @ s / len(src)
    u, sig, vt = np.linalg.svd(cov)
    r = u @ vt
    if np.linalg.det(r) < 0:
        u[:, -1] *= -1
        r = u @ vt
    scale = sig.sum() / (s ** 2).sum() * len(src)
    t = mu_d - scale * r @ mu_s
    return np.hstack([scale * r, t[:, None]])


def align(im, kps):
    m = similarity(kps.astype(np.float32), ARC_REF)
    inv = np.linalg.inv(np.vstack([m, [0, 0, 1]]))[:2]
    return im.transform((112, 112), Image.AFFINE, inv.flatten().tolist(), resample=Image.BILINEAR)


def faces_for(path):
    return faces_in(Image.open(path).convert("RGB"), 2560)


def faces_in(im, full):
    """Faces in a decoded picture. `full` is the long side the picture was meant to have (the size
    limit for a face is set in those pixels, so a reduced decode keeps the same rule)."""
    det, rec = get("faces", load_faces)
    w, h = im.size
    min_px = 24 * max(w, h) / max(full, 1)
    out = []
    for box, score, kps in detect(det, im):
        bw, bh = box[2] - box[0], box[3] - box[1]
        if min(bw, bh) < min_px:  # too small to recognise reliably
            continue
        crop = align(im, kps)
        blob = ((np.asarray(crop, dtype=np.float32) - 127.5) / 127.5).transpose(2, 0, 1)[None]
        vec = norm(rec({0: blob})[0][0])
        out.append({
            "box": [float(max(0.0, box[0] / w)), float(max(0.0, box[1] / h)), float(min(1.0, bw / w)), float(min(1.0, bh / h))],
            "score": score,
            "landmarks": (np.asarray(kps) / [w, h]).round(4).astype(float).tolist(),
            "vector": base64.b64encode(vec.astype(np.float32).tobytes()).decode(),
        })
    return out


# ---------------- text in pictures: PP-OCRv5 mobile (detection + Latin and Arabic recognition) ----
# Runs on the CPU with a few threads: the models are small (20 MB together) and only pictures likely
# to hold text are sent (the server gates on what it already knows), so the GPU stays free.
OCR = MODELS / "ocr"
OCR_THREADS = os.environ.get("OCR_THREADS", "4")
REC_H = 48


def load_ocr():
    import yaml

    def compile_(p):
        return core.compile_model(core.read_model(p / "inference.onnx"), "CPU", {"PERFORMANCE_HINT": "LATENCY", "INFERENCE_NUM_THREADS": OCR_THREADS})

    def charset(p):
        chars = yaml.safe_load(open(p / "inference.yml"))["PostProcess"]["character_dict"]
        return ["\0"] + [str(c) for c in chars] + [" "]  # CTC blank first; PaddleOCR adds the space last
    return {"det": compile_(OCR / "det"), "latin": (compile_(OCR / "latin"), charset(OCR / "latin")), "arabic": (compile_(OCR / "arabic"), charset(OCR / "arabic"))}


def text_boxes(det, rgb):
    """DB text detection: quadrilaterals (4 x 2, in picture pixels) around lines of text."""
    import cv2
    h, w = rgb.shape[:2]
    s = min(1.0, 960 / max(h, w))
    nh, nw = max(32, int(round(h * s / 32)) * 32), max(32, int(round(w * s / 32)) * 32)
    x = cv2.resize(rgb, (nw, nh)).astype(np.float32) / 255.0
    x = ((x - [0.485, 0.456, 0.406]) / [0.229, 0.224, 0.225]).transpose(2, 0, 1)[None].astype(np.float32)
    prob = det({0: x})[0][0, 0]
    mask = (prob > 0.3).astype(np.uint8)
    contours, _ = cv2.findContours(mask, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
    out = []
    for c in contours[:1000]:
        if cv2.contourArea(c) < 9:
            continue
        rect = cv2.minAreaRect(c)
        (cx, cy), (rw, rh), ang = rect
        if min(rw, rh) < 3:
            continue
        m = np.zeros_like(mask)
        cv2.fillPoly(m, [c], 1)
        if prob[m.astype(bool)].mean() < 0.6:
            continue
        # unclip: grow the box by area * 1.5 / perimeter on every side, like DBPostProcess
        d = rw * rh * 1.5 / (2 * (rw + rh))
        box = cv2.boxPoints(((cx, cy), (rw + 2 * d, rh + 2 * d), ang))
        box[:, 0] *= w / nw
        box[:, 1] *= h / nh
        out.append(box)
    return out


def order_box(b):
    """Corners as top-left, top-right, bottom-right, bottom-left."""
    s, d = b.sum(1), np.diff(b, axis=1)[:, 0]
    return np.array([b[np.argmin(s)], b[np.argmin(d)], b[np.argmax(s)], b[np.argmax(d)]], dtype=np.float32)


def crop_line(rgb, box):
    import cv2
    b = order_box(box)
    bw = int(max(np.linalg.norm(b[0] - b[1]), np.linalg.norm(b[2] - b[3])))
    bh = int(max(np.linalg.norm(b[0] - b[3]), np.linalg.norm(b[1] - b[2])))
    if bw < 2 or bh < 2:
        return None
    m = cv2.getPerspectiveTransform(b, np.array([[0, 0], [bw, 0], [bw, bh], [0, bh]], dtype=np.float32))
    crop = cv2.warpPerspective(rgb, m, (bw, bh), borderMode=cv2.BORDER_REPLICATE)
    if crop_is_vertical(b):  # a vertical line: turn it to read left to right
        crop = np.rot90(crop)
    return crop


def crop_is_vertical(b):
    bw = max(np.linalg.norm(b[0] - b[1]), np.linalg.norm(b[2] - b[3]))
    bh = max(np.linalg.norm(b[0] - b[3]), np.linalg.norm(b[1] - b[2]))
    return bh > bw * 1.5


def recognise(model, chars, crop):
    """CTC greedy decoding: (text, mean confidence, words), where words are (start, end) fractions of
    the crop's width, left to right, from the frames where each word's characters were emitted."""
    import cv2
    h, w = crop.shape[:2]
    nw = int(min(3200, max(16, round(w * REC_H / h))))
    x = (cv2.resize(crop, (nw, REC_H)).astype(np.float32) / 255.0 - 0.5) / 0.5
    probs = model({0: x.transpose(2, 0, 1)[None].astype(np.float32)})[0][0]
    idx, conf = probs.argmax(1), probs.max(1)
    T = max(1, len(idx))
    emitted, prev = [], -1  # (char, first frame, last frame, confidence)
    for f, (i, c) in enumerate(zip(idx, conf)):
        if i != prev and i != 0 and i < len(chars):
            emitted.append([chars[i], f, f, c])
        elif i == prev and i != 0 and emitted:
            emitted[-1][2] = f
        prev = i
    words, cur = [], None
    for ch, a, b, _ in emitted:
        if ch.isspace():
            if cur:
                words.append(cur)
            cur = None
        elif cur is None:
            cur = [a, b]
        else:
            cur[1] = b
    if cur:
        words.append(cur)
    text = " ".join("".join(e[0] for e in emitted).split())
    spans = [(round(a / T, 4), round(min(T, b + 1) / T, 4)) for a, b in words]
    return text, float(np.mean([e[3] for e in emitted])) if emitted else 0.0, spans


AR_CHARS = re.compile(r"[\u0600-\u06ff]")


def ocr_in(im):
    """The text lines in a decoded picture, top to bottom: text, language, mean confidence, and where
    it sits, for selecting it on the photo: `q` the line's corners in reading order (top-left,
    top-right, bottom-right, bottom-left) as fractions of the picture, `w` each word's (start, end)
    along the line, as fractions of its width, left to right on the picture."""
    m = get("ocr", load_ocr)
    rgb = np.asarray(im)
    H, W = rgb.shape[:2]
    lines = []
    for box in text_boxes(m["det"], rgb):
        crop = crop_line(rgb, box)
        if crop is None:
            continue
        text, conf, words = recognise(*m["latin"], crop)
        lang = "latin"
        if conf < 0.75:
            # weak as Latin script: try Arabic, keep the better reading (Arabic comes out in visual
            # order, right to left, so it is turned around; its words then run right to left)
            ar, ar_conf, ar_words = recognise(*m["arabic"], crop)
            if ar_conf > conf and AR_CHARS.search(ar):
                text, conf, lang, words = ar[::-1], ar_conf, "arabic", ar_words[::-1]
        if text and conf >= 0.5:
            b = order_box(box)
            if crop_is_vertical(b):
                b = b[[1, 2, 3, 0]]  # crop_line turned it a quarter: its top edge is the box's right one
            q = [round(float(v), 4) for pt in b for v in (min(1.0, max(0.0, pt[0] / W)), min(1.0, max(0.0, pt[1] / H)))]
            y, x = float(box[:, 1].mean()), float(box[:, 0].min())
            line = {"text": text, "lang": lang, "conf": round(conf, 3), "q": q}
            if len(words) == len(text.split()):
                line["w"] = words
            lines.append((y, x, line))
    lines.sort(key=lambda t: (round(t[0] / 12), t[1]))
    return [l for _, _, l in lines]


# ---------------- a written description: Florence-2-base (0.23B, MIT), PyTorch on the CPU ----------
# One English description per real photo, for search and the details panel. The server sends only
# real photos (no screenshots, no extra shots of a burst) and the existing library only at night.
CAPTION_MODEL = "florence-community/Florence-2-base"
CAPTION_REV = "00921df66db728a9ceb750f5eca43e5c203a2051"
CAPTION_THREADS = int(os.environ.get("CAPTION_THREADS", "4"))
BOILER = re.compile(r"^(the image (shows|is|depicts|features)|this image (shows|is)|in this image,?|the photo (shows|is))\s+", re.I)


def load_caption():
    import torch
    from transformers import AutoModelForImageTextToText, AutoProcessor
    torch.set_num_threads(CAPTION_THREADS)
    proc = AutoProcessor.from_pretrained(CAPTION_MODEL, revision=CAPTION_REV)
    model = AutoModelForImageTextToText.from_pretrained(CAPTION_MODEL, revision=CAPTION_REV, dtype=torch.float32).eval()
    return proc, model


def caption_in(im):
    """Two sentences at most about what the picture shows ("a selfie of a young man with curly hair...")."""
    import torch
    proc, model = get("caption", load_caption)
    with torch.inference_mode():
        inp = proc(text="<MORE_DETAILED_CAPTION>", images=im, return_tensors="pt")
        out = model.generate(**inp, max_new_tokens=64, num_beams=1, do_sample=False)
    text = proc.batch_decode(out, skip_special_tokens=True)[0].strip()
    text = BOILER.sub("", text)
    sentences = re.split(r"(?<=[.!?])\s+", text)
    text = " ".join(sentences[:2]).strip()
    # a sentence cut by the token limit loses its broken end
    if text and text[-1] not in ".!?" and len(sentences) > 1:
        text = " ".join(sentences[:1])
    return text[:1].upper() + text[1:] if text else None


# ---------------- Files: documents' words (multilingual-e5-small, PyTorch on the CPU) ----------------
# Downloaded once into /models/text/multilingual-e5-small (docs/operations.md § ML models). Its
# vectors are named by FILES_TEXT_MODEL: Files re-embeds everything when the name changes.
E5_DIR = MODELS / "text" / "multilingual-e5-small"
FILES_TEXT_MODEL = "multilingual-e5-small"
E5_THREADS = int(os.environ.get("E5_THREADS", "4"))
e5_lock = threading.Lock()


def load_e5():
    import torch
    from transformers import AutoModel, AutoTokenizer
    torch.set_num_threads(E5_THREADS)
    return AutoTokenizer.from_pretrained(E5_DIR), AutoModel.from_pretrained(E5_DIR).eval()


def e5_vecs(texts, kind):
    """e5 wants "query: " before a question and "passage: " before what it is matched against;
    the vector is the mean of the last layer over the real tokens, normalised."""
    import torch
    tok, model = get("files-text", load_e5)
    out = []
    with e5_lock, torch.inference_mode():
        for i in range(0, len(texts), 16):
            batch = [f"{kind}: {t}" for t in texts[i:i + 16]]
            enc = tok(batch, padding=True, truncation=True, max_length=512, return_tensors="pt")
            h = model(**enc).last_hidden_state
            m = enc["attention_mask"].unsqueeze(-1).float()
            v = (h * m).sum(1) / m.sum(1).clamp(min=1e-9)
            v = torch.nn.functional.normalize(v, dim=-1)
            out.extend(v.numpy().astype(np.float32))
    return out


def as_list(v):
    return [round(float(x), 6) for x in np.asarray(v, dtype=np.float32)]


def from_b64f16(s):
    return np.frombuffer(base64.b64decode(s), dtype=np.float16).astype(np.float32)


# ---------------- Files: the local language model (GPU only) ----------------
# OpenVINO/Qwen3-4B-int4-ov (Apache-2.0), in /models/llm/qwen3-4b-int4-ov. It runs in the picture
# worker, so it shares the GPU lock and its memory goes back when the worker stops when idle.
LLM_DIR = MODELS / "llm" / "qwen3-4b-int4-ov"


def llm_ready():
    return DEVICE == "GPU" and "GPU" in core.available_devices and (LLM_DIR / "openvino_model.xml").exists()


def load_llm():
    import openvino_genai as og
    return og.LLMPipeline(str(LLM_DIR), "GPU", CACHE_DIR=str(MODELS / "ov-cache"))


def generate_local(msg):
    import openvino_genai as og
    pipe = get("llm", load_llm)
    cfg = og.GenerationConfig()
    cfg.max_new_tokens = int(msg.get("max_tokens", 400))
    cfg.do_sample = False
    with gpu_work():
        pipe.start_chat(msg.get("system", ""))
        try:
            # Qwen3 answers at once with /no_think (no reasoning trace first)
            out = pipe.generate(msg["prompt"] + "\n/no_think", cfg)
        finally:
            pipe.finish_chat()
    return str(out)


# ---------------- HTTP ----------------
app = FastAPI(title="photos-ml")


class Paths(BaseModel):
    paths: list[str]


class Text(BaseModel):
    text: str
    lang: str | None = None


class Item(BaseModel):
    path: str
    stages: list[str]
    full: int = 2560  # the long side of the original preview, for size rules


class Items(BaseModel):
    items: list[Item]


@app.get("/health")
def health():
    files = {"text": (E5_DIR / "config.json").exists(), "llm": llm_ready(), "model": f"{FILES_TEXT_MODEL}+{CLIP_MODEL}"}
    return {"ok": True, "device": device(), "loaded": list(loaded), "worker": worker.alive(), "devices": core.available_devices, "vision": CLIP_DIR.name, "text": TEXT_DIR.name, "files": files}


# the decode size each stage needs on the long side; the biggest asked for wins
NEED = {"embed": 384, "faces": DET_SIZE, "ocr": 1600, "caption": 768}


def analyze_local(items):
    """Worker side: decode each picture once, run every stage it asked for. items: [{path, stages, full}]."""
    def decode(k):
        it = items[k]
        try:
            return open_rgb(it["path"], max(NEED.get(s, 384) for s in it["stages"]))
        except Exception as e:
            print(f"analyze: cannot read {it['path']}: {e}", flush=True)
            return None
    images = list(pool.map(decode, range(len(items))))
    results = [{} for _ in items]
    with gpu_work():
        # embeddings: every picture that asked, through the async queue in one go
        want = [k for k, it in enumerate(items) if "embed" in it["stages"] and images[k] is not None]
        if want:
            vis = get("clip-vision", load_clip_vision)
            tensors = dict(zip(want, pool.map(lambda k: clip_input(images[k]), want)))
            q = ov.AsyncInferQueue(vis, 4)

            def done(req, k):
                try:
                    results[k]["embed"] = b64f16(norm(req.get_output_tensor(0).data[0]))
                except Exception as e:
                    print(f"embed callback {k}: {e}", flush=True)
            q.set_callback(done)
            for k in want:
                q.start_async({0: tensors[k][None]}, k)
            q.wait_all()
        for k, it in enumerate(items):
            if "faces" in it["stages"] and images[k] is not None:
                try:
                    results[k]["faces"] = faces_in(images[k], it.get("full", 2560))
                except Exception as e:
                    print(f"faces {it['path']}: {e}", flush=True)
    for k, it in enumerate(items):
        if "ocr" in it["stages"] and images[k] is not None:
            try:
                results[k]["ocr"] = ocr_in(images[k])
            except Exception as e:
                print(f"ocr {it['path']}: {e}", flush=True)
        if "caption" in it["stages"] and images[k] is not None:
            try:
                results[k]["caption"] = caption_in(images[k])
            except Exception as e:
                print(f"caption {it['path']}: {e}", flush=True)
    for r, it in zip(results, items):
        for st in it["stages"]:
            r.setdefault(st, None)
    return results


def worker_main(conn):
    """The picture process: answer batches until told to stop (or killed by the watchdog)."""
    print("worker: started", flush=True)
    while True:
        try:
            msg = conn.recv()
        except EOFError:
            break
        if msg is None:
            break
        try:
            if isinstance(msg, dict) and msg.get("op") == "generate":
                conn.send(("ok", generate_local(msg)))
                continue
            conn.send(("ok", analyze_local(msg)))
        except Exception as e:
            conn.send(("error", repr(e)))
    print("worker: stopping", flush=True)


class Worker:
    """The server's handle on the picture process: one batch at a time, started on demand,
    stopped when idle, killed (and the batch failed) when a call outlives WATCHDOG."""

    def __init__(self):
        self.proc, self.conn, self.last = None, None, 0.0
        self.lock = threading.Lock()

    def _start(self):
        ctx = mp.get_context("spawn")
        self.conn, child = ctx.Pipe()
        os.environ["ML_ROLE"] = "worker"  # the child imports this module without the server's threads
        try:
            self.proc = ctx.Process(target=worker_main, args=(child,), daemon=True)
            self.proc.start()
        finally:
            os.environ["ML_ROLE"] = "server"
        child.close()

    def run(self, items):
        with self.lock:
            if self.proc is None or not self.proc.is_alive():
                self._start()
            self.last = time.time()
            state["busy_since"] = time.time()
            try:
                self.conn.send(items)
                if not self.conn.poll(WATCHDOG):
                    print(f"watchdog: a batch ran over {WATCHDOG}s; stopping the worker", flush=True)
                    self._kill()
                    raise HTTPException(503, "the picture worker got stuck and was restarted")
                kind, res = self.conn.recv()
            except (EOFError, BrokenPipeError, OSError):
                self._kill()
                raise HTTPException(503, "the picture worker stopped; try again")
            finally:
                state["busy_since"] = None
                self.last = time.time()
            if kind != "ok":
                raise HTTPException(500, res)
            return res

    def _kill(self):
        if self.proc is not None:
            self.proc.kill()
            self.proc.join(5)
        self.proc, self.conn = None, None

    def stop_if_idle(self):
        if self.proc is None or time.time() - self.last < IDLE_GPU or not self.lock.acquire(blocking=False):
            return
        try:
            try:
                self.conn.send(None)
                self.proc.join(15)
            except Exception:
                pass
            self._kill()
            print("idle: picture worker stopped (GPU memory given back)", flush=True)
        finally:
            self.lock.release()

    def alive(self):
        return self.proc is not None and self.proc.is_alive()


worker = Worker()
if ROLE == "server":
    threading.Thread(target=reaper, daemon=True).start()


def items_of(b: Items):
    return [{"path": str(safe_path(i.path)), "stages": i.stages, "full": i.full} for i in b.items]


@app.post("/analyze")
def analyze(b: Items):
    return {"model": CLIP_MODEL, "results": worker.run(items_of(b))}


@app.post("/embed/images")
def embed_images(b: Paths):
    res = worker.run([{"path": str(safe_path(p)), "stages": ["embed"], "full": 2560} for p in b.paths])
    return {"model": CLIP_MODEL, "vectors": [r.get("embed") for r in res]}


@app.post("/embed/text")
def embed_text(b: Text):
    text = b.text.strip()[:300]
    if not text:
        raise HTTPException(400, "empty query")
    lang = b.lang or detect_lang(text)
    v = text_vec(text)
    translated = None
    if lang in ("fr", "ar"):
        try:
            translated = translate(text, lang)
            v = norm(v + text_vec(translated))
        except Exception as e:  # translation is a bonus; never fail the search for it
            print(f"translate failed: {e}", flush=True)
    return {"model": CLIP_MODEL, "vector": b64f16(v), "lang": lang, "translated": translated}


@app.post("/faces")
def faces(b: Paths):
    res = worker.run([{"path": str(safe_path(p)), "stages": ["faces"], "full": 2560} for p in b.paths])
    return {"faces": [r.get("faces") for r in res]}


# ---------------- Files ----------------
class FilesTexts(BaseModel):
    texts: list[str]
    kind: str = "passage"


class FilesQuery(BaseModel):
    text: str


class FilesPicture(BaseModel):
    image: str
    stages: list[str]


class FilesGenerate(BaseModel):
    system: str = ""
    prompt: str
    max_tokens: int = 400


@app.post("/files/embed")
def files_embed(b: FilesTexts):
    if b.kind not in ("passage", "query"):
        raise HTTPException(400, "kind is passage or query")
    if len(b.texts) > 64:
        raise HTTPException(413, "at most 64 texts")
    return {"model": FILES_TEXT_MODEL, "vectors": [as_list(v) for v in e5_vecs([t[:4000] for t in b.texts], b.kind)]}


@app.post("/files/query")
def files_query(b: FilesQuery):
    text = b.text.strip()[:300]
    if not text:
        raise HTTPException(400, "empty query")
    doc = e5_vecs([text], "query")[0]
    img = None
    try:
        img = from_b64f16(embed_text(Text(text=text))["vector"])
    except Exception as e:  # the picture side is a bonus: documents still answer
        print(f"files query: picture side: {e}", flush=True)
    return {"doc": as_list(doc), "img": as_list(img) if img is not None else None}


@app.post("/files/picture")
def files_picture(b: FilesPicture):
    stages = [s for s in b.stages if s in ("embed", "ocr")]
    if not stages:
        raise HTTPException(400, "stages: embed, ocr")
    raw = base64.b64decode(b.image)
    if len(raw) > 64 << 20:
        raise HTTPException(413, "too big")
    import tempfile
    fd, path = tempfile.mkstemp(prefix="files-", dir="/tmp")
    try:
        with os.fdopen(fd, "wb") as f:
            f.write(raw)
        r = worker.run([{"path": path, "stages": stages, "full": 2560}])[0]
    finally:
        os.unlink(path)
    img = from_b64f16(r["embed"]) if r.get("embed") else None
    text = "\n".join(l["text"] for l in (r.get("ocr") or []))
    return {"img": as_list(img) if img is not None else None, "text": text}


@app.post("/files/generate")
def files_generate(b: FilesGenerate):
    if not llm_ready():
        raise HTTPException(409, "no GPU language model")
    return {"text": worker.run({"op": "generate", "system": b.system, "prompt": b.prompt[:24000], "max_tokens": min(b.max_tokens, 800)})}
