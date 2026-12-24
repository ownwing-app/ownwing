#!/usr/bin/env bash
# The narration pass: every line is cloned in the voice script.json gives it ("voice"), the takes of all
# voices are scored together, the pick rule runs once, then the picked takes are trimmed and timed.
#   vo/voices.sh <seeds e.g. 1,2,3,4,5> [line ids to (re)build, comma separated; default: every line]   (VO_LANG=en; ≈ 20 s of GPU per take on the Arc)
#   A changed line: delete its old takes first (vo/takes/<voice>/<id>-s*, vo/takes/all/<id>-s*), then pass its id.
set -euo pipefail
cd "$(dirname "$0")/.."
SEEDS="$1"; ONLY="${2:-}"
for V in $(python3 -c "import json;print(' '.join(sorted({l['voice'] for l in json.load(open('vo/script.json'))['lines']})))"); do
  IDS=$(python3 -c "import json,sys;o=set('$ONLY'.split(',')) - {''};print(','.join(l['id'] for l in json.load(open('vo/script.json'))['lines'] if l['voice']=='$V' and (not o or l['id'] in o)))")
  [ -n "$IDS" ] || continue
  vo/run-gpu.sh build.py "$V" "$SEEDS" "$IDS"
done
mkdir -p vo/takes/all && for V in $(python3 -c "import json;print(' '.join(sorted({l['voice'] for l in json.load(open('vo/script.json'))['lines']})))"); do cp -f vo/takes/$V/*-s*.wav vo/takes/$V/*-s*.json vo/takes/all/; done
vo/run-gpu.sh score.py vo/takes/all > vo/scores.json
vo/run-gpu.sh langprob.py vo/takes/all > vo/langprob.json
python3 vo/choose.py vo/scores.json vo/langprob.json --wps 3.3
vo/run-gpu.sh pick.py vo/takes/all vo/force.json
vo/run-gpu.sh words.py
echo VOICES-DONE
