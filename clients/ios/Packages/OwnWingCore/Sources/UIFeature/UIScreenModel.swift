import SwiftUI
#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif
import Observation
import OwnWingCore
import OwnWingUI
import UICore

/// One state variable (§ 7): a block that reads it is drawn again when it changes, and only then.
@Observable final class UIBox {
    var value: JSON
    init(_ v: JSON) { value = v }
}

/// A data source's value and `status.<name>` (§ 6.1).
@Observable final class UISourceBox {
    var value: JSON = .null
    var loading = true
    var error: String?
    var more = false
    var offline = false
    var updatedAt: String?

    var status: JSON {
        .map(["loading": .bool(loading), "error": error.map(JSON.string) ?? .null, "more": .bool(more), "offline": .bool(offline), "updatedAt": updatedAt.map(JSON.string) ?? .null])
    }
}

/// `env`'s parts that change while a screen is open: each is read separately, so a block that reads
/// `env.width` is drawn again on rotation and nothing else is.
@Observable final class UIEnvBox {
    private(set) var now: String
    private(set) var width: Double = 390
    /// revision 4: the height the body gets (§ 5.6, § 8.3)
    private(set) var height: Double = 844
    /// revision 4: `granted`, `denied`, `default` or `unsupported` (§ 8.3)
    private(set) var notifications = UINotifications.shared.status
    private(set) var colorScheme = "light"
    private(set) var reducedMotion = false
    private(set) var offline = false
    @ObservationIgnored private let base: UIEnv
    /// what an evaluation runs with: read without tracking (the reads that matter go through the scope)
    @ObservationIgnored private(set) var snapshot: UIEnv

    init(base: UIEnv) {
        self.base = base
        now = base.now
        snapshot = base
        rebuild()
    }

    var sizeClass: String { width < 600 ? "compact" : "regular" }
    /// `landscape` when the width is greater, else `portrait` (revision 4)
    var orientation: String { width > height ? "landscape" : "portrait" }

    /// the screen's own space, and a `tabs` block's page while one is on screen (its bars are inside the body)
    @ObservationIgnored private var screenSize = UIBodySize(width: 390, height: 844)
    @ObservationIgnored private var tabPage: UIBodySize?

    /// The space the screen's body gets (§ 5.6): `screen` its own, `tabPage` a tabs block's page (`.some(nil)` when it goes).
    func set(screen: UIBodySize? = nil, tabPage: UIBodySize?? = nil) {
        if let screen { screenSize = screen }
        if let tabPage { self.tabPage = tabPage }
        let r = UIBodySize.reported(screen: screenSize, tabPage: self.tabPage)
        set(width: r.width, height: r.height)
    }

    private func set(width: Double, height: Double) {
        guard width != self.width || height != self.height else { return }
        if width != self.width { self.width = width }
        if height != self.height { self.height = height }
        rebuild()
    }

    func set(now: String? = nil, notifications: String? = nil, colorScheme: String? = nil, reducedMotion: Bool? = nil, offline: Bool? = nil) {
        if let now, now != self.now { self.now = now }
        if let notifications, notifications != self.notifications { self.notifications = notifications }
        if let colorScheme, colorScheme != self.colorScheme { self.colorScheme = colorScheme }
        if let reducedMotion, reducedMotion != self.reducedMotion { self.reducedMotion = reducedMotion }
        if let offline, offline != self.offline { self.offline = offline }
        rebuild()
    }

    private func rebuild() {
        snapshot = base.with(now: now).with("width", .number(width)).with("height", .number(height)).with("orientation", .string(orientation))
            .with("sizeClass", .string(width < 600 ? "compact" : "regular")).with("colorScheme", .string(colorScheme))
            .with("reducedMotion", .bool(reducedMotion)).with("notifications", .string(notifications)).with("offline", .bool(offline))
    }

    /// Reads every part, so whoever reads `env` whole is told of any change.
    func readAll() { _ = (now, width, height, notifications, colorScheme, reducedMotion, offline) }

    func member(_ key: String) -> JSON? {
        switch key {
        case "now": return .string(now)
        case "width": return .number(width)
        case "height": return .number(height)
        case "orientation": return .string(orientation)
        case "notifications": return .string(notifications)
        case "sizeClass": return .string(sizeClass)
        case "colorScheme": return .string(colorScheme)
        case "reducedMotion": return .bool(reducedMotion)
        case "offline": return .bool(offline)
        default: return base.value[key]
        }
    }
}

/// A form's fields: `form.<name>` (§ 4.3), each its own box.
@Observable final class UIFormModel {
    @ObservationIgnored var boxes: [String: UIBox] = [:]
    @ObservationIgnored var edited: Set<String> = []
    @ObservationIgnored var errors: [String: UIBox] = [:]
    /// what `file` and `photo` fields picked: the bytes go with a multipart `http`
    @ObservationIgnored var files: [String: [(name: String, type: String, data: Data)]] = [:]
    var showErrors = false

    func box(_ n: String) -> UIBox {
        if let b = boxes[n] { return b }
        let b = UIBox(.null)
        boxes[n] = b
        return b
    }
    func error(_ n: String) -> UIBox {
        if let b = errors[n] { return b }
        let b = UIBox(.null)
        errors[n] = b
        return b
    }
    var values: JSON {
        var m = JSONMap()
        for k in boxes.keys.sorted() { m[k] = boxes[k]!.value }
        return .map(m)
    }
}

/// What the screen's expressions read: state, data, status, params, env. Expressions are evaluated
/// on the main actor (while views draw), which is what lets the reads be tracked.
struct ScreenScope: ExprScope {
    unowned let screen: UIScreenModel

    nonisolated func value(of root: String) -> JSON? {
        MainActor.assumeIsolated {
            switch root {
            case "state":
                var m = JSONMap()
                for k in screen.stateBoxes.keys.sorted() { m[k] = screen.stateBoxes[k]!.value }
                return .map(m)
            case "data":
                var m = JSONMap()
                for k in screen.sources.keys.sorted() { m[k] = screen.sources[k]!.value }
                return .map(m)
            case "status":
                var m = JSONMap()
                for k in screen.sources.keys.sorted() { m[k] = screen.sources[k]!.status }
                return .map(m)
            case "params": return screen.params
            default: return nil
            }
        }
    }

    nonisolated func member(_ root: String, _ key: String) -> JSON? {
        MainActor.assumeIsolated {
            switch root {
            case "state": return screen.box(key).value
            case "data": return screen.sources[key]?.value ?? .null
            case "status": return screen.sources[key]?.status ?? .null
            case "env": return screen.env.member(key)
            default: return nil
            }
        }
    }

    nonisolated func didRead(_ what: String) {
        MainActor.assumeIsolated {
            if what == "now" { _ = screen.env.now }
            if what == "env" { screen.env.readAll() }
        }
    }
}

/// One screen document on the screen: its state, its data sources, its actions.
@MainActor @Observable
final class UIScreenModel: UIActionHost {
    enum Phase: Equatable { case loading, ready, failed(String), tooLarge, newer }

    let path: String
    let context: AdaptiveContext
    unowned let navigator: UINavigator
    private(set) var document: UIScreenDocument?
    private(set) var phase: Phase = .loading
    /// the cached copy is what is drawn
    private(set) var offlineSince: String?
    var currentToast: UIToast?
    let env: UIEnvBox
    let params: JSON
    @ObservationIgnored var stateBoxes: [String: UIBox] = [:]
    @ObservationIgnored var sources: [String: UISourceBox] = [:]
    @ObservationIgnored var forms: [String: UIFormModel] = [:]
    @ObservationIgnored private var specs: [String: UISourceSpec] = [:]
    @ObservationIgnored private var cursors: [String: String] = [:]
    @ObservationIgnored private var generations: [String: Int] = [:]
    @ObservationIgnored private var tasks: [Task<Void, Never>] = []
    @ObservationIgnored private var visible = false
    @ObservationIgnored private var started = false
    /// the number of expression warnings logged (the dev outline)
    @ObservationIgnored private(set) var warningCount = 0
    /// scroll requests for the scroll view that holds a block (the `scroll` action)
    var scrollRequest: (id: String, anchor: String, animate: Bool, n: Int)?
    /// the screen is in front: shortcuts fire only then (§ 4.4)
    private(set) var isFront = false
    /// revision 3: the extension's accessory (§ 2.1): its `back` does nothing and its `navigate` pushes on the screen on top
    let isAccessory: Bool
    /// `photo` fields' camera and scanner triggers, by `<form id>.<name>` and by `bind` path (§ 4.12.3)
    @ObservationIgnored var captureTriggers: [String: UICaptureTrigger] = [:]
    @ObservationIgnored private var persistGeneration = 0
    @ObservationIgnored private var persistTask: Task<Void, Never>?
    /// temporary files of this screen's downloads, deleted when it goes
    @ObservationIgnored private var downloadFiles: [URL] = []

    init(path: String, context: AdaptiveContext, navigator: UINavigator, isAccessory: Bool = false) {
        self.path = path
        self.context = context
        self.navigator = navigator
        self.isAccessory = isAccessory
        params = .map(UIPath.params(path))
        let tzID = TimeZone.current.identifier
        let cal = Calendar.current
        let first = cal.firstWeekday == 1 ? 7 : cal.firstWeekday - 1  // Calendar: 1 Sunday; the spec: 7 Sunday
        let formatter = DateFormatter()
        formatter.locale = I18n.locale
        formatter.setLocalizedDateFormatFromTemplate("j")
        let hour12 = formatter.dateFormat.contains("a") ? true : (formatter.dateFormat.contains("H") ? false : nil)
        let base = UIEnv(locale: I18n.current.bcp47, timeZone: UIDate.validZone(tzID) ? tzID : "UTC", now: UIScreenModel.nowString(),
                         firstWeekday: first, hour12: hour12,
                         extra: ["platform": .string("ios"), "app": .map(["id": .string(context.appID), "name": .string(context.appName), "color": .null]),
                                 "person": .map(["sub": .null, "name": .null, "username": .null])])
        env = UIEnvBox(base: base)
    }

    static func nowString() -> String {
        UIDate.formatInstant(Int(Date().timeIntervalSince1970 * 1000)) ?? "1970-01-01T00:00:00Z"
    }

    var scope: ScreenScope { ScreenScope(screen: self) }

    func box(_ k: String) -> UIBox {
        if let b = stateBoxes[k] { return b }
        let b = UIBox(.null)
        stateBoxes[k] = b
        return b
    }

    func form(_ id: String) -> UIFormModel {
        if let f = forms[id] { return f }
        let f = UIFormModel()
        forms[id] = f
        return f
    }

    var reduceMotion: Bool { env.reducedMotion }

    /// The `accent` token on this screen: the document's `accent` when it gives a colour, else the extension's (§ 2).
    func accent(in scope: ExprScope) -> Color {
        guard let a = document?.accent, !a.isNull else { return context.accent }
        guard case .string(let s) = eval(a, scope: scope), s != "clear", UIFill.isColor(s), let c = UIStyle.color(s, accent: context.accent) else { return context.accent }
        return c
    }

    // MARK: expressions

    func eval(_ value: JSON, scope: ExprScope) -> JSON {
        switch value {
        case .string(let s) where s.hasPrefix("="):
            guard let parsed = try? Expr.parse(String(s.dropFirst())) else {
                log("doesn't parse: \(s)")
                return .null
            }
            let r = Expr.evaluate(parsed, scope: scope, env: env.snapshot)
            for w in r.warnings { warn(s, w) }
            return r.value
        case .list(let l): return .list(l.map { eval($0, scope: scope) })
        case .map(let m):
            var o = JSONMap()
            for (k, v) in m.entries { o[k] = eval(v, scope: scope) }
            return .map(o)
        default: return value
        }
    }

    private func warn(_ source: String, _ w: UIWarning) {
        warningCount += 1
        uiLog.debug("\(self.path, privacy: .public): \(source, privacy: .public) → \(w.description, privacy: .public)")
    }

    func log(_ message: String) { uiLog.notice("\(self.path, privacy: .public): \(message, privacy: .public)") }

    // MARK: loading

    func load() async {
        guard !started else { return }
        started = true
        await fetchDocument()
    }

    /// "Try again" after a failure.
    func reload() async {
        stop()
        started = false
        phase = .loading
        await load()
    }

    private func fetchDocument() async {
        let r = await context.transport.send(AdaptiveRequest(method: "GET", path: path))
        if r.status == 401 { context.sessionEnded() }
        if (200..<300).contains(r.status), let doc = try? UIScreenDocument.decode(r.data) {
            env.set(offline: false)
            show(doc, cached: nil)
            return
        }
        if (200..<300).contains(r.status) {
            if let _ = try? JSON.parse(r.data), r.data.count > UIScreenDocument.maxBytes { phase = .tooLarge } else { phase = .failed(t("ios.ui.bad_screen", "This screen isn't one this app can read.")) }
            return
        }
        // not reachable: the last copy, marked as offline (§ 12)
        if r.status == 0 || r.status >= 500, let e = context.cache?.load(path), let doc = try? UIScreenDocument(json: e.document) {
            env.set(offline: true)
            offlineSince = e.updatedAt
            show(doc, cached: e)
            return
        }
        let body = (try? JSON.parse(r.data))?["error"].string
        phase = .failed(body ?? r.message ?? t("ios.ui.cant_reach", "Couldn't reach {app}", ["app": context.appName]))
    }

    private func show(_ doc: UIScreenDocument, cached: UIScreenCache.Entry?) {
        document = doc
        if doc.isNewer { phase = .newer; return }
        phase = .ready
        // state: a string starting "=" is evaluated once, with `params` and `env` (not `data`)
        for (k, v) in doc.state.entries {
            if case .string(let s) = v, s.hasPrefix("=") { stateBoxes[k] = UIBox(eval(v, scope: ScreenScope(screen: self))) } else { stateBoxes[k] = UIBox(v) }
        }
        applyPersisted(doc)
        for spec in doc.sources {
            specs[spec.name] = spec
            let b = UISourceBox()
            if let value = spec.value { b.value = value; b.loading = false }
            if let c = cached?.sources[spec.name] { b.value = c; b.loading = false; b.offline = true; b.updatedAt = cached?.updatedAt }
            sources[spec.name] = b
        }
        startSources(doc, offline: cached != nil)
        startClock()
        observePersist()
        if doc.eventsURL != nil && cached == nil { startEvents(doc) }
    }

    func disappear() { visible = false; isFront = false }
    func appear() {
        visible = true; isFront = true
        // revision 4: a screen of the extension appears, its live document is fetched again (§ 2.2)
        if !isAccessory { context.liveHandler?() }
    }

    // MARK: persisted state (§ 7)

    /// The stored value replaces the key's first value, before the first evaluation of anything that reads it.
    private func applyPersisted(_ doc: UIScreenDocument) {
        guard let store = context.persist else { return }
        for (key, scope) in doc.persist {
            let kept = store.load(UIPersistStore.scopeKey(scope, path: path))
            if let v = kept[key] { stateBoxes[key] = UIBox(v) }
        }
    }

    private func observePersist() {
        guard let doc = document, !doc.persist.isEmpty, context.persist != nil else { return }
        let generation = persistGeneration
        withObservationTracking {
            for k in doc.persist.keys { _ = self.box(k).value }
        } onChange: { [weak self] in
            Task { @MainActor [weak self] in
                guard let self, self.persistGeneration == generation else { return }
                self.writePersistedSoon()
                self.observePersist()
            }
        }
    }

    /// 500 ms after the last change
    private func writePersistedSoon() {
        persistTask?.cancel()
        persistTask = Task { @MainActor [weak self] in
            try? await Task.sleep(for: .milliseconds(500))
            guard !Task.isCancelled, let self else { return }
            self.writePersisted()
        }
    }

    private func writePersisted() {
        guard let doc = document, let store = context.persist else { return }
        var byScope: [String: JSONMap] = [:]
        for (key, scope) in doc.persist { byScope[UIPersistStore.scopeKey(scope, path: path), default: JSONMap()][key] = box(key).value }
        for (scopeKey, values) in byScope where !store.save(scopeKey, values) { log("persist: more than 64 KiB; the write is dropped") }
    }

    private func startClock() {
        tasks.append(Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(60))
                self?.env.set(now: UIScreenModel.nowString())
            }
        })
    }

    private func startEvents(_ doc: UIScreenDocument) {
        guard let url = doc.eventsURL, UIPath.isValid(url) else { return }
        let stream = context.transport.events(path: url)
        tasks.append(Task { [weak self] in
            var pending: Set<String> = []
            var flush: Task<Void, Never>?
            for await name in stream {
                pending.insert(name)
                flush?.cancel()
                flush = Task { [weak self] in
                    try? await Task.sleep(for: .milliseconds(250))
                    guard !Task.isCancelled, let self else { return }
                    let names = pending
                    pending = []
                    let hit = self.specs.values.filter { !Set($0.on).isDisjoint(with: names) }.map(\.name)
                    // revision 4: an event on a screen's stream fetches the live document again (§ 2.2)
                    self.context.liveHandler?()
                    if !hit.isEmpty { await self.refresh(hit) }
                }
            }
        })
    }

    private func startSources(_ doc: UIScreenDocument, offline: Bool) {
        var first: [Task<Void, Never>] = []
        for spec in doc.sources {
            if spec.value != nil { continue }
            first.append(Task { [weak self] in await self?.fetch(spec.name, reset: true) })
            observeURL(spec.name)
            if let secs = spec.interval {
                tasks.append(Task { [weak self] in
                    while !Task.isCancelled {
                        try? await Task.sleep(for: .seconds(secs))
                        if self?.visible == true { await self?.fetch(spec.name, reset: true, quiet: true) }
                    }
                })
            }
        }
        tasks.append(Task { [weak self] in
            for t in first { await t.value }
            guard let self, let doc = self.document else { return }
            await UIActionRunner(host: self).run(doc.onAppear, scope: self.scope)
        })
    }

    /// The source's `url` reads state: when it changes, fetch again 250 ms after the last change.
    private func observeURL(_ name: String) {
        guard let spec = specs[name], let u = spec.url, case .string(let s) = u, s.hasPrefix("=") else { return }
        withObservationTracking {
            _ = self.eval(u, scope: self.scope)
        } onChange: { [weak self] in
            Task { @MainActor [weak self] in
                guard let self else { return }
                self.generations[name, default: 0] += 1
                let g = self.generations[name]!
                try? await Task.sleep(for: .milliseconds(250))
                guard self.generations[name] == g else { self.observeURL(name); return }
                await self.fetch(name, reset: true)
                self.observeURL(name)
            }
        }
    }

    private func sourcePath(_ spec: UISourceSpec) -> String? {
        guard let u = spec.url else { return nil }
        let v = eval(u, scope: scope)
        guard case .string(let p) = v, UIPath.isValid(p) else { return nil }
        return p
    }

    /// Fetches a source (the first page when `reset`); keeps the old value until the new one arrives.
    func fetch(_ name: String, reset: Bool, quiet: Bool = false) async {
        guard let spec = specs[name], let box = sources[name] else { return }
        guard let p = sourcePath(spec) else {
            box.value = .null; box.loading = false; box.more = false
            return
        }
        generations[name, default: 0] += 1
        let g = generations[name]!
        if !quiet { box.loading = true }
        var request = p
        if !reset, let c = cursors[name], let param = spec.pageParam { request = UIPath.adding(p, param: param, value: c) }
        let r = await context.transport.send(AdaptiveRequest(method: "GET", path: request))
        guard generations[name] == g else { return }  // an answer for an older URL is dropped
        box.loading = false
        if r.status == 401 { context.sessionEnded() }
        guard (200..<300).contains(r.status), r.data.count <= 4 * 1024 * 1024, let answer = try? JSON.parse(r.data) else {
            box.error = r.status == 0 ? (r.message ?? t("ios.ui.offline_short", "You're offline.")) : ((try? JSON.parse(r.data))?["error"].string ?? t("ios.ui.source_failed", "Couldn't load this."))
            if r.status == 0 { env.set(offline: true) }
            return
        }
        env.set(offline: false)
        offlineSince = nil
        box.error = nil
        box.offline = false
        if spec.paged {
            let page = UISource.page(spec, answer)
            let existing = reset ? [] : (box.value.list ?? [])
            box.value = .list(existing + page.items)
            cursors[name] = page.next
            box.more = page.next != nil
        } else {
            box.value = UISource.select(spec.select, in: answer)
        }
        box.updatedAt = UIScreenModel.nowString()
        keep()
    }

    /// Keeps the screen and what its sources hold, for offline (§ 12).
    private func keep() {
        guard let doc = document, doc.cache, let cache = context.cache else { return }
        var values: [String: JSON] = [:]
        for (k, b) in sources where specs[k]?.cache ?? true { values[k] = b.value }
        cache.store(.init(path: path, document: doc.raw, sources: values, updatedAt: UIScreenModel.nowString()))
    }

    func refresh(_ names: [String]?) async {
        let list = names ?? Array(specs.keys)
        await withTaskGroup(of: Void.self) { g in
            for n in list where specs[n]?.value == nil { g.addTask { @MainActor in await self.fetch(n, reset: true, quiet: true) } }
        }
    }

    func more(_ source: String) async {
        guard let b = sources[source], b.more, !b.loading, cursors[source] != nil else { return }
        await fetch(source, reset: false, quiet: true)
    }

    /// Coming back to the screen: every source, quietly (§ 6.3).
    func comeBack() { Task { await refresh(nil) } }

    func stop() {
        for t in tasks { t.cancel() }
        tasks = []
        persistGeneration += 1
        if persistTask != nil { persistTask?.cancel(); persistTask = nil; writePersisted() }
        for f in downloadFiles { try? FileManager.default.removeItem(at: f) }
        downloadFiles = []
    }

    // MARK: state

    func setState(_ values: [(String, JSON)], animate: JSON?) {
        let apply = {
            for (path, v) in values {
                let parts = path.split(separator: ".").map(String.init)
                guard let first = parts.first else { continue }
                if parts.count == 1 { self.box(first).value = v } else { self.box(first).value = UIScreenModel.assign(self.box(first).value, Array(parts.dropFirst()), v) }
            }
        }
        if let animation = UIAnimate.animation(animate, reduce: reduceMotion) { withAnimation(animation) { apply() } } else { apply() }
    }

    static func assign(_ into: JSON, _ path: [String], _ v: JSON) -> JSON {
        guard let k = path.first else { return v }
        var m = into.map ?? JSONMap()
        m[k] = assign(m[k] ?? .null, Array(path.dropFirst()), v)
        return .map(m)
    }

    // MARK: actions

    @ObservationIgnored private var busyBlocks: Set<String> = []

    /// Runs a block's actions; a second tap while one runs is ignored (§ 4.5.1).
    func fire(_ actions: [UIScreenAction], scope: ExprScope, locals: [String: JSON] = [:], owner: String? = nil) {
        if actions.isEmpty { return }
        if let o = owner {
            if busyBlocks.contains(o) { return }
            busyBlocks.insert(o)
        }
        Task { @MainActor in
            await UIActionRunner(host: self).run(actions, scope: scope, locals: locals)
            if let o = owner { busyBlocks.remove(o) }
        }
    }

    /// Runs synchronously what can be (the `set` of a drag's `change`, so blocks follow the finger).
    func fireNow(_ actions: [UIScreenAction], scope: ExprScope, locals: [String: JSON]) {
        let layered = LayeredScope(locals, over: scope)
        var rest: [UIScreenAction] = []
        for (i, a) in actions.enumerated() {
            if let c = a["if"], !eval(c, scope: layered).truthy { continue }
            if a.kind == "set" {
                var values: [(String, JSON)] = []
                if let p = a["state"]?.string { values.append((p, eval(a["value"] ?? .null, scope: layered))) }
                if let m = a["values"]?.map { for (k, v) in m.entries { values.append((k, eval(v, scope: layered))) } }
                setState(values, animate: a["animate"])
            } else { rest = Array(actions[i...]); break }
        }
        if !rest.isEmpty { fire(rest, scope: scope, locals: locals) }
    }

    func performHTTP(_ call: UIHTTPCall) async -> UIHTTPResult {
        var req = AdaptiveRequest(method: call.method, path: call.path)
        if let b = call.body, !b.isNull, call.method != "GET" {
            if call.multipart { (req.body, req.contentType) = multipart(b) } else { req.body = b.serializedData() }
        } else if call.method != "GET" {
            req.body = Data("{}".utf8)
        }
        if let tok = call.stepUpToken { req.headers[OwnWingStepUp.header] = tok }
        else if call.stepUp, let tok = try? await context.stepUp(call.reason ?? t("ios.ui.confirm_reason", "Confirm it's you")) { req.headers[OwnWingStepUp.header] = tok }
        let progress = Self.progressReporter(call.progress, model: self)
        var r = await context.transport.send(req, progress: progress)
        // 403 {"stepUp": true}: a step-up, then once more (§ 4.5.1)
        let needs = r.status == 403 && (((try? JSON.parse(r.data))?["stepUp"].bool == true) || r.headers["x-ownwing-step-up-required"] == "1")
        if needs, req.headers[OwnWingStepUp.header] == nil {
            guard let tok = try? await context.stepUp(call.reason ?? t("ios.ui.confirm_reason", "Confirm it's you")) else { return UIHTTPResult(status: 403, body: .null, message: nil) }
            req.headers[OwnWingStepUp.header] = tok
            r = await context.transport.send(req, progress: progress)
        }
        if let path = call.progress { setState([(path, .null)], animate: nil) }
        if r.status == 401 { context.sessionEnded() }
        if r.status == 0 {
            env.set(offline: true)
            return UIHTTPResult(status: 0, message: r.message ?? t("ios.ui.couldnt_reach", "Couldn't reach {app}", ["app": context.appName]))
        }
        let body = (try? JSON.parse(r.data)) ?? .null
        let generic = (200..<300).contains(r.status) ? nil : t("ios.ui.went_wrong", "Something went wrong")
        if (200..<300).contains(r.status), call.method != "GET" { context.mutationHandler?(); context.liveHandler?() }
        return UIHTTPResult(status: r.status, body: body, message: generic)
    }

    /// Sets a state path to 0–1 as bytes go (at most about 30 times a second), from any thread.
    nonisolated static func progressReporter(_ path: String?, model: UIScreenModel) -> (@Sendable (Double) -> Void)? {
        guard let path else { return nil }
        let last = ProgressGate()
        return { [weak model] fraction in
            guard last.pass(fraction) else { return }
            Task { @MainActor in model?.setState([(path, .number(fraction))], animate: nil) }
        }
    }

    // MARK: download (§ 4.5)

    func download(_ call: UIDownloadCall) async -> UIDownloadResult {
        if isOffline { return UIDownloadResult(status: 0, message: t("ios.ui.offline_short", "You're offline.")) }
        var req = AdaptiveRequest(method: call.method, path: call.path)
        if let b = call.body, !b.isNull { req.body = b.serializedData() }
        let reason = call.reason ?? t("ios.ui.confirm_reason", "Confirm it's you")
        if let tok = call.stepUpToken { req.headers[OwnWingStepUp.header] = tok }
        else if call.stepUp {
            guard let tok = try? await context.stepUp(reason) else { return UIDownloadResult(status: 403, message: t("ios.ui.not_unlocked", "Not unlocked")) }
            req.headers[OwnWingStepUp.header] = tok
        }
        let progress = Self.progressReporter(call.progress, model: self)
        var r = await context.transport.download(req, limit: UIDownloadResult.limit, progress: progress ?? { _ in })
        let needs = r.status == 403 && r.headers["x-ownwing-step-up-required"] == "1"
        if needs, req.headers[OwnWingStepUp.header] == nil {
            guard let tok = try? await context.stepUp(reason) else { return UIDownloadResult(status: 403, message: t("ios.ui.not_unlocked", "Not unlocked")) }
            req.headers[OwnWingStepUp.header] = tok
            r = await context.transport.download(req, limit: UIDownloadResult.limit, progress: progress ?? { _ in })
        }
        if let path = call.progress { setState([(path, .null)], animate: nil) }
        if r.status == 401 { context.sessionEnded() }
        if r.status == 0 { return UIDownloadResult(status: 0, message: r.message ?? t("ios.ui.couldnt_reach", "Couldn't reach {app}", ["app": context.appName])) }
        if r.tooLarge { return UIDownloadResult(status: r.status, message: t("ios.ui.download_too_large", "Too large"), tooLarge: true) }
        guard (200..<300).contains(r.status), let file = r.file else {
            let body = r.message.flatMap { try? JSON.parse(Data($0.utf8)) } ?? .null
            return UIDownloadResult(status: r.status, body: body, message: t("ios.ui.went_wrong", "Something went wrong"))
        }
        downloadFiles.append(file)
        let name = UIDownloadResult.name(contentDisposition: r.headers["content-disposition"], filename: call.filename, path: call.path)
        // the name the person sees: move it under its own name, so the share sheet and Files show it
        let folder = file.deletingLastPathComponent().appendingPathComponent("ownwing-dl-" + UUID().uuidString, isDirectory: true)
        var named = file
        if (try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)) != nil {
            let target = folder.appendingPathComponent(name)
            if (try? FileManager.default.moveItem(at: file, to: target)) != nil { named = target; downloadFiles.append(folder) }
        }
        return UIDownloadResult(status: r.status, file: named, fileName: name, contentType: r.headers["content-type"])
    }

    /// Save to Files (`UIDocumentPickerViewController` exporting a copy: streamed, never held in memory) or the share sheet.
    func deliver(_ file: UIDownloadResult, mode: String) async -> Bool {
        guard let url = file.file else { return false }
        #if canImport(UIKit)
        return await withCheckedContinuation { cont in
            if mode == "share" {
                let vc = UIActivityViewController(activityItems: [url], applicationActivities: nil)
                vc.completionWithItemsHandler = { _, completed, _, _ in cont.resume(returning: completed) }
                UIScreenModel.present(vc)
            } else {
                let picker = UIDocumentPickerViewController(forExporting: [url], asCopy: true)
                let delegate = UIExportDelegate { cont.resume(returning: $0) }
                picker.delegate = delegate
                objc_setAssociatedObject(picker, &UIExportDelegate.key, delegate, .OBJC_ASSOCIATION_RETAIN_NONATOMIC)
                UIScreenModel.present(picker)
            }
        }
        #else
        if mode == "share" { Self.share([url]); return true }
        let panel = NSSavePanel()
        panel.nameFieldStringValue = url.lastPathComponent
        guard panel.runModal() == .OK, let target = panel.url else { return false }
        try? FileManager.default.removeItem(at: target)
        return (try? FileManager.default.copyItem(at: url, to: target)) != nil
        #endif
    }

    // MARK: capture (§ 4.5, § 4.12.3)

    func captureTrigger(_ key: String) -> UICaptureTrigger {
        if let t = captureTriggers[key] { return t }
        let t = UICaptureTrigger()
        captureTriggers[key] = t
        return t
    }

    /// Opens the field's camera or scanner at once. A field that isn't on screen yet (an `onAppear` capture) gets a moment to appear.
    func capture(field: String) async -> Bool {
        for _ in 0..<10 {
            if let t = captureTriggers[field], t.mounted { t.fire(); return true }
            try? await Task.sleep(for: .milliseconds(100))
        }
        return false
    }

    /// `multipart/form-data`: a part per key; a key a `file` or `photo` field of the same name filled sends its files.
    private func multipart(_ body: JSON) -> (Data, String) {
        let boundary = "ownwing-" + UUID().uuidString
        var data = Data()
        func add(_ s: String) { data.append(Data(s.utf8)) }
        for (k, v) in (body.map ?? JSONMap()).entries {
            let files = forms.values.compactMap { $0.files[k] }.first
            if let files {
                for f in files {
                    add("--\(boundary)\r\nContent-Disposition: form-data; name=\"\(k)\"; filename=\"\(f.name)\"\r\nContent-Type: \(f.type)\r\n\r\n")
                    data.append(f.data)
                    add("\r\n")
                }
            } else if !v.isNull {
                add("--\(boundary)\r\nContent-Disposition: form-data; name=\"\(k)\"\r\n\r\n\(Expr.str(v))\r\n")
            }
        }
        add("--\(boundary)--\r\n")
        return (data, "multipart/form-data; boundary=\(boundary)")
    }

    func navigate(to path: String, present: String) async {
        switch present {
        case "sheet": navigator.sheet = UIScreenRef(path: path)
        case "fullScreen": navigator.cover = UIScreenRef(path: path)
        case "replace":
            if let i = navigator.stack.lastIndex(where: { navigator.screens[$0.id] === self }) {
                navigator.stack[i] = UIScreenRef(path: path)
            } else if navigator.isModal, !navigator.stack.isEmpty { navigator.stack[navigator.stack.count - 1] = UIScreenRef(path: path) }
        default: navigator.stack.append(UIScreenRef(path: path))
        }
    }

    func replaceScreen(with body: JSON) {
        guard let doc = try? UIScreenDocument(json: body) else { toast("This screen isn't one this app can read.", style: "error"); return }
        stop()
        stateBoxes = [:]; sources = [:]; specs = [:]; forms = [:]; captureTriggers = [:]
        show(doc, cached: nil)
    }

    func back() {
        if isAccessory { return }
        if navigator.isModal {
            if navigator.stack.isEmpty { navigator.parent?.dismissModal() } else { navigator.stack.removeLast() }
        } else if !navigator.stack.isEmpty {
            navigator.stack.removeLast()
        }
    }

    func open(url: URL) {
        if context.openApp(url) { return }
        Platform.open(url)
    }

    func share(text: String?, url: String?, title: String?) {
        var items: [Any] = []
        if let text, !text.isEmpty { items.append(text) }
        if let url, let u = URL(string: url) { items.append(u) }
        guard !items.isEmpty else { return }
        UIScreenModel.share(items)
    }

    func copy(_ text: String, toast message: String?) {
        Pasteboard.copy(text)
        if let m = message { toast(m, style: "info") }
    }

    func haptic(_ style: String) {
        switch style {
        case "success": Haptics.success()
        case "warning": Haptics.warning()
        case "error": Haptics.error()
        case "light": Haptics.impact(.light)
        case "medium": Haptics.impact(.medium)
        case "heavy": Haptics.impact(.heavy)
        default: Haptics.selection()
        }
    }

    /// One toast at a time (a new one replaces the last). `duration`: 2,000–10,000 ms, default 4,000 (6,000 with an action),
    /// doubled while VoiceOver is on, so the button stays in reach (§ 4.5).
    func toast(_ message: String, style: String, action: UIToastAction?, duration: Double?) {
        var ms = min(10_000, max(2_000, duration ?? (action == nil ? 4_000 : 6_000)))
        if Self.voiceOverRunning { ms *= 2 }
        withAnimation(.spring(duration: 0.35)) { currentToast = UIToast(message: message, style: style, action: action, duration: ms) }
        let id = currentToast?.id
        if Self.voiceOverRunning { Self.announce(message) }
        Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(ms))
            if self.currentToast?.id == id { withAnimation { self.currentToast = nil } }
        }
    }

    /// The toast's button: runs its action in the context of the screen that showed it, and closes the toast.
    func runToastAction(_ toast: UIToast) {
        guard let action = toast.action else { return }
        withAnimation { if currentToast?.id == toast.id { currentToast = nil } }
        fire(action.actions, scope: action.scope)
    }

    func toast(_ message: String, style: String) { toast(message, style: style, action: nil, duration: nil) }

    func scroll(to id: String, anchor: String, animate: Bool) {
        scrollRequest = (id, anchor, animate, (scrollRequest?.n ?? 0) + 1)
    }

    var pendingConfirmation: UIConfirmation?

    func confirm(title: String, message: String?, confirm: String?, cancel: String?, role: String?) async -> Bool {
        await withCheckedContinuation { cont in
            pendingConfirmation = UIConfirmation(title: title, message: message, confirm: confirm ?? t("ios.ui.ok", "OK"), cancel: cancel ?? t("ios.ui.cancel", "Cancel"), destructive: role == "destructive") { ok in
                cont.resume(returning: ok)
            }
        }
    }

    func stepUp(reason: String?) async throws -> String {
        try await context.stepUp(reason ?? t("ios.ui.confirm_reason", "Confirm it's you"))
    }

    var isOffline: Bool { env.offline }

    /// Revision 4 (§ 4.5): asks once; an answer already given comes back at once. `env.notifications` follows on every screen.
    func allowNotifications() async -> Bool {
        let granted = await UINotifications.shared.request()
        env.set(notifications: UINotifications.shared.status)
        return granted
    }

    static var voiceOverRunning: Bool {
        #if canImport(UIKit)
        UIKit.UIAccessibility.isVoiceOverRunning
        #else
        NSWorkspace.shared.isVoiceOverEnabled
        #endif
    }

    static func announce(_ message: String) {
        #if canImport(UIKit)
        UIKit.UIAccessibility.post(notification: .announcement, argument: message)
        #else
        NSAccessibility.post(element: NSApp as Any, notification: .announcementRequested, userInfo: [.announcement: message])
        #endif
    }

    #if canImport(UIKit)
    @MainActor static func present(_ vc: UIViewController) {
        guard let scene = UIApplication.shared.connectedScenes.compactMap({ $0 as? UIWindowScene }).first, var top = scene.keyWindow?.rootViewController else { return }
        while let p = top.presentedViewController { top = p }
        top.present(vc, animated: true)
    }
    #endif

    /// The system's share sheet: UIKit's activity controller, the Mac's sharing picker under the window's top edge.
    @MainActor static func share(_ items: [Any]) {
        #if canImport(UIKit)
        present(UIActivityViewController(activityItems: items, applicationActivities: nil))
        #else
        guard let view = NSApp.keyWindow?.contentView else { return }
        let anchor = NSRect(x: view.bounds.midX, y: view.bounds.maxY - 1, width: 1, height: 1)
        NSSharingServicePicker(items: items).show(relativeTo: anchor, of: view, preferredEdge: .minY)
        #endif
    }
}

/// The question a `confirm` asks.
struct UIConfirmation: Identifiable {
    let id = UUID()
    let title: String
    let message: String?
    let confirm: String
    let cancel: String
    let destructive: Bool
    let answer: (Bool) -> Void
}

extension UINavigator {
    func dismissModal() {
        sheet = nil
        cover = nil
    }
}

/// `animate` (§ 3): `{type: spring | ease | linear | none, duration, bounce}`.
enum UIAnimate {
    static func animation(_ j: JSON?, reduce: Bool) -> Animation? {
        guard let j, !reduce, case .map(let m) = j else { return nil }
        let ms = max(0, min(2000, m["duration"]?.number ?? 300))
        switch m["type"]?.string ?? "ease" {
        case "spring": return .spring(duration: ms / 1000, bounce: max(0, min(1, m["bounce"]?.number ?? 0)))
        case "linear": return .linear(duration: ms / 1000)
        case "none": return nil
        default: return .easeInOut(duration: ms / 1000)
        }
    }
}


/// Lets progress through about 30 times a second (and always the last).
final class ProgressGate: @unchecked Sendable {
    private let lock = NSLock()
    private var at = Date.distantPast
    func pass(_ fraction: Double) -> Bool {
        lock.lock(); defer { lock.unlock() }
        let now = Date()
        if fraction >= 1 || now.timeIntervalSince(at) >= 1.0 / 30 { at = now; return true }
        return false
    }
}

#if canImport(UIKit)
/// Tells a `download`'s `save` whether the person kept the file.
final class UIExportDelegate: NSObject, UIDocumentPickerDelegate {
    nonisolated(unsafe) static var key = 0
    let done: (Bool) -> Void
    private var finished = false
    init(_ done: @escaping (Bool) -> Void) { self.done = done }
    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) { finish(true) }
    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) { finish(false) }
    private func finish(_ ok: Bool) { if !finished { finished = true; done(ok) } }
}
#endif

/// What a `photo` field listens to: the `capture` action (§ 4.5) bumps `count`; the field opens when it sees it.
@MainActor @Observable
final class UICaptureTrigger {
    private(set) var count = 0
    /// the field is on screen
    @ObservationIgnored var mounted = false
    func fire() { count += 1 }
}
