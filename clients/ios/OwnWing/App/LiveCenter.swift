import SwiftUI
#if os(iOS)
import UIKit
import ActivityKit
#else
import AppKit
#endif
import UserNotifications
import os
import OwnWingCore
import UICore
import UIFeature

private let liveLog = Logger(subsystem: "app.ownwing", category: "live")

/// The live activities of the adaptive extensions (packages/contracts/ui/README.md § 2.2, revision 4). For each extension
/// whose `/api/apps` entry has `ui.live` (an `AdaptiveModule` with `live`), it fetches the live document at the moments
/// the spec lists (a screen of the extension appears, a successful `http` other than GET on its screens or accessory, an
/// event on a screen's stream, the app comes to the foreground, `refreshAt` while the app runs, after a control) and:
/// - starts, updates or ends its Live Activity (one per extension; started only while the app is in front, the system's
///   rule; a new activity `id` ends the old one, null ends it at once; the stale date is a countdown's end);
/// - replaces the extension's pending notification requests with the document's `alerts` (`live.<ext id>.<alert id>`),
///   with the category `live.<ext id>` carrying the controls when an alert asks for them;
/// - plays or stops its focus sound with the timer.
/// The controls (a Live Activity's buttons, a notification's actions) run here, in the app's process, with the
/// extension's session (its `AdaptiveModule` transport: the § 1 headers, `X-OwnWing-UI: 1`), never opening the app.
/// It is also the notification center's delegate: alerts show in the foreground too (banner and sound).
/// On the Mac (decision 0018) there is no Live Activity: what it would show is `shown`, the menu bar's live item.
@MainActor @Observable
final class LiveCenter: NSObject, UNUserNotificationCenterDelegate {
    static let shared = LiveCenter()

    private struct Entry {
        let module: AdaptiveModule
        let path: String
        /// the extension's colour, `#RRGGBB`, the activity's tint when it names none
        let tint: String
        var fetching = false
        var again = false
        var refreshTask: Task<Void, Never>?
        var soundTask: Task<Void, Never>?
    }

    @ObservationIgnored private var entries: [String: Entry] = [:]
    /// Opens an extension at a screen (a tap on its Live Activity or on one of its alerts): the app sets it.
    @ObservationIgnored var open: (@MainActor (_ ext: String, _ path: String?) -> Void)?
    /// What each extension's live document shows now, in the order they started: the Mac's menu bar item draws it.
    private(set) var shown: [LiveShown] = [] {
        didSet { if inMenuBar != !shown.isEmpty { inMenuBar = !shown.isEmpty } }
    }
    /// The Mac's menu bar item is in the menu bar: true while something is shown (a stored value the menu bar may
    /// also write, as `MenuBarExtra(isInserted:)` wants).
    var inMenuBar = false

    struct LiveShown: Identifiable, Equatable {
        let ext: String
        let name: String
        let state: OwnWingLiveAttributes.ContentState
        var id: String { ext }
    }

    static let extKey = "ownwing.live.ext"
    static let controlsKey = "ownwing.live.controls"
    static let openKey = "ownwing.live.open"
    static let fallbackTint = "#1068F0"

    override private init() {
        super.init()
        OwnWingLiveControls.handler = { [weak self] c in await self?.run(c) }
        #if os(iOS)
        let foreground = UIApplication.willEnterForegroundNotification
        #else
        let foreground = NSApplication.didBecomeActiveNotification
        #endif
        NotificationCenter.default.addObserver(forName: foreground, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.refreshAll() }
        }
    }

    // MARK: which extensions

    /// The adaptive modules now (after `/api/apps`, an account switch, signing out): each one with `live` is followed;
    /// one that went has its activity ended, its alerts removed and its sound stopped.
    func sync(_ modules: [AdaptiveModule], colors: [String: String]) {
        var next: [String: Entry] = [:]
        var added: [String] = []
        for m in modules {
            guard let path = m.live, UIPath.isValid(path) else { continue }
            if let e = entries[m.appID], e.module === m, e.path == path { next[m.appID] = e; continue }
            entries[m.appID]?.refreshTask?.cancel()
            let id = m.appID
            m.context.liveHandler = { [weak self] in self?.refresh(id) }
            let tint = colors[id].flatMap { UILiveActivity.rgb($0) != nil ? $0 : nil } ?? Self.fallbackTint
            next[id] = Entry(module: m, path: path, tint: tint)
            added.append(id)
        }
        for (id, e) in entries where next[id]?.module !== e.module {
            e.refreshTask?.cancel(); e.soundTask?.cancel()
            if next[id] == nil {
                e.module.context.liveHandler = nil
                Task { await self.forget(id) }
            }
        }
        entries = next
        if Self.inFront { for id in added { refresh(id) } }
    }

    /// The app is in front (the iPhone's foreground; a Mac app runs while any window or the menu bar item is there).
    private static var inFront: Bool {
        #if os(iOS)
        UIApplication.shared.applicationState != .background
        #else
        true
        #endif
    }

    /// Ends what an extension that went shows.
    private func forget(_ ext: String) async {
        shown.removeAll { $0.ext == ext }
        #if os(iOS)
        for a in Activity<OwnWingLiveAttributes>.activities where a.attributes.ext == ext { await a.end(nil, dismissalPolicy: .immediate) }
        #endif
        let center = UNUserNotificationCenter.current()
        let pending = await center.pendingNotificationRequests().map(\.identifier).filter { $0.hasPrefix(UILiveAlertPlan.prefix(ext)) }
        center.removePendingNotificationRequests(withIdentifiers: pending)
        UIFocusSound.shared.stop(owner: ext)
    }

    // MARK: fetching

    /// Every extension followed, when the app comes to the foreground.
    func refreshAll() { for id in entries.keys { refresh(id) } }

    /// Fetches it again soon; calls while one runs make one more fetch after it.
    func refresh(_ ext: String) {
        guard entries[ext] != nil else { return }
        if entries[ext]!.fetching { entries[ext]!.again = true; return }
        entries[ext]!.fetching = true
        Task {
            await fetch(ext)
            entries[ext]?.fetching = false
            if entries[ext]?.again == true {
                entries[ext]?.again = false
                refresh(ext)
            }
        }
    }

    /// One fetch, then what it says is shown. A failed fetch keeps what is shown (§ 2.2).
    private func fetch(_ ext: String) async {
        guard let e = entries[ext] else { return }
        let signedIn = await e.module.client.isSignedIn
        guard signedIn || e.module.context.dev else { return }
        let r = await e.module.context.transport.send(AdaptiveRequest(method: "GET", path: e.path))
        guard (200..<300).contains(r.status) else { return }
        do {
            let doc = try UILiveDocument.decode(r.data)
            if doc.isNewer { return }
            await apply(doc, ext: ext)
        } catch {
            liveLog.notice("\(ext, privacy: .public): the live document isn't one (\(String(describing: error), privacy: .public))")
        }
    }

    func apply(_ doc: UILiveDocument, ext: String) async {
        guard let e = entries[ext] else { return }
        await show(doc.activity, ext: ext, name: e.module.name, tint: e.tint)
        await schedule(doc, ext: ext)
        sound(doc.activity, ext: ext)
        entries[ext]?.refreshTask?.cancel()
        entries[ext]?.refreshTask = nil
        if let at = doc.refreshAt {
            let wait = at / 1000 - Date().timeIntervalSince1970
            if wait > 0 {
                entries[ext]?.refreshTask = Task { [weak self] in
                    try? await Task.sleep(for: .seconds(wait + 0.25))
                    guard !Task.isCancelled else { return }
                    self?.refresh(ext)
                }
            }
        }
    }

    // MARK: the Live Activity

    private func show(_ a: UILiveActivity?, ext: String, name: String, tint: String) async {
        guard let a else {
            shown.removeAll { $0.ext == ext }
            #if os(iOS)
            for x in Activity<OwnWingLiveAttributes>.activities where x.attributes.ext == ext { await x.end(nil, dismissalPolicy: .immediate) }
            #endif
            return
        }
        let state = OwnWingLiveAttributes.ContentState(activity: a, tint: a.color ?? tint, locale: I18n.current.bcp47, paused: t("ios.ui.timer_paused", "Paused"))
        let item = LiveShown(ext: ext, name: name, state: state)
        if let i = shown.firstIndex(where: { $0.ext == ext }) { if shown[i] != item { shown[i] = item } } else { shown.append(item) }
        #if os(iOS)
        let current = Activity<OwnWingLiveAttributes>.activities.filter { $0.attributes.ext == ext }
        let content = ActivityContent(state: state, staleDate: a.timer?.end.map { Date(timeIntervalSince1970: $0 / 1000) })
        var kept = false
        for x in current {
            if !kept, x.attributes.activityID == a.id, x.activityState == .active || x.activityState == .stale {
                await x.update(content)
                kept = true
            } else {
                await x.end(nil, dismissalPolicy: .immediate)
            }
        }
        // a new one starts only while the app is in front (the system's rule)
        guard !kept, UIApplication.shared.applicationState == .active, ActivityAuthorizationInfo().areActivitiesEnabled else { return }
        do {
            _ = try Activity.request(attributes: OwnWingLiveAttributes(ext: ext, name: name, activityID: a.id), content: content, pushType: nil)
        } catch {
            liveLog.notice("\(ext, privacy: .public): no Live Activity (\(error.localizedDescription, privacy: .public))")
        }
        #endif
    }

    // MARK: alerts

    private func schedule(_ doc: UILiveDocument, ext: String) async {
        let center = UNUserNotificationCenter.current()
        let pending = await center.pendingNotificationRequests().map(\.identifier)
        let now = Date().timeIntervalSince1970 * 1000
        let plan = UILiveAlertPlan(document: doc, ext: ext, now: now, pending: pending)
        if !plan.remove.isEmpty { center.removePendingNotificationRequests(withIdentifiers: plan.remove) }
        if let category = plan.category { await setCategory(category.id, controls: category.controls) }
        let controls = (try? JSONEncoder().encode(doc.activity?.actions ?? [])).flatMap { String(data: $0, encoding: .utf8) } ?? "[]"
        for r in plan.add {
            let c = UNMutableNotificationContent()
            c.title = r.title
            if let body = r.body { c.body = body }
            c.sound = r.sound ? .default : nil
            if let category = r.category { c.categoryIdentifier = category }
            c.threadIdentifier = UILiveAlertPlan.categoryID(ext)
            c.userInfo = [Self.extKey: ext, Self.controlsKey: controls, Self.openKey: doc.activity?.open ?? ""]
            let trigger = UNTimeIntervalNotificationTrigger(timeInterval: max(1, (r.at - now) / 1000), repeats: false)
            do { try await center.add(UNNotificationRequest(identifier: r.identifier, content: c, trigger: trigger)) } catch {
                liveLog.notice("\(ext, privacy: .public): alert not scheduled (\(error.localizedDescription, privacy: .public))")
            }
        }
    }

    /// The extension's category, its actions the activity's controls (they run in the background, never opening the app).
    private func setCategory(_ id: String, controls: [UILiveControl]) async {
        let center = UNUserNotificationCenter.current()
        var categories = await center.notificationCategories().filter { $0.identifier != id }
        let actions = controls.prefix(UILiveDocument.maxControls).map { c in
            UNNotificationAction(identifier: c.id, title: c.label, options: [], icon: c.icon.map { UNNotificationActionIcon(systemImageName: UIIcons.symbol($0)) })
        }
        categories.insert(UNNotificationCategory(identifier: id, actions: Array(actions), intentIdentifiers: [], options: []))
        center.setNotificationCategories(categories)
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification) async -> UNNotificationPresentationOptions {
        // shown even when the app is in front (§ 2.2)
        [.banner, .list, .sound]
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
        let info = response.notification.request.content.userInfo
        // one of OwnWing's notifications (NotificationsCenter): it opens, and is read
        if let id = info[NotificationsCenter.idKey] as? String {
            let app = info[NotificationsCenter.appKey] as? String ?? "", url = info[NotificationsCenter.urlKey] as? String ?? "", title = info[NotificationsCenter.titleKey] as? String ?? ""
            await NotificationsCenter.tapped(id: id, app: app, url: url, title: title)
            return
        }
        guard let ext = info[Self.extKey] as? String else { return }
        let action = response.actionIdentifier
        let controls = (info[Self.controlsKey] as? String).flatMap { try? JSONDecoder().decode([UILiveControl].self, from: Data($0.utf8)) } ?? []
        let open = (info[Self.openKey] as? String).flatMap { $0.isEmpty ? nil : $0 }
        await respond(ext: ext, action: action, controls: controls, open: open)
    }

    private func respond(ext: String, action: String, controls: [UILiveControl], open: String?) async {
        if action == UNNotificationDefaultActionIdentifier {
            self.open?(ext, open)
        } else if let c = controls.first(where: { $0.id == action }) {
            await run(OwnWingLiveControl(ext: ext, control: c.id, path: c.path, method: c.method, body: c.body))
        }
    }

    // MARK: controls

    /// Calls the control on the extension as the person, then fetches the live document again (§ 2.2). Awaited to the
    /// end, so the Live Activity is updated before the system suspends the app again.
    func run(_ c: OwnWingLiveControl) async {
        guard let e = entries[c.ext], UIPath.isValid(c.path), UILiveControl.methods.contains(c.method) else {
            liveLog.notice("\(c.ext, privacy: .public): a control for an extension not followed, or not a control")
            return
        }
        let r = await e.module.context.transport.send(AdaptiveRequest(method: c.method, path: c.path, body: c.body.map { Data($0.utf8) }))
        if (200..<300).contains(r.status) {
            // as after any change on its screens: the accessory refreshes too (§ 2.1)
            e.module.context.mutationHandler?()
        } else {
            liveLog.notice("\(c.ext, privacy: .public): control \(c.control, privacy: .public) answered \(r.status)")
        }
        await fetch(c.ext)
    }

    // MARK: the focus sound

    private func sound(_ a: UILiveActivity?, ext: String) {
        entries[ext]?.soundTask?.cancel()
        entries[ext]?.soundTask = nil
        let now = Date().timeIntervalSince1970 * 1000
        guard let a, let kind = a.sound, let t = a.timer, t.running, !(t.countdown && t.at <= now) else {
            UIFocusSound.shared.stop(owner: ext)
            return
        }
        UIFocusSound.shared.play(kind, volume: a.volume, owner: ext)
        // it stops when the countdown ends, even before the next fetch
        if let end = t.end {
            entries[ext]?.soundTask = Task {
                try? await Task.sleep(for: .seconds((end - now) / 1000))
                guard !Task.isCancelled else { return }
                UIFocusSound.shared.stop(owner: ext)
            }
        }
    }
}
