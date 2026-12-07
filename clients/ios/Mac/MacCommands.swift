import SwiftUI
import OwnWingCore
import OwnWingUI

/// The menus: the app menu's Settings… (⌘,) and Sign Out, the View menu's sidebar (⌃⌘S), and a Go menu with Home and each
/// app (⌘1 Home, ⌘2… the apps in Home's order) for the window in front.
struct MacCommands: Commands {
    let app: AppModel
    let settingsRoute: MacSettingsRoute
    @FocusedBinding(\.macPlace) private var place
    @FocusedBinding(\.macSidebar) private var sidebar
    @Environment(\.openSettings) private var openSettings

    var body: some Commands {
        ToolbarCommands()
        CommandGroup(before: .toolbar) {
            Button(sidebar == false ? t("ios.mac.menu.show_sidebar", "Show Sidebar") : t("ios.mac.menu.hide_sidebar", "Hide Sidebar")) { sidebar?.toggle() }
                .keyboardShortcut("s", modifiers: [.control, .command])
                .disabled(sidebar == nil)
        }
        CommandGroup(after: .appSettings) {
            Button(t("ios.mac.menu.account", "Your Account…")) { settingsRoute.open([.profile], with: openSettings) }
                .disabled(!app.signedIn)
        }
        CommandGroup(replacing: .appTermination) {
            Button(t("ios.mac.menu.sign_out", "Sign Out of OwnWing")) {
                app.goHome()
                Task { await app.signOut() }
            }
            .disabled(!app.signedIn || app.devMode)
            Divider()
            Button(t("ios.mac.menu.quit", "Quit OwnWing")) { NSApp.terminate(nil) }
                .keyboardShortcut("q")
        }
        CommandMenu(t("ios.mac.menu.go", "Go")) {
            Button(t("ios.ui.home", "Home")) { go(nil) }
                .keyboardShortcut("1")
                .disabled(place == nil)
            Divider()
            ForEach(Array(app.modules.prefix(8).enumerated()), id: \.element) { i, m in
                Button(m.title) { go(m) }
                    .keyboardShortcut(KeyEquivalent(Character(String(i + 2))))
                    .disabled(place == nil)
            }
            ForEach(Array(app.modules.dropFirst(8)), id: \.self) { m in
                Button(m.title) { go(m) }.disabled(place == nil)
            }
        }
    }

    func go(_ m: ModuleID?) {
        place = MacPlace(m)
    }
}
