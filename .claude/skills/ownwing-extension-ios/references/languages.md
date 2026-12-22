# The module's own strings and catalog

Read when the module shows any text. Core never depends on an extension, so the extension's
strings live with it. The pipeline itself: the ownwing-i18n skill.

1. Write `t("<id>.ios.<area>.<what>", "English")` (OwnWingCore's global `t`, in Core and Feature
   alike). Ids must not collide with another catalog's: prefix them with the extension's id.
2. Give `tools/i18n/apps.json` an entry for the package: `catalog` = a `Locales` folder inside the
   Feature target, `code` = the package's `Sources` (id `<id>-ios`; `./ownwing ext new <id> --ios` adds it).
3. Bundle the folder with `resources: [.copy("Locales")]` in `Package.swift`.
4. On the module type: `static var catalogBundle: Bundle? { Bundle.module }`.
   `OwnWingModule.register()` (run at launch for every module) hands it to
   `I18n.register(bundle:)`, which merges the package's `Locales/<code>.json` into the language's
   catalog, so `t()` finds it.
5. Make `info` a computed `static var` when its subtitle speaks.
6. `tools/scripts/i18n/i18n extract` and `build` write the catalog like any app's, in English; another
   language only when someone asks (the ownwing-i18n skill).
