# Simulator routes, dev servers, the build Mac, installing

Read when picking a `--route`, feeding a module data in the simulator, reaching the Mac, or
installing on the phone. Reaching and building on the Mac: `tools/agent/runbooks/iphone.md`.

## Routes (`OWNWING_DEV_ROUTE`, Debug builds only)

`server`, `signin`, `signin-face`, `hub`, `hub/search-<text>`, `settings`, `settings/<page>` (profile,
security, passkeys, devices, people, activity, language, appearance, server, certificate, about,
`app-<module>`), `settings/end`, `settings/at-<group>`, `stepup`, `marks` (every `AppMark`, no
sign-in), `<module>/entry-settings`, `photos/<tab>`, an extension's `<id>/…` (its guide),
`files/<drive|recent|starred|trash|search|settings|…>`. `OWNWING_DEV_ADMIN=1` shows the admin groups;
`OWNWING_DEV_LANG=fr` a language. Grep `OWNWING_DEV_ROUTE` for the rest.

## Navigation

Every way into a module goes through `AppModel.open`, and out through `goHome`; an app picked inside
a sheet opens after the sheet closes (`openAfterDismiss`), so back always lands on the hub.
`clients/ios/OwnWingUITests/HubNavigationUITests.swift` covers it.

## Data in the simulator

A module's data comes from a dev server through `OWNWING_DEV_*` variables (`clients/ios/scripts/dev-sim.sh`
lists them; `tools/agent/trees/ios.md` names each module's dev server). Never point the simulator at a
real library or real prefs.

## The build Mac

`mac.sh` reaches the Mac at `MAC_HOST=user@mac` or `local/scripts/mac-hosts`; if it doesn't answer,
ask for it to be woken. No Mac: say the screens are unchecked.

## Install on the phone (only when asked)

Commit and push first (`mac.sh install` builds what is pushed), then `tools/scripts/agent/mac.sh install`
and read its log (`tools/agent/runbooks/iphone.md`).
