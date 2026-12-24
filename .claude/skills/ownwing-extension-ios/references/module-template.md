# The module type and its simulator hooks

Read when writing the `OwnWingModule` conformance or making your screens screenshot-able.

```swift
public extension ModuleID { static let <id> = ModuleID(rawValue: "<id>") }   // the manifest's id

public extension Drawing {                            // the logo, tile and symbol, on the 120 grid: one shape a line,
    static let <id> = Drawing(0, 0, 120, 120, """     // fill|stroke|width|rule|part|jointX|jointY|clip|path (OwnWingUI/Drawing.swift)
    FFFFFF|FFFFFF|4.6||||||M…Z
    """)
}

public extension AppMark.Kind {                       // that logo, and the one colour everything is worked out from
    static let <id> = AppMark.Kind(id: "<id>", color: 0x…, drawing: .<id>)
}

@MainActor public final class <Name>Module: OwnWingModule {
    public static let info = ModuleInfo(id: .<id>, title: "<Name>", subtitle: "…", symbol: "<SF Symbol>", appIDs: ["<id>"], order: <launcher.order>)
    public static let look = ModuleLook(mark: .<id>)   // its paint, text and soft ground all come from the logo's colour
    public init(client: APIClient) { … }                                   // its base URL and credential
    public func signIn(ownwingToken: String, deviceName: String) async throws { … }
    public func signOut() async { … }
    public var unauthorized: Bool { … }                                    // its last call got a 401
    public func rootView() -> AnyView { … }
    // optional: static devSession(_:) for the simulator,
    // static var catalogBundle (languages.md)
}
```

- `info` becomes a computed `static var` when its subtitle speaks (`t()`).
- The app registers every listed module at launch; Home (its tile), the launcher, sign-in and
  reconnects treat it like a core module.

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
