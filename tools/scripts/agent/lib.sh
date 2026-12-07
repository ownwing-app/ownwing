# Shared by the scripts in tools/scripts/agent/. Source it; don't run it.
# REPO: the checkout this script lives in. CACHE: build caches, logs and the Mac lock, kept across
# sessions and reboots (never inside the repo).
REPO=$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")/../../.." && pwd)
CACHE=${OWNWING_AGENT_CACHE:-$HOME/.cache/ownwing-agent}
# Rust's build folder, one per checkout: every checkout mounts as /repo, so worktrees sharing one folder
# would take each other's builds for their own (cargo fingerprints the path, which is the same)
TARGET=$CACHE/cargo-target/$(printf '%s' "$REPO" | sha1sum | cut -c1-10)
mkdir -p "$CACHE"
