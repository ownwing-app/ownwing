#!/bin/sh
# Signs in to the dev server (scripts/dev-server.sh) without OwnWing ID, the way the phone does:
# a DEV-key token (apps/files/scripts/dev-signin.mjs) traded at POST /api/auth/phone. Prints the
# browser's cookie, `calendar_session=<token>` (the token is also the phone's Bearer session).
#   scripts/dev-signin.sh            alex, the owner
#   scripts/dev-signin.sh sam        someone else in the household
#   BASE=http://127.0.0.1:8095 scripts/dev-signin.sh
set -eu
cd "$(dirname "$0")/.."
WHO=${1:-alex}
BASE=${BASE:-http://127.0.0.1:8095}
case $WHO in
  alex) SUB=owner ;;
  *) SUB=u_$(printf '%s' "$WHO" | tr -cd 'a-z2-7' | cut -c1-10); while [ ${#SUB} -lt 12 ]; do SUB=${SUB}a; done ;;
esac
TOKEN=$(node ../files/scripts/dev-signin.mjs --mint --aud calendar --sub "$SUB" --usr "$WHO" --scope "calendar shared")
curl -fsS -X POST "$BASE/api/auth/phone" -H 'content-type: application/json' --data "{\"token\":\"$TOKEN\"}" \
  | node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>console.log("calendar_session="+JSON.parse(s).token))'
