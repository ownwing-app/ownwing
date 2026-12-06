# 0001 Smart-search model: SigLIP2 so400m + local query translation

Date: 2026-11-25. Status: accepted.

## Question
Which image-text model gives the best natural-language search over the owner's own library, typed
in English, French and Arabic, and runs well on the NAS (Intel Arc iGPU, OpenVINO)?

## Method (reproducible: `ml/bakeoff/bakeoff.py`)
- 4,000 photos sampled at random from the real catalogue (seed 20261125).
- 25 concepts that occur in this library (snow, a mosque, couscous or tajine, a graduation ceremony,
  Arabic calligraphy, a receipt, ...), each written in EN, FR and AR (`ml/bakeoff/concepts.json`).
- For each concept the top-10 of every model x language were pooled on one numbered contact sheet and
  judged by eye (`ml/bakeoff/labels.json`); precision@10 per model and language.
- Both towers exported to OpenVINO IR (FP16) and run on the iGPU.

## Results
| model | EN P@10 | FR P@10 | AR P@10 | iGPU throughput (incl. Python preprocessing) |
|---|---|---|---|---|
| **google/siglip2-so400m-patch16-384** | **0.92** | 0.75 | **0.66** | **17.1 img/s** |
| open_clip nllb-clip-large-siglip (v1) | 0.75 | 0.75 | 0.61 | 11.8 img/s |
| jinaai/jina-clip-v2 | not run: its remote code no longer loads on transformers 5 (removed `clip_loss`), and the weights are CC BY-NC |

Query translation with local Marian models (Helsinki-NLP opus-mt-fr-en / opus-mt-ar-en, CPU,
~100 ms per query), SigLIP2, averaging the original and translated text embeddings:

| | original | translated only | original + translated |
|---|---|---|---|
| FR | 0.75 | 0.83 | 0.82 |
| AR | 0.66 | 0.64 | 0.67 |

(The pool was built from untranslated queries, so the translated numbers are a lower bound.)

## Decision
- Embeddings: SigLIP2 so400m-patch16-384, 1152-d, FP16 on the iGPU, CPU fallback.
- Queries in French or Arabic (script/word detection) are also translated to English locally and
  the two text embeddings are averaged; English queries are embedded as typed (lower-cased,
  padded to 64 tokens as SigLIP requires).
- Revisit when a stronger multilingual SigLIP-family model appears; the bake-off script and labels
  are kept so a new candidate can be scored the same way in minutes.


## Update 2026-11-28: INT8 weights (docs/perf/2026-11-28-int8-check.json)
NNCF INT8 weight compression was measured against the FP16 export on 2,000 library photos and the
25 concepts in EN/FR/AR. The text tower keeps identical query vectors (cosine 0.9997) and now runs
INT8 (`models/ov/siglip2-int8/text.*`, half the memory, 38 ms per query). The image tower lost too
much (top-10 overlap 0.81, only ~10% faster) and stays FP16. The NLLB-CLIP export and the unused
bake-off downloads were deleted (12 GB).
