"""Voice design audition (Qwen3-TTS 1.7B VoiceDesign): one described voice, several seeds, for a human pick.
The chosen take becomes the CLONE REFERENCE for every line (build.py): "design once, then clone", so all lines share
one timbre. Run: vo/run-gpu.sh design.py <voice> <seeds e.g. 1,2,3,4> [audition text file]
Reads the description from vo/voices/<voice>.instruct.txt (a paragraph: age, origin, accent, register, role, pace,
and a "not …" list). Writes vo/voices/<voice>-design-s<seed>.wav + .json (text, instruct, seed).
After listening (the user decides), copy the chosen one to vo/voices/<voice>.wav and its .json (keep "text").
Example instruct that worked (Québec presenter): "A confident, warm woman in her late thirties to mid-forties from
Montréal, Québec — an experienced Radio-Canada presenter giving a keynote to a university audience. Authentic Québécois
French accent, natural and educated, not exaggerated. Rich, mid-to-low register, clear articulation, calm authority and
genuine warmth … Natural rhythm with purposeful pauses, a lively but unhurried pace. Not young, not airy, not breathy,
not theatrical, not robotic." """
import json, sys, time, torch, soundfile as sf
from qwen_tts import Qwen3TTSModel
from vocommon import HERE, TTS_LANG, script

voice = sys.argv[1]
seeds = [int(s) for s in (sys.argv[2] if len(sys.argv) > 2 else "1,2,3,4").split(",")]
instruct = (HERE / "voices" / f"{voice}.instruct.txt").read_text().strip()
if len(sys.argv) > 3: text = open(sys.argv[3]).read().strip()
else: text = " ".join(l["text"] for l in list(script().values())[:3])   # ~10 s of the film's own lines
device = "xpu" if hasattr(torch, "xpu") and torch.xpu.is_available() else "cpu"
model = Qwen3TTSModel.from_pretrained("Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign", device_map=device, dtype=torch.bfloat16)
for seed in seeds:
    torch.manual_seed(seed)
    if device == "xpu": torch.xpu.manual_seed(seed)
    t = time.time()
    wavs, sr = model.generate_voice_design(text=text, language=TTS_LANG, instruct=instruct, temperature=0.7)
    dst = HERE / "voices" / f"{voice}-design-s{seed}.wav"; sf.write(dst, wavs[0], sr)
    json.dump({"voice": voice, "seed": seed, "sr": sr, "dur": round(len(wavs[0]) / sr, 2), "gen_s": round(time.time() - t, 1), "text": text, "instruct": instruct},
              open(dst.with_suffix(".json"), "w"), ensure_ascii=False, indent=1)
    print(dst.name, round(len(wavs[0]) / sr, 1), "s", flush=True)
