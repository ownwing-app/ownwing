// OwnWing for Mac (decision 0018): the iPhone's modules and app shell (OwnWing/App) in a Mac's own frame. One window
// per scene, each with its sidebar (MacWindow.swift); Settings in the app menu (⌘,); the menus and their shortcuts
// (MacCommands.swift); an extension's live document in the menu bar (MacLive.swift), where the iPhone shows a Live
// Activity.
import SwiftUI
import AppKit
import UserNotifications
import OwnWingCore
import OwnWingUI

@main
struct OwnWingMacApp: App {
    @NSApplicationDelegateAdaptor(MacAppDelegate.self) private var delegate
    @State private var app = AppModel()
    /// One lock for every window: Touch ID on launch and after five minutes away from the app.
    @State private var lock = Lock()
    @State private var settingsRoute = MacSettingsRoute()
    @State private var live = LiveCenter.shared

    var body: some Scene {
        WindowGroup(id: MacWindow.sceneID) {
            MacRootView()
                .environment(app)
                .environment(lock)
                .environment(settingsRoute)
                .ownwingMotion()
        }
        .defaultSize(width: 1180, height: 780)
        .windowToolbarStyle(.unified)
        .commands { MacCommands(app: app, settingsRoute: settingsRoute) }

        // OwnWing's Settings, the iPhone's pages in a window of their own (the app menu's Settings…, ⌘,)
        Settings {
            MacSettingsWindow()
                .environment(app)
                .environment(lock)
                .environment(settingsRoute)
                .ownwingMotion()
        }

        // an extension's live document (Pomodoro's timer): the counter in the menu bar, its controls under it
        @Bindable var live = live
        MenuBarExtra(isInserted: $live.inMenuBar) {
            MacLiveMenu(live: live)
                .environment(app)
        } label: {
            MacLiveLabel(live: live)
        }
        .menuBarExtraStyle(.menu)

        #if DEBUG
        // OWNWING_DEV_ROUTE=ext/<id>/menubar (dev-mac.sh): the menu bar item and its menu in a window, for screenshots
        Window("Menu bar", id: MacLiveDev.sceneID) {
            MacLiveDev(live: live)
                .environment(app)
                .ownwingMotion()
        }
        .windowResizability(.contentSize)
        #endif
    }
}

/// What has to be ready before the first window: the live documents' alerts show in front too and their actions run
/// here (packages/contracts/ui/README.md § 2.2).
final class MacAppDelegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_ notification: Notification) {
        UNUserNotificationCenter.current().delegate = LiveCenter.shared
        #if DEBUG
        MainActor.assumeIsolated { MacDevShot.start() }
        #endif
    }

    /// Closing the last window keeps OwnWing running while a live document is in the menu bar.
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        MainActor.assumeIsolated { LiveCenter.shared.shown.isEmpty }
    }
}
