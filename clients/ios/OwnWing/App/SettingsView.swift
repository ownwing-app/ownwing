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
    /// Health: the extensions that read Apple Health, on or off.
    case health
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
        case "health": .health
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

/// Settings, on OwnWing's own paint: search, you first,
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
    @AppStorage(OwnWingAppearance.key) private var appearance = OwnWingAppearance.system.rawValue
    @AppStorage(OwnWingMotion.key) private var motion = "full"
    @AppStorage(Haptics.key) private var haptics = true
    @Environment(\.accessibilityReduceMotion) private var systemReduced

    init(path: [SettingsPage] = []) { _path = State(initialValue: path) }

    var person: OwnWingID.Person? { data.account?.user ?? app.person }
    var admin: Bool { app.isAdmin(data.account) }

    var body: some View {
        NavigationStack(path: $path) {
            list
            .roomStack()
            .navigationDestination(for: SettingsPage.self) { page in
                destination(page).roomPage()
            }
            .confirmationDialog(t("ios.settings.sign_out_title", "Sign out of OwnWing?"), isPresented: $confirmSignOut, titleVisibility: .visible) {
                Button(t("ios.settings.sign_out", "Sign Out"), role: .destructive) {
                    Task { await app.signOut(); dismiss() }
                }
            } message: {
                Text(t("ios.settings.sign_out_message", "Every app on this iPhone signs out. You'll need your passcode or {unlock} again.", ["unlock": Biometry.available ? Biometry.current.name : t("ios.settings.your_passcode", "your passcode")]))
            }
        }
        .room(.ownwing)
        .environment(data)
        .environment(adminData)
        // a language picked here shows in the rest of the app once Settings is closed
        .onDisappear { app.language.flush() }
        .task {
            data.close = { dismiss() }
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
        case .health: HealthSettingsPage()
        case .language: LanguagePage()
        case .ownwingID: OwnWingIDPage()
        case .certificate: CertificatePage()
        case .about: AboutPage()
        }
    }

    /// Settings: every group on one screen, with search.
    var list: some View {
        ScrollViewReader { scroller in
            GroupedList {
                searchField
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
        .roomTitle(t("ios.settings.title", "Settings"))
        .toolbar {
            RoomTool(.topBarLeading) { AppMark(.home, size: 38).accessibilityHidden(true) }
            RoomTool { Button(t("ios.settings.done", "Done")) { dismiss() }.typeface(.label) }
        }
    }

    // MARK: the groups

    var searchField: some View {
        Section {
            HStack(spacing: 10) {
                Image(systemName: "magnifyingglass").foregroundStyle(Palette.label2).accessibilityHidden(true)
                TextField(admin ? t("ios.settings.search.prompt_admin", "Search settings, apps and people") : t("ios.settings.search.prompt", "Search settings and apps"), text: $query)
                    .submitLabel(.search).autocorrectionDisabled().textInputAutocapitalization(.never)
                    .accessibilityIdentifier("settings.search")
                if !query.isEmpty {
                    Button { query = "" } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(Palette.label2) }
                        .buttonStyle(.plain)
                        .accessibilityLabel(t("ios.settings.search.clear", "Clear search"))
                }
            }
            .searchWell()
            .listRowSeparator(.hidden)
        }
    }

    /// You first: your card, opening your OwnWing account.
    @ViewBuilder var personCard: some View {
        if let p = person {
            Section {
                Button { path.append(.profile) } label: { OwnWingPersonCard(name: p.name) }
                    .buttonStyle(.plain)
                    .listRowSeparator(.hidden)
                    .accessibilityIdentifier("settings.profile")
            }
        }
    }

    /// Sign Out, alone at the end: a red row.
    var signOut: some View {
        let privacy = app.ownwingIDHost.isEmpty ? t("ios.settings.footer_private", "OwnWing · private to your server") : t("ios.settings.footer_private_host", "OwnWing · {host} · private to your server", ["host": app.ownwingIDHost])
        return Section {
            Button(role: .destructive) { confirmSignOut = true } label: {
                Text(t("ios.settings.sign_out", "Sign Out")).frame(maxWidth: .infinity)
            }
            .foregroundStyle(Palette.danger)
            .accessibilityIdentifier("settings.signout")
        } footer: {
            Label(privacy, systemImage: "lock")
                .font(.footnote)
                .frame(maxWidth: .infinity)
                .padding(.top, 8)
        }
        .id("signout")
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
        } header: { SectionHead(t("ios.settings.apps", "Apps")) } footer: {
            Text(t("ios.settings.apps_footer", "Each app's own settings, and the server it talks to. Which apps you have is up to your OwnWing admin."))
        }
    }

    var security: some View {
        Section {
            NavigationLink(value: SettingsPage.security) {
                SettingLabel(SecurityPage.title) { IconChip(Biometry.available ? Biometry.current.symbol : "lock") }
            }
            .id("security")
            NavigationLink(value: SettingsPage.passkeys) {
                SettingLabel(t("ios.settings.passkeys", "Passkeys"), value: data.account.map { "\($0.passkeyList?.count ?? $0.passkeys)" }) { IconChip("person.badge.key") }
            }
            NavigationLink(value: SettingsPage.twoStep) {
                SettingLabel(t("ios.settings.two_step", "Two-Step Codes"), value: data.account?.mfa.map { $0 ? t("ios.settings.on", "On") : t("ios.settings.off", "Off") }) { IconChip("lock.shield") }
            }
            NavigationLink(value: SettingsPage.devices) {
                SettingLabel(t("ios.settings.devices", "Devices"), value: data.account.map { "\(SignedIn.all($0).count)" }) { IconChip("laptopcomputer.and.iphone") }
            }
            NavigationLink(value: SettingsPage.appPasswords) {
                SettingLabel(t("ios.apppw.title", "App Passwords")) { IconChip("key") }
            }
            .accessibilityIdentifier("settings.app_passwords")
            NavigationLink(value: SettingsPage.agents) {
                SettingLabel(t("ios.agents.title", "Connected Agents")) { IconChip("chevron.left.forwardslash.chevron.right") }
            }
            .accessibilityIdentifier("settings.agents")
        } header: { SectionHead(t("ios.settings.security_header", "Sign-in & security")) } footer: {
            Text(t("ios.settings.security_footer", "{lock} and the passcode keep OwnWing safe on this iPhone. Passkeys, two-step codes and devices are your OwnWing account everywhere.", ["lock": Biometry.available ? Biometry.current.name : t("ios.settings.the_lock", "The lock")]))
        }
    }

    /// This iPhone's own apps synced with OwnWing (a setup profile, `DeviceSyncPage`).
    var thisDevice: some View {
        Section {
            NavigationLink(value: SettingsPage.deviceSync) {
                SettingLabel(t("ios.sync.title", "Calendar, Reminders & Contacts")) { IconChip("calendar") }
            }
            .id("this-iphone")
            .accessibilityIdentifier("settings.sync")
        } header: { SectionHead(app.deviceKind == "ipad" ? t("ios.settings.this_ipad", "This iPad") : t("ios.settings.this_iphone", "This iPhone")) }
    }

    var administration: some View {
        Group {
            Section {
                NavigationLink(value: SettingsPage.people) {
                    SettingLabel(t("ios.settings.people", "People")) { IconChip("person.2") }
                }
                .id("people")
                NavigationLink(value: SettingsPage.groups) {
                    SettingLabel(t("ios.settings.groups", "Groups")) { IconChip("person.3") }
                }
                NavigationLink(value: SettingsPage.activity) {
                    SettingLabel(t("ios.settings.activity", "Activity")) { IconChip("list.bullet.rectangle") }
                }
            } header: { SectionHead(t("ios.settings.people_header", "People & groups")) } footer: {
                Text(t("ios.settings.people_footer", "Everyone on your server, the apps each person has, and what happened at OwnWing. Every change asks for {unlock} first.", ["unlock": Biometry.available ? Biometry.current.name : t("ios.settings.your_passcode", "your passcode")]))
            }
            Section {
                NavigationLink(value: SettingsPage.sso) {
                    SettingLabel(t("ios.settings.sso_apps", "Applications & Sites")) { IconChip("square.grid.2x2") }
                }
            } header: { SectionHead(t("ios.settings.sso_header", "Single sign-on")) } footer: {
                Text(t("ios.settings.sso_footer", "The apps and protected sites that sign in with OwnWing, and their roles. Every change asks for {unlock} first.", ["unlock": Biometry.available ? Biometry.current.name : t("ios.settings.your_passcode", "your passcode")]))
            }
        }
    }

    var general: some View {
        Section {
            NavigationLink(value: SettingsPage.appearance) {
                SettingLabel(t("ios.settings.appearance", "Appearance"), value: OwnWingAppearance(rawValue: appearance)?.label) { IconChip("circle.lefthalf.filled") }
            }
            .id("general")
            NavigationLink(value: SettingsPage.notifications) {
                SettingLabel(t("ios.notifications.title", "Notifications")) { IconChip("bell.badge") }
            }
            .id("notifications")
            .accessibilityIdentifier("settings.notifications")
            if !app.health.links.isEmpty {
                NavigationLink(value: SettingsPage.health) {
                    SettingLabel(t("ios.health.title", "Health")) { IconChip("heart") }
                }
                .id("health")
                .accessibilityIdentifier("settings.health")
            }
            NavigationLink(value: SettingsPage.language) {
                SettingLabel(t("ios.settings.language", "Language"), value: app.language.summary) { IconChip("globe") }
            }
            Toggle(isOn: Binding(get: { motion == "full" && !systemReduced }, set: { motion = $0 ? "full" : "reduced" })) {
                SettingLabel(t("ios.settings.animations", "Animations")) { IconChip("sparkles") }
            }
            .disabled(systemReduced)
            .id("animations")
            Toggle(isOn: $haptics) {
                SettingLabel(t("ios.settings.haptics", "Haptics")) { IconChip("hand.tap") }
            }
            .id("haptics")
            .onChange(of: haptics) { _, on in if on { Haptics.success() } }
        } header: { SectionHead(t("ios.settings.general", "General")) } footer: {
            Text(systemReduced
                 ? t("ios.settings.general_footer_reduced", "Appearance is one setting for every app, here and on the web. Reduce Motion is on in iOS Settings, so OwnWing keeps still.")
                 : t("ios.settings.general_footer", "Appearance is one setting for every app, here and on the web. Animations and haptics are for this iPhone."))
        }
    }

    var server: some View {
        Section {
            NavigationLink(value: SettingsPage.ownwingID) {
                SettingLabel(t("ios.settings.ownwing_id", "OwnWing"), value: app.ownwingIDHost.isEmpty ? nil : app.ownwingIDHost) { AppMark(.home, size: IconChip.size) }
            }
            .id("server")
            NavigationLink(value: SettingsPage.certificate) {
                SettingLabel(t("ios.settings.certificate", "Certificate")) { IconChip("checkmark.seal") }
            }
            NavigationLink(value: SettingsPage.about) {
                SettingLabel(t("ios.settings.about", "About"), value: AboutPage.version) { IconChip("info") }
            }
        } header: { SectionHead(t("ios.settings.server", "Server")) } footer: {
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
