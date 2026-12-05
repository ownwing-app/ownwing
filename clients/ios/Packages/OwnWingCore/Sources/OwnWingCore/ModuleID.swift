import Foundation

/// A module the app holds: one of OwnWing's core apps (Photos, Files, Calendar, Reminders, Contacts) or an extension's
/// native module (tools/agent/design/extensions.md § On the iPhone). Adding a core one: a static here and
/// a `ModuleInfo` in `ModuleCatalog.core`, a `<Name>Core` + `<Name>Feature` target pair in
/// Package.swift, a tab in the app, a row in tools/agent/parity.md (tools/agent/trees/ios.md). An extension
/// registers its own (`OwnWingModule` in OwnWingUI); core never names one.
///
/// The raw value keys what this phone keeps for the module: its keychain credential and the
/// `server.<id>`, `discovered.<id>` and `clientid.<id>` settings. A core module's raw value is
/// its application id at OwnWing ID (`photos`, `files`; `init(appID:)`).
public struct ModuleID: RawRepresentable, Hashable, Codable, Sendable, Identifiable, CustomStringConvertible {
    public let rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }

    public static let photos = ModuleID(rawValue: "photos")
    public static let files = ModuleID(rawValue: "files")
    public static let notes = ModuleID(rawValue: "notes")
    public static let calendar = ModuleID(rawValue: "calendar")
    public static let reminders = ModuleID(rawValue: "reminders")
    public static let contacts = ModuleID(rawValue: "contacts")

    public var id: String { rawValue }
    public var description: String { rawValue }

    public init(from decoder: Decoder) throws { rawValue = try decoder.singleValueContainer().decode(String.self) }
    public func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        try c.encode(rawValue)
    }

    /// Every module this build holds, in the hub's order: the core ones and each registered
    /// extension's.
    public static var allCases: [ModuleID] { ModuleCatalog.all.map(\.id) }

    /// What this build knows of it (nil: a module it doesn't hold).
    public var info: ModuleInfo? { ModuleCatalog.info(self) }

    /// The name people see (Photos, Files: the owner's plain names, 2026-12-01).
    public var title: String { info?.title ?? rawValue }
    public var subtitle: String { info?.subtitle ?? "" }
    /// SF Symbol for tabs and the hub.
    public var symbol: String { info?.symbol ?? "square.dashed" }

    /// The module OwnWing ID means by an application id (`photos`, `files`, an
    /// extension's id). nil: no module of this build.
    public init?(appID: String) {
        guard let m = ModuleCatalog.module(forAppID: appID) else { return nil }
        self = m
    }
}

/// What the hub, the launcher and Settings know of a module.
public struct ModuleInfo: Sendable {
    public let id: ModuleID
    public let title: String
    public let subtitle: String
    public let symbol: String
    /// The application ids OwnWing ID lists it under (an extension's is its manifest `id`).
    public let appIDs: [String]
    /// Its place in the hub and the launcher, lower first (an extension's manifest
    /// `launcher.order`).
    public let order: Int

    public init(id: ModuleID, title: String, subtitle: String, symbol: String, appIDs: [String], order: Int) {
        self.id = id; self.title = title; self.subtitle = subtitle; self.symbol = symbol
        self.appIDs = appIDs; self.order = order
    }
}

/// The modules this build holds: the core ones, and each extension module the app registers at
/// launch (`OwnWingModule.register()`, from clients/ios/OwnWing/App/Extensions.swift).
public enum ModuleCatalog {
    public static let core: [ModuleInfo] = [
        ModuleInfo(id: .photos, title: "Photos", subtitle: t("ios.core.photos_subtitle", "Your library"), symbol: "photo.on.rectangle.angled", appIDs: ["photos"], order: 10),
        ModuleInfo(id: .files, title: "Files", subtitle: t("ios.core.files_subtitle", "Your drive"), symbol: "externaldrive", appIDs: ["files"], order: 30),
        ModuleInfo(id: .notes, title: "Notes", subtitle: t("ios.core.notes_subtitle", "Your notes"), symbol: "note.text", appIDs: ["notes"], order: 40),
        ModuleInfo(id: .calendar, title: "Calendar", subtitle: t("ios.core.calendar_subtitle", "Your days"), symbol: "calendar", appIDs: ["calendar"], order: 50),
        ModuleInfo(id: .reminders, title: "Reminders", subtitle: t("ios.core.reminders_subtitle", "Your to-dos"), symbol: "checklist", appIDs: ["reminders"], order: 60),
        ModuleInfo(id: .contacts, title: "Contacts", subtitle: t("ios.core.contacts_subtitle", "Your people"), symbol: "person.crop.circle", appIDs: ["contacts"], order: 70),
    ]

    private static let lock = NSLock()
    nonisolated(unsafe) private static var extensions: [ModuleInfo] = []

    /// Adds an extension's module (registering it again replaces it).
    public static func register(_ info: ModuleInfo) {
        lock.lock(); defer { lock.unlock() }
        extensions.removeAll { $0.id == info.id }
        extensions.append(info)
    }

    /// Every module, by `order` (ties: core first, then as registered).
    public static var all: [ModuleInfo] {
        lock.lock(); defer { lock.unlock() }
        return (core + extensions).enumerated()
            .sorted { ($0.element.order, $0.offset) < ($1.element.order, $1.offset) }
            .map(\.element)
    }

    public static func info(_ m: ModuleID) -> ModuleInfo? { all.first { $0.id == m } }

    /// The module an application id names: by its ids on OwnWing ID, else by its own id.
    public static func module(forAppID appID: String) -> ModuleID? {
        let list = all
        return (list.first { $0.appIDs.contains(appID) } ?? list.first { $0.id.rawValue == appID })?.id
    }
}
