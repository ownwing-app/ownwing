"""Whisper large-v3-turbo on the Intel Arc GPU (torch XPU, transformers) for scoring takes and timing words.
Imported by score.py, langprob.py, words.py, word_check.py, cut_ctx.py inside qwen-tts-xpu:local (vo/run-gpu.sh).
Falls back to CPU when no XPU is visible. Language from VO_LANG (vocommon.ASR_LANG)."""
import numpy as np, torch
from transformers import pipeline
from vocommon import ASR_LANG

MODEL = "openai/whisper-large-v3-turbo"
_pipe = None


def pipe():
    global _pipe
    if _pipe is None:
        dev = "xpu" if hasattr(torch, "xpu") and torch.xpu.is_available() else "cpu"
        _pipe = pipeline("automatic-speech-recognition", model=MODEL, device=dev, torch_dtype=torch.float16 if dev == "xpu" else torch.float32)
    return _pipe


def transcribe(y16k):
    return pipe()({"raw": np.asarray(y16k, np.float32), "sampling_rate": 16000}, generate_kwargs={"language": ASR_LANG, "task": "transcribe"})["text"].strip()


def words(y16k):
    """[(word, start_s, end_s)] for 16 kHz mono audio. Starts after a pause run EARLY (inside the silence) and ends
    before a pause run LATE: fix them with silencedetect (words.py)."""
    out = pipe()({"raw": np.asarray(y16k, np.float32), "sampling_rate": 16000}, return_timestamps="word", generate_kwargs={"language": ASR_LANG, "task": "transcribe"})
    return [(c["text"].strip(), float(c["timestamp"][0]), float(c["timestamp"][1] if c["timestamp"][1] is not None else c["timestamp"][0]))
            for c in out["chunks"] if c["text"].strip()]


def transcribe_conf(y16k):
    """(text, mean token probability): the model's own confidence in its transcript, the naturalness proxy."""
    p = pipe(); m, fe = p.model, p.feature_extractor
    feats = fe(np.asarray(y16k, np.float32), sampling_rate=16000, return_tensors="pt").input_features.to(m.device, m.dtype)
    with torch.no_grad():
        g = m.generate(feats, language=ASR_LANG, task="transcribe", return_dict_in_generate=True, output_scores=True)
    sc = m.compute_transition_scores(g.sequences, g.scores, normalize_logits=True)[0].float().cpu().numpy()
    text = p.tokenizer.decode(g.sequences[0], skip_special_tokens=True).strip(); sc = sc[np.isfinite(sc)]
    return text, float(np.exp(sc).mean()) if len(sc) else 0.0
