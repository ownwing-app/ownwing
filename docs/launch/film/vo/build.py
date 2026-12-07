"""Render every line with the cloned voice, several seeds each (Qwen3-TTS 1.7B Base voice clone).
Run: vo/run-gpu.sh build.py <voice> <seeds e.g. 1,…,12> [line ids comma-separated]
Reference: vo/voices/<voice>.wav + .json {"text": what it says}. Writes vo/takes/<voice>/<id>-s<seed>.wav + .json.
Rules (references/narration.md): ≥ 8 seeds per line, ≥ 12 for short lines and brand names; full sentences only
(short isolated imperatives come out least native from a clone); skips takes that already exist (resumable)."""
import json, os, sys, time, torch, soundfile as sf
from qwen_tts import Qwen3TTSModel
from vocommon import HERE, TTS_LANG, script

voice = sys.argv[1]
seeds = [int(s) for s in (sys.argv[2] if len(sys.argv) > 2 else "1,2,3,4,5,6,7,8").split(",")]
only = set(sys.argv[3].split(",")) if len(sys.argv) > 3 else None
device = os.environ.get("DEVICE") or ("xpu" if hasattr(torch, "xpu") and torch.xpu.is_available() else "cpu")
ref = HERE / "voices" / f"{voice}.wav"; ref_text = json.load(open(ref.with_suffix(".json")))["text"]
out = HERE / "takes" / voice; out.mkdir(parents=True, exist_ok=True)
model = Qwen3TTSModel.from_pretrained("Qwen/Qwen3-TTS-12Hz-1.7B-Base", device_map=device, dtype=torch.bfloat16)
prompt = model.create_voice_clone_prompt(ref_audio=str(ref), ref_text=ref_text)
print(f"device={device} voice={voice} lang={TTS_LANG}", flush=True)
for lid, line in script().items():
    if only and lid not in only: continue
    for seed in seeds:
        path = out / f"{lid}-s{seed}.wav"
        if path.exists(): continue
        torch.manual_seed(seed)
        if device == "xpu": torch.xpu.manual_seed(seed)
        t = time.time()
        wavs, sr = model.generate_voice_clone(text=line["text"], language=TTS_LANG, voice_clone_prompt=prompt, temperature=0.7)
        sf.write(path, wavs[0], sr)
        json.dump({"line": lid, "seed": seed, "voice": voice, "text": line["text"], "dur": round(len(wavs[0]) / sr, 2), "gen_s": round(time.time() - t, 1)},
                  open(path.with_suffix(".json"), "w"), ensure_ascii=False, indent=1)
        print(f"{lid} s{seed} {len(wavs[0]) / sr:.1f}s gen={time.time() - t:.0f}s", flush=True)
