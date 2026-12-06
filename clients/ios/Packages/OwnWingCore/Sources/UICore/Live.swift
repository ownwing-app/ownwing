import Foundation

/// The live document (packages/contracts/ui/README.md § 2.2, revision 4): what an extension's manifest `ui.live` path
/// answers, the activity the phone shows outside the app (a Live Activity, the Dynamic Island) and the alerts it
/// schedules as local notifications. Plain data, never expressions. Decoded leniently, as every document is: a part
/// that is wrong is dropped (an unknown icon is `timer`, a control with a bad path is left out, a title past 80
/// characters is cut), and only a document that isn't one at all fails (then what is shown stays, § 2.2).
public struct UILiveDocument: Equatable, Sendable {
    public static let maxControls = 3
    public static let maxAlerts = 16
    /// the activity's JSON, the Live Activity's budget (§ 2.2 Limits)
    public static let maxActivityBytes = 4096

    public var version: Int
    /// nil: nothing runs (the platform ends what it shows)
    public var activity: UILiveActivity?
    public var alerts: [UILiveAlert]
    /// epoch ms: fetch it again then
    public var refreshAt: Double?

    /// A document with a greater `version` than this app knows is ignored like a failed fetch (§ 13).
    public var isNewer: Bool { version > UIScreenDocument.version }

    public enum Failure: Error, Equatable { case notADocument, activityTooLarge }

    public init(version: Int = 1, activity: UILiveActivity? = nil, alerts: [UILiveAlert] = [], refreshAt: Double? = nil) {
        self.version = version; self.activity = activity; self.alerts = alerts; self.refreshAt = refreshAt
    }

    public init(json: JSON) throws {
        guard case .map(let m) = json else { throw Failure.notADocument }
        version = m["version"]?.int ?? 1
        switch m["activity"] {
        case nil, .null?: activity = nil
        case .map(let a)?:
            if JSON.map(a).serializedData().count > Self.maxActivityBytes { throw Failure.activityTooLarge }
            // an activity with no id or title is no activity the platform can show: the document isn't one
            guard let act = UILiveActivity(a) else { throw Failure.notADocument }
            activity = act
        default: throw Failure.notADocument
        }
        var seen = Set<String>()
        var alerts: [UILiveAlert] = []
        for j in (m["alerts"]?.list ?? []).prefix(Self.maxAlerts) {
            guard let a = UILiveAlert(j), !seen.contains(a.id) else { continue }
            seen.insert(a.id)
            alerts.append(a)
        }
        self.alerts = alerts
        refreshAt = m["refreshAt"]?.number.flatMap { $0.isFinite ? $0 : nil }
    }

    public static func decode(_ data: Data) throws -> UILiveDocument {
        guard let json = try? JSON.parse(data) else { throw Failure.notADocument }
        return try UILiveDocument(json: json)
    }
}

/// Text cut to `max` characters (grapheme clusters), as a validator would refuse longer.
func uiCut(_ s: String, _ max: Int) -> String { s.count > max ? String(s.prefix(max)) : s }

/// A name of § 3: `^[a-z][A-Za-z0-9_]{0,63}$` (`dash` also allows `-`).
func uiIsName(_ s: String, dash: Bool = false) -> Bool {
    guard let f = s.unicodeScalars.first, ("a"..."z").contains(f), s.unicodeScalars.count <= 64 else { return false }
    return s.unicodeScalars.dropFirst().allSatisfy { c in
        ("a"..."z").contains(c) || ("A"..."Z").contains(c) || ("0"..."9").contains(c) || c == "_" || (dash && c == "-")
    }
}

/// What runs now (§ 2.2 `activity`).
public struct UILiveActivity: Equatable, Sendable, Codable, Hashable {
    public var id: String
    public var title: String
    public var subtitle: String?
    /// an icon name of § 3 (`timer` when absent or unknown)
    public var icon: String
    /// `#RRGGBB`; nil: the extension's colour
    public var color: String?
    public var timer: UILiveTimer?
    public var actions: [UILiveControl]
    /// the screen a tap on it opens; nil: the manifest's `ui.entry`
    public var open: String?
    public var sound: UILiveSound?
    /// 0–1
    public var volume: Double

    public init(id: String, title: String, subtitle: String? = nil, icon: String = "timer", color: String? = nil, timer: UILiveTimer? = nil, actions: [UILiveControl] = [], open: String? = nil, sound: UILiveSound? = nil, volume: Double = 0.5) {
        self.id = id; self.title = title; self.subtitle = subtitle; self.icon = icon; self.color = color; self.timer = timer; self.actions = actions; self.open = open; self.sound = sound; self.volume = volume
    }

    init?(_ m: JSONMap) {
        guard let id = m["id"]?.string, uiIsName(id, dash: true), let title = m["title"]?.string, !title.isEmpty else { return nil }
        self.id = id
        self.title = uiCut(title, 80)
        subtitle = m["subtitle"]?.string.map { uiCut($0, 120) }.flatMap { $0.isEmpty ? nil : $0 }
        let icon = m["icon"]?.string ?? "timer"
        self.icon = UIIcons.symbols[icon] != nil ? icon : "timer"
        color = m["color"]?.string.flatMap { s in UILiveActivity.isHex6(s) ? s : nil }
        timer = m["timer"].flatMap(UILiveTimer.init)
        var seen = Set<String>()
        var controls: [UILiveControl] = []
        for j in m["actions"]?.list ?? [] {
            guard controls.count < UILiveDocument.maxControls else { break }
            guard let c = UILiveControl(j), !seen.contains(c.id) else { continue }
            seen.insert(c.id)
            controls.append(c)
        }
        actions = controls
        open = m["open"]?.string.flatMap { UIPath.isValid($0) && $0.count <= 2000 ? $0 : nil }
        sound = m["sound"]?.string.flatMap(UILiveSound.init(rawValue:))
        if let v = m["volume"]?.number, v.isFinite { volume = min(1, max(0, v)) } else { volume = 0.5 }
    }

    static func isHex6(_ s: String) -> Bool {
        s.count == 7 && s.hasPrefix("#") && s.dropFirst().allSatisfy { $0.isHexDigit }
    }

    /// The tint as `0xRRGGBB`, or nil.
    public static func rgb(_ hex: String?) -> UInt32? {
        guard let hex, isHex6(hex) else { return nil }
        return UInt32(hex.dropFirst(), radix: 16)
    }
}

/// `{since | until, running, base, total}` with instants in epoch milliseconds (§ 2.2), the `timer` block's arithmetic.
public struct UILiveTimer: Equatable, Sendable, Codable, Hashable {
    public var countdown: Bool
    /// `since` or `until`, epoch ms
    public var at: Double
    public var running: Bool
    public var base: Double
    /// what a full round is (ms); nil or not positive: no progress is drawn
    public var total: Double?

    public init(countdown: Bool, at: Double, running: Bool = true, base: Double = 0, total: Double? = nil) {
        self.countdown = countdown; self.at = at; self.running = running; self.base = base; self.total = total
    }

    init?(_ j: JSON) {
        guard case .map(let m) = j else { return nil }
        let since = m["since"]?.number, until = m["until"]?.number
        // exactly one of the two, a finite number (§ 2.2: epoch milliseconds only)
        switch (since, until) {
        case (let s?, nil) where s.isFinite: countdown = false; at = s
        case (nil, let u?) where u.isFinite: countdown = true; at = u
        default: return nil
        }
        running = m["running"]?.bool ?? true
        base = m["base"]?.number.flatMap { $0.isFinite ? max(0, $0) : nil } ?? 0
        total = m["total"]?.number.flatMap { $0.isFinite && $0 > 0 ? $0 : nil }
    }

    public var spec: UITimerSpec { UITimerSpec(countdown: countdown, at: at, running: running, base: base) }

    /// How far along the round is, 0–1, at `now` (a progress bar fills as time passes): nil without a `total`.
    public func progress(now: Double) -> Double? {
        total.map { UITimerRing.fraction(spec, now: now, total: $0, show: .elapsed) }
    }

    /// The interval a system counter (`Text(timerInterval:)`, `ProgressView(timerInterval:)`) counts over while
    /// running: a countdown from now to `until` (ending at 0), a count up from `since - base`. nil when paused or
    /// a countdown has ended.
    public func interval(now: Double) -> (start: Double, end: Double)? {
        guard running else { return nil }
        if countdown {
            guard at > now else { return nil }
            let start = total.map { at - $0 } ?? now
            return (min(start, now), at)
        }
        let start = at - base
        return (start, max(start, total.map { start + $0 } ?? start + 24 * 3_600_000))
    }

    /// When the counter stops changing: the end of a countdown (the Live Activity's stale date), nil otherwise.
    public var end: Double? { countdown && running ? at : nil }
}

/// A control (§ 2.2 `activity.actions`): the platform calls `path` on the extension as the person.
public struct UILiveControl: Equatable, Sendable, Codable, Hashable {
    public var id: String
    public var label: String
    public var icon: String?
    public var path: String
    /// `POST` (default), `PUT`, `PATCH` or `DELETE`
    public var method: String
    /// the JSON body, serialized; nil: none
    public var body: String?

    public static let methods: Set<String> = ["POST", "PUT", "PATCH", "DELETE"]

    public init(id: String, label: String, icon: String? = nil, path: String, method: String = "POST", body: String? = nil) {
        self.id = id; self.label = label; self.icon = icon; self.path = path; self.method = method; self.body = body
    }

    init?(_ j: JSON) {
        guard case .map(let m) = j, let id = m["id"]?.string, uiIsName(id), let label = m["label"]?.string, !label.isEmpty,
              let path = m["path"]?.string, UIPath.isValid(path), path.count <= 2000 else { return nil }
        let method = (m["method"]?.string ?? "POST").uppercased()
        guard Self.methods.contains(method) else { return nil }
        self.id = id
        self.label = uiCut(label, 80)
        icon = m["icon"]?.string.flatMap { UIIcons.symbols[$0] != nil ? $0 : nil }
        self.path = path
        self.method = method
        body = m["body"].flatMap { $0.isNull ? nil : $0.serialized() }
    }
}

/// A local notification at `at` (§ 2.2 `alerts`).
public struct UILiveAlert: Equatable, Sendable {
    public var id: String
    public var at: Double
    public var title: String
    public var body: String?
    public var sound: Bool
    /// the notification carries the activity's controls
    public var actions: Bool

    public init(id: String, at: Double, title: String, body: String? = nil, sound: Bool = true, actions: Bool = false) {
        self.id = id; self.at = at; self.title = title; self.body = body; self.sound = sound; self.actions = actions
    }

    init?(_ j: JSON) {
        guard case .map(let m) = j, let id = m["id"]?.string, Self.isID(id), let at = m["at"]?.number, at.isFinite,
              let title = m["title"]?.string, !title.isEmpty else { return nil }
        self.id = id
        self.at = at
        self.title = uiCut(title, 80)
        body = m["body"]?.string.map { uiCut($0, 240) }.flatMap { $0.isEmpty ? nil : $0 }
        sound = m["sound"]?.bool ?? true
        actions = m["actions"]?.bool ?? false
    }

    /// `^[A-Za-z0-9_.:-]{1,64}$`
    static func isID(_ s: String) -> Bool {
        !s.isEmpty && s.unicodeScalars.count <= 64 && s.unicodeScalars.allSatisfy { c in
            ("a"..."z").contains(c) || ("A"..."Z").contains(c) || ("0"..."9").contains(c) || "_.:-".unicodeScalars.contains(c)
        }
    }
}

/// A focus sound the platform makes itself (§ 2.2 `activity.sound`).
public enum UILiveSound: String, Sendable, Codable, Hashable, CaseIterable {
    case white, pink, brown, tick
}

// MARK: alerts as notifications

/// Which notification requests stand for a live document's alerts (§ 2.2): each fetch replaces every alert of the
/// extension scheduled before, so the plan names what to remove (every pending request of the extension) and what
/// to add (the alerts still ahead). Identifiers are `live.<extension id>.<alert id>`; an alert with `actions` carries
/// the category `live.<extension id>`, whose actions are the activity's controls.
public struct UILiveAlertPlan: Equatable, Sendable {
    public struct Request: Equatable, Sendable {
        public var identifier: String
        /// epoch ms
        public var at: Double
        public var title: String
        public var body: String?
        public var sound: Bool
        /// the category carrying the controls; nil: a plain notification
        public var category: String?
    }

    /// pending identifiers to remove
    public var remove: [String]
    public var add: [Request]
    /// the extension's category and its actions (the controls), when any alert carries them
    public var category: (id: String, controls: [UILiveControl])?

    public static func == (a: UILiveAlertPlan, b: UILiveAlertPlan) -> Bool {
        a.remove == b.remove && a.add == b.add && a.category?.id == b.category?.id && a.category?.controls == b.category?.controls
    }

    public static func prefix(_ ext: String) -> String { "live.\(ext)." }
    public static func categoryID(_ ext: String) -> String { "live.\(ext)" }

    /// The extension a notification identifier or category belongs to, among `known` ids.
    public static func extensionID(ofCategory category: String, known: [String]) -> String? {
        known.first { categoryID($0) == category }
    }

    /// `pending`: the identifiers of every notification request scheduled now (any extension's).
    public init(document: UILiveDocument, ext: String, now: Double, pending: [String]) {
        let pre = Self.prefix(ext)
        remove = pending.filter { $0.hasPrefix(pre) }
        let controls = document.activity?.actions ?? []
        let cat = Self.categoryID(ext)
        add = document.alerts.filter { $0.at > now }.map { a in
            Request(identifier: pre + a.id, at: a.at, title: a.title, body: a.body, sound: a.sound, category: a.actions && !controls.isEmpty ? cat : nil)
        }
        category = add.contains { $0.category != nil } ? (cat, controls) : nil
    }
}

// MARK: the timer's ring (§ 4.7, revision 4)

/// The arc of a `timer` with a `ring`: the shown value over `total`, so it moves with the digits.
public enum UITimerRing {
    public enum Show: String, Sendable { case remaining, elapsed }

    /// The share of the ring that is drawn, 0–1 (`ringFraction` in the SDK's `ui/timer`, `timers.ring` in vectors.json):
    /// the value the digits show (to the second, format `auto`) over `total`, clamped; a countdown's value is what is
    /// left and a count up's what has passed, so the other reading is `1 -` it. A `total` that isn't positive gives 0
    /// (the track alone).
    public static func fraction(_ spec: UITimerSpec, now: Double, total: Double?, show: Show = .remaining) -> Double {
        guard let total, total.isFinite, total > 0 else { return 0 }
        let f = min(1, max(0, spec.shownMillis(now: now, format: "auto") / total))
        return spec.countdown == (show == .remaining) ? f : 1 - f
    }

    /// The block's side when it has a ring: its `width` or `height` when given, else the smaller of the space offered and 280 points.
    public static func side(width: Double?, height: Double?, offered: Double?) -> Double {
        if let w = width, w.isFinite, w > 0 { return w }
        if let h = height, h.isFinite, h > 0 { return h }
        if let o = offered, o.isFinite, o > 0 { return min(o, 280) }
        return 280
    }

    /// The stroke: 8 points by default, 1–40.
    public static func strokeWidth(_ v: Double?) -> Double {
        guard let v, v.isFinite else { return 8 }
        return min(40, max(1, v))
    }
}

// MARK: ambient screens (§ 2.3, revision 4)

/// An ambient screen's manners, after its expressions are evaluated.
public struct UIAmbient: Equatable, Sendable {
    public var keepAwake: Bool
    /// seconds without a touch before the body dims; nil: never
    public var dim: Double?
    public var shift: Bool

    /// the opacity a dimmed body fades to
    public static let dimmedOpacity = 0.35
    /// how long the Close button stays after a touch, seconds
    public static let closeSeconds = 3.0

    public init(keepAwake: Bool = true, dim: Double? = nil, shift: Bool = true) {
        self.keepAwake = keepAwake; self.dim = dim; self.shift = shift
    }

    /// `dim` in seconds: 0 (or absent, or not a number) never; else held to 10–3600.
    public static func dimSeconds(_ v: Double?) -> Double? {
        guard let v, v.isFinite, v > 0 else { return nil }
        return min(3600, max(10, v))
    }

    /// The burn-in shift's fixed eight steps, in points from the centre (at most 6), one a minute: a slow walk
    /// around the centre that never comes back on itself within the cycle.
    public static let shiftCycle: [(x: Double, y: Double)] = [(0, 0), (4, -4), (6, 0), (4, 4), (0, 6), (-4, 4), (-6, 0), (-4, -4)]

    /// The offset at `now` (epoch ms): the step is the wall clock's minute modulo 8, so every ambient screen agrees.
    public static func shift(at now: Double) -> (x: Double, y: Double) {
        let minute = Int((now / 60_000).rounded(.down))
        let i = ((minute % 8) + 8) % 8
        return shiftCycle[i]
    }

    /// The next minute boundary after `now`, when the shift moves.
    public static func nextShift(after now: Double) -> Double { ((now / 60_000).rounded(.down) + 1) * 60_000 }
}
