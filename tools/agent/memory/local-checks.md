---
name: local-checks
description: every check runs locally before a commit (tools/scripts/agent/checks.sh, swift.sh, cargo.sh); GitHub Actions runs after the push, slower, and can be refused when minutes run out
metadata:
  type: reference
---

The local checks are the gate. GitHub Actions (`.github/workflows/`, path-filtered; none for Files)
runs after the push, takes longer, and can be refused when an account's minutes run out.

- `tools/scripts/agent/checks.sh [area…]` runs the checks in `AGENTS.md` § Checks before
  you commit, in parallel (the areas: `tools/scripts/agent/checks.sh --list`).
- `tools/scripts/agent/swift.sh test`: OwnWingCore's Core tests (and each extension's iPhone package) on Linux in `swift:6.2-noble`.
- `tools/scripts/agent/cargo.sh <crate folder> test`: Rust tests in `rust:1.100.0-trixie`.
  Photos and Files use their own `scripts/dev.sh cargo test --release` (dev images on the same toolchain,
  with libvips/ffmpeg).
- iOS app builds and installs go to a Mac ([[ios-builds]]).

**Why:** CI comes after the push and isn't always there; a broken commit is caught soonest by running
the checks before it.
**How to apply:** run the checks locally before committing and say which ran; look at the Actions runs
afterwards (`gh run list`), and don't read a missing or refused run as a pass or a failure.
