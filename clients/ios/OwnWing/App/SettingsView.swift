import SwiftUI
import OwnWingCore
import OwnWingUI

/// A page of Settings, pushed on its navigation stack.
enum SettingsPage: Hashable {
    case profile
    case app(ModuleID)
    case security
    case passkeys
    /// Two-step codes: on or off.
    case twoStep
    case devices
    case appPasswords
    /// Connected agents: the coding agents using this person's apps (`AgentsPage`).
    case agents
    case deviceSync
    case people
    /// Someone in People, their sheet open (a search hit).
    case person(String)
    /// The groups, and one of them ("new": a new one).
    case groups
    case group(String)
    case activity
    /// Single sign-on: the applications and protected sites, one application, one site, one role
    /// (`role(id, app:)`; id "new" makes one for `app`).
    case sso
    case ssoApp(String)
    case ssoSite(String)
    case ssoRole(String, app: String?)
    case appearance
    /// Notifications: this device's alerts, and each app on or off.
    case notifications
    case language
    case ownwingID
    case certificate
    case about

    #if DEBUG
    /// The page a dev route names (`settings/<name>`; `settings/app-photos` for an app's page).
    static func dev(_ name: String) -> SettingsPage? {
        switch name {
        case "profile", "storage": .profile
        case "security", "faceid": .security
        case "passkeys": .passkeys
        case "two-step": .twoStep
        case "devices": .devices
        case "app-passwords": .appPasswords
        case "agents": .agents
        case "sync", "this-iphone": .deviceSync
        case "people": .people
        case "groups": .groups
        case "activity": .activity
        case "sso": .sso
        case "appearance": .appearance
        case "notifications": .notifications
        case "language": .language
        case "server", "ownwingid": .ownwingID
        case "certificate": .certificate
        case "about": .about
        case let n where n.hasPrefix("app-"): ModuleID(appID: String(n.dropFirst(4))).map { .app($0) }
        // settings/person-<sub>: their sheet; settings/groups/group-<id|first|new>;
        // settings/sso/sso-app-<id>, sso-site-<id>, sso-role-<id>
        case let n where n.hasPrefix("person-"): .person(String(n.dropFirst(7)))
        case let n where n.hasPrefix("group-"): .group(String(n.dropFirst(6)))
        case let n where n.hasPrefix("sso-app-"): .ssoApp(String(n.dropFirst(8)))
        case let n where n.hasPrefix("sso-site-"): .ssoSite(String(n.dropFirst(9)))
        case let n where n.hasPrefix("sso-role-"): .ssoRole(String(n.dropFirst(9)), app: nil)
        default: nil
        }
    }
    #endif
}

/// A pane of the Mac's Settings window (its toolbar's tabs): the iPhone's Settings groups, in the iPhone's order and
/// words (brand.md § 11 "Settings"). The iPhone shows them all on one screen.
enum SettingsPane: String, CaseIterable, Identifiable, Hashable {
    case account, apps, general, people, server
    var id: String { rawValue }

    var title: String {
        switch self {
        case .account: t("ios.settings.profile.account", "Account")
        case .apps: t("ios.settings.apps", "Apps")
        case .general: t("ios.settings.general", "General")
        case .people: t("ios.settings.people", "People")
        case .server: t("ios.settings.server", "Server")
        }
    }

    var symbol: String {
        switch self {
        case .account: "person.crop.circle"
        case .apps: "square.grid.2x2"
        case .general: "gearshape"
        case .people: "person.2"
        case .server: "server.rack"
        }
    }

    /// The pane a page lives in (an empty path: Account, as Home's avatar opens it).
    static func of(_ page: SettingsPage?) -> SettingsPane {
        switch page {
        case nil, .profile, .security, .passkeys, .twoStep, .devices, .appPasswords, .agents: .account
        case .app: .apps
        case .appearance, .notifications, .language, .deviceSync: .general
        case .people, .person, .groups, .group, .activity, .sso, .ssoApp, .ssoSite, .ssoRole: .people
        case .ownwingID, .certificate, .about: .server
        }
    }
}

/// How tall a Mac Settings pane's groups are, so the window fits them (Mac/MacSettings.swift).
struct SettingsPaneHeight: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = max(value, nextValue()) }
}

/// Settings opened at a page (the hub's avatar, a module's "Your OwnWing account", a dev route).
struct SettingsLaunch: Identifiable {
    let id = UUID()
    let path: [SettingsPage]
    init(_ path: [SettingsPage]) { self.path = path }

    #if DEBUG
    /// OWNWING_DEV_ROUTE=settings (or hub/account), settings/<page>[/<page>], hub/people, hub/activity,
    /// hub/settings/<page>. Only OwnWing's own routes: a module's (`<module>/settings`) is the module's.
    static func dev(_ route: String) -> [SettingsPage]? {
        switch route {
        case "hub/account", "hub/settings", "settings": return []
        case "hub/people": return [.people]
        case "hub/activity": return [.activity]
        default:
            let parts = route.split(separator: "/").map(String.init)
            guard parts.first == "settings" || parts.first == "hub", let i = parts.firstIndex(of: "settings") else { return nil }
            return parts.dropFirst(i + 1).compactMap(SettingsPage.dev)
        }
    }
    #endif
}

/// What every Settings page reads: OwnWing's account view (who you are, your apps, passkeys,
/// devices, two-step codes) and your recent activity, loaded once when Settings opens.
@MainActor @Observable
final class SettingsData {
    var account: OwnWingID.Account?
    var events: [OwnWingID.AuditEvent] = []
    var loading = true
    var error: String?
    /// Closes Settings (the sheet), from any page.
    var close: () -> Void = {}
    /// Opens another page on top (a site just protected), from any page.
    var push: (SettingsPage) -> Void = { _ in }

    func load(_ app: AppModel) async {
        loading = true
        account = await app.reportSecurity() ?? account
        events = (try? await app.ownwingID.activity(limit: 8)) ?? events
        #if DEBUG
        // the dev servers have no OwnWing: the contract's samples (dev-sim.sh passes them)
        if app.devMode {
            struct Envelope<T: Decodable>: Decodable { let data: T }
            struct Events: Decodable { let events: [OwnWingID.AuditEvent] }
            let env = ProcessInfo.processInfo.environment
            if account == nil, let json = env["OWNWING_DEV_ACCOUNT"] {
                do { account = try JSONDecoder().decode(Envelope<OwnWingID.Account>.self, from: Data(json.utf8)).data } catch { self.error = "Sample account: \(error)" }
            }
            if events.isEmpty, let json = env["OWNWING_DEV_ACTIVITY"] {
                events = Array(((try? JSONDecoder().decode(Envelope<Events>.self, from: Data(json.utf8)).data.events) ?? []).prefix(6))
            }
        }
        #endif
        loading = false
    }
}

/// Settings, in Apple Settings' structure (.claude/skills/ownwing-design § Settings): you first,
/// then your apps, sign-in and security, people and single sign-on for admins, general, the server,
/// and Sign Out alone at the end. Each row opens a page that repeats the pattern.
struct SettingsScreen: View {
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var path: [SettingsPage]
    @State private var data = SettingsData()
    /// People, roles, groups and applications for the admin pages, loaded when one opens.
    @State private var adminData = AdminData()
    @State private var confirmSignOut = false
    @State private var query = ""
    /// A row on this screen a search hit asked for (a switch, with no page): scrolled to once the search closes.
    @State private var scrollTarget: String?
    /// The people on the server, for search (admins; loaded on the first query).
    @State private var people: [OwnWingID.AdminPerson] = []
    @State private var peopleAsked = false
    /// A Mac pane's groups, measured (their content, the margin under them and 20 above): the Settings window is as tall as
    /// them (`SettingsPaneHeight`).
    @State private var paneHeight: CGFloat = 0
    @AppStorage(OwnWingAppearance.key) private var appearance = OwnWingAppearance.system.rawValue
    @AppStorage(OwnWingMotion.key) private var motion = "full"
    @AppStorage(Haptics.key) private var haptics = true
    @Environment(\.accessibilityReduceMotion) private var systemReduced

    /// The Mac Settings window's pane this screen draws (its groups only, as System Settings' boxes); nil on the
    /// iPhone: every group on one screen, with search.
    let pane: SettingsPane?

    init(path: [SettingsPage] = [], pane: SettingsPane? = nil) { _path = State(initialValue: path); self.pane = pane }

    var person: OwnWingID.Person? { data.account?.user ?? app.person }
    var admin: Bool { app.isAdmin(data.account) }

    var body: some View {
        NavigationStack(path: $path) {
            Group {
                if let pane { paneList(pane) } else { phoneList }
            }
            .navigationDestination(for: SettingsPage.self) { page in
                destination(page)
                    .settingsPaneBack(back: path.first == page ? pane?.title : nil)
            }
            .confirmationDialog(t("ios.settings.sign_out_title", "Sign out of OwnWing?"), isPresented: $confirmSignOut, titleVisibility: .visible) {
                Button(t("ios.settings.sign_out", "Sign Out"), role: .destructive) {
                    Task { await app.signOut(); dismiss() }
                }
            } message: {
                Text((AppleDevice.isMac ? t("ios.settings.sign_out_message_mac", "Every app on this Mac signs out. You'll need your passcode or {unlock} again.", ["unlock": Biometry.available ? Biometry.current.name : t("ios.settings.your_passcode", "your passcode")]) : t("ios.settings.sign_out_message", "Every app on this iPhone signs out. You'll need your passcode or {unlock} again.", ["unlock": Biometry.available ? Biometry.current.name : t("ios.settings.your_passcode", "your passcode")])))
            }
        }
        .environment(data)
        .environment(adminData)
        .environment(\.settingsPane, pane)
        // a language picked here shows in the rest of the app once Settings is closed
        .onDisappear { app.language.flush() }
        .task {
            // the Mac's Settings window has no sheet whose dismissal opens an app picked here: it opens now
            data.close = { dismiss(); if pane != nil { app.openPending() } }
            data.push = { path.append($0) }
            await data.load(app)
        }
    }

    /// A page of Settings, as a row opens it.
    @ViewBuilder func destination(_ page: SettingsPage) -> some View {
        switch page {
        case .profile: ProfilePage()
        case .app(let m): AppSettingsPage(module: m)
        case .security: SecurityPage()
        case .passkeys: PasskeysPage()
        case .twoStep: TwoStepPage()
        case .devices: DevicesPage()
        case .appPasswords: AppPasswordsPage()
        case .agents: AgentsPage()
        case .deviceSync: DeviceSyncPage()
        case .people: PeoplePage(me: person)
        case .person(let sub): PeoplePage(me: person, openSub: sub)
        case .groups: GroupsPage()
        case .group(let id): GroupPage(id: id)
        case .activity: AdminActivityPage()
        case .sso: SingleSignOnPage()
        case .ssoApp(let id): SSOAppPage(id: id)
        case .ssoSite(let id): SSOSitePage(id: id)
        case .ssoRole(let id, let a): SSORolePage(id: id, app: a)
        case .appearance: AppearancePage()
        case .notifications: NotificationsSettingsPage()
        case .language: LanguagePage()
        case .ownwingID: OwnWingIDPage()
        case .certificate: CertificatePage()
        case .about: AboutPage()
        }
    }

    /// The iPhone's Settings: every group on one screen, with search.
    var phoneList: some View {
        ScrollViewReader { scroller in
            List {
                if !query.trimmingCharacters(in: .whitespaces).isEmpty {
                    let q = query.trimmingCharacters(in: .whitespaces)
                    SettingsSearchResults(hits: SettingsHit.index(app: app, person: person, admin: admin, people: people).filter { $0.matches(q) }, open: open)
                } else {
                personCard
                apps
                security
                thisDevice
                if admin { administration }
                general
                server
                signOut
                }
            }
            .onChange(of: scrollTarget) { _, target in
                guard let target else { return }
                Task {
                    // the search's results give way to Settings' groups first
                    try? await Task.sleep(for: .milliseconds(300))
                    withAnimation { scroller.scrollTo(target, anchor: .center) }
                    scrollTarget = nil
                }
            }
            .searchable(text: $query, prompt: admin ? t("ios.settings.search.prompt_admin", "Search settings, apps and people") : t("ios.settings.search.prompt", "Search settings and apps"))
            .onChange(of: query) { _, q in
                guard admin, !peopleAsked, !q.isEmpty else { return }
                peopleAsked = true
                Task { people = (try? await app.ownwingID.people()) ?? [] }
            }
            #if DEBUG
            // OWNWING_DEV_ROUTE=settings/search-<query> (search with a query),
            // OWNWING_DEV_ROUTE=settings/end (the bottom) or settings/at-<group> (apps, security,
            // people, general, server): Settings scrolled there, for screenshots
            .task {
                guard let r = ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"], r.hasPrefix("settings/") else { return }
                let last = r.split(separator: "/").last.map(String.init) ?? ""
                try? await Task.sleep(for: .milliseconds(600))
                if last == "end" { scroller.scrollTo("signout", anchor: .bottom) }
                if last.hasPrefix("at-") { scroller.scrollTo(String(last.dropFirst(3)), anchor: .top) }
                if last.hasPrefix("search-") { query = String(last.dropFirst(7)) }
            }
            #endif
        }
        .listStyle(.insetGrouped)
        .navigationTitle(t("ios.settings.title", "Settings"))
        .navigationBarTitleDisplayMode(.large)
        .toolbar {
            // the Mac's Settings are a window of their own, closed like any window
            if !Platform.isMac {
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("ios.settings.done", "Done")) { dismiss() }.fontWeight(.semibold)
                }
            }
        }
    }

    /// A pane of the Mac's Settings window: its groups as System Settings' boxes, the window's title its name.
    func paneList(_ pane: SettingsPane) -> some View {
        GroupedList {
            switch pane {
            case .account:
                personCard
                security
                signOut
            case .apps: apps
            case .general:
                general
                thisDevice
            case .people: if admin { administration }
            case .server: server
            }
        }
        .navigationTitle(pane.title)
        .onScrollGeometryChange(for: CGFloat.self) { $0.contentSize.height + $0.contentInsets.bottom + 20 } action: { _, h in
            paneHeight = h.rounded()
        }
        .preference(key: SettingsPaneHeight.self, value: paneHeight)
    }

    // MARK: the groups

    /// You first: your card, opening your OwnWing account.
    @ViewBuilder var personCard: some View {
        if let p = person {
            Section {
                NavigationLink(value: SettingsPage.profile) { OwnWingPersonCard(name: p.name, seed: p.sub) }
                    .accessibilityIdentifier("settings.profile")
            }
        }
    }

    /// Sign Out, alone at the end: the iPhone's red row; in the Mac's Account pane a push button at the row's trailing
    /// edge beside where OwnWing is, as System Settings signs out of an account.
    var signOut: some View {
        let privacy = app.ownwingIDHost.isEmpty ? t("ios.settings.footer_private", "OwnWing · private to your server") : t("ios.settings.footer_private_host", "OwnWing · {host} · private to your server", ["host": app.ownwingIDHost])
        return Group {
            if pane == nil {
                Section {
                    Button(role: .destructive) { confirmSignOut = true } label: {
                        Text(t("ios.settings.sign_out", "Sign Out")).frame(maxWidth: .infinity)
                    }
                    .foregroundStyle(Palette.danger)
                    .accessibilityIdentifier("settings.signout")
                } footer: {
                    Label(privacy, systemImage: "lock.fill")
                        .font(.footnote)
                        .frame(maxWidth: .infinity)
                        .padding(.top, 8)
                }
                .id("signout")
            } else {
                Section {
                    LabeledContent {
                        // it asks first, so its title ends with "…" (Apple's HIG)
                        Button(t("ios.mac.settings.sign_out", "Sign Out…")) { confirmSignOut = true }
                            .buttonStyle(.bordered)
                            .accessibilityIdentifier("settings.signout")
                    } label: {
                        Label(privacy, systemImage: "lock.fill").foregroundStyle(Palette.label2)
                    }
                }
            }
        }
    }

    var apps: some View {
        Section {
            ForEach(app.modules) { m in
                NavigationLink(value: SettingsPage.app(m)) {
                    SettingLabel(m.title, value: app.problem(m)) { AppMark(m.mark, size: IconChip.size) }
                }
                .accessibilityIdentifier("settings.app.\(m.rawValue)")
                .id(m == app.modules.first ? "apps" : m.rawValue)
            }
        } header: {
            // a pane of the same name needs no header
            if pane != .apps { Text(t("ios.settings.apps", "Apps")) }
        } footer: {
            Text(t("ios.settings.apps_footer", "Each app's own settings, and the server it talks to. Which apps you have is up to your OwnWing admin."))
        }
    }

    var security: some View {
        Section {
            NavigationLink(value: SettingsPage.security) {
                SettingLabel(SecurityPage.title) { IconChip(Biometry.available ? Biometry.current.symbol : "lock.fill", .green) }
            }
            .id("security")
            NavigationLink(value: SettingsPage.passkeys) {
                SettingLabel(t("ios.settings.passkeys", "Passkeys"), value: data.account.map { "\($0.passkeyList?.count ?? $0.passkeys)" }) { IconChip("person.badge.key.fill", .gray) }
            }
            NavigationLink(value: SettingsPage.twoStep) {
                SettingLabel(t("ios.settings.two_step", "Two-Step Codes"), value: data.account?.mfa.map { $0 ? t("ios.settings.on", "On") : t("ios.settings.off", "Off") }) { IconChip("lock.shield.fill", .blue) }
            }
            NavigationLink(value: SettingsPage.devices) {
                SettingLabel(t("ios.settings.devices", "Devices"), value: data.account.map { "\(SignedIn.all($0).count)" }) { IconChip("laptopcomputer.and.iphone", .blue) }
            }
            NavigationLink(value: SettingsPage.appPasswords) {
                SettingLabel(t("ios.apppw.title", "App Passwords")) { IconChip("key.fill", .indigo) }
            }
            .accessibilityIdentifier("settings.app_passwords")
            NavigationLink(value: SettingsPage.agents) {
                SettingLabel(t("ios.agents.title", "Connected Agents")) { IconChip("chevron.left.forwardslash.chevron.right", .blue) }
            }
            .accessibilityIdentifier("settings.agents")
        } header: {
            Text(t("ios.settings.security_header", "Sign-in & security"))
        } footer: {
            Text((AppleDevice.isMac ? t("ios.settings.security_footer_mac", "{lock} and the passcode keep OwnWing safe on this Mac. Passkeys, two-step codes and devices are your OwnWing account everywhere.", ["lock": Biometry.available ? Biometry.current.name : t("ios.settings.the_lock", "The lock")]) : t("ios.settings.security_footer", "{lock} and the passcode keep OwnWing safe on this iPhone. Passkeys, two-step codes and devices are your OwnWing account everywhere.", ["lock": Biometry.available ? Biometry.current.name : t("ios.settings.the_lock", "The lock")])))
        }
    }

    /// This iPhone's own apps synced with OwnWing (a setup profile, `DeviceSyncPage`).
    var thisDevice: some View {
        Section {
            NavigationLink(value: SettingsPage.deviceSync) {
                SettingLabel(t("ios.sync.title", "Calendar, Reminders & Contacts")) { IconChip("calendar", .red) }
            }
            .id("this-iphone")
            .accessibilityIdentifier("settings.sync")
        } header: {
            Text(app.deviceKind == "ipad" ? t("ios.settings.this_ipad", "This iPad") : app.deviceKind == "mac" ? t("ios.settings.this_mac", "This Mac") : (AppleDevice.isMac ? t("ios.settings.this_iphone_mac", "This Mac") : t("ios.settings.this_iphone", "This iPhone")))
        }
    }

    var administration: some View {
        Group {
            Section {
                NavigationLink(value: SettingsPage.people) {
                    SettingLabel(t("ios.settings.people", "People")) { IconChip("person.2.fill", .indigo) }
                }
                .id("people")
                NavigationLink(value: SettingsPage.groups) {
                    SettingLabel(t("ios.settings.groups", "Groups")) { IconChip("person.3.fill", .indigo) }
                }
                NavigationLink(value: SettingsPage.activity) {
                    SettingLabel(t("ios.settings.activity", "Activity")) { IconChip("list.bullet.rectangle.fill", .gray) }
                }
            } header: {
                Text(t("ios.settings.people_header", "People & groups"))
            } footer: {
                Text(t("ios.settings.people_footer", "Everyone on your server, the apps each person has, and what happened at OwnWing. Every change asks for {unlock} first.", ["unlock": Biometry.available ? Biometry.current.name : t("ios.settings.your_passcode", "your passcode")]))
            }
            Section {
                NavigationLink(value: SettingsPage.sso) {
                    SettingLabel(t("ios.settings.sso_apps", "Applications & Sites")) { IconChip("square.grid.2x2.fill", .purple) }
                }
            } header: {
                Text(t("ios.settings.sso_header", "Single sign-on"))
            } footer: {
                Text(t("ios.settings.sso_footer", "The apps and protected sites that sign in with OwnWing, and their roles. Every change asks for {unlock} first.", ["unlock": Biometry.available ? Biometry.current.name : t("ios.settings.your_passcode", "your passcode")]))
            }
        }
    }

    var general: some View {
        Section {
            NavigationLink(value: SettingsPage.appearance) {
                SettingLabel(t("ios.settings.appearance", "Appearance"), value: OwnWingAppearance(rawValue: appearance)?.label) { IconChip("circle.lefthalf.filled", .blue) }
            }
            .id("general")
            NavigationLink(value: SettingsPage.notifications) {
                SettingLabel(t("ios.notifications.title", "Notifications")) { IconChip("bell.badge.fill", .red) }
            }
            .id("notifications")
            .accessibilityIdentifier("settings.notifications")
            NavigationLink(value: SettingsPage.language) {
                SettingLabel(t("ios.settings.language", "Language"), value: app.language.current.name) { IconChip("globe", .teal) }
            }
            Toggle(isOn: Binding(get: { motion == "full" && !systemReduced }, set: { motion = $0 ? "full" : "reduced" })) {
                SettingLabel(t("ios.settings.animations", "Animations")) { IconChip("sparkles", .purple) }
            }
            .disabled(systemReduced)
            .id("animations")
            // a Mac has no haptics to turn off (decision 0018)
            if !Platform.isMac {
                Toggle(isOn: $haptics) {
                    SettingLabel(t("ios.settings.haptics", "Haptics")) { IconChip("hand.tap.fill", .pink) }
                }
                .id("haptics")
                .onChange(of: haptics) { _, on in if on { Haptics.success() } }
            }
        } header: {
            if pane != .general { Text(t("ios.settings.general", "General")) }
        } footer: {
            Text(systemReduced
                 ? (AppleDevice.isMac ? t("ios.settings.general_footer_reduced_mac", "Appearance is one setting for every app, here and on the web. Reduce Motion is on in System Settings, so OwnWing keeps still.") : t("ios.settings.general_footer_reduced", "Appearance is one setting for every app, here and on the web. Reduce Motion is on in iOS Settings, so OwnWing keeps still."))
                 : (AppleDevice.isMac ? t("ios.settings.general_footer_mac", "Appearance is one setting for every app, here and on the web. Animations are for this Mac.") : t("ios.settings.general_footer", "Appearance is one setting for every app, here and on the web. Animations and haptics are for this iPhone.")))
        }
    }

    var server: some View {
        Section {
            NavigationLink(value: SettingsPage.ownwingID) {
                SettingLabel(t("ios.settings.ownwing_id", "OwnWing"), value: app.ownwingIDHost.isEmpty ? nil : app.ownwingIDHost) { OwnWingMark(size: IconChip.size) }
            }
            .id("server")
            NavigationLink(value: SettingsPage.certificate) {
                SettingLabel(t("ios.settings.certificate", "Certificate")) { IconChip("checkmark.seal.fill", .gray) }
            }
            NavigationLink(value: SettingsPage.about) {
                SettingLabel(t("ios.settings.about", "About"), value: AboutPage.version) { IconChip("info", .gray) }
            }
        } header: {
            if pane != .server { Text(t("ios.settings.server", "Server")) }
        } footer: {
            Text(t("ios.settings.server_footer", "OwnWing talks only to your own server. Nothing goes anywhere else."))
        }
    }

    /// A search hit: its page.
    func open(_ hit: SettingsHit) {
        if let page = hit.page { path.append(page) } else if let row = hit.anchor { query = ""; scrollTarget = row }
    }
}

extension AppModel {
    /// Whether the signed-in person runs this server (People, Activity, single sign-on).
    func isAdmin(_ account: OwnWingID.Account?) -> Bool {
        #if DEBUG
        if devMode && ProcessInfo.processInfo.environment["OWNWING_DEV_ADMIN"] == "1" { return true }
        #endif
        return account?.admin ?? (person?.kind == "admin")
    }

    /// What is wrong with a module's connection, for its row in Settings (nil when it's fine).
    func problem(_ m: ModuleID) -> String? {
        if connected.contains(m) { return nil }
        if !isSetUp(m) { return t("ios.settings.not_set_up", "Not set up") }
        return connectErrors[m] == nil ? t("ios.settings.connecting", "Connecting…") : t("ios.settings.offline", "Offline")
    }
}

extension EnvironmentValues {
    /// The Mac Settings window's pane a page is pushed in (nil on the iPhone).
    @Entry var settingsPane: SettingsPane? = nil
}

/// A pushed page's title, for the Mac pane's bar (`SettingsPaneBack`).
struct SettingsPageTitle: PreferenceKey {
    static let defaultValue: String? = nil
    static func reduce(value: inout String?, nextValue: () -> String?) { value = nextValue() ?? value }
}

extension View {
    /// A Settings page's title: the iPhone's navigation title; on the Mac the title in the pane's bar beside the back
    /// chevron, the window's title staying the pane's name (Apple's HIG for a settings window).
    @ViewBuilder func settingsTitle(_ title: String) -> some View {
        #if os(macOS)
        preference(key: SettingsPageTitle.self, value: title)
        #else
        navigationTitle(title)
        #endif
    }

    /// A page pushed in a Mac Settings pane gets its way back and its title at the top of the pane
    /// (`SettingsPaneBack`); `back`: where it goes back to (the pane's name from its first page, nil: "Back"). Nothing
    /// changes on the iPhone.
    func settingsPaneBack(back: String? = nil) -> some View { modifier(SettingsPaneBack(back: back)) }
}

/// A page pushed in a Mac Settings pane, as System Settings shows one: a back chevron and the page's title at the top
/// of the pane (⌘[ goes back), the window's title staying the pane's name, and no back button in the toolbar, which
/// holds the panes. The iPhone's pages keep their navigation bar.
struct SettingsPaneBack: ViewModifier {
    let back: String?
    @Environment(\.settingsPane) private var pane
    @Environment(\.dismiss) private var dismiss
    /// the page's title (`settingsTitle`)
    @State private var title: String?
    /// the page's groups, measured with the bar above them: the window grows to fit a taller page (`SettingsPaneHeight`)
    @State private var height: CGFloat = 0

    func body(content: Content) -> some View {
        if let pane {
            content
                .onPreferenceChange(SettingsPageTitle.self) { title = $0 }
                .onScrollGeometryChange(for: CGFloat.self) { $0.contentSize.height + $0.contentInsets.bottom + 56 } action: { _, h in
                    height = h.rounded()
                }
                .preference(key: SettingsPaneHeight.self, value: height)
                .navigationBarBackButtonHidden(true)
                .navigationTitle(pane.title)
                .safeAreaInset(edge: .top, spacing: 0) {
                    HStack(spacing: 8) {
                        Button { dismiss() } label: {
                            Image(systemName: "chevron.backward").fontWeight(.semibold).frame(width: 20, height: 20).contentShape(Rectangle())
                        }
                        .buttonStyle(.borderless)
                        .keyboardShortcut("[", modifiers: .command)
                        .help(back ?? t("ios.mac.settings.back", "Back"))
                        .accessibilityLabel(back ?? t("ios.mac.settings.back", "Back"))
                        .accessibilityIdentifier("settings.back")
                        if let title { Text(title).font(.headline).lineLimit(1) }
                        Spacer()
                    }
                    .padding(.horizontal, 20)
                    .padding(.top, 12)
                    .padding(.bottom, 4)
                    // the window's own background, the grouped form's under it
                    .background(.background)
                }
        } else {
            content
        }
    }
}
