import UIFeature
import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosFeature
import FilesFeature
import CalendarFeature
import RemindersFeature
import ContactsFeature

/// Home: the one place every app starts from. A greeting, what needs you across the apps, then
/// each app as a card in its own design language (Photos' pictures, Files' drive, an
/// extension's own card); a card zooms into its app.
struct HubView: View {
    let zoom: Namespace.ID
    @Environment(AppModel.self) private var app
    @Environment(\.ownwingReducedMotion) private var reduced
    /// Settings, open at a page (nil: closed)
    @State private var settings: SettingsLaunch?
    @State private var launcher = false
    @State private var shown = false
    /// The search across the apps, and the cards' reload on pull to refresh (HubWorkspace.swift)
    @State private var search = HubSearch()
    @State private var reload = 0

    /// Every module this build holds, in order (the core ones and each extension's,
    /// `ModuleCatalog`).
    static var order: [ModuleID] { ModuleID.allCases }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    header
                    HubSearchField(search: search)
                        .rise(shown, 1)
                    if search.active {
                        HubSearchResults(search: search) { m, hit in app.open(m, hit: hit) }
                    } else {
                    NeedsYou(items: needs, open: { app.open($0) })
                        .rise(shown, 1)
                    HubCards(reload: reload)
                        .rise(shown, 2)
                    let mine = Self.order.filter { app.modules.contains($0) }
                    let core = mine.filter { app.isCore($0) }
                    let more = mine.filter { !app.isCore($0) }
                    if !core.isEmpty { groupHead(t("ios.app.hub.ownwing_apps", "OwnWing apps")) }
                    ForEach(Array(core.enumerated()), id: \.element) { i, m in moduleCard(m, i + 3) }
                    if !more.isEmpty { groupHead(t("ios.app.hub.more_apps", "More apps")) }
                    ForEach(Array(more.enumerated()), id: \.element) { i, m in moduleCard(m, core.count + i + 3) }
                    }
                    Text(t("ios.app.hub.tagline", "Your agentic private cloud."))
                        .font(.footnote).foregroundStyle(Palette.label2)
                        .frame(maxWidth: .infinity).padding(.top, 6)
                }
                .padding(.horizontal, 16)
                .padding(.bottom, 96)
            }
            .scrollIndicators(.hidden)
            .scrollDismissesKeyboard(.immediately)
            .refreshable { reload += 1; await refresh() }
            .background(Palette.bg.ignoresSafeArea())
            // the centre button: every app, a tap away
            .overlay(alignment: .bottom) {
                Button { Haptics.tap(); launcher = true } label: {
                    Image(systemName: "square.grid.2x2")
                        .font(.system(size: 21, weight: .semibold))
                        .foregroundStyle(Palette.accentText)
                        .frame(width: 56, height: 56)
                }
                .glassEffect(.regular.interactive(), in: Circle())
                .padding(.bottom, 6)
                .accessibilityLabel(t("ios.app.hub.your_apps", "Your apps"))
            }
            // an app picked in the launcher or in Settings opens once the sheet has gone, so closing
            // the app lands here, on the hub
            .sheet(isPresented: $launcher, onDismiss: app.openPending) { AppLauncher(apps: app.ownwingApps(current: nil, inSheet: true)) }
            #if DEBUG
            .task {
                let r = ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"] ?? ""
                if r == "hub/apps" { try? await Task.sleep(for: .seconds(1)); launcher = true }
                // hub/search-<text>: the search across the apps with that text typed
                if r.hasPrefix("hub/search-") { try? await Task.sleep(for: .seconds(1)); search.text = String(r.dropFirst(11)) }
                if let path = SettingsLaunch.dev(r) { try? await Task.sleep(for: .seconds(1)); settings = SettingsLaunch(path) }
                // the step-up passcode prompt (UIKit's alert), as a module's sensitive action asks it
                if r == "stepup" { try? await Task.sleep(for: .seconds(1)); _ = await StepUpPrompt.ask(title: "Confirm it's you", message: "Unlock the Mac screen\n\nEnter your OwnWing passcode. Next time, \(Biometry.name) will do.") }
            }
            #endif
            .toolbar(.hidden, for: .navigationBar)
            .sheet(item: $settings, onDismiss: app.openPending) { s in SettingsScreen(path: s.path) }
            .task { await refresh() }
            .onAppear { withAnimation(.spring(response: 0.6, dampingFraction: 0.9)) { shown = true } }
        }
    }

    func groupHead(_ text: String) -> some View {
        Text(text).font(.footnote.weight(.semibold)).foregroundStyle(Palette.label2).padding(.top, 6).padding(.leading, 4)
    }

    func moduleCard(_ m: ModuleID, _ i: Int) -> some View {
        Button { app.open(m) } label: { card(m) }
            .buttonStyle(CardPress())
            .accessibilityIdentifier("hub.card.\(m.rawValue)")
            .modifier(ZoomSource(id: m, namespace: zoom))
            .rise(shown, i)
    }

    // MARK: header

    var header: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 10) {
                OwnWingMark(size: 34)
                Text(t("ios.app.hub.ownwing", "OwnWing")).font(.system(size: 20, weight: .bold)).tracking(-0.4).foregroundStyle(Palette.label)
                Spacer()
                // Settings: you, your apps, sign-in and security, this iPhone, the server
                Button { Haptics.tap(); settings = SettingsLaunch([]) } label: {
                    if let p = app.person {
                        Avatar(name: p.name, seed: p.sub, size: 38).padding(2)
                    } else {
                        Image(systemName: "person.crop.circle").font(.system(size: 19, weight: .medium)).foregroundStyle(Palette.accentText)
                            .frame(width: 42, height: 42)
                    }
                }
                .glassEffect(.regular.interactive(), in: Circle())
                .accessibilityLabel(t("ios.app.hub.settings", "Settings"))
                .accessibilityIdentifier("hub.settings")
            }
            VStack(alignment: .leading, spacing: 4) {
                Text(hello).font(.system(size: 34, weight: .bold)).tracking(-0.4).foregroundStyle(Palette.label)
                    .accessibilityIdentifier("hub.greeting")
                Text(subtitle).font(.system(size: 15)).foregroundStyle(Palette.label2)
            }
            .rise(shown, 0)
        }
        .padding(.top, 8)
    }

    var hello: String {
        let h = Calendar.current.component(.hour, from: Date())
        return h < 5 ? t("ios.app.hub.good_night", "Good night") : h < 12 ? t("ios.app.hub.good_morning", "Good morning") : h < 18 ? t("ios.app.hub.good_afternoon", "Good afternoon") : t("ios.app.hub.good_evening", "Good evening")
    }

    var subtitle: String {
        let date = Date().formatted(Date.FormatStyle().weekday(.wide).month(.wide).day().locale(I18n.locale))
        let n = app.connected.count
        let total = app.modules.count
        if n != total {
            return t("ios.app.hub.some_connected", "{date} · {n} of {total, plural, one {# app} other {# apps}} connected", ["date": date, "n": n, "total": total])
        } else if total == 1 {
            return t("ios.app.hub.one_connected", "{date} · your app is connected", ["date": date])
        }
        return t("ios.app.hub.all_connected", "{date} · all {total} apps connected", ["date": date, "total": total])
    }

    // MARK: needs you, across the apps

    var needs: [NeedsYou.Item] {
        var out: [NeedsYou.Item] = []
        for (m, module) in app.extensions where app.connected.contains(m) && app.modules.contains(m) {
            for n in module.needsYou {
                out.append(.init(id: "\(m.rawValue)-\(n.id)", module: m, text: n.text, severe: n.severe))
            }
        }
        return out.sorted { $0.severe && !$1.severe }
    }

    // MARK: cards

    @ViewBuilder func card(_ m: ModuleID) -> some View {
        if app.connected.contains(m) {
            switch m {
            case .photos: PhotosHubCard(model: app.photos)
            case .files: FilesHubCard(model: app.files)
            case .calendar: CalendarHubCard(model: app.calendar)
            case .reminders: RemindersHubCard(model: app.reminders)
            case .contacts: ContactsHubCard(model: app.contacts)
            default: app.extensions[m]?.hubCard() ?? app.adaptive[m]?.hubCard()
            }
        } else {
            HStack(spacing: 12) {
                AppMark(m.mark, size: 40)
                VStack(alignment: .leading, spacing: 2) {
                    Text(m.title).font(.headline).foregroundStyle(Palette.label)
                    Text(app.isSetUp(m) ? app.connectErrors[m] ?? t("ios.app.hub.connecting", "Connecting to {host}…", ["host": app.host(m)]) : AppModel.notSetUp)
                        .font(.subheadline).foregroundStyle(Palette.label2).lineLimit(2)
                }
                Spacer()
                if app.isSetUp(m) && app.connectErrors[m] == nil { ProgressView() }
            }
            .padding(18)
            .background(Palette.card, in: RoundedRectangle(cornerRadius: Metrics.cardRadius, style: .continuous))
        }
    }

    func refresh() async {
        let photos = app.connected.contains(.photos) ? app.photos : nil
        let files = app.connected.contains(.files) ? app.files : nil
        let calendar = app.connected.contains(.calendar) ? app.calendar : nil
        let reminders = app.connected.contains(.reminders) ? app.reminders : nil
        let contacts = app.connected.contains(.contacts) ? app.contacts : nil
        let extensions = app.extensions.filter { app.connected.contains($0.key) }.map(\.value)
        await withTaskGroup(of: Void.self) { g in
            if let photos { g.addTask { await photos.loadMemories(); await photos.refreshStatus() } }
            if let files { g.addTask { await files.refreshHub() } }
            if let calendar { g.addTask { await calendar.refreshHub() } }
            if let reminders { g.addTask { await reminders.refreshHub() } }
            if let contacts { g.addTask { await contacts.refreshHub() } }
            for e in extensions { g.addTask { await e.refresh() } }
        }
    }
}

/// What needs the owner, from every app, worst first; a tap opens that app.
struct NeedsYou: View {
    struct Item: Identifiable { let id: String; let module: ModuleID; let text: String; let severe: Bool }
    let items: [Item]
    let open: (ModuleID) -> Void

    var body: some View {
        if items.isEmpty {
            HStack(spacing: 8) {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(Palette.success)
                Text(t("ios.app.hub.nothing", "Nothing needs you right now.")).foregroundStyle(Palette.label2)
            }
            .font(.system(size: 15, weight: .medium))
        } else {
            VStack(alignment: .leading, spacing: 10) {
                Text(t("ios.app.hub.needs_you", "Needs you")).font(.system(size: 13, weight: .semibold)).foregroundStyle(Palette.label2)
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        ForEach(items) { it in
                            Button { open(it.module) } label: {
                                HStack(spacing: 8) {
                                    AppMark(it.module.mark, size: 24)
                                    Text(it.text).font(.system(size: 14, weight: .medium)).foregroundStyle(it.severe ? Palette.danger : Palette.label).lineLimit(1)
                                }
                                .padding(.leading, 6).padding(.trailing, 14).frame(height: 40)
                                .background(Palette.card, in: Capsule())
                            }
                            .buttonStyle(CardPress())
                        }
                    }
                    .padding(.horizontal, 16)
                }
                .padding(.horizontal, -16)
            }
        }
    }
}

/// Cards press in a touch (the web's .press), and lift out of the way while you scroll past.
struct CardPress: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.975 : 1)
            .animation(.spring(response: 0.25, dampingFraction: 0.9), value: configuration.isPressed)
    }
}

extension View {
    /// Rises into place one after another when the hub opens (still with Animations off).
    func rise(_ shown: Bool, _ order: Int) -> some View {
        self.opacity(shown ? 1 : 0)
            .offset(y: shown ? 0 : 22)
            .animation(.spring(response: 0.6, dampingFraction: 0.88).delay(Double(order) * 0.06), value: shown)
    }
}

/// The card a module zooms out of.
struct ZoomSource: ViewModifier {
    let id: ModuleID
    let namespace: Namespace.ID
    func body(content: Content) -> some View {
        content.matchedTransitionSource(id: id, in: namespace)
    }
}
