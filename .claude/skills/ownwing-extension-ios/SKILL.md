---
name: ownwing-extension-ios
description: "Builds a compiled native iPhone module for an OwnWing extension, only for what adaptive screens (ownwing-extension-screens) can't express: the Swift package in extensions/<id>/ios (Core tested on Linux, SwiftUI Feature), an OwnWingModule type, the manifest's ios entry, clients/ios/scripts/extensions.sh wiring, the /api/auth/phone exchange, Face ID step-up, its strings. Use when an extension needs native iPhone screens instead of Safari, when adding or wiring an extension's Swift package, or when its module doesn't show in the hub."
---

# A compiled iPhone module for an extension

**Try screens first** (`ownwing-extension-screens`): an extension that describes its screens as data (manifest `ui`)
is drawn natively on the iPhone, Android and the web with nothing compiled, and that is what `./ownwing ext new`
makes. A compiled module is for what blocks can't express (a terminal, screen sharing, a custom engine) and wins on
the phone when present; the extension may ship both.

Without either, the iPhone lists the extension (from `/api/apps`) and opens its web address in
Safari. A module is native SwiftUI compiled into the app (Apple allows no code loaded at run
time); never a `WKWebView`.

Worked example: the generator's template, `tools/templates/extension-ios/Package.swift` and
`tools/templates/extension-ios/Sources/__Type__Feature/__Type__Module.swift` (`__Type__` is the
module's type name). The protocol:
`clients/ios/Packages/OwnWingCore/Sources/OwnWingUI/OwnWingModule.swift` (~70 lines). Tutorial:
`docs/extensions.md` § 10.

## Add a module

1. **The package** `extensions/<id>/ios/`: `./ownwing ext new <id> --ios` writes it from
   `tools/templates/extension-ios` (with steps 2, 3, 6 and 7 done); by hand, shape it like the
   template's `Package.swift`:
   - `<Name>Core`: Foundation + `OwnWingCore` only (API client, models, decoding); builds and tests
     on Linux in `<Name>Tests`.
   - `<Name>Feature`: SwiftUI, `OwnWingUI`, the module type; only under `#if !os(Linux)`, its library
     product there too.
   - `.package(path: "../../../clients/ios/Packages/OwnWingCore")` (products `OwnWingCore`, `OwnWingUI`); the Swift
     SDK only for its helpers: `.package(path: "../../../packages/sdk/swift")`, product `OwnWingSDK`
     (fetches swift-crypto on Linux). `platforms: [.iOS(.v26), .macOS(.v26)]`. Use only what
     OwnWingCore/OwnWingUI export publicly. Optional `UITests/` join `OwnWingUITests`.
2. **The manifest**: `"ios": { "module": "<Name>Module", "product": "<Name>Feature" }` (the Swift
   type, and the library holding it).
3. **The module type** in `<Name>Feature`, conforming to `OwnWingModule`: the template is
   [references/module-template.md](references/module-template.md). Keep `info` and `look` in step
   with the manifest (`id`, `name`, `launcher.order`, the icon's colours; the mark: `ownwing-icons`).
4. **Sign-in**: the app gets a five-minute OwnWing token with your id as audience and calls
   `signIn(ownwingToken:deviceName:)`. Trade it with `POST <base>/api/auth/phone {token, deviceName}`
   (`client.raw("POST", "/api/auth/phone", …)` as the template's `__Type__API.signIn` does, or OwnWingSDK's
   `OwnWingExchange.request(base:ownwingToken:deviceName:)`); keep the cookie or bearer as the client's
   credential. A 401 sets `unauthorized`; the app exchanges again once. Server side:
   `ownwing-extension-signin`.
5. **Step-up** for a sensitive action:
   ```swift
   let token = try await OwnWingStepUp.token(for: .<id>, reason: "Delete everything", bioOnly: false)
   // send it as the OwnWingStepUp.header ("X-OwnWing-Step-Up") header of that one request
   ```
   `bioOnly: true` where Face ID itself is the point. Cancelling throws `CancellationError`: "not
   now", not an error. The simulator has no Secure Enclave, so Face ID step-ups can't run there.
6. **Strings**: `t("<id>.ios.<area>.<what>", "English")` and the package's own catalog:
   [references/languages.md](references/languages.md).
7. **Wire it in** (new Swift files need no project edits):
   ```sh
   clients/ios/scripts/extensions.sh            # rewrites clients/ios/Extensions.yml, clients/ExtensionPackages/, clients/ios/OwnWing/App/Extensions.swift
   ```
   Those files are per-checkout and git-ignored, never committed: `mac.sh sim`, the install on a
   phone and CI write them before every xcodegen, from the extensions in that checkout.
   Xcode names a local package after its folder, and every extension's is `ios`; so the app takes
   each one through the link `clients/ExtensionPackages/<id>` → `../../extensions/<id>/ios`, named by
   its id, at the same depth as `extensions/<id>/ios` (three folders down: that is why the link sits in
   `clients/`, not in `clients/ios/`), so `../../../clients/ios/Packages/OwnWingCore` resolves from either. Any number of
   modules build together.
8. **Test and look**:
   ```sh
   tools/scripts/agent/swift.sh --package extensions/<id>/ios test        # yours (Linux, Core only)
   tools/scripts/agent/swift.sh test                                      # OwnWingCore and every extensions/*/ios
   tools/scripts/agent/mac.sh sim --route marks --route hub [--dark]      # the Mac: tools/agent/runbooks/iphone.md
   ```
   The Feature target compiles only on the Mac. Screens of your own: a dev route and `devSession`
   ([references/module-template.md](references/module-template.md) § Simulator). Light and dark.
   Your dev server's port and variables go in `extensions/<id>/.agents/dev.json`
   (`{"simTunnels": [<port>], "simEnv": ["OWNWING_DEV_<ID>_URL", …]}`): `mac.sh sim` tunnels each port.
9. A web feature and its iPhone side change together (`tools/agent/parity.md`); finish with
   `ownwing-workflow`.

## Don'ts

- No web views or embedded web pages; Safari only for an external site's own UI.
- Core (`clients/ios/`, `apps/`, `packages/contracts/`) never names your extension: only the generated, git-ignored
  files do, in each checkout.
- Don't hand-edit `clients/ios/Extensions.yml`, `clients/ExtensionPackages/` or `clients/ios/OwnWing/App/Extensions.swift`.
- No SwiftUI in the Core target (the Linux tests stop building). Swift style: `write-swift`.
