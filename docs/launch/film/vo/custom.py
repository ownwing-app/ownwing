"""Audition Qwen3-TTS's built-in speakers (1.7B CustomVoice) with a delivery instruction, when VoiceDesign does not
give the voice asked for (it would not make a deep male voice for this film). The chosen take becomes a clone
reference like a designed one (vo/voices/<voice>.wav + .json), so build.py clones every line from it.
Run: vo/run-gpu.sh custom.py <voice name> <speakers e.g. Ryan,Aiden> <audition text file> [seed]
Reads vo/voices/<voice>.instruct.txt; writes vo/voices/<voice>-<speaker>.wav + .json. Without speakers: lists them."""
import json, sys, time, torch, soundfile as sf
from qwen_tts import Qwen3TTSModel
from vocommon import HERE, TTS_LANG
device = "xpu" if hasattr(torch, "xpu") and torch.xpu.is_available() else "cpu"
model = Qwen3TTSModel.from_pretrained("Qwen/Qwen3-TTS-12Hz-1.7B-CustomVoice", device_map=device, dtype=torch.bfloat16)
print("speakers:", model.get_supported_speakers(), flush=True)
if len(sys.argv) < 4: sys.exit(0)
voice, speakers, text = sys.argv[1], sys.argv[2].split(","), open(sys.argv[3]).read().strip()
seed = int(sys.argv[4]) if len(sys.argv) > 4 else 1
instruct = (HERE / "voices" / f"{voice}.instruct.txt").read_text().strip()
for spk in speakers:
    torch.manual_seed(seed)
    if device == "xpu": torch.xpu.manual_seed(seed)
    t = time.time()
    wavs, sr = model.generate_custom_voice(text=text, language=TTS_LANG, speaker=spk, instruct=instruct)
    dst = HERE / "voices" / f"{voice}-{spk}.wav"; sf.write(dst, wavs[0], sr)
    json.dump({"voice": voice, "speaker": spk, "seed": seed, "sr": sr, "dur": round(len(wavs[0]) / sr, 2), "text": text, "instruct": instruct}, open(dst.with_suffix(".json"), "w"), indent=1)
    print(dst.name, round(len(wavs[0]) / sr, 1), "s", flush=True)
