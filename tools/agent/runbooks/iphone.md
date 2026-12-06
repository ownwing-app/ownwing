# Runbook: build, screenshot and install the iPhone app

Installing on an iPhone needs a Mac with Xcode (CI builds unsigned and can't install). One script
does every Mac step over SSH and holds a lock, so parallel sessions never build at once:
`tools/scripts/agent/mac.sh` (read its header). It reaches the Mac at `MAC_HOST=user@mac`, or the
addresses in `local/scripts/mac-hosts`; an install's own Mac facts live in `local/` (git-ignored),
see `local/AGENTS.md` if present. People building the app for themselves: `docs/iphone.md`.

## Steps

1. **Core logic** (models, clients, contracts) on Linux: `tools/scripts/agent/swift.sh test`.
2. **Compile and look** in the simulator: `tools/scripts/agent/mac.sh sim --route <route> [--route …] [--dark]`.
   It syncs your working tree's `clients/ios/` and `packages/contracts/` (no commit needed) and prints the
   screenshot paths (`~/.cache/ownwing-agent/shots/`). Open them with the Read tool and look.
   - Routes are `OWNWING_DEV_ROUTE` values, read by Debug builds only (`hub`, `settings`, `marks`,
     `photos/<tab>`, `files/<page>`, an extension's
     `<id>/<page>`): `tools/scripts/agent/routes.sh` prints every one, read from the code.
   - Modules sign in to dev servers when `OWNWING_DEV_*` are set (`clients/ios/scripts/dev-sim.sh` lists
     them); Photos' test server signs in by itself when `photos-test` runs.
   - The simulator has no Secure Enclave: Face ID step-ups (an extension's Face ID gates) can't run there.
3. **Commit and push** (the install builds what is pushed to `main`).
4. **Install on the iPhone**: `tools/scripts/agent/mac.sh install`. It builds `main` plus the extensions this checkout has (sent from here: they are git-ignored), and ends with the install log.
   - `· done` + "failed to launch … could not be unlocked": installed; the phone was just locked.
   - "internal error in Code Signing subsystem": the Mac's login keychain is locked. Ask for it to
     be unlocked, then run it again.
   - The Mac doesn't answer: it is asleep or unreachable. Ask for it to be woken.

## Facts

- Checkout on the Mac: `~/Developer/ownwing` (`mac.sh install` stashes anything left there,
  then pulls `main`).
- Signing: `clients/ios/Config.xcconfig` (git-ignored; copy `Config.example.xcconfig`; `mac.sh` sends
  `local/ios/Config.xcconfig` when there is one) sets the bundle-id prefix and team; without it,
  the team found in the keychain and `app.ownwing.<team>.ownwing`. A free Apple ID's installs stop
  opening after 7 days, so install again to renew.
- New Swift files are picked up by XcodeGen (`clients/ios/project.yml`); no project edits.
- UI checks belong in light **and** dark (`--dark`).
