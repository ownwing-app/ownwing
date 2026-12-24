import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore
import PhotosFeature
import FilesFeature
import CalendarFeature
import RemindersFeature
import ContactsFeature
import UIFeature

/// Home: sign in once, Face ID to open, the hub as the home screen, and each module full screen
/// as if it were its own app (it zooms out of its tile). However it was opened (a tile, a search
/// hit, Today, the launcher, Settings, a dev route), "‹ Home", a swipe down, a swipe from the left edge of
/// its first screen (`ModuleEdgeSwipe`) and signing out all land on the hub.
struct RootView: View {
    @Environment(AppModel.self) private var app
    @Environment(\.scenePhase) private var phase
    @State private var lock = Lock()
    @AppStorage(OwnWingAppearance.key) private var appearance = OwnWingAppearance.system.rawValue
    @State private var accountFromModule = false
    @Namespace private var zoom

    var body: some View {
        Group {
            if DevMarks.shown {
                // OWNWING_DEV_ROUTE=marks (Debug builds): every app mark, for screenshots
                DevMarks()
            } else if DevLivePreview.shown {
                // OWNWING_DEV_ROUTE=live/preview (Debug builds): the Live Activity's faces with sample data
                DevLivePreview()
            } else if app.serverAddress == nil && !app.devMode {
                // the first launch: where this person's OwnWing is (nothing is built in)
                ServerAddressView()
            } else if !app.signedIn {
                OwnWingSignInView()
            } else if lock.locked && (!app.devMode || Lock.shown) {
                LockView(lock: lock)
            } else {
                HubView(zoom: zoom)
                    .task { await app.connectAll() }
                    .task { await app.refreshAccount() }
                    // after a sign-in, backup off: asked once, over Home or over the app that's open
                    .onChange(of: app.askBackup, initial: true) { _, ask in if ask { BackupPrompt.show(app) } }
                    // a swipe down (the zoom's own gesture) sets nil: back to the hub, like the button
                    .fullScreenCover(item: Binding(get: { app.openModule }, set: { if $0 == nil { app.goHome() } })) { m in
                        ModuleScreen(module: m)
                            .moduleContext(app) { accountFromModule = true }
                            // an app picked in Settings opens once Settings has gone
                            .sheet(isPresented: $accountFromModule, onDismiss: app.openPending) { SettingsScreen() }
                            // Home shows under the module while the left-edge swipe moves it (ModuleEdgeSwipe)
                            .presentationBackground(.clear)
                            .modifier(ZoomFrom(id: m, namespace: zoom))
                    }
            }
        }
        // the language in force: a change made in Settings rebuilds the screens once Settings closes
        // and another account: every screen, sheet and Settings starts over for the person now open
        .id("\(app.language.appliedRevision)-\(app.accountGeneration)")
        .modifier(LanguageEnvironment(language: app.language))
        // OwnWing's blue for everything the shell draws; each module sets its own inside it
        .room(.ownwing)
        .preferredColorScheme(OwnWingAppearance(rawValue: appearance)?.scheme)
        .ownwingSensory(.impact(weight: .medium), trigger: app.openModule)
        .onChange(of: phase) { _, p in
            if p == .background { lock.didEnterBackground() }
            if p == .active { lock.willEnterForeground(); PhotosBackup.shared.foreground() }
        }
        .onChange(of: app.connected.contains(.photos)) { _, on in if on { PhotosBackup.shared.kick() } }
        // a tap on an extension's Live Activity: its screen (packages/contracts/ui/README.md § 2.2 `open`)
        .onOpenURL { url in
            if let link = OwnWingLiveLink.parse(url) { app.openLive(ext: link.ext, path: link.path) }
        }
    }
}

/// After each sign-in, with photo backup off: "Back up this iPhone's photos?" (an alert, as iOS asks
/// for iCloud Photos). Turn on asks for photo access the usual way and backs up everything; Not now
/// waits for the next sign-in (`AppModel.askBackup`). Android asks the same. UIKit's alert, over
/// whatever is on top: it fills Turn on with OwnWing's blue under a white label, where SwiftUI's
/// alert drew that label in the tint too (black or blue on the blue).
@MainActor
enum BackupPrompt {
    static func show(_ app: AppModel) {
        guard let top = StepUpPrompt.topController() else { return }
        let a = UIAlertController(title: t("ios.photos.prompt.title", "Back up this iPhone's photos?"),
                                  message: t("ios.photos.prompt.message", "Your photos and videos go to your own server, even when OwnWing is closed. Deleting a photo here never deletes it there."),
                                  preferredStyle: .alert)
        a.addAction(UIAlertAction(title: t("ios.photos.not_now", "Not now"), style: .cancel) { _ in app.askBackup = false })
        let on = UIAlertAction(title: t("ios.photos.prompt.turn_on", "Turn on"), style: .default) { _ in
            app.askBackup = false
            Task { await PhotosBackup.shared.turnOn(everything: true) }
        }
        a.addAction(on)
        a.preferredAction = on
        a.view.tintColor = UIColor(named: "AccentColor")
        top.present(a, animated: true)
    }
}

/// iOS 18's zoom transition from the tile on Home; a plain cover before that.
struct ZoomFrom: ViewModifier {
    let id: ModuleID
    let namespace: Namespace.ID
    func body(content: Content) -> some View {
        if #available(iOS 18.0, *) {
            content.navigationTransition(.zoom(sourceID: id, in: namespace))
        } else {
            content
        }
    }
}
