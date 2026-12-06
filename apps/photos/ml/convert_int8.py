"""INT8 weights for the SigLIP2 IR (NNCF weight compression, activations stay FP16). Writes
/models/ov/siglip2-int8 next to the FP16 export. Checked with bakeoff/int8_check.py (2026-11-28,
docs/perf): the text tower is kept (query vectors identical, cosine 0.9997, half the memory); the
image tower is not (top-10 overlap 0.81, only ~10% faster), so delete its vision.* after converting."""
import shutil
from pathlib import Path

import nncf
import openvino as ov

src, dst = Path("/models/ov/siglip2"), Path("/models/ov/siglip2-int8")
dst.mkdir(parents=True, exist_ok=True)
core = ov.Core()
for part in ("vision", "text"):
    m = nncf.compress_weights(core.read_model(src / f"{part}.xml"), mode=nncf.CompressWeightsMode.INT8_ASYM)
    ov.save_model(m, dst / f"{part}.xml", compress_to_fp16=True)
    print(part, "done", flush=True)
if (dst / "tokenizer").exists():
    shutil.rmtree(dst / "tokenizer")
shutil.copytree(src / "tokenizer", dst / "tokenizer")
for f in sorted(dst.iterdir()):
    print(f.name, f.stat().st_size >> 20 if f.is_file() else "", "MB")
