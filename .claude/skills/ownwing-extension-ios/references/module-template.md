# The module type and its simulator hooks

Read when writing the `OwnWingModule` conformance or making your screens screenshot-able.

```swift
public extension ModuleID { static let <id> = ModuleID(rawValue: "<id>") }   // the manifest's id

public extension AppMark.Kind {                       // the launcher mark, drawn natively
    static let <id> = AppMark.Kind(id: "<id>", top: Color(hex: 0x…), bottom: Color(hex: 0x…), pale: Color(hex: 0x…)) { k, ink in
        AnyView(/* AppMark.path(k) { … } strokes and fills on the 120 grid: ownwing-icons */)
    }
}

@MainActor public final class <Name>Module: OwnWingModule {
    public static let info = ModuleInfo(id: .<id>, title: "<Name>", subtitle: "…", symbol: "<SF Symbol>", appIDs: ["<id>"], order: <launcher.order>)
    public static let look = ModuleLook(mark: .<id>, style: ModuleStyle(accent: …, accent2: …, accentInk: …, accentSoft: …))
    public init(client: APIClient) { … }                                   // its base URL and credential
    public func signIn(ownwingToken: String, deviceName: String) async throws { … }
    public func signOut() async { … }
    public var unauthorized: Bool { … }                                    // its last call got a 401
    public func rootView() -> AnyView { … }
    public func hubCard() -> AnyView { … }
    // optional: needsYou, refresh(), static devSession(_:) for the simulator,
    // static var catalogBundle (languages.md)
}
```

- `info` becomes a computed `static var` when its subtitle speaks (`t()`).
- The app registers every listed module at launch; the hub, launcher, sign-in and reconnects treat
  it like a core module.

## Simulator

- For screenshots of your own screens, read `OWNWING_DEV_ROUTE` (`<id>/<screen>`) in a Debug-only hook
  as the template's `__Type__Views.swift` does.
- Implement `devSession` from `OWNWING_DEV_<ID>_URL` plus a credential variable
  (`clients/ios/scripts/dev-sim.sh` passes every `OWNWING_DEV_*` on).
- A dev server on this machine reaches the simulator through a tunnel `tools/scripts/agent/mac.sh sim`
  opens: list its port and your variables in `extensions/<id>/.agents/dev.json`,
  `{"simTunnels": [<port>], "simEnv": ["OWNWING_DEV_<ID>_URL", "OWNWING_DEV_<ID>_COOKIE"]}`
  (`tools/agent/design/extensions.md` § An extension's agent material); `tools/scripts/agent/mac.sh tunnels`
  shows what it found. No core script names your port.
- `tools/scripts/agent/mac.sh sim --route <id>/<screen>`, light and `--dark`.
