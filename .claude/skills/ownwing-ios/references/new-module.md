# A new core module

Read only when asked for a new core module; an extension (`ownwing-extension-new`,
`ownwing-extension-ios`) is the usual way. The authoritative list: `tools/agent/trees/ios.md` § New module.

1. Server JSON + `packages/contracts/<m>/` fixtures (`ownwing-contracts`).
2. A `ModuleID` static and a `ModuleInfo` in `ModuleCatalog.core`; a `ModuleLook` in
   `ModuleLook.core`.
3. `<M>Core` + `<M>Feature` products in `clients/ios/Packages/OwnWingCore/Package.swift`, dependencies in
   `clients/ios/project.yml`.
4. Client and model in `AppModel`, its root in `RootView.ModuleScreen`; its tile on Home comes from `ModuleID` by itself.
5. The app registered in OwnWing ID (`ownwing-id`); its mark (`ownwing-icons`, `AppMark`).
6. `CoreTests` for its fixtures; `tools/agent/parity.md` rows.
