#!/usr/bin/env bash
# Run one product-motion VO script on the Intel Arc GPU, inside the Qwen3-TTS XPU image (built from
# ~/tools/qwen-xpu/Dockerfile as qwen-tts-xpu:local; torch-xpu + qwen_tts + librosa + soundfile + ffmpeg).
# Copy scripts/vo/* into <project>/vo/ first; run from anywhere:
#   vo/run-gpu.sh design.py presenter-f "<instruct>"           voice design audition → vo/voices/
#   vo/run-gpu.sh build.py presenter-f 1,2,3,4,5,6,7,8 [ids]    seeds per line → vo/takes/<voice>/
#   vo/run-gpu.sh score.py vo/takes/presenter-f > vo/scores.json
# Env passed through: VO_LANG (fr|en|…), ASR (xpu), NOTEMPO, BATCH, HF_HUB_OFFLINE. Models cache in ~/.cache/huggingface.
set -uo pipefail
cd "$(dirname "$0")/.."
IMG="${QWEN_IMAGE:-qwen-tts-xpu:local}"
docker run --rm --device /dev/dri -e ASR="${ASR:-xpu}" -e VO_LANG="${VO_LANG:-fr}" -e NOTEMPO -e BATCH -e HF_HUB_OFFLINE -e HF_HOME=/hf \
  -v "$HOME/.cache/huggingface:/hf" -v "$PWD/vo:/work/vo" -w /work \
  "$IMG" bash -c "python vo/$1 ${*:2}; s=\$?; chown -R $(id -u):$(id -g) /work/vo 2>/dev/null; exit \$s"
