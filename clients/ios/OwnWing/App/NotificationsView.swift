import SwiftUI
import OwnWingCore
import OwnWingUI

// The notifications' screens (.claude/skills/ownwing-design/references/notifications.md), the same parts, order and
// words as the web's and Android's: the inbox (Home's bell, the Mac's sidebar), each app's own place (its module's
// bell; no app headings) and Settings › Notifications.

/// The list: the inbox (`appID` nil: every app, grouped by app within a day) or one app's place.
struct NotificationsScreen: View {
    let appID: String?
    /// Shown in a sheet over a module: Done closes it, and a tap opens once it has gone.
    var inSheet = false
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @Environment(\.openURL) private var openURL
    @State private var items: [Notifications.Item] = []
    @State private var next: Double?
    @State private var loaded = false
    @State private var failed: String?
    @State private var loadingMore = false
    @State private var confirmClear = false

    var center: NotificationsCenter { app.notifications }

    /// Unread in this view: the server's count, or at least what is shown.
    var unread: Int {
        let counted = appID.map { center.unreadByApp[$0] ?? 0 } ?? center.unread
        return max(counted, items.filter { !$0.read }.count)
    }

    var body: some View {
        List {
            if center.showsBanner {
                Section { NotificationsBanner() }
            }
            ForEach(Notifications.days(items)) { day in
                let title = Notifications.dayTitle(day.start, now: HubClock.now(), locale: I18n.locale)
                if appID == nil {
                    let groups = Notifications.byApp(day.items)
                    ForEach(Array(groups.enumerated()), id: \.element.id) { i, g in
                        Section {
                            NotificationsAppHeading(appID: g.app)
                            ForEach(g.items) { row($0) }
                        } header: {
                            if i == 0 { Text(title) }
                        }
                    }
                } else {
                    Section(title) {
                        ForEach(day.items) { row($0) }
                    }
                }
            }
            if next != nil {
                HStack { Spacer(); ProgressView(); Spacer() }
                    .listRowBackground(Color.clear)
                    .onAppear { Task { await loadMore() } }
            }
        }
        .listStyle(.insetGrouped)
        #if os(iOS)
        // a day's app groups sit close together
        .listSectionSpacing(.compact)
        #endif
        // an app's heading row is as tall as its line
        .environment(\.defaultMinListRowHeight, 20)
        .overlay {
            if loaded && items.isEmpty {
                if let failed {
                    MessageView(symbol: "wifi.exclamationmark", title: t("ios.notifications.failed", "Couldn't load your notifications"), message: failed,
                                action: (t("ios.notifications.try_again", "Try again"), { Task { await load() } }))
                } else {
                    MessageView(symbol: "bell", title: t("ios.notifications.empty", "No notifications"),
                                message: t("ios.notifications.empty_message", "When your apps have something to tell you, it shows up here."))
                }
            } else if !loaded {
                ProgressView()
            }
        }
        .background(Palette.bg.ignoresSafeArea())
        .navigationTitle(t("ios.notifications.title", "Notifications"))
        .navigationBarTitleDisplayMode(.large)
        #if os(iOS)
        // Home hides its bar; the inbox pushed from it shows its own
        .toolbar(.visible, for: .navigationBar)
        #endif
        .toolbar { toolbar }
        .alert(t("ios.notifications.clear_all_title", "Clear all notifications?"), isPresented: $confirmClear) {
            Button(t("ios.notifications.clear", "Clear"), role: .destructive) { Task { await clearAll() } }
            Button(t("ios.notifications.cancel", "Cancel"), role: .cancel) {}
        } message: {
            Text(t("ios.notifications.clear_all_message", "They're removed for good."))
        }
        .refreshable { await load() }
        .task { await load() }
        .accessibilityIdentifier("notifications.list")
    }

    @ToolbarContentBuilder var toolbar: some ToolbarContent {
        if inSheet {
            ToolbarItem(placement: .confirmationAction) {
                Button(t("ios.notifications.done", "Done")) { dismiss() }.fontWeight(.semibold)
            }
        }
        if Platform.isMac {
            ToolbarItemGroup(placement: .topBarTrailing) {
                if unread > 0 { Button(t("ios.notifications.mark_all_read", "Mark all as read")) { Task { await markAllRead() } } }
                if !items.isEmpty { Button(t("ios.notifications.clear_all", "Clear all")) { confirmClear = true } }
            }
        } else if unread > 0 || !items.isEmpty {
            ToolbarItem(placement: .topBarTrailing) {
                Menu {
                    if unread > 0 {
                        Button(t("ios.notifications.mark_all_read", "Mark all as read"), systemImage: "envelope.open") { Task { await markAllRead() } }
                    }
                    if !items.isEmpty {
                        Button(t("ios.notifications.clear_all", "Clear all"), systemImage: "xmark.circle", role: .destructive) { confirmClear = true }
                    }
                } label: {
                    Image(systemName: "ellipsis").accessibilityLabel(t("ios.notifications.more_actions", "More"))
                }
                .accessibilityIdentifier("notifications.menu")
            }
        }
    }

    func row(_ n: Notifications.Item) -> some View {
        NotificationRow(item: n, showsMark: true, open: { tap(n) }, action: { a in tap(n, url: a.url) }, clear: { Task { await clear(n) } })
            .swipeActions(edge: .trailing, allowsFullSwipe: true) {
                Button(role: .destructive) { Task { await clear(n) } } label: {
                    Label(t("ios.notifications.clear", "Clear"), systemImage: "xmark")
                }
            }
            .swipeActions(edge: .leading, allowsFullSwipe: true) {
                if !n.read {
                    Button { Task { await markRead(n) } } label: {
                        Label(t("ios.notifications.mark_read", "Mark as read"), systemImage: "envelope.open")
                    }
                    .tint(Palette.accent)
                }
            }
            .contextMenu {
                if !n.read {
                    Button(t("ios.notifications.mark_read", "Mark as read"), systemImage: "envelope.open") { Task { await markRead(n) } }
                }
                Button(t("ios.notifications.clear", "Clear"), systemImage: "xmark", role: .destructive) { Task { await clear(n) } }
            }
            .onAppear { if n.id == items.last?.id, next != nil { Task { await loadMore() } } }
    }

    // MARK: actions

    /// A tap: it opens (its module at the item, else the browser) and is read.
    func tap(_ n: Notifications.Item, url: String? = nil) {
        Haptics.tap()
        if !n.read { Task { await markRead(n) } }
        let target = url ?? n.url
        guard target != nil else { return }
        let center = center
        if inSheet {
            center.openAfterDismiss { center.open(app: n.app, url: target, title: n.title) }
        } else {
            center.open(app: n.app, url: target, title: n.title)
        }
    }

    func load() async {
        do {
            let page = try await center.list(app: appID)
            items = page.items
            next = page.next
            failed = nil
        } catch {
            failed = (error as? APIError)?.errorDescription ?? error.localizedDescription
        }
        loaded = true
    }

    func loadMore() async {
        guard !loadingMore, let before = next else { return }
        loadingMore = true
        defer { loadingMore = false }
        guard let page = try? await center.list(app: appID, before: before) else { return }
        let have = Set(items.map(\.id))
        items += page.items.filter { !have.contains($0.id) }
        next = page.next
    }

    func markRead(_ n: Notifications.Item) async {
        if let i = items.firstIndex(where: { $0.id == n.id }) { items[i].read = true }
        await center.read(ids: [n.id], app: nil)
    }

    func clear(_ n: Notifications.Item) async {
        withAnimation { items.removeAll { $0.id == n.id } }
        await center.clear(ids: [n.id], app: nil)
    }

    func markAllRead() async {
        for i in items.indices { items[i].read = true }
        await center.read(ids: nil, app: appID)
    }

    func clearAll() async {
        withAnimation { items = [] }
        next = nil
        await center.clear(ids: nil, app: appID)
    }
}

/// One notification: the unread dot, the app's mark (32), the title (15 semibold, two lines) with the time at the end
/// of its line, the body (15, secondary, three lines), its actions as small bordered buttons.
struct NotificationRow: View {
    let item: Notifications.Item
    var showsMark = true
    let open: () -> Void
    let action: (Notifications.Item.Action) -> Void
    let clear: () -> Void
    @State private var hovering = false

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Circle()
                .fill(item.read ? Color.clear : Palette.accent)
                .frame(width: 8, height: 8)
                .padding(.top, 12)
            if showsMark { NotificationMark(appID: item.app, size: 32) }
            VStack(alignment: .leading, spacing: 2) {
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Text(verbatim: item.title)
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(item.read ? Palette.label2 : Palette.label)
                        .lineLimit(2)
                    Spacer(minLength: 4)
                    if Platform.isMac && hovering {
                        // the Mac's hover button, where the phones swipe
                        Button(t("ios.notifications.clear", "Clear"), action: clear)
                            .buttonStyle(.bordered).controlSize(.small)
                    } else {
                        Text(item.date.formatted(Date.FormatStyle(date: .omitted, time: .shortened).locale(I18n.locale)))
                            .font(.system(size: 13)).foregroundStyle(Palette.label2).monospacedDigit()
                    }
                }
                if let body = item.body {
                    Text(verbatim: body)
                        .font(.system(size: 15)).foregroundStyle(Palette.label2)
                        .lineLimit(3)
                }
                if !item.actions.isEmpty {
                    HStack(spacing: 8) {
                        ForEach(item.actions) { a in
                            Button(a.title) { action(a) }
                                .buttonStyle(.bordered).controlSize(.small)
                        }
                    }
                    .padding(.top, 6)
                }
            }
        }
        .padding(.vertical, 2)
        .contentShape(Rectangle())
        .onTapGesture(perform: open)
        .onHover { hovering = $0 }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
        .accessibilityAction(.default, open)
        .accessibilityIdentifier("notifications.row.\(item.id)")
    }
}

/// The inbox's small heading of one app within a day: its mark (20) and name (13 semibold, secondary).
struct NotificationsAppHeading: View {
    let appID: String
    @Environment(AppModel.self) private var app

    var body: some View {
        HStack(spacing: 8) {
            NotificationMark(appID: appID, size: 20)
            Text(verbatim: app.notifications.name(appID))
                .font(.system(size: 13, weight: .semibold)).foregroundStyle(Palette.label2)
                .lineLimit(1)
        }
        .listRowSeparator(.hidden)
        .listRowInsets(EdgeInsets(top: 12, leading: 16, bottom: 0, trailing: 16))
        .accessibilityAddTraits(.isHeader)
    }
}

/// An app's mark in the notifications: OwnWing's own for `ownwing`, a module's drawn one, an extension's from
/// `/api/apps`, else its first letter on the colour the answer gave.
struct NotificationMark: View {
    let appID: String
    let size: CGFloat
    var color: String?
    @Environment(AppModel.self) private var app

    var body: some View {
        if appID == "ownwing" {
            OwnWingMark(size: size)
        } else {
            HomeMark(source: source, size: size)
        }
    }

    var source: HomeMark.Source {
        let name = app.notifications.name(appID)
        if ModuleID(appID: appID) != nil || app.directory.contains(where: { $0.id == appID }) { return app.homeMark(appID, name: name) }
        let css = color ?? app.notifications.apps[appID]?.color
        return .letter(color: css.flatMap(Color.init(css:)) ?? Color(hex: 0x636366), name: name)
    }
}

/// The inbox's quiet banner: `Get alerts on this iPhone?` with `Turn on` and `Not now` (never asked at launch).
struct NotificationsBanner: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Label {
                Text(AppleDevice.isMac ? t("ios.notifications.banner_mac", "Get alerts on this Mac?") : t("ios.notifications.banner", "Get alerts on this iPhone?"))
                    .font(.system(size: 15, weight: .semibold)).foregroundStyle(Palette.label)
            } icon: {
                Image(systemName: "bell.badge").foregroundStyle(Palette.accent)
            }
            HStack(spacing: 8) {
                Button(t("ios.notifications.turn_on", "Turn on")) { Task { await app.notifications.answerBanner(turnOn: true) } }
                    .buttonStyle(.borderedProminent)
                Button(t("ios.notifications.not_now", "Not now")) { Task { await app.notifications.answerBanner(turnOn: false) } }
                    .buttonStyle(.bordered)
            }
            .controlSize(.small)
        }
        .padding(.vertical, 4)
        .accessibilityIdentifier("notifications.banner")
    }
}

// MARK: - Settings › Notifications

/// `Alerts on this device` (this device's own switch) and `Apps` (each app on or off for the person, everywhere).
struct NotificationsSettingsPage: View {
    @Environment(AppModel.self) private var app
    @State private var settings: Notifications.Settings?
    @State private var failed: String?

    var center: NotificationsCenter { app.notifications }

    var body: some View {
        List {
            Section {
                Toggle(isOn: Binding(get: { center.alertsOn }, set: { on in Task { await center.setAlerts(on) } })) {
                    SettingLabel(t("ios.notifications.alerts_device", "Alerts on this device")) { IconChip("bell.badge.fill", .red) }
                }
                .disabled(center.refused)
                .accessibilityIdentifier("notifications.alerts")
            } footer: {
                if center.refused {
                    VStack(alignment: .leading, spacing: 8) {
                        Text(t("ios.notifications.refused", "Alerts are turned off in the system's Settings."))
                        Button(t("ios.notifications.open_settings", "Open Settings")) { Platform.openSettings() }
                            .font(.footnote.weight(.semibold))
                    }
                } else {
                    Text(t("ios.notifications.alerts_footer", "OwnWing checks for new notifications while it's open, and on phones in the background."))
                }
            }
            Section {
                if let settings {
                    ForEach(settings.apps) { a in
                        Toggle(isOn: Binding(get: { a.on }, set: { on in Task { await set(a.app, on) } })) {
                            SettingLabel(a.name) { NotificationMark(appID: a.app, size: 29, color: a.color) }
                        }
                        .accessibilityIdentifier("notifications.app.\(a.app)")
                    }
                } else if let failed {
                    Text(failed).foregroundStyle(Palette.label2)
                } else {
                    HStack { Spacer(); ProgressView(); Spacer() }
                }
            } header: {
                Text(t("ios.notifications.apps", "Apps"))
            } footer: {
                Text(t("ios.notifications.apps_footer", "An app that's off sends you nothing. What it sent before stays until you clear it."))
            }
        }
        .listStyle(.insetGrouped)
        .navigationTitle(t("ios.notifications.title", "Notifications"))
        .navigationBarTitleDisplayMode(.inline)
        .task {
            await center.refreshPermission()
            do { settings = try await center.settings() } catch { failed = (error as? APIError)?.errorDescription ?? error.localizedDescription }
        }
    }

    func set(_ appID: String, _ on: Bool) async {
        guard let i = settings?.apps.firstIndex(where: { $0.app == appID }) else { return }
        Haptics.selection()
        settings?.apps[i].on = on
        do { settings = try await center.set(app: appID, on: on) } catch { settings?.apps[i].on = !on }
    }
}
