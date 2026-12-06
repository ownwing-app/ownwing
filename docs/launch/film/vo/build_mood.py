"""Render lines in a MOOD with the same cloned voice. The Qwen3-TTS clone API has NO instruct input
(generate_voice_clone(text, language, ref_audio, ref_text, x_vector_only_mode, voice_clone_prompt…); instruct exists
only in generate_custom_voice / generate_voice_design), so the delivery is steered by the REFERENCE: a clip of the
same voice already speaking in the wanted mood (make_ref.py). Batched: n takes per line in one call.
Run: vo/run-gpu.sh build_mood.py <mood e.g. calm|bright> <n e.g. 10> <line ids>       (BATCH env, default 10)
Reads vo/voices/<voice>-<mood>.wav + .json (VOICE env, default presenter) and vo/script.json.
Writes vo/takes/mood-<mood>/<id>-s<k>.wav + .json; then score.py, langprob.py and prosody.py on that folder."""
import json, os, sys, time, zlib, torch, soundfile as sf
from qwen_tts import Qwen3TTSModel
from vocommon import HERE, TTS_LANG, script

mood, n, only = sys.argv[1], int(sys.argv[2]), sys.argv[3].split(",")
voice = os.environ.get("VOICE", "presenter"); B = int(os.environ.get("BATCH", "10"))
device = "xpu" if hasattr(torch, "xpu") and torch.xpu.is_available() else "cpu"
ref = HERE / "voices" / f"{voice}-{mood}.wav"; ref_text = json.load(open(ref.with_suffix(".json")))["text"]
lines = script(); out = HERE / "takes" / f"mood-{mood}"; out.mkdir(parents=True, exist_ok=True)
model = Qwen3TTSModel.from_pretrained("Qwen/Qwen3-TTS-12Hz-1.7B-Base", device_map=device, dtype=torch.bfloat16)
prompt = model.create_voice_clone_prompt(ref_audio=str(ref), ref_text=ref_text)
print(f"device={device} mood={mood} ref={ref.name}", flush=True)
for lid in only:
    text = lines[lid]["text"]
    for k0 in range(1, n + 1, B):
        ks = [k for k in range(k0, min(n, k0 + B - 1) + 1) if not (out / f"{lid}-s{k}.wav").exists()]
        if not ks: continue
        seed = zlib.crc32(f"{mood}:{lid}:{k0}".encode()) % 2 ** 31
        torch.manual_seed(seed)
        if device == "xpu": torch.xpu.manual_seed(seed)
        t = time.time()
        wavs, sr = model.generate_voice_clone(text=[text] * len(ks), language=TTS_LANG, voice_clone_prompt=prompt, temperature=0.7)
        for k, w in zip(ks, wavs):
            p = out / f"{lid}-s{k}.wav"; sf.write(p, w, sr)
            json.dump({"line": lid, "seed": k, "batch_seed": seed, "mood": mood, "ref": ref.name, "text": text, "dur": round(len(w) / sr, 2)},
                      open(p.with_suffix(".json"), "w"), ensure_ascii=False, indent=1)
        print(f"{lid} s{ks[0]}-{ks[-1]} gen={time.time() - t:.0f}s", flush=True)
