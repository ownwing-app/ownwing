#!/bin/sh
# Measure the ML side of Photos: memory of photos-ml, image embedding and face throughput, text-query
# latency (cold and warm), and search latency through the read-only review server (:8098).
# Usage: [WAIT_UNLOAD=330] scripts/ml-bench.sh LABEL     -> docs/perf/<date>-LABEL.json
# (WAIT_UNLOAD: seconds to wait after the run, then measure memory again once models have unloaded)
# Read-only: uses thumbnails already on disk; the review server's catalogue copy for the photo list.
set -eu
cd "$(dirname "$0")/.."
. scripts/env.sh
LABEL=${1:?label}
DB=$PHOTOS_DEV_HOME/review/catalog.db
OUT="docs/perf/$(date +%F)-$LABEL.json"
# 64 photos for embeddings ('l' thumbnails) and 32 for faces ('p' previews), the same ones every run
KEYS=$(sqlite3 -readonly "$DB" "SELECT printf('%016x', thumb_key) FROM asset WHERE status='present' AND thumbs_ok=1 AND kind='photo' ORDER BY id LIMIT 64")
ML_RES=$(printf '%s\n' "$KEYS" | docker exec -i -e WAIT_UNLOAD="${WAIT_UNLOAD:-}" photos-ml python3 -c '
import json, sys, time, urllib.request
keys = [k.strip() for k in sys.stdin if k.strip()]
def rel(k, s): return "thumbs/%s/%s/%s-%s.%s" % (k[:2], k[2:4], k, s, "jpg" if s == "p" else "webp")
def post(path, body):
    t = time.time()
    r = urllib.request.urlopen(urllib.request.Request("http://127.0.0.1:8000" + path, json.dumps(body).encode(), {"content-type": "application/json"}), timeout=600)
    r.read()
    return time.time() - t
def mem():
    st = dict(l.split() for l in open("/sys/fs/cgroup/memory.stat"))
    rss = int([l for l in open("/proc/1/status") if l.startswith("VmRSS")][0].split()[1]) * 1024
    return {"rss_mb": rss >> 20, "anon_mb": int(st["anon"]) >> 20, "shmem_mb": int(st["shmem"]) >> 20, "file_mb": int(st["file"]) >> 20}
def cpu():
    u = dict(l.split() for l in open("/sys/fs/cgroup/cpu.stat"))
    return int(u["usage_usec"]) / 1e6
res = {"mem_before": mem()}
c0 = cpu()
res["text_cold_s"] = round(post("/embed/text", {"text": "a cat on a sofa", "lang": "en"}), 3)
res["text_warm_s"] = round(min(post("/embed/text", {"text": "a cat on a sofa %d" % i, "lang": "en"}) for i in range(5)), 3)
post("/embed/images", {"paths": [rel(k, "l") for k in keys[:4]]})
c1 = cpu()
t = post("/embed/images", {"paths": [rel(k, "l") for k in keys]})
res["embed_img_per_s"] = round(len(keys) / t, 1)
res["embed_cpu_s_per_100"] = round((cpu() - c1) / len(keys) * 100, 1)
c2 = cpu()
t = post("/faces", {"paths": [rel(k, "p") for k in keys[:32]]})
res["faces_photo_per_s"] = round(32 / t, 1)
res["faces_cpu_s_per_100"] = round((cpu() - c2) / 32 * 100, 1)
try:
    c3 = cpu()
    t = post("/analyze", {"items": [{"path": rel(k, "p"), "stages": ["embed", "faces"]} for k in keys[32:64]]})
    res["analyze_both_photo_per_s"] = round(32 / t, 1)
    res["analyze_cpu_s_per_100"] = round((cpu() - c3) / 32 * 100, 1)
except Exception as e:
    res["analyze"] = "n/a: %s" % e
res["mem_busy"] = mem()
import os
if os.environ.get("WAIT_UNLOAD"):
    time.sleep(int(os.environ["WAIT_UNLOAD"]))
    res["mem_after_unload"] = mem()
print(json.dumps(res))
')
# search latency through the review server (server-side time incl. the text embedding)
# signed in with a dev OwnWing token (scripts/dev-signin.mjs; the review server trusts only the dev key)
COOKIE=$(node scripts/dev-signin.mjs http://127.0.0.1:8098)
SEARCH=$(for q in beach "neige%20%C3%A0%20Montr%C3%A9al" "%D9%85%D8%B3%D8%AC%D8%AF" receipts laptop; do
  for i in 1 2 3 4 5 6; do curl -s -b "$COOKIE" -o /dev/null -w '%{time_total}\n' "http://127.0.0.1:8098/api/search?q=$q"; done
done | sort -n | awk '{a[NR]=$1} END {printf "{\"search_p50_s\": %.3f, \"search_p95_s\": %.3f}", a[int(NR*0.5)], a[int(NR*0.95)]}')
python3 - "$OUT" "$LABEL" "$ML_RES" "$SEARCH" <<'PY'
import json, sys
out, label, ml, search = sys.argv[1:]
d = {"label": label, **json.loads(ml), **json.loads(search)}
json.dump(d, open(out, "w"), indent=2)
print(json.dumps(d, indent=2))
PY
