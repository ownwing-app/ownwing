"""Audition candidates for a voice without an ear: Qwen3-TTS CustomVoice speakers (with a delivery instruction) and
VoiceDesign briefs, all reading the same text, written to vo/auditions/work/<name>.wav + .json (text, how made), ready for
score.py (WER, Whisper confidence, pace, f0) and prosody.py. Candidates: vo/auditions/candidates.json
  {"text": "...", "custom": {"name": ["speaker", "instruct"]}, "design": {"name": ["instruct", [seeds]]}}
Run: VO_LANG=en vo/run-gpu.sh audition.py [custom|design|all]"""
import json, sys, time, torch, soundfile as sf
from qwen_tts import Qwen3TTSModel
from vocommon import HERE, TTS_LANG

mode = sys.argv[1] if len(sys.argv) > 1 else "all"
C = json.load(open(HERE / "auditions" / "candidates.json")); text = C["text"]
out = HERE / "auditions" / "work"; out.mkdir(parents=True, exist_ok=True)
device = "xpu" if hasattr(torch, "xpu") and torch.xpu.is_available() else "cpu"


def save(name, wav, sr, meta):
    dst = out / f"{name}.wav"; sf.write(dst, wav, sr)
    json.dump({"text": text, "sr": sr, "dur": round(len(wav) / sr, 2), **meta}, open(dst.with_suffix(".json"), "w"), indent=1)
    print(name, round(len(wav) / sr, 1), "s", flush=True)


def seeded(seed):
    torch.manual_seed(seed)
    if device == "xpu": torch.xpu.manual_seed(seed)


if mode in ("custom", "all"):
    m = Qwen3TTSModel.from_pretrained("Qwen/Qwen3-TTS-12Hz-1.7B-CustomVoice", device_map=device, dtype=torch.bfloat16)
    for name, (spk, ins) in C["custom"].items():
        if (out / f"{name}.wav").exists(): continue
        seeded(1); w, sr = m.generate_custom_voice(text=text, language=TTS_LANG, speaker=spk, instruct=ins)
        save(name, w[0], sr, {"how": "custom", "speaker": spk, "instruct": ins})
    del m
if mode in ("design", "all"):
    m = Qwen3TTSModel.from_pretrained("Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign", device_map=device, dtype=torch.bfloat16)
    for name, (ins, seeds) in C["design"].items():
        for s in seeds:
            if (out / f"{name}-s{s}.wav").exists(): continue
            seeded(s); w, sr = m.generate_voice_design(text=text, language=TTS_LANG, instruct=ins, temperature=0.7)
            save(f"{name}-s{s}", w[0], sr, {"how": "design", "seed": s, "instruct": ins})
