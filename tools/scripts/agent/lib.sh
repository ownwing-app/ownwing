# Shared by the scripts in tools/scripts/agent/. Source it; don't run it.
# REPO: the checkout this script lives in. CACHE: build caches, logs and the Mac lock, kept across
# sessions and reboots (never inside the repo).
REPO=$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")/../../.." && pwd)
CACHE=${OWNWING_AGENT_CACHE:-$HOME/.cache/ownwing-agent}
mkdir -p "$CACHE"
