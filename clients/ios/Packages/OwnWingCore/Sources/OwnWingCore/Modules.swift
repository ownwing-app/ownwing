import Foundation

/// Where OwnWing ID and each module's server live. Nothing is built in: the first launch asks
/// for the address of the person's OwnWing ID, and each module's address comes from it after
/// sign-in (`/api/apps`, or the account's `apps[].url` before a server has it), unless the
/// person typed their own in Settings › Apps › <app> › Server.
/// Kept in UserDefaults; credentials are in the keychain.
public enum ServerSettings {
    /// The address typed for a module in Settings (it wins over the one OwnWing ID gives).
    static func key(_ m: ModuleID) -> String { "server.\(m.rawValue)" }
    /// The address OwnWing ID gave for a module at the last sign-in or launch.
    static func discoveredKey(_ m: ModuleID) -> String { "discovered.\(m.rawValue)" }
    /// The address of OwnWing ID, typed at first launch.
    public static let ownwingIDKey = "server.ownwingid"
    /// Stands in for a module without an address, so its client has one; nothing answers there
    /// (`.invalid` is reserved, RFC 2606). The app checks `url(for:)` before connecting.
    public static let unset = URL(string: "https://not-set-up.invalid")!

    /// The module's address: the one typed in Settings, else the one OwnWing ID gave, else nil
    /// ("not set up on this server").
    public static func url(for m: ModuleID, defaults: UserDefaults = .standard) -> URL? {
        override(for: m, defaults: defaults) ?? discovered(for: m, defaults: defaults)
    }

    /// The address typed in Settings, if any.
    public static func override(for m: ModuleID, defaults: UserDefaults = .standard) -> URL? {
        stored(key(m), defaults)
    }

    /// The address OwnWing ID gave, if any.
    public static func discovered(for m: ModuleID, defaults: UserDefaults = .standard) -> URL? {
        stored(discoveredKey(m), defaults)
    }

    /// Sets (or with nil clears) the address typed in Settings.
    public static func setURL(_ url: URL?, for m: ModuleID, defaults: UserDefaults = .standard) {
        defaults.set(url?.absoluteString, forKey: key(m))
    }

    /// The id OwnWing ID knows a module's application by (`photos`, …): the token exchange's and
    /// step-ups' audience. From `/api/apps`; the
    /// module's own id until OwnWing ID has listed it.
    public static func clientID(for m: ModuleID, defaults: UserDefaults = .standard) -> String {
        defaults.string(forKey: clientIDKey(m)) ?? m.rawValue
    }
    static func clientIDKey(_ m: ModuleID) -> String { "clientid.\(m.rawValue)" }

    /// Keeps the addresses OwnWing ID lists (each app's id and public URL); a module it doesn't
    /// list loses its discovered address. Each listed module's id there becomes its `clientID`.
    /// Returns the modules whose address (`url(for:)`) changed.
    @discardableResult
    public static func setDiscovered(_ apps: [(id: String, url: String)], defaults: UserDefaults = .standard) -> [ModuleID] {
        var found: [ModuleID: URL] = [:]
        for a in apps {
            guard let m = ModuleID(appID: a.id) else { continue }
            defaults.set(a.id, forKey: clientIDKey(m))
            if let u = normalize(a.url) { found[m] = u }
        }
        var changed: [ModuleID] = []
        for m in ModuleID.allCases {
            let before = url(for: m, defaults: defaults)
            defaults.set(found[m]?.absoluteString, forKey: discoveredKey(m))
            if url(for: m, defaults: defaults) != before { changed.append(m) }
        }
        return changed
    }

    /// OwnWing ID's address; nil until the person has typed it.
    public static func ownwingID(defaults: UserDefaults = .standard) -> URL? { stored(ownwingIDKey, defaults) }

    public static func setOwnWingID(_ url: URL?, defaults: UserDefaults = .standard) {
        defaults.set(url?.absoluteString, forKey: ownwingIDKey)
    }

    static func stored(_ key: String, _ defaults: UserDefaults) -> URL? {
        guard let s = defaults.string(forKey: key), let u = URL(string: s), u.scheme != nil, u.host != nil else { return nil }
        return u
    }

    /// Accepts "photos.example.com", "https://photos.example.com/", "http://10.0.0.5:8080".
    public static func normalize(_ text: String) -> URL? {
        var s = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !s.isEmpty else { return nil }
        if !s.contains("://") { s = "https://" + s }
        while s.hasSuffix("/") { s.removeLast() }
        guard let u = URL(string: s), let host = u.host, !host.isEmpty,
              ["http", "https"].contains(u.scheme?.lowercased() ?? "") else { return nil }
        return u
    }
}

/// This build's own identity. The bundle id comes from `clients/ios/Config.xcconfig` (each person builds
/// with their own Apple account), so keychain services and background task ids derive from it.
public enum AppIdentity {
    /// The bundle id, or a generic one where there is no bundle (tests on Linux).
    public static var bundleID: String { Bundle.main.bundleIdentifier ?? "app.ownwing.home" }
    /// `<bundle id>.<suffix>`: a keychain service, a background task or session id.
    public static func id(_ suffix: String) -> String { "\(bundleID).\(suffix)" }
}
