import SwiftUI
import OwnWingCore
import Observation

/// Leaving a module for the Home hub. Every module puts its logo top-left (like the web apps'
/// brand mark, which goes home) and calls this.
public struct GoHomeAction: Sendable {
    let action: @MainActor @Sendable () -> Void
    public init(_ action: @escaping @MainActor @Sendable () -> Void) { self.action = action }
    @MainActor public func callAsFunction() { action() }
}

private struct GoHomeKey: EnvironmentKey {
    static let defaultValue: GoHomeAction? = nil
}

public extension EnvironmentValues {
    var goHome: GoHomeAction? {
        get { self[GoHomeKey.self] }
        set { self[GoHomeKey.self] = newValue }
    }
}

/// How deep the module's navigation stacks on screen are, for the shell (`StackDepths`): a swipe
/// from the left edge goes Home only while each shows its first page. The shell puts one in the
/// environment; each stack reports itself with `reportsModuleDepth(_:)`.
@MainActor @Observable
public final class ModuleDepth {
    public private(set) var stacks = StackDepths()
    public init() {}
    public var atRoot: Bool { stacks.atRoot }
    func set(_ key: String, _ depth: Int?) { stacks.set(key, depth) }
}

private struct ModuleDepthKey: EnvironmentKey {
    static let defaultValue: ModuleDepth? = nil
}

public extension EnvironmentValues {
    var moduleDepth: ModuleDepth? {
        get { self[ModuleDepthKey.self] }
        set { self[ModuleDepthKey.self] = newValue }
    }
}

private struct ReportsModuleDepth: ViewModifier {
    let depth: Int
    @Environment(\.moduleDepth) private var report
    @State private var key = UUID().uuidString
    func body(content: Content) -> some View {
        content
            .onAppear { report?.set(key, depth) }
            .onChange(of: depth) { _, d in report?.set(key, d) }
            .onDisappear { report?.set(key, nil) }
    }
}

public extension View {
    /// This navigation stack is `depth` pages deep (its path's count): told to the shell while it is on screen.
    func reportsModuleDepth(_ depth: Int) -> some View { modifier(ReportsModuleDepth(depth: depth)) }
}

/// Opens a person's page in Photos (Contacts' "See their photos"): the app switches to the Photos
/// module at that person. The shell sets it; nil (an extension's host, a test) hides the button.
public struct OpenPhotosPerson: Sendable {
    let action: @MainActor @Sendable (_ id: Int, _ name: String?) -> Void
    public init(_ action: @escaping @MainActor @Sendable (_ id: Int, _ name: String?) -> Void) { self.action = action }
    @MainActor public func callAsFunction(_ id: Int, name: String?) { action(id, name) }
}

private struct OpenPhotosPersonKey: EnvironmentKey {
    static let defaultValue: OpenPhotosPerson? = nil
}

public extension EnvironmentValues {
    var openPhotosPerson: OpenPhotosPerson? {
        get { self[OpenPhotosPersonKey.self] }
        set { self[OpenPhotosPersonKey.self] = newValue }
    }
}

/// Where a module starts when it opens: its main screen, or straight at its own settings
/// (OwnWing's Settings › Apps › the app). A module that has settings pushes them once on appear.
public enum ModuleEntry: Sendable, Hashable {
    case main
    case settings
}

private struct ModuleEntryKey: EnvironmentKey {
    static let defaultValue: ModuleEntry = .main
}

public extension EnvironmentValues {
    var moduleEntry: ModuleEntry {
        get { self[ModuleEntryKey.self] }
        set { self[ModuleEntryKey.self] = newValue }
    }
}

/// The app's own logo at the start of its top row: a tap goes Home (never to the app list), a long press
/// lists the other apps, as a back button's long press lists where it can go.
public struct OwnWingHubButton: View {
    @Environment(\.goHome) private var goHome
    @Environment(\.ownwingApps) private var apps
    let mark: AppMark.Kind
    public init(_ mark: AppMark.Kind) { self.mark = mark }
    public var body: some View {
        if let goHome {
            Menu {
                if let apps {
                    Button(t("ios.ui.home", "Home"), systemImage: "house") { goHome() }
                    Section(t("ios.ui.switch_to", "Switch to")) {
                        ForEach(apps.entries.filter { $0.id != apps.current }) { e in
                            Button(e.title) { apps(e.id) }
                        }
                    }
                }
            } label: {
                AppMark(mark, size: 38).frame(width: 44, height: 44)
            } primaryAction: {
                goHome()
            }
            .menuIndicator(.hidden)
            .accessibilityLabel(t("ios.ui.home", "Home"))
            .accessibilityHint(t("ios.ui.home_hint", "Goes back to Home, every app at a glance. Hold to switch to another app."))
            .accessibilityIdentifier("module.home")
        }
    }
}

// MARK: - Your account, the same in every module

/// What every module's avatar menu needs from the app around it: who is signed in, the account
/// pages (OwnWing), and signing out of OwnWing (one Sign out for everything, like Google or Apple).
public struct OwnWingAccount: Sendable {
    public let sub: String
    public let name: String
    public let username: String
    /// Opens Your OwnWing account (a module's Settings can link to it; its search can list it)
    public let openAccount: @MainActor @Sendable () -> Void
    /// Signs this account out of OwnWing on this iPhone (every app); others signed in here stay
    public let signOut: @MainActor @Sendable () -> Void
    /// The other people signed in on this iPhone (a shared phone): `sub`, name, username
    public let others: [(sub: String, name: String, username: String)]
    /// Opens one of `others`
    public let switchTo: @MainActor @Sendable (String) -> Void
    /// Signs someone else in on this iPhone; nil where it can't (dev builds)
    public let addAccount: (@MainActor @Sendable () -> Void)?
    public init(sub: String, name: String, username: String, others: [(sub: String, name: String, username: String)] = [], openAccount: @escaping @MainActor @Sendable () -> Void, switchTo: @escaping @MainActor @Sendable (String) -> Void = { _ in }, addAccount: (@MainActor @Sendable () -> Void)? = nil, signOut: @escaping @MainActor @Sendable () -> Void) {
        self.sub = sub
        self.name = name
        self.username = username
        self.others = others
        self.openAccount = openAccount
        self.switchTo = switchTo
        self.addAccount = addAccount
        self.signOut = signOut
    }
    public var initials: String { OwnWingAvatar.initials(name) }
}

private struct OwnWingAccountKey: EnvironmentKey {
    static let defaultValue: OwnWingAccount? = nil
}

public extension EnvironmentValues {
    var ownwingAccount: OwnWingAccount? {
        get { self[OwnWingAccountKey.self] }
        set { self[OwnWingAccountKey.self] = newValue }
    }
}

/// The avatar menu every module shows top right, in the same order everywhere (and as on the web):
/// who you are, the module's Settings, Your OwnWing account, All apps, Sign out of OwnWing. Light or
/// dark, motion, haptics, Face ID and devices live only in OwnWing's Settings (the hub's avatar).
public struct ModuleAccountMenu: View {
    @Environment(\.ownwingAccount) private var account
    @Environment(\.ownwingApps) private var apps
    @State private var confirmSignOut = false
    let settings: () -> Void
    var extra: [(title: String, symbol: String, action: () -> Void)]

    /// `extra`: a module's own items, shown before Settings (Photos' Backup, for example).
    public init(extra: [(title: String, symbol: String, action: () -> Void)] = [], settings: @escaping () -> Void) {
        self.extra = extra
        self.settings = settings
    }

    public var body: some View {
        // the module's Notifications first (its bell, the same everywhere), then the avatar
        HStack(spacing: 10) {
            ModuleNotificationsButton()
            menu
        }
    }

    var menu: some View {
        Menu {
            if let account {
                Section(t("ios.ui.account_header", "{name} · @{username}", ["name": account.name, "username": account.username])) {}
            }
            ForEach(Array(extra.enumerated()), id: \.offset) { _, e in
                Button(e.title, systemImage: e.symbol, action: e.action)
            }
            Button(t("ios.ui.settings", "Settings"), systemImage: "gearshape", action: settings)
            if let account {
                Button(t("ios.ui.your_account", "Your OwnWing account"), systemImage: "person.crop.circle") { account.openAccount() }
            }
            if let show = apps?.show {
                Button(t("ios.ui.all_apps", "All apps"), systemImage: "square.grid.2x2") { show() }
            }
            // a shared iPhone: the others signed in here, and someone new
            if let account, !account.others.isEmpty || account.addAccount != nil {
                Menu(t("ios.ui.switch_account", "Switch account"), systemImage: "person.2") {
                    ForEach(account.others.indices, id: \.self) { i in
                        let o = account.others[i]
                        Button(t("ios.ui.account_header", "{name} · @{username}", ["name": o.name, "username": o.username])) { account.switchTo(o.sub) }
                    }
                    if let add = account.addAccount {
                        Divider()
                        Button(t("ios.ui.add_account", "Add another account"), systemImage: "person.badge.plus") { add() }
                    }
                }
            }
            if account != nil {
                Divider()
                Button(t("ios.ui.sign_out_ownwing", "Sign out of OwnWing"), systemImage: "rectangle.portrait.and.arrow.right", role: .destructive) { confirmSignOut = true }
            }
        } label: {
            Group {
                if let account {
                    OwnWingAvatar(name: account.name, me: true, size: 38)
                } else {
                    Image(systemName: "person.crop.circle").font(.system(size: 24, weight: .medium))
                        .frame(width: 38, height: 38)
                }
            }
            .accessibilityLabel(t("ios.ui.your_account_short", "Your account"))
        }
        .ownwingSignOutConfirmation(isPresented: $confirmSignOut, account: account)
    }
}

/// A person's initials: ink for the one signed in (`me`), else quiet in the colours of the app around them.
public struct OwnWingAvatar: View {
    let name: String
    let me: Bool
    var size: CGFloat
    @Environment(\.room) private var room
    public init(name: String, me: Bool = false, size: CGFloat = 40) { self.name = name; self.me = me; self.size = size }
    public var body: some View {
        Text(OwnWingAvatar.initials(name))
            .font(.custom(Typeface.name, fixedSize: size * 0.38)).foregroundStyle(me ? Brand.onInk : room.text)
            .frame(width: size, height: size)
            .background(me ? Brand.ink : room.soft, in: Circle())
            .accessibilityHidden(true)
    }
    public static func initials(_ name: String) -> String {
        let parts = name.split(separator: " ")
        var out = parts.first?.first.map(String.init) ?? "?"
        if parts.count > 1, let c = parts.last?.first { out.append(c) }
        return out.uppercased()
    }
}
