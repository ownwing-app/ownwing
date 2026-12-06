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
/// hit, Today, the launcher, Settings, a dev route), "‹ Home", a swipe down and signing out all land on the hub.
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
                // the first launch: where this person's OwnWing ID is (nothing is built in)
                ServerAddressView()
            } else if !app.signedIn {
                OwnWingSignInView()
            } else if lock.locked && !app.devMode {
                LockView(lock: lock)
            } else {
                HubView(zoom: zoom)
                    .task { await app.connectAll() }
                    .task { await app.refreshAccount() }
                    // a swipe down (the zoom's own gesture) sets nil: back to the hub, like the button
                    .fullScreenCover(item: Binding(get: { app.openModule }, set: { if $0 == nil { app.goHome() } })) { m in
                        ModuleScreen(module: m)
                            .environment(\.goHome, GoHomeAction { app.goHome() })
                            .environment(\.moduleEntry, app.openEntry)
                            // Contacts' "See their photos": Photos opens on that person
                            .environment(\.openPhotosPerson, OpenPhotosPerson { id, name in
                                // the face and count come from Photos; the contact's own copy of the name if it doesn't answer
                                Task {
                                    let person = (try? await app.photos.api.person(Int64(id))) ?? Person(id: Int64(id), name: name)
                                    app.photos.link = .person(person)
                                    app.open(.photos)
                                }
                            })
                            // every module's avatar menu: Your OwnWing account, Sign out of OwnWing
                            .environment(\.ownwingAccount, app.person.map { p in
                                OwnWingAccount(sub: p.sub, name: p.name, username: p.username, others: app.accounts.others.map { ($0.sub, $0.name, $0.username) }, openAccount: { accountFromModule = true }, switchTo: { sub in
                                    _ = Task { await app.switchAccount(to: sub) }
                                }, addAccount: {
                                    _ = Task { await app.beginAddingAccount() }
                                }, signOut: {
                                    app.goHome()
                                    Task { await app.signOut() }
                                })
                            })
                            // an app picked in Settings opens once Settings has gone
                            .sheet(isPresented: $accountFromModule, onDismiss: app.openPending) { SettingsScreen() }
                            .modifier(ZoomFrom(id: m, namespace: zoom))
                    }
            }
        }
        // the language in force: a change made in Settings rebuilds the screens once Settings closes
        // and another account: every screen, sheet and Settings starts over for the person now open
        .id("\(app.language.appliedRevision)-\(app.accountGeneration)")
        .modifier(LanguageEnvironment(language: app.language))
        // OwnWing's blue for everything the shell draws; each module sets its own inside it
        .tint(Palette.accent)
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

/// One module, full screen: its native screens once OwnWing ID has connected it.
struct ModuleScreen: View {
    let module: ModuleID
    @Environment(AppModel.self) private var app
    @Environment(\.goHome) private var goHome
    @State private var launcher = false

    var body: some View {
        Group {
            if app.connected.contains(module) {
                switch module {
                case .photos: PhotosApp(model: app.photos)
                case .files: FilesApp(model: app.files)
                case .calendar: CalendarApp(model: app.calendar)
                case .reminders: RemindersApp(model: app.reminders)
                case .contacts: ContactsApp(model: app.contacts)
                default: app.extensions[module]?.rootView() ?? app.adaptive[module]?.rootView()
                }
            } else {
                NavigationStack {
                    Group {
                        if !app.isSetUp(module) {
                            MessageView(symbol: "square.dashed", title: t("ios.app.root.not_set_up", "{app} isn't set up on this server", ["app": module.title]),
                                        message: t("ios.app.root.ask_admin", "Ask whoever runs your OwnWing to turn it on, or enter its address in Settings › Apps › {app}.", ["app": module.title]))
                        } else if let e = app.connectErrors[module] {
                            MessageView(symbol: "wifi.exclamationmark", title: t("ios.app.root.cant_reach", "Couldn't reach {app}", ["app": module.title]), message: e, action: (t("ios.app.root.try_again", "Try again"), { Task { await app.connect(module) } }))
                        } else {
                            ProgressView(t("ios.app.root.connecting", "Connecting to {app}…", ["app": module.title])).task { await app.connect(module) }
                        }
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .shellBackground()
                    .toolbar { ToolbarItem(placement: .topBarLeading) { OwnWingHubButton() } }
                }
            }
        }
        .id("\(module.rawValue)-\(app.generation[module] ?? 0)")
        // "‹ Home" (its long press) and the avatar menu's All apps; this screen presents the launcher
        .environment(\.ownwingApps, launcherApps)
        // a pick in the launcher opens once it has gone, so nothing stays stacked under the app
        .sheet(isPresented: $launcher, onDismiss: app.openPending) { AppLauncher(apps: app.ownwingApps(current: module, inSheet: true)) }
        .onChange(of: unauthorized) { _, gone in
            if gone { app.handleUnauthorized(module) }
        }
    }

    var launcherApps: OwnWingApps {
        var a = app.ownwingApps(current: module)
        a.show = { launcher = true }
        return a
    }

    /// The module's main screen got a 401: its own session ended; OwnWing ID reconnects it.
    var unauthorized: Bool {
        guard app.connected.contains(module) else { return false }
        switch module {
        case .photos: return app.photos.memories.error?.isUnauthorized ?? false
        case .files: return app.files.unauthorized
        case .calendar: return app.calendar.unauthorized
        case .reminders: return app.reminders.unauthorized
        case .contacts: return app.contacts.unauthorized
        default: return app.extensions[module]?.unauthorized ?? app.adaptive[module]?.unauthorized ?? false
        }
    }
}
