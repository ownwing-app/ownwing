# Checks: one-offs, the build Mac, the cache

Read when running a single test, checking iPhone screens, or when a check behaves oddly.

- **One-offs**: `tools/scripts/agent/cargo.sh <crate dir> test <filter>`,
  `tools/scripts/agent/swift.sh test --filter <Name>`, `tools/scripts/agent/swift.sh --package packages/sdk/swift test`.
  Photos and Files use their own dev image: `scripts/dev.sh cargo test --release` in `apps/photos`
  or `apps/files`.
- **docs-paths.py**: every path named in backticks in the agent docs and the OwnWing skills must
  exist (a line saying "(planned)" is skipped); it also validates each skill's name and
  description.
- **iPhone screens**: `tools/scripts/agent/mac.sh sim --route <route>` and again with `--dark`; read the
  screenshots in `~/.cache/ownwing-agent/shots/`. Reaching the Mac and the routes:
  `tools/agent/runbooks/iphone.md`; the routes themselves: the ownwing-ios skill.
- **The cache**: `OWNWING_AGENT_CACHE` (default `~/.cache/ownwing-agent`) holds gigabytes of cargo and
  Swift builds and the Mac lock shared by parallel sessions. Leave it at the default; never point
  it at a RAM-backed `/tmp`. Its logs are shared by every checkout, so read yours right after your
  run.
