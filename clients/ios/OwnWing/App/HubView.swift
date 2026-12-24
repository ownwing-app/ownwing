import SwiftUI
import OwnWingCore
import OwnWingUI

/// Home: the one screen the web, the iPhone and Android draw alike, OwnWing's own room. On the paint its
/// mark, the bell and the avatar (Settings), the date and a big two-line greeting, one search across the apps
/// with Owen standing on it; on the sheet the app library (HubLibrary.swift), then Today; nothing else. Search
/// and Today come from OwnWing (HubWorkspace.swift); a logo zooms into its module.
struct HubView: View {
    let zoom: Namespace.ID
    @Environment(AppModel.self) private var app
    @Environment(\.openURL) private var openURL
    /// Settings, open at a page (nil: closed)
    @State private var settings: SettingsLaunch?
    /// The search across the apps, and Today (HubWorkspace.swift)
    @State private var search = HubSearch()
    @State private var today = HubToday()
    @State private var size = CGSize(width: 390, height: 800)
    /// The entrance (HubArrival.swift): plays once, when Home first appears.
    @State private var arrival = HubArrival()
    /// The inbox, pushed from the bell (NotificationsView.swift)
    @State private var inbox = false

    var body: some View {
        NavigationStack {
            ScrollView {
                TimelineView(.animation(paused: arrival.settled)) { clock in
                    page.environment(\.hubArrivalMs, arrival.ms(at: clock.date))
                }
            }
            .onAppear { arrival.begin(logos: places.count) }
            .onGeometryChange(for: CGSize.self) { $0.size } action: { size = $0 }
            .scrollIndicators(.hidden)
            .scrollDismissesKeyboard(.immediately)
            .refreshable { await today.load(app) }
            // pulled down there is more of the room, pulled up more of the sheet
            .background { VStack(spacing: 0) { ModuleStyle.ownwing.soft; Brand.surface }.ignoresSafeArea() }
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
            // the app itself doesn't speak the chosen language: said here, once
            .languageNotice(id: "ownwing", app: "OwnWing")
            .navigationTitle("OwnWing")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar(removing: .title)
            .toolbar { topRow }
            .roomStack()
            // an app picked in Settings opens once the sheet has gone, so closing the app lands here
            .sheet(item: $settings, onDismiss: app.openPending) { s in SettingsScreen(path: s.path) }
            .task { await today.load(app) }
            .navigationDestination(isPresented: $inbox) { NotificationsScreen(appID: nil) }
            // the inbox asked for from elsewhere (a tapped summary alert)
            .onChange(of: app.notifications.inboxRequests) { inbox = true }
            // OwnWing's notifications: every 60 s while open, the counts and the alerts
            .task { await app.notifications.watch() }
            // Apple Health to the extensions that read it: now, then when the app comes to the front
            .task { await app.health.watch() }
        }
    }

    /// Between the page's edges.
    var width: CGFloat { min(size.width - 40, 720) }

    /// The page: the greeting and the search on the room, then the sheet to the bottom of the screen.
    var page: some View {
        VStack(spacing: 0) {
            RoomZone {
                VStack(alignment: .leading, spacing: 0) {
                    greeting
                    HubSearchField(search: search)
                        .padding(.top, 16)
                        .arrive(160, 560, rise: 20)
                        .overlay(alignment: .topTrailing) { owen }
                }
                .padding(.top, 4).padding(.bottom, 14)
                .frame(maxWidth: 720, alignment: .leading)
                .frame(maxWidth: .infinity)
            }
            .zIndex(1)
            Group {
                if search.active {
                    HubSearchResults(search: search) { app.openFound(app: $0, url: $1, origin: $2, title: $3, subtitle: $4, kind: $5, openURL: openURL) }
                } else {
                    VStack(alignment: .leading, spacing: 28) {
                        HubLibrary(places: places, none: places.count == 1, width: width, zoom: zoom) { openURL(Self.communityApps) }
                        if !today.items.isEmpty {
                            HubTodayList(items: today.items, now: today.now) { i in
                                app.openFound(app: i.app, url: i.url, origin: nil, title: i.title, subtitle: i.subtitle, kind: i.kind, openURL: openURL)
                            }
                            .arrive(500, 520, rise: 20)
                        }
                    }
                }
            }
            .transition(.opacity)
            .frame(maxWidth: 720, alignment: .leading)
            .padding(.horizontal, 20).padding(.top, 24).padding(.bottom, 32)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            .background(Brand.surface)
        }
        .frame(maxWidth: .infinity, minHeight: size.height, alignment: .top)
        .animation(.easeOut(duration: 0.2), value: search.active)
        .animation(.easeOut(duration: 0.2), value: today.items)
    }

    /// Owen with the key, standing on the search field; asleep before 5.
    var owen: some View {
        DrawingView(hour < 5 ? .owenSleep : .owenKey, height: 62)
            .flipsForRightToLeftLayoutDirection(true)
            .modifier(Land(delay: 300))
            .offset(y: 16 - 60)
            .padding(.trailing, 4)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }

    var hour: Int { Calendar.current.component(.hour, from: HubClock.now()) }

    /// OwnWing's Settings at a page: a sheet over Home.
    func openSettingsPage(_ path: [SettingsPage]) {
        settings = SettingsLaunch(path)
    }

    /// The inbox: pushed here.
    func openInbox() {
        inbox = true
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

    /// OwnWing's mark at the start; the bell and the avatar (Settings) at the end.
    @ToolbarContentBuilder var topRow: some ToolbarContent {
        RoomTool(.topBarLeading) { DrawingView(.ownwing, height: 36).accessibilityHidden(true) }
        RoomTool {
            HStack(spacing: 6) {
                // the inbox, with the unread count
                Button { Haptics.tap(); openInbox() } label: {
                    NotificationsBell(count: app.notifications.unread, size: 20)
                        .frame(width: 48, height: 48)
                        .contentShape(Rectangle())
                }
                .accessibilityLabel(NotificationsBell.label(app.notifications.unread))
                .accessibilityIdentifier("hub.notifications")
                // Settings: you, your apps, sign-in and security, this iPhone, the server
                Button { Haptics.tap(); openSettingsPage([]) } label: {
                    if let p = person {
                        OwnWingAvatar(name: p.name, me: true, size: HubLayout.avatar)
                    } else {
                        Image(systemName: "person.crop.circle").font(.system(size: 26, weight: .medium))
                            .frame(width: HubLayout.avatar, height: HubLayout.avatar)
                    }
                }
                .accessibilityLabel(t("ios.app.hub.settings", "Settings"))
                .accessibilityIdentifier("hub.settings")
            }
            .buttonStyle(.plain)
        }
    }

    /// The date, then the greeting on two lines, 44: the hour's greeting, the first name; each one line, a
    /// long one smaller (down to 28). Read aloud as one sentence.
    var greeting: some View {
        let h = hour
        let name = person?.name.split(separator: " ").first.map(String.init) ?? ""
        let line = h < 5 ? t("ios.app.hub.good_night", "Good night") : h < 12 ? t("ios.app.hub.good_morning", "Good morning") : h < 18 ? t("ios.app.hub.good_afternoon", "Good afternoon") : t("ios.app.hub.good_evening", "Good evening")
        let v = ["name": name]
        let spoken = name.isEmpty ? line : h < 5 ? t("ios.app.hub.hello_night", "Good night, {name}", v) : h < 12 ? t("ios.app.hub.hello_morning", "Good morning, {name}", v) : h < 18 ? t("ios.app.hub.hello_afternoon", "Good afternoon, {name}", v) : t("ios.app.hub.hello_evening", "Good evening, {name}", v)
        return VStack(alignment: .leading, spacing: 0) {
            Text(HubClock.now().formatted(Date.FormatStyle().weekday(.wide).month(.wide).day().locale(I18n.locale)))
                .font(.callout.weight(.medium))
                .padding(.bottom, 2)
                .arrive(0, 560, rise: 20)
            Text(verbatim: line).typeface(.number(44)).padding(.bottom, -7)
                .lineLimit(1).minimumScaleFactor(28.0 / 44)
                .arrive(80, 560, rise: 20)
            if !name.isEmpty {
                Text(verbatim: name).typeface(.number(44))
                    .lineLimit(1).minimumScaleFactor(28.0 / 44)
                    // room for Owen beside it
                    .padding(.trailing, 104)
                    .arrive(80, 560, rise: 20)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(spoken)
        .accessibilityAddTraits(.isHeader)
        .accessibilityIdentifier("hub.greeting")
    }

    // MARK: the library

    /// Its apps: OwnWing's own in their fixed order, the extensions in the launcher's (one with no module here opens
    /// in Safari), then Settings.
    var places: [HubPlace] {
        let mine = app.modules, web = app.webApps, unread = app.notifications.unreadByApp
        let order: [ModuleID] = [.photos, .files, .calendar, .notes, .contacts, .reminders]
        func place(_ m: ModuleID) -> HubPlace {
            HubPlace(id: m.rawValue, name: m.title, mark: app.homeMark(m.rawValue, name: m.title), module: m, ready: app.connected.contains(m), unread: unread[m.rawValue] ?? 0) { app.open(m) }
        }
        func place(_ e: OwnWingAppEntry) -> HubPlace {
            HubPlace(id: e.id, name: e.title, mark: app.homeMark(e.id, name: e.title), unread: unread[e.id] ?? 0, hint: t("ios.ui.open_in_safari", "Open {app} in Safari", ["app": e.title])) { if let u = e.url { openURL(u) } }
        }
        let core = order.filter(mine.contains) + mine.filter { app.isCore($0) && !order.contains($0) }
        return core.map(place) + web.filter(\.core).map(place)
            + mine.filter { !core.contains($0) }.map(place) + web.filter { !$0.core }.map(place)
            + [HubPlace(id: "settings", name: t("ios.app.hub.settings", "Settings"), mark: .settings) { openSettingsPage([]) }]
    }

    /// Community apps, on OwnWing's own site.
    static let communityApps = URL(string: "https://ownwing.app/apps/")!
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

/// Home's measures.
enum HubLayout {
    static let groupGap: CGFloat = 24
    static let avatar: CGFloat = 40
}

/// A card presses in a touch.
struct CardPress: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .animation(.spring(response: 0.25, dampingFraction: 0.9), value: configuration.isPressed)
    }
}

/// The logo a module zooms out of (none for one that opens in Safari).
struct ZoomSource: ViewModifier {
    let id: ModuleID?
    let namespace: Namespace.ID
    func body(content: Content) -> some View {
        if let id { content.matchedTransitionSource(id: id, in: namespace) } else { content }
    }
}
