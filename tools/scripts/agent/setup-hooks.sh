#!/bin/sh
# Turn on the repo's git hooks (.githooks/: pre-commit blocks secrets and runs the doc and
# translation checks on what you stage), and attach the extensions' agent material once
# (tools/scripts/agent/sync-agents.sh; Claude Code also runs it at every session start). Once per clone;
# worktrees share the hooks setting.
#   tools/scripts/agent/setup-hooks.sh
set -eu
cd "$(dirname "$0")/../../.."
git config core.hooksPath .githooks
chmod +x .githooks/* 2>/dev/null || true
echo "git hooks: $(git config core.hooksPath) (pre-commit). Skip once with git commit --no-verify."
tools/scripts/agent/sync-agents.sh
