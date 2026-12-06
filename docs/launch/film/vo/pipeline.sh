#!/usr/bin/env bash
# The standard narration pass, end to end (≈ 1 min of GPU per take on the Arc; run it in the background and keep
# building the film with estimated word times meanwhile). Copy scripts/vo/* into <project>/vo/ first.
#   vo/pipeline.sh <voice> <seeds e.g. 1,2,3,4,5,6,7,8> [line ids]
# build → score → langprob → choose → pick → words. Then: scripts/audio/mix_master.py places the lines.
set -euo pipefail
cd "$(dirname "$0")/.."
V="$1"; SEEDS="$2"; IDS="${3:-}"
vo/run-gpu.sh build.py "$V" "$SEEDS" $IDS
vo/run-gpu.sh score.py "vo/takes/$V" > vo/scores.json
vo/run-gpu.sh langprob.py "vo/takes/$V" > vo/langprob.json
python3 vo/choose.py vo/scores.json vo/langprob.json
vo/run-gpu.sh pick.py "vo/takes/$V" vo/force.json
vo/run-gpu.sh words.py
echo "VO-PIPELINE-DONE (listen to vo/final/*.wav; vo/choice.json flags close calls)"
