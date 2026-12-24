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

/// One module: its native screens once OwnWing has connected it, full screen (RootView's cover).
struct ModuleScreen: View {
    let module: ModuleID
    @Environment(AppModel.self) private var app
    @Environment(\.goHome) private var goHome
    @State private var launcher = false
    /// Its stacks' depths: a swipe from the left edge of its first screen goes Home.
    @State private var depth = ModuleDepth()

    var body: some View {
        Group {
            if app.connected.contains(module) {
                switch module {
                case .photos: PhotosApp(model: app.photos)
                case .files: FilesApp(model: app.files)
                case .calendar: CalendarApp(model: app.calendar)
                case .reminders: RemindersApp(model: app.reminders)
                case .contacts: ContactsApp(model: app.contacts)
                default:
                    (app.extensions[module]?.rootView() ?? app.adaptive[module]?.rootView())
                        .modifier(ExtensionLanguage(app: app.directory.first { $0.id == module.rawValue }))
                }
            } else {
                NavigationStack {
                    Group {
                        if !app.isSetUp(module) {
                            Moment(.owenThink, title: t("ios.app.root.not_set_up", "{app} isn't set up on this server", ["app": module.title]),
                                   message: t("ios.app.root.ask_admin", "Ask whoever runs your OwnWing to turn it on, or enter its address in Settings › Apps › {app}.", ["app": module.title]))
                        } else if let e = app.connectErrors[module] {
                            Moment(.owenSleep, title: t("ios.app.root.cant_reach", "Couldn't reach {app}", ["app": module.title]), message: e, floor: 0.52, height: 200) {
                                Button(t("ios.app.root.try_again", "Try again")) { Task { await app.connect(module) } }.buttonStyle(.room(.ink))
                            }
                        } else {
                            ProgressView(t("ios.app.root.connecting", "Connecting to {app}…", ["app": module.title])).task { await app.connect(module) }
                        }
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .shellBackground()
                    .toolbar { RoomTool(.topBarLeading) { OwnWingHubButton(module.mark) } }
                    .roomStack()
                }
                .room(module.style)
                .reportsModuleDepth(0)
            }
        }
        .id("\(module.rawValue)-\(app.generation[module] ?? 0)")
        // a swipe from the left edge of its first screen: Home, following the finger
        .modifier(ModuleEdgeSwipe(depth: depth) { app.goHome() })
        // "‹ Home" (its long press) and the avatar menu's All apps; this screen presents the launcher
        .environment(\.ownwingApps, launcherApps)
        // a pick in the launcher opens once it has gone, so nothing stays stacked under the app
        .sheet(isPresented: $launcher, onDismiss: app.openPending) { AppLauncher(apps: app.ownwingApps(current: module, inSheet: true)) }
        // its Notifications: the bell in its top bar, the inbox for this app only in a sheet (a tap opens once it has gone)
        .environment(\.moduleNotifications, ModuleNotifications(unread: app.notifications.unreadByApp[module.rawValue] ?? 0) { [notifications = app.notifications, id = module.rawValue] in
            notifications.sheet = NotificationsSheet(app: id)
        })
        .sheet(item: Bindable(app.notifications).sheet, onDismiss: app.notifications.openPending) { s in
            NavigationStack { NotificationsScreen(appID: s.app, inSheet: true) }
        }
        // an extension that reads Apple Health asks, once, when its screens first come up
        .task(id: app.connected.contains(module)) { if app.connected.contains(module) { app.health.opened(module) } }
        .sheet(item: Bindable(app.health).offer) { HealthConnectSheet(link: $0.link) }
        .onChange(of: unauthorized) { _, gone in
            if gone { app.handleUnauthorized(module) }
        }
    }

    var launcherApps: OwnWingApps {
        var a = app.ownwingApps(current: module)
        a.show = { launcher = true }
        return a
    }

    /// The module's main screen got a 401: its own session ended; OwnWing reconnects it.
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

/// An extension that doesn't speak the chosen language says so, over its own screens.
struct ExtensionLanguage: ViewModifier {
    let app: OwnWingID.AppEntry?
    func body(content: Content) -> some View {
        if let app, let tags = app.languages {
            content.languageNotice(id: app.id, app: app.name, bottom: 92, speaks: I18n.speaksTags(tags))
        } else {
            content
        }
    }
}

extension View {
    /// What every module reads from the app around it: Home, where it was opened at, Contacts' "See their photos",
    /// and the avatar menu's account (`openAccount`: OwnWing's Settings, a sheet).
    func moduleContext(_ app: AppModel, openAccount: @escaping @MainActor () -> Void) -> some View {
        environment(\.goHome, GoHomeAction { app.goHome() })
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
                OwnWingAccount(sub: p.sub, name: p.name, username: p.username, others: app.accounts.others.map { ($0.sub, $0.name, $0.username) }, openAccount: openAccount, switchTo: { sub in
                    _ = Task { await app.switchAccount(to: sub) }
                }, addAccount: {
                    _ = Task { await app.beginAddingAccount() }
                }, signOut: {
                    app.goHome()
                    Task { await app.signOut() }
                })
            })
    }
}
