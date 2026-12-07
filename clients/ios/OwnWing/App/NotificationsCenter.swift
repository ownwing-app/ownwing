import SwiftUI
import UserNotifications
#if os(iOS)
import UIKit
import BackgroundTasks
#else
import AppKit
#endif
import OwnWingCore
import OwnWingUI

// The notifications on the iPhone and the Mac (tools/agent/decisions/0019-notifications.md,
// .claude/skills/ownwing-design/references/notifications.md): OwnWing's one feed, asked with this device's access
// token. No push keys: the app asks every 60 s while open and in background app refresh, shows what is new as local
// notifications (at most five a look, then one summary) and keeps the app icon's badge at the unread count.

/// A module's own Notifications, shown in a sheet over it.
struct NotificationsSheet: Identifiable {
    let app: String
    var id: String { app }
}

/// The counts, the device's alerts and the polling, one for the app (`AppModel.notifications`).
@MainActor @Observable
final class NotificationsCenter {
    /// The one the app holds, for background refresh and a tapped alert (which come without a view).
    @ObservationIgnored static weak var current: NotificationsCenter?
    @ObservationIgnored weak var app: AppModel?

    /// Unread in every app (Home's bell, the app icon's badge), and in each (each module's bell).
    private(set) var unread = 0
    private(set) var unreadByApp: [String: Int] = [:]
    /// What the answers said of each app present (its name, address and colour).
    private(set) var apps: [String: Notifications.AppCount] = [:]
    /// The person's choice for this device's alerts; nil: never chosen (then what the system says).
    private(set) var alertsChoice: Bool?
    /// What the system allows.
    private(set) var permission: UNAuthorizationStatus = .notDetermined
    /// The inbox's banner was answered (`Turn on` or `Not now`): never again.
    private(set) var bannerAnswered: Bool
    /// Bumped to show the inbox (Home pushes it on the iPhone; the Mac's window selects its sidebar item).
    private(set) var inboxRequests = 0
    /// A module's Notifications in a sheet over it (its bell).
    var sheet: NotificationsSheet?
    /// What a tap in a module's sheet opens once the sheet has gone.
    @ObservationIgnored private var pending: (() -> Void)?
    @ObservationIgnored private var watching = false
    #if DEBUG
    @ObservationIgnored private var dev: DevNotifications?
    #endif

    static let alertsKey = "notifications.alerts"
    static let bannerKey = "notifications.banner"
    static let seenSetting = "notifications.seen"
    /// The keys a local notification carries, so a tap opens it.
    nonisolated static let idKey = "ownwing.notification"
    nonisolated static let appKey = "ownwing.notification.app"
    nonisolated static let urlKey = "ownwing.notification.url"
    nonisolated static let kindKey = "ownwing.notification.kind"
    nonisolated static let titleKey = "ownwing.notification.title"

    init() {
        let d = UserDefaults.standard
        alertsChoice = d.object(forKey: Self.alertsKey) as? Bool
        bannerAnswered = d.bool(forKey: Self.bannerKey)
    }

    func attach(_ app: AppModel) {
        self.app = app
        Self.current = self
    }

    // MARK: the device's alerts

    /// Alerts on this device: the person's choice (else what the system already allows), never when refused.
    var alertsOn: Bool {
        guard permission != .denied else { return false }
        return alertsChoice ?? [.authorized, .provisional].contains(permission)
    }

    /// The system refused: the switch is off and Settings › Notifications says where to change it.
    var refused: Bool { permission == .denied }

    /// The inbox's quiet banner (`Get alerts on this iPhone?`): until it is answered, while nothing is decided.
    var showsBanner: Bool { !bannerAnswered && alertsChoice == nil && permission == .notDetermined }

    func refreshPermission() async {
        permission = await UNUserNotificationCenter.current().notificationSettings().authorizationStatus
    }

    /// The switch (or the banner's `Turn on`): asks the system the first time, never at launch.
    func setAlerts(_ on: Bool) async {
        alertsChoice = on
        UserDefaults.standard.set(on, forKey: Self.alertsKey)
        if on && permission == .notDetermined {
            _ = try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound, .badge])
        }
        await refreshPermission()
        await updateBadge()
    }

    /// The banner's answer: `Turn on` or `Not now`; either hides it for good.
    func answerBanner(turnOn: Bool) async {
        bannerAnswered = true
        UserDefaults.standard.set(true, forKey: Self.bannerKey)
        if turnOn { await setAlerts(true) } else { alertsChoice = false; UserDefaults.standard.set(false, forKey: Self.alertsKey) }
    }

    private func updateBadge() async {
        guard [.authorized, .provisional].contains(permission) else { return }
        try? await UNUserNotificationCenter.current().setBadgeCount(alertsOn ? unread : 0)
    }

    // MARK: the server (or a dev build's sample)

    /// A page of the list: every app's (`app` nil, the inbox) or one app's. The inbox's answer refreshes the counts.
    func list(app appID: String?, since: Double? = nil, before: Double? = nil, limit: Int = Notifications.pageSize) async throws -> Notifications.Page {
        guard let model = app else { throw CancellationError() }
        let page: Notifications.Page
        #if DEBUG
        if let dev = devStore(model) {
            page = dev.list(app: appID, since: since, before: before, limit: limit)
        } else {
            page = try await model.ownwingID.notifications(app: appID, since: since, before: before, limit: limit)
        }
        #else
        page = try await model.ownwingID.notifications(app: appID, since: since, before: before, limit: limit)
        #endif
        for a in page.apps { apps[a.app] = a }
        if appID == nil { apply(page) } else { unreadByApp[appID!] = page.unread }
        return page
    }

    private func apply(_ page: Notifications.Page) {
        unread = page.unread
        unreadByApp = Dictionary(page.apps.map { ($0.app, $0.unread) }, uniquingKeysWith: { a, _ in a })
    }

    /// The counts only (`limit=0`): every bell and the app icon's badge.
    func refreshCounts() async {
        guard let model = app, model.signedIn else { clearCounts(); return }
        if let page = try? await list(app: nil, limit: 0) { apply(page) }
        await updateBadge()
    }

    private func clearCounts() {
        unread = 0
        unreadByApp = [:]
    }

    /// Marks `ids` read (nil: all of `app`, or of every app).
    func read(ids: [String]?, app appID: String?) async {
        guard let model = app else { return }
        #if DEBUG
        if let dev = devStore(model) { dev.read(ids: ids, app: appID); await refreshCounts(); return }
        #endif
        _ = try? await model.ownwingID.readNotifications(ids: ids, app: appID)
        await refreshCounts()
    }

    /// Removes `ids` for good (nil: all of `app`, or of every app).
    func clear(ids: [String]?, app appID: String?) async {
        guard let model = app else { return }
        #if DEBUG
        if let dev = devStore(model) { dev.clear(ids: ids, app: appID); await refreshCounts(); return }
        #endif
        _ = try? await model.ownwingID.clearNotifications(ids: ids, app: appID)
        await refreshCounts()
    }

    /// Settings › Notifications' apps.
    func settings() async throws -> Notifications.Settings {
        guard let model = app else { throw CancellationError() }
        #if DEBUG
        if let dev = devStore(model) { return dev.settings }
        #endif
        return try await model.ownwingID.notificationSettings()
    }

    func set(app appID: String, on: Bool) async throws -> Notifications.Settings {
        guard let model = app else { throw CancellationError() }
        #if DEBUG
        if let dev = devStore(model) { return dev.set(app: appID, on: on) }
        #endif
        return try await model.ownwingID.setNotifications(app: appID, on: on)
    }

    #if DEBUG
    /// A dev build (dev-sim.sh, dev-mac.sh) reads the contract's samples and keeps changes in memory.
    private func devStore(_ model: AppModel) -> DevNotifications? {
        guard model.devMode else { return nil }
        if dev == nil { dev = DevNotifications(now: HubClock.now()) }
        return dev
    }
    #endif

    // MARK: names and opening

    /// An app's name: what the answers said, else its module's or OwnWing's launcher name.
    func name(_ appID: String) -> String {
        if appID == "ownwing" { return "OwnWing" }
        return apps[appID]?.name ?? app?.appName(appID) ?? appID
    }

    /// Opens a notification (or one of its actions' `url`) the way a search hit opens: in the app's module at the
    /// item, else in the browser. Nothing to open: nothing.
    func open(app appID: String, url: String?, title: String) {
        guard let model = app, let url, !url.isEmpty else { return }
        let openURL = OpenURLAction { u in Platform.open(u); return .handled }
        model.openFound(app: appID, url: url, origin: apps[appID]?.url, title: title, subtitle: nil, kind: "", openURL: openURL)
    }

    /// Shows the inbox: Home's, from wherever the app is.
    func showInbox() {
        sheet = nil
        #if os(iOS)
        app?.goHome()
        #endif
        inboxRequests += 1
    }

    /// A row tapped in a module's sheet: opened once the sheet has gone.
    func openAfterDismiss(_ open: @escaping () -> Void) {
        pending = open
        sheet = nil
    }

    func openPending() {
        let p = pending
        pending = nil
        p?()
    }

    /// A local notification tapped (the notification center's delegate, LiveCenter).
    static func tapped(id: String, app: String, url: String, title: String) async {
        await current?.tapped(id: id, app: app, url: url, title: title)
    }

    /// A local notification tapped: it opens, and is read; the summary opens the inbox.
    func tapped(id: String, app appID: String, url: String, title: String) async {
        guard !id.isEmpty else { showInbox(); return }
        open(app: appID, url: url, title: title)
        await read(ids: [id], app: nil)
    }

    // MARK: polling and alerts

    /// While the app is open: now, then every 60 s, and each time it comes to the front; schedules the background
    /// refresh when it goes. Runs as long as the view that starts it (Home's, the Mac window's).
    func watch() async {
        // one watcher at a time (each Mac window starts one; the next takes over when it closes)
        guard !watching else { return }
        watching = true
        defer { watching = false }
        await refreshPermission()
        await poll()
        let center = NotificationCenter.default
        #if os(iOS)
        let active = UIApplication.didBecomeActiveNotification
        #else
        let active = NSApplication.didBecomeActiveNotification
        #endif
        await withTaskGroup(of: Void.self) { group in
            group.addTask { @MainActor in
                for await _ in center.notifications(named: active) {
                    await self.refreshPermission()
                    await self.poll()
                }
            }
            #if os(iOS)
            // going to the background: the next look is background app refresh's
            group.addTask { @MainActor in
                for await _ in center.notifications(named: UIApplication.didEnterBackgroundNotification) { self.scheduleBackground() }
            }
            #endif
            group.addTask { @MainActor in
                while !Task.isCancelled {
                    try? await Task.sleep(for: .seconds(Notifications.pollSeconds))
                    if self.isActive { await self.poll() }
                }
            }
        }
    }

    private var isActive: Bool {
        #if os(iOS)
        UIApplication.shared.applicationState == .active
        #else
        true
        #endif
    }

    /// One look: the counts, and what is new since the last look as local notifications (when alerts are on).
    /// The first look on a device only notes where it is (nothing old is alerted).
    func poll() async {
        guard let model = app, model.signedIn else { clearCounts(); return }
        let key = model.key(Self.seenSetting)
        let seen = UserDefaults.standard.double(forKey: key)
        guard let page = try? await list(app: nil, since: seen > 0 ? seen : nil, limit: seen > 0 ? Notifications.pageSize : 1) else { return }
        if seen > 0 { await deliver(Notifications.alerts(page.items, after: seen)) }
        let newest = page.items.map(\.time).max() ?? 0
        if newest > seen { UserDefaults.standard.set(newest, forKey: key) }
        else if seen == 0 { UserDefaults.standard.set(Date().timeIntervalSince1970 * 1000, forKey: key) }
        await updateBadge()
    }

    private func deliver(_ plan: Notifications.AlertPlan) async {
        guard alertsOn, !plan.isEmpty else { return }
        let center = UNUserNotificationCenter.current()
        // the oldest first, so the newest is on top
        for item in plan.shown.reversed() {
            let c = UNMutableNotificationContent()
            c.title = t("ios.notifications.alert_title", "{app}: {title}", ["app": name(item.app), "title": item.title])
            if let body = item.body { c.body = body }
            c.sound = .default
            c.threadIdentifier = "notifications.\(item.app)"
            c.userInfo = [Self.idKey: item.id, Self.appKey: item.app, Self.urlKey: item.url ?? "", Self.kindKey: item.kind, Self.titleKey: item.title]
            try? await center.add(UNNotificationRequest(identifier: "notification.\(item.id)", content: c, trigger: nil))
        }
        if plan.more > 0 {
            let c = UNMutableNotificationContent()
            c.title = "OwnWing"
            c.body = t("ios.notifications.more", "{count, plural, one {# more notification} other {# more notifications}}", ["count": plan.more])
            c.threadIdentifier = "notifications"
            c.userInfo = [Self.idKey: ""]
            try? await center.add(UNNotificationRequest(identifier: "notification.more.\(Int64(Date().timeIntervalSince1970))", content: c, trigger: nil))
        }
    }

    // MARK: background (iPhone)

    #if os(iOS)
    static let refreshID = AppIdentity.id("notifications.refresh")

    /// At launch, before the first screen (AppDelegate): background app refresh asks too.
    static func registerBackground() {
        BGTaskScheduler.shared.register(forTaskWithIdentifier: refreshID, using: nil) { task in
            Task { @MainActor in await NotificationsCenter.handle(task) }
        }
    }

    private static func handle(_ task: BGTask) async {
        current?.scheduleBackground()
        let work = Task { @MainActor in await NotificationsCenter.current?.poll() }
        task.expirationHandler = { work.cancel() }
        await work.value
        task.setTaskCompleted(success: !work.isCancelled)
    }

    /// The next background look: iOS decides when (not before 15 minutes).
    func scheduleBackground() {
        guard app?.signedIn == true, app?.devMode == false else { return }
        let r = BGAppRefreshTaskRequest(identifier: Self.refreshID)
        r.earliestBeginDate = Date().addingTimeInterval(15 * 60)
        try? BGTaskScheduler.shared.submit(r)
    }
    #endif
}

#if DEBUG
/// The contract's samples (`packages/contracts/notifications`, passed by dev-env.sh), laid out from now so the
/// screenshots show Today and Yesterday; read and clear change them in memory.
@MainActor
final class DevNotifications {
    private(set) var items: [Notifications.Item]
    private let names: [Notifications.AppCount]
    private(set) var settings: Notifications.Settings

    init(now: Date) {
        let page = DevFixture.data("OWNWING_DEV_NOTIFICATIONS", Notifications.Page.self) ?? Notifications.Page()
        let ms = now.timeIntervalSince1970 * 1000
        let minute = 60_000.0
        let ago: [Double] = [4, 38, 130, 26 * 60]
        items = page.items.enumerated().map { i, n in
            Notifications.Item(id: n.id, app: n.app, kind: n.kind, title: n.title, body: n.body, url: n.url,
                               time: ms - (i < ago.count ? ago[i] : Double(i) * 30 * 60) * minute, read: n.read, actions: n.actions)
        }
        names = page.apps
        settings = DevFixture.data("OWNWING_DEV_NOTIFICATION_SETTINGS", Notifications.Settings.self) ?? Notifications.Settings(apps: [])
    }

    func list(app: String?, since: Double?, before: Double?, limit: Int) -> Notifications.Page {
        let scope = items.filter { app == nil || $0.app == app }
        let page = scope.filter { n in since.map { n.time > $0 } ?? true }.filter { n in before.map { n.time < $0 } ?? true }
        let shown = Array(page.prefix(limit))
        let apps = names.compactMap { a -> Notifications.AppCount? in
            let mine = scope.filter { $0.app == a.app }
            return mine.isEmpty ? nil : Notifications.AppCount(app: a.app, name: a.name, url: a.url, color: a.color, unread: mine.filter { !$0.read }.count)
        }
        return Notifications.Page(items: shown, unread: scope.filter { !$0.read }.count, apps: apps, next: limit > 0 && page.count > limit ? shown.last?.time : nil)
    }

    func read(ids: [String]?, app: String?) {
        for i in items.indices where (ids?.contains(items[i].id) ?? true) && (app == nil || items[i].app == app) { items[i].read = true }
    }

    func clear(ids: [String]?, app: String?) {
        items.removeAll { (ids?.contains($0.id) ?? true) && (app == nil || $0.app == app) }
    }

    func set(app: String, on: Bool) -> Notifications.Settings {
        if let i = settings.apps.firstIndex(where: { $0.app == app }) { settings.apps[i].on = on }
        return settings
    }
}
#endif
