import SwiftUI
import OwnWingCore
import OwnWingUI

/// Which Settings pane and page the Settings window opens at (Home's avatar, a module's "Your OwnWing account", the app
/// menu, a dev route).
@MainActor @Observable
final class MacSettingsRoute {
    /// The pane shown (the toolbar's selection): the one last viewed, kept across launches (Apple's HIG: Settings
    /// reopens the pane last viewed, unless something asks for a page).
    var pane: SettingsPane = SettingsPane(rawValue: UserDefaults.standard.string(forKey: MacSettingsRoute.paneKey) ?? "") ?? .account {
        didSet { UserDefaults.standard.set(pane.rawValue, forKey: Self.paneKey) }
    }
    static let paneKey = "ownwing.mac.settings.pane"
    /// The pane the last `open` asked for, and the pages it opens on top of that pane's groups.
    private(set) var opened: SettingsPane = .account
    private(set) var path: [SettingsPage] = []
    /// Bumped on each open, so the window starts at the page asked for even when it is already open.
    private(set) var revision = 0

    func open(_ path: [SettingsPage], with openSettings: OpenSettingsAction) {
        let pane = SettingsPane.of(path.first)
        self.opened = pane
        self.pane = pane
        self.path = path
        #if DEBUG
        // OWNWING_DEV_ROUTE=settings/pane-<account|apps|general|people|server>: that pane's groups, for screenshots
        if let r = ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"], let i = r.range(of: "pane-"),
           let asked = SettingsPane(rawValue: String(r[i.upperBound...])) {
            self.opened = asked
            self.pane = asked
        }
        #endif
        revision += 1
        openSettings()
        NSApp.activate()
        // the Settings window in front and key, even when it was already open behind the main window
        Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(250))
            Self.window?.makeKeyAndOrderFront(nil)
        }
    }

    /// The Settings scene's window.
    static var window: NSWindow? { NSApp.windows.first { $0.identifier?.rawValue == "com_apple_SwiftUI_Settings_window" } }

    /// The pages a pane starts at: the ones asked for in the pane they belong to, none in the others.
    func start(_ pane: SettingsPane) -> [SettingsPage] { pane == opened ? path : [] }
}

/// OwnWing's Settings in the app menu's window (OwnWing › Settings…, ⌘,): a macOS Settings window whose toolbar holds
/// the panes, in the iPhone's order and words (brand.md § 11 "Settings"): Account, Apps, General, People (admins),
/// Server. Each pane is the iPhone's groups as System Settings' boxes and pushes the iPhone's own pages (a back chevron
/// and the page's title at the top of the pane); the window's title is the pane's name, it reopens the pane last viewed,
/// and minimise and zoom are dimmed (Apple's HIG, macos.md § 9). Signed out, or locked: the window says so instead.
struct MacSettingsWindow: View {
    @Environment(AppModel.self) private var app
    @Environment(Lock.self) private var lock
    @Environment(MacSettingsRoute.self) private var route
    @AppStorage(OwnWingAppearance.key) private var appearance = OwnWingAppearance.system.rawValue

    /// A pane's width: System Settings' content column.
    static let width: CGFloat = 650

    var panes: [SettingsPane] { SettingsPane.allCases.filter { $0 != .people || app.isAdmin(nil) } }

    var body: some View {
        @Bindable var route = route
        Group {
            if app.signedIn && (!lock.locked || app.devMode) {
                TabView(selection: $route.pane) {
                    ForEach(panes) { pane in
                        Tab(pane.title, systemImage: pane.symbol, value: pane) {
                            MacSettingsPane(pane: pane, path: route.start(pane))
                                .id(route.revision)
                        }
                    }
                }
            } else {
                ContentUnavailableView(t("ios.mac.settings.signed_out", "Sign in to OwnWing first"), systemImage: "person.crop.circle",
                                       description: Text(t("ios.mac.settings.signed_out_note", "Your account, your apps and this Mac's settings show here once you're signed in.")))
                    .frame(width: Self.width, height: 360)
            }
        }
        .modifier(LanguageEnvironment(language: app.language))
        .tint(Palette.accent)
        // every form in the window, its sheets' too, as System Settings' boxed groups, their switches the small ones
        .formStyle(.grouped)
        .toggleStyle(MacSettingsSwitch())
        // a button as the shared screens mean it (the iPhone's default): its label in the tint, a list row with no
        // push-button bezel around it, a toolbar item the system's own; a screen that wants a bordered or prominent one says so
        .buttonStyle(MacButtonStyle())
        .preferredColorScheme(OwnWingAppearance(rawValue: appearance)?.scheme)
        // switching panes keeps the toolbar still and moves the window's bottom edge
        .windowResizeAnchor(.top)
        .onAppear {
            // a pane this person no longer has (People, for someone who isn't an admin now): Account
            if !panes.contains(route.pane) { route.pane = .account }
            // a settings window is neither minimised nor zoomed: both buttons dimmed
            Task { @MainActor in
                try? await Task.sleep(for: .milliseconds(100))
                guard let w = MacSettingsRoute.window else { return }
                w.standardWindowButton(.miniaturizeButton)?.isEnabled = false
                w.standardWindowButton(.zoomButton)?.isEnabled = false
            }
        }
    }
}

/// One pane: a fixed width, and as tall as its groups (260–640): a taller page pushed on it makes the window taller
/// (a page beyond 640 scrolls), and going back gives the pane's own height again.
private struct MacSettingsPane: View {
    let pane: SettingsPane
    let path: [SettingsPage]
    @State private var height: CGFloat = 0

    var body: some View {
        SettingsScreen(path: path, pane: pane)
            .onPreferenceChange(SettingsPaneHeight.self) { h in
                // the tallest of the groups and the page over them, once drawn
                if h > 0 { height = h }
            }
            .frame(width: MacSettingsWindow.width, height: min(max(height == 0 ? 460 : height, 260), 640))
    }
}

/// A switch as System Settings draws one in a row: the small switch at the trailing edge.
private struct MacSettingsSwitch: ToggleStyle {
    func makeBody(configuration: Configuration) -> some View {
        HStack {
            configuration.label.accessibilityHidden(true)
            Spacer(minLength: 8)
            Toggle(isOn: configuration.$isOn) { configuration.label }
                .labelsHidden()
                .toggleStyle(.switch)
                .controlSize(.small)
        }
    }
}
