---
name: ios-builds
description: iOS simulator builds and iPhone installs run on a Mac over SSH (tools/scripts/agent/mac.sh); OwnWingCore's Core targets test on Linux in swift:6.2-noble; CI builds unsigned
metadata:
  type: reference
---

Simulator builds and installs on the iPhone go through a Mac with Xcode. `.github/workflows/ios.yml`
also builds and tests on every push to `clients/ios/`, unsigned, so it can't install.

- **Reach the Mac:** `MAC_HOST=user@mac`, or the addresses listed in `local/scripts/mac-hosts`
  (an install's own, git-ignored), tried in order; key `~/.ssh/id_ed25519_mac` (`MAC_KEY`); the
  checkout on the Mac is `~/Developer/ownwing`. An install's Mac facts: `local/AGENTS.md`.
- **Repo-side helper:** `tools/scripts/agent/mac.sh`: `sim` syncs `clients/ios/` (and `packages/contracts/`, the
  extensions' iPhone packages) to the Mac and runs `clients/ios/scripts/dev-sim.sh` for simulator
  screenshots; `install` runs `clients/ios/scripts/install-on-iphone.sh` (it pulls `main` on the Mac, so
  push first); `run '<cmd>'` for anything else. Mac steps are serialised with a lock, so sessions
  never collide.
- **Code-signing errors** (e.g. `errSecInternalComponent`) mean the Mac's login keychain is
  locked: ask the person you work for to unlock it; never try to type its password.
- **Signing:** `clients/ios/Config.xcconfig` (git-ignored; copy `Config.example.xcconfig`) sets the
  bundle-id prefix and team; `mac.sh` sends `local/ios/Config.xcconfig` when there is one. A free
  Apple ID's installs expire after 7 days; reinstall to renew. TestFlight needs a paid account.
- **On Linux:** `tools/scripts/agent/swift.sh test`, or
  `docker run --rm -v "$PWD":/repo -w /repo/clients/ios/Packages/OwnWingCore swift:6.2-noble swift test`,
  checks OwnWingCore and every `*Core` target; SwiftUI targets are left out on Linux by `Package.swift`.

**Why:** most machines that run the checks are Linux; only a Mac has Xcode.
**How to apply:** run Core tests on Linux first, then one Mac step through `tools/scripts/agent/mac.sh`.
Tree: `tools/agent/trees/ios.md` § Build and test. Related: [[local-checks]].
