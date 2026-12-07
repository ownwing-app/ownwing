import SwiftUI
import OwnWingCore
import OwnWingUI

/// Home: the one screen the web, the iPhone and Android draw alike
/// (`.claude/skills/ownwing-design/references/home.md`). The date and the avatar (Settings), a big
/// two-line greeting, one search across the apps, Today as a bento, and every app as a card; nothing
/// else. Search and Today come from OwnWing (HubWorkspace.swift); a card zooms into its module.
struct HubView: View {
    let zoom: Namespace.ID
    @Environment(AppModel.self) private var app
    @Environment(\.openURL) private var openURL
    /// Settings, open at a page (nil: closed)
    @State private var settings: SettingsLaunch?
    /// The search across the apps, and Today (HubWorkspace.swift)
    @State private var search = HubSearch()
    @State private var today = HubToday()
    @State private var width: CGFloat = 390
    /// The entrance (HubArrival.swift): plays once, when Home first appears.
    @State private var arrival = HubArrival()
    /// The inbox, pushed from the bell (NotificationsView.swift)
    @State private var inbox = false
    #if os(macOS)
    /// The Mac's Settings are the app menu's window (Mac/MacSettings.swift), not a sheet
    @Environment(\.openSettings) private var openSettings
    @Environment(MacSettingsRoute.self) private var settingsRoute
    #endif

    var body: some View {
        NavigationStack {
            ScrollView {
                TimelineView(.animation(paused: arrival.settled)) { clock in
                    page.environment(\.hubArrivalMs, arrival.ms(at: clock.date))
                }
            }
            .onAppear { arrival.begin() }
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
            .scrollIndicators(.hidden)
            #if os(macOS)
            .searchable(text: $search.text, placement: .toolbar, prompt: t("ios.app.hub.search.prompt", "Search your apps"))
            .onChange(of: search.text) { _, _ in search.changed(app) }
            #endif
            .scrollDismissesKeyboard(.immediately)
            .refreshable { await today.load(app) }
            .background(Palette.bg.ignoresSafeArea())
            #if DEBUG
            .task {
                let r = ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"] ?? ""
                // hub/search-<text>: the search across the apps with that text typed
                if r.hasPrefix("hub/search-") { try? await Task.sleep(for: .seconds(1)); search.text = String(r.dropFirst(11)) }
                if let path = SettingsLaunch.dev(r) { try? await Task.sleep(for: .seconds(1)); openSettingsPage(path) }
                // notifications: the inbox; notifications/app-<id>: that app's own place, over its module
                if r == "notifications" { try? await Task.sleep(for: .seconds(1)); openInbox() }
                if r.hasPrefix("notifications/app-"), let m = ModuleID(appID: String(r.dropFirst(18))) {
                    try? await Task.sleep(for: .seconds(1)); app.open(m)
                    try? await Task.sleep(for: .seconds(1)); app.notifications.sheet = NotificationsSheet(app: m.rawValue)
                }
                // the step-up passcode prompt (UIKit's alert), as a module's sensitive action asks it
                if r == "stepup" { try? await Task.sleep(for: .seconds(1)); _ = await StepUpPrompt.ask(title: "Confirm it's you", message: "Unlock the Mac screen\n\nEnter your OwnWing passcode. Next time, \(Biometry.name) will do.") }
            }
            #endif
            #if os(iOS)
            .toolbar(.hidden, for: .navigationBar)
            #endif
            // an app picked in Settings opens once the sheet has gone, so closing the app lands here
            .sheet(item: $settings, onDismiss: app.openPending) { s in SettingsScreen(path: s.path) }
            .task { await today.load(app) }
            .navigationDestination(isPresented: $inbox) { NotificationsScreen(appID: nil) }
            #if os(iOS)
            // the inbox asked for from elsewhere (a tapped summary alert); the Mac's window selects its sidebar item
            .onChange(of: app.notifications.inboxRequests) { inbox = true }
            // OwnWing's notifications: every 60 s while open, the counts and the alerts (the Mac's window runs it there)
            .task { await app.notifications.watch() }
            #endif
        }
    }

    /// The page: the top row, the greeting, the search pill, then the results or Today and the apps,
    /// over the glow (home.md).
    var page: some View {
        VStack(alignment: .leading, spacing: 0) {
            topRow
                .arrive(0, 300, rise: 0)
            greeting
                .padding(.top, 14)
            // the Mac's search is the toolbar's field (below), as in Apple's Mac apps
            if !Platform.isMac {
                HubSearchField(search: search)
                    .padding(.top, 22)
                    .arrive(420, 420, rise: 12)
            }
            Group {
                if search.active {
                    HubSearchResults(search: search) { app.openFound(app: $0, url: $1, origin: $2, title: $3, subtitle: $4, kind: $5, openURL: openURL) }
                        .transition(.opacity)
                } else {
                    VStack(alignment: .leading, spacing: HubLayout.groupGap) {
                        if !today.items.isEmpty {
                            HubTodayBento(items: today.items, now: today.now) { i in
                                app.openFound(app: i.app, url: i.url, origin: nil, title: i.title, subtitle: i.subtitle, kind: i.kind, openURL: openURL)
                            } openApp: { id in
                                openApp(id)
                            }
                            .transition(.opacity)
                        }
                        apps
                    }
                    .transition(.opacity)
                }
            }
            .padding(.top, HubLayout.groupGap)
            .animation(.easeOut(duration: 0.2), value: search.active)
            .animation(.easeOut(duration: 0.2), value: today.items)
        }
        .frame(maxWidth: 720, alignment: .leading)
        // the glow: from 20 outside the content's sides and 10 above the top row, 420 high; it
        // scrolls with the page
        .background(alignment: .top) {
            HubGlow().padding(.horizontal, -20).offset(y: -10)
        }
        .frame(maxWidth: .infinity)
        .padding(.horizontal, 20)
        .padding(.bottom, 32)
    }

    /// OwnWing's Settings at a page: a sheet over Home on the iPhone, the Settings window on the Mac.
    func openSettingsPage(_ path: [SettingsPage]) {
        #if os(macOS)
        settingsRoute.open(path, with: openSettings)
        #else
        settings = SettingsLaunch(path)
        #endif
    }

    /// The inbox: pushed here on the iPhone, the window's sidebar item on the Mac.
    func openInbox() {
        #if os(macOS)
        app.notifications.showInbox()
        #else
        inbox = true
        #endif
    }

    /// An app by its id: its module, else its address in Safari.
    func openApp(_ id: String) {
        if let m = app.module(appID: id) { Haptics.tap(); app.open(m); return }
        if let u = app.webApps.first(where: { $0.id == id })?.url { openURL(u) }
    }

    /// The person shown: the one signed in (a dev build: `OWNWING_DEV_PERSON`, else the contract's
    /// sample account).
    var person: OwnWingID.Person? {
        #if DEBUG
        if app.person == nil, app.devMode {
            return DevFixture.decode("OWNWING_DEV_PERSON", OwnWingID.Person.self) ?? DevFixture.data("OWNWING_DEV_ACCOUNT", OwnWingID.Account.self)?.user
        }
        #endif
        return app.person
    }

    /// The date, small, at the start; the avatar at the end (Settings).
    var topRow: some View {
        HStack(alignment: .center, spacing: 12) {
            Text(HubClock.now().formatted(Date.FormatStyle().weekday(.wide).month(.wide).day().locale(I18n.locale)))
                .font(.system(size: Metrics.type(15))).foregroundStyle(Palette.label2)
            Spacer(minLength: 8)
            // the inbox, with the unread count
            Button { Haptics.tap(); openInbox() } label: {
                NotificationsBell(count: app.notifications.unread, size: 20)
                    .frame(width: 40, height: 40)
                    .background(Palette.card, in: Circle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(NotificationsBell.label(app.notifications.unread))
            .accessibilityIdentifier("hub.notifications")
            // Settings: you, your apps, sign-in and security, this iPhone, the server
            Button { Haptics.tap(); openSettingsPage([]) } label: {
                if let p = person {
                    // your own avatar is the accent, as on the web and Android
                    OwnWingAvatar(name: p.name, seed: p.sub, size: HubLayout.avatar, fill: Palette.accent)
                } else {
                    Image(systemName: "person.crop.circle.fill").font(.system(size: Metrics.type(36))).foregroundStyle(Palette.label3)
                        .frame(width: HubLayout.avatar, height: HubLayout.avatar)
                }
            }
            .buttonStyle(.plain)
            .accessibilityLabel(t("ios.app.hub.settings", "Settings"))
            .accessibilityIdentifier("hub.settings")
        }
    }

    /// The greeting on two lines, 44: the hour's greeting, then the first name in bold; each one
    /// line, a long one smaller (down to 28). Read aloud as one sentence.
    var greeting: some View {
        let h = Calendar.current.component(.hour, from: HubClock.now())
        let name = person?.name.split(separator: " ").first.map(String.init) ?? ""
        let line = h < 5 ? t("ios.app.hub.good_night", "Good night") : h < 12 ? t("ios.app.hub.good_morning", "Good morning") : h < 18 ? t("ios.app.hub.good_afternoon", "Good afternoon") : t("ios.app.hub.good_evening", "Good evening")
        let v = ["name": name]
        let spoken = name.isEmpty ? line : h < 5 ? t("ios.app.hub.hello_night", "Good night, {name}", v) : h < 12 ? t("ios.app.hub.hello_morning", "Good morning, {name}", v) : h < 18 ? t("ios.app.hub.hello_afternoon", "Good afternoon, {name}", v) : t("ios.app.hub.hello_evening", "Good evening, {name}", v)
        // line height 1.05 (a 44 pt line is about 52 high on its own)
        return VStack(alignment: .leading, spacing: -6) {
            Text(verbatim: line).font(.system(size: Metrics.type(44), weight: .regular))
                .lineLimit(1).minimumScaleFactor(28.0 / 44)
                .arrive(120, 560, rise: 20)
            if !name.isEmpty {
                Text(verbatim: name).font(.system(size: Metrics.type(44), weight: .bold))
                    .lineLimit(1).minimumScaleFactor(28.0 / 44)
                    .arrive(220, 560, rise: 20)
            }
        }
        .tracking(-0.6)
        .foregroundStyle(Palette.label)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(spoken)
        .accessibilityAddTraits(.isHeader)
        .accessibilityIdentifier("hub.greeting")
    }

    // MARK: apps

    /// Two groups of tiles: Workspace, OwnWing's own apps in their fixed order; More apps, the
    /// extensions in the launcher's order, then each app OwnWing lists with no module here
    /// (opened in Safari).
    var groups: (workspace: [HubTile], more: [HubTile]) {
        let mine = app.modules
        let web = app.webApps.map { HubTile(id: $0.id, title: $0.title, module: nil, url: $0.url, core: $0.core) }
        let native = mine.map { HubTile(id: $0.rawValue, title: $0.title, module: $0, url: nil, core: app.isCore($0)) }
        return (native.filter(\.core) + web.filter(\.core), native.filter { !$0.core } + web.filter { !$0.core })
    }

    var apps: some View {
        let g = groups
        // the entrance: from 760 ms, each title then its cards, 40 ms apart (More apps after Workspace)
        let first: Double = 760
        let more = first + 40 * Double(g.workspace.isEmpty ? 0 : g.workspace.count + 1)
        return VStack(alignment: .leading, spacing: HubLayout.groupGap) {
            if g.workspace.isEmpty && g.more.isEmpty {
                Text(t("ios.app.hub.empty", "No apps yet. Your OwnWing admin chooses which apps you get."))
                    .font(.subheadline).foregroundStyle(Palette.label2)
                    .arrive(first, 300, rise: 0)
            }
            if !g.workspace.isEmpty { group(t("ios.app.hub.workspace", "Workspace"), g.workspace, from: first) }
            if !g.more.isEmpty { group(t("ios.app.hub.more_apps", "More apps"), g.more, from: more) }
        }
    }

    func group(_ title: String, _ cards: [HubTile], from delay: Double) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            HubSectionHead(text: title)
                .arrive(delay, 300, rise: 0)
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: HubLayout.cardGap), count: HubLayout.columns(width)), spacing: HubLayout.cardGap) {
                ForEach(Array(cards.enumerated()), id: \.element.id) { i, c in
                    card(c).arriveCard(delay + 40 * Double(i + 1))
                }
            }
        }
    }

    /// An app card: its mark (44) at the top start, its name at the bottom start.
    func card(_ tile: HubTile) -> some View {
        // a module that can't be used yet (connecting, can't connect, not set up) is drawn faint
        let ready = tile.module.map { app.connected.contains($0) } ?? true
        return Button {
            Haptics.tap()
            if let m = tile.module { app.open(m) } else if let url = tile.url { openURL(url) }
        } label: {
            VStack(alignment: .leading, spacing: 0) {
                HomeMark(source: app.homeMark(tile.id, name: tile.title), size: HubLayout.cardMark)
                    .modifier(ZoomSource(id: tile.module, namespace: zoom))
                Spacer(minLength: 0)
                Text(verbatim: tile.title).font(.system(size: HubLayout.cardTitle, weight: .semibold)).foregroundStyle(Palette.label).lineLimit(1)
            }
            .padding(14)
            .frame(maxWidth: .infinity, minHeight: HubLayout.cardHeight, maxHeight: HubLayout.cardHeight, alignment: .leading)
            .background(Palette.card, in: RoundedRectangle(cornerRadius: HubLayout.cardRadius, style: .continuous))
            .opacity(ready ? 1 : 0.4)
            .contentShape(RoundedRectangle(cornerRadius: HubLayout.cardRadius, style: .continuous))
        }
        .buttonStyle(CardPress())
        .accessibilityLabel(tile.url != nil ? t("ios.ui.open_in_safari", "Open {app} in Safari", ["app": tile.title]) : tile.title)
        .accessibilityIdentifier("hub.app.\(tile.id)")
    }
}

/// An app on Home: a module, or an address opened in Safari.
struct HubTile: Identifiable {
    let id: String
    let title: String
    let module: ModuleID?
    let url: URL?
    /// OwnWing's own app (Workspace), not an extension (More apps)
    let core: Bool
}

/// Home's clock: now, or in a dev build the instant `OWNWING_DEV_NOW` names (ISO 8601), so the
/// greeting, the date and Today's Overdue match the web's and Android's screenshots.
enum HubClock {
    static func now() -> Date {
        #if DEBUG
        if let s = ProcessInfo.processInfo.environment["OWNWING_DEV_NOW"], let d = ISO8601DateFormatter().date(from: s) { return d }
        #endif
        return Date()
    }
}

/// An app's mark on Home, 60 in the tiles and 20 or 36 in the results: OwnWing's own drawn mark,
/// an extension's own (its manifest icon as a PNG from `/api/apps`), else its first letter on its
/// colour, all in the icon family's squircle.
struct HomeMark: View {
    enum Source: Equatable {
        case drawn(AppMark.Kind)
        case image(URL, color: Color, name: String)
        case letter(color: Color, name: String)

        static func == (a: Source, b: Source) -> Bool {
            switch (a, b) {
            case (.drawn(let x), .drawn(let y)): x.id == y.id
            case (.image(let x, _, let n), .image(let y, _, let m)): x == y && n == m
            case (.letter(_, let n), .letter(_, let m)): n == m
            default: false
            }
        }
    }
    let source: Source
    let size: CGFloat
    @State private var image: PlatformImage?
    @State private var failed = false

    var shape: RoundedRectangle { RoundedRectangle(cornerRadius: size * 0.225, style: .continuous) }

    var body: some View {
        switch source {
        case .drawn(let kind):
            AppMark(kind, size: size)
        case .letter(let color, let name):
            letter(color, name)
        case .image(let url, let color, let name):
            Group {
                if let image {
                    Image(platformImage: image).resizable().scaledToFill().frame(width: size, height: size).clipShape(shape)
                } else if failed {
                    letter(color, name)
                } else {
                    shape.fill(Palette.card2).frame(width: size, height: size)
                }
            }
            .task(id: url) {
                // a dev build's fixture is a file; a server's mark is public, no sign-in
                let img = url.isFileURL ? PlatformImage(contentsOfFile: url.path) : await ImageLoader.shared.image(url, headers: [:], maxPixel: 180)
                image = img
                failed = img == nil
            }
        }
    }

    func letter(_ color: Color, _ name: String) -> some View {
        shape.fill(color)
            .frame(width: size, height: size)
            .overlay {
                Text(verbatim: name.trimmingCharacters(in: .whitespaces).first.map { String($0).uppercased() } ?? "?")
                    .font(.system(size: size * 0.5, weight: .semibold))
                    .foregroundStyle(.white)
            }
    }
}

/// Home's measures: the iPhone's (home.md), and on the Mac a Mac app's (brand.md § 11): cards of radius 12, 14 inside,
/// 12 apart, a 13 pt name under a 36 pt mark, 17 pt section titles, 20 between groups, a 32 pt avatar.
enum HubLayout {
    static let mac = AppleDevice.isMac
    static let groupGap: CGFloat = mac ? 20 : 28
    static let cardGap: CGFloat = mac ? Metrics.gap : 10
    static let cardRadius: CGFloat = mac ? Metrics.cardRadius : 22
    static let cardHeight: CGFloat = mac ? 88 : 104
    static let cardMark: CGFloat = mac ? 36 : 44
    static let cardTitle: CGFloat = mac ? 13 : 15
    static let sectionTitle: CGFloat = mac ? 17 : 20
    static let avatar: CGFloat = mac ? 32 : 40
    /// Today's short cards (the tall one is two of them and the gap)
    static let todayHeight: CGFloat = mac ? 96 : 112
    /// a card's small label and line: the Mac's 11 secondary, the iPhone's 13
    static let small: CGFloat = mac ? 11 : 13
    /// two app cards to a row on a phone, three from 600 wide, four in a Mac window's column from 620
    static func columns(_ width: CGFloat) -> Int { width < 600 ? 2 : (mac && width >= 620 ? 4 : 3) }
}

/// A section's title on Home: 20 bold, primary (17 on the Mac).
struct HubSectionHead: View {
    let text: String
    var body: some View {
        Text(text).font(.system(size: HubLayout.sectionTitle, weight: .bold)).tracking(-0.3).foregroundStyle(Palette.label)
            .accessibilityAddTraits(.isHeader)
    }
}

/// A card presses in a touch.
struct CardPress: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .animation(.spring(response: 0.25, dampingFraction: 0.9), value: configuration.isPressed)
    }
}

/// The mark a module zooms out of (none for a Safari card).
struct ZoomSource: ViewModifier {
    let id: ModuleID?
    let namespace: Namespace.ID
    func body(content: Content) -> some View {
        if let id { content.matchedTransitionSource(id: id, in: namespace) } else { content }
    }
}
