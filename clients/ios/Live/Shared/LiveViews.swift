// Compiled into both the app (its `live/preview` dev route draws them) and the OwnWingLive widget extension.
// The Live Activity's faces (packages/contracts/ui/README.md § 2.2): the Lock Screen and the Dynamic Island. The
// extension's paint under its glyph and its controls, its text colour on the counter; the system's own ground and
// text for the rest, so light and dark follow the system. Every text is the extension's, as sent.
import SwiftUI
import AppIntents
import UICore
import OwnWingCore

/// What a face draws, from the attributes and the content state.
public struct OwnWingLiveModel {
    public let ext: String
    public let state: OwnWingLiveAttributes.ContentState

    public init(ext: String, state: OwnWingLiveAttributes.ContentState) { self.ext = ext; self.state = state }

    var activity: UILiveActivity { state.activity }
    var room: RoomColors { UILiveActivity.rgb(state.tint).map { RoomColors(UInt32($0)) } ?? .ownwing }
    /// Its colour as text and as the bar, readable by day and by night (the Dynamic Island is always night).
    var tint: Color { Self.color(room.text) }
    var paint: Color { Self.color(room.paint) }
    var on: Color { Self.color(room.on) }
    var soft: Color { Self.color(room.soft) }

    private static func color(_ p: RoomColors.Pair) -> Color {
        Color(uiColor: UIColor { t in
            let c = t.userInterfaceStyle == .dark ? p.dark : p.light
            return UIColor(red: CGFloat((c >> 16) & 0xFF) / 255, green: CGFloat((c >> 8) & 0xFF) / 255, blue: CGFloat(c & 0xFF) / 255, alpha: 1)
        })
    }
    var symbol: String { UIIcons.symbol(activity.icon) }
    var paused: Bool { activity.timer.map { !$0.running } ?? false }

    /// The counter's interval while it counts (a countdown to `until`, a count up from `since - base`), else nil.
    func counting(now: Date) -> ClosedRange<Date>? {
        guard let t = activity.timer, t.running else { return nil }
        let ms = now.timeIntervalSince1970 * 1000
        if t.countdown {
            guard t.at > ms else { return nil }
            return Date(timeIntervalSince1970: min(ms, t.at - (t.total ?? 0)) / 1000)...Date(timeIntervalSince1970: t.at / 1000)
        }
        let start = Date(timeIntervalSince1970: (t.at - t.base) / 1000)
        return start...start.addingTimeInterval(24 * 3600)
    }

    /// The progress bar's interval while it moves (from `total`), else nil.
    func progressing(now: Date) -> ClosedRange<Date>? {
        guard let t = activity.timer, t.running, let total = t.total else { return nil }
        let ms = now.timeIntervalSince1970 * 1000
        let start = t.countdown ? t.at - total : t.at - t.base
        let end = start + total
        guard end > ms else { return nil }
        return Date(timeIntervalSince1970: start / 1000)...Date(timeIntervalSince1970: end / 1000)
    }

    /// The value shown when it doesn't count: the `timer` block's text (`auto`), e.g. "12:34".
    func still(now: Date) -> String? {
        guard let t = activity.timer else { return nil }
        return t.spec.text(now: now.timeIntervalSince1970 * 1000, format: "auto", locale: state.locale)
    }

    /// How far along, 0–1, when it doesn't move.
    func fraction(now: Date) -> Double? { activity.timer?.progress(now: now.timeIntervalSince1970 * 1000) }

    func intent(_ c: UILiveControl) -> OwnWingLiveControlIntent {
        OwnWingLiveControlIntent(ext: ext, control: c.id, path: c.path, method: c.method, body: c.body)
    }
}

/// The glyph on the extension's paint.
public struct OwnWingLiveIcon: View {
    let model: OwnWingLiveModel
    var size: CGFloat = 44
    public var body: some View {
        Image(systemName: model.symbol)
            .font(.system(size: size * 0.45, weight: .semibold))
            .foregroundStyle(model.on)
            .frame(width: size, height: size)
            .background(model.paint, in: RoundedRectangle(cornerRadius: size * 0.3))
            .accessibilityHidden(true)
    }
}

/// The counter: counting while it runs, else the value it holds.
public struct OwnWingLiveCounter: View {
    let model: OwnWingLiveModel
    var size: CGFloat = 34
    var width: CGFloat? = nil

    public var body: some View {
        let now = Date()
        Group {
            if let range = model.counting(now: now) {
                Text(timerInterval: range, countsDown: model.activity.timer?.countdown ?? true, showsHours: true)
            } else {
                Text(verbatim: model.still(now: now) ?? "")
            }
        }
        .font(.system(size: size, weight: .heavy).monospacedDigit())
        .multilineTextAlignment(.trailing)
        .lineLimit(1)
        .minimumScaleFactor(0.6)
        .frame(maxWidth: width ?? size * 3.6, alignment: .trailing)
    }
}

/// How far along the round is, from `total`.
public struct OwnWingLiveProgress: View {
    let model: OwnWingLiveModel
    public var body: some View {
        let now = Date()
        Group {
            if let range = model.progressing(now: now) {
                ProgressView(timerInterval: range, countsDown: false) { EmptyView() } currentValueLabel: { EmptyView() }
            } else if let f = model.fraction(now: now) {
                ProgressView(value: f)
            }
        }
        .progressViewStyle(.linear)
        .tint(model.tint)
        .accessibilityHidden(true)
    }
}

/// The controls, each its own button running its intent in the app's process.
public struct OwnWingLiveButtons: View {
    let model: OwnWingLiveModel
    var compact = false
    public var body: some View {
        HStack(spacing: 8) {
            ForEach(model.activity.actions, id: \.id) { c in
                Button(intent: model.intent(c)) {
                    HStack(spacing: 6) {
                        if let icon = c.icon { Image(systemName: UIIcons.symbol(icon)).font(.system(size: compact ? 13 : 14, weight: .semibold)) }
                        Text(verbatim: c.label).font(.system(size: compact ? 14 : 15, weight: .semibold)).lineLimit(1)
                    }
                    .foregroundStyle(model.tint)
                    .frame(maxWidth: .infinity, minHeight: compact ? 34 : 38)
                    .background(model.soft, in: Capsule())
                    .contentShape(Capsule())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(Text(verbatim: c.label))
            }
        }
    }
}

/// The title and the line under it.
struct OwnWingLiveTitles: View {
    let model: OwnWingLiveModel
    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(verbatim: model.activity.title).font(.headline).lineLimit(1)
            if let s = model.activity.subtitle { Text(verbatim: s).font(.subheadline).foregroundStyle(.secondary).lineLimit(1) }
        }
    }
}

/// The Lock Screen (and the banner on a phone without a Dynamic Island).
public struct OwnWingLiveLockScreen: View {
    public let model: OwnWingLiveModel
    public init(model: OwnWingLiveModel) { self.model = model }

    public var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .center, spacing: 12) {
                OwnWingLiveIcon(model: model)
                OwnWingLiveTitles(model: model)
                Spacer(minLength: 8)
                if model.activity.timer != nil {
                    VStack(alignment: .trailing, spacing: 0) {
                        OwnWingLiveCounter(model: model)
                            .foregroundStyle(model.paused ? Color.secondary : Color.primary)
                        if model.paused {
                            Text(verbatim: model.state.paused).font(.caption.weight(.semibold)).foregroundStyle(.secondary)
                        }
                    }
                }
            }
            OwnWingLiveProgress(model: model)
            if !model.activity.actions.isEmpty { OwnWingLiveButtons(model: model) }
        }
        .padding(16)
        .accessibilityElement(children: .contain)
    }
}

/// The Dynamic Island's parts.
public enum OwnWingLiveIsland {
    /// compact leading: the glyph in the tint
    public struct CompactLeading: View {
        let model: OwnWingLiveModel
        public init(model: OwnWingLiveModel) { self.model = model }
        public var body: some View {
            Image(systemName: model.symbol).font(.system(size: 15, weight: .semibold)).foregroundStyle(model.tint).padding(.leading, 2)
        }
    }

    /// compact trailing: the counter, fixed width
    public struct CompactTrailing: View {
        let model: OwnWingLiveModel
        public init(model: OwnWingLiveModel) { self.model = model }
        public var body: some View {
            if model.activity.timer != nil {
                OwnWingLiveCounter(model: model, size: 15, width: 52)
                    .foregroundStyle(model.paused ? Color.secondary : model.tint)
            } else {
                OwnWingLiveIcon(model: model, size: 22)
            }
        }
    }

    /// minimal: a small ring of the round around the glyph, or the glyph
    public struct Minimal: View {
        let model: OwnWingLiveModel
        public init(model: OwnWingLiveModel) { self.model = model }
        public var body: some View {
            let now = Date()
            if let range = model.progressing(now: now) {
                ProgressView(timerInterval: range, countsDown: true) { EmptyView() } currentValueLabel: {
                    Image(systemName: model.symbol).font(.system(size: 10, weight: .bold)).foregroundStyle(model.tint)
                }
                .progressViewStyle(.circular)
                .tint(model.tint)
            } else {
                Image(systemName: model.symbol).font(.system(size: 14, weight: .semibold)).foregroundStyle(model.tint)
            }
        }
    }

    /// expanded: leading the glyph, trailing the big counter, bottom the titles, progress and controls
    public struct ExpandedLeading: View {
        let model: OwnWingLiveModel
        public init(model: OwnWingLiveModel) { self.model = model }
        public var body: some View { OwnWingLiveIcon(model: model, size: 40).padding(.leading, 4).padding(.top, 4) }
    }

    public struct ExpandedTrailing: View {
        let model: OwnWingLiveModel
        public init(model: OwnWingLiveModel) { self.model = model }
        public var body: some View {
            if model.activity.timer != nil {
                VStack(alignment: .trailing, spacing: 0) {
                    OwnWingLiveCounter(model: model, size: 30, width: 120)
                        .foregroundStyle(model.paused ? Color.secondary : model.tint)
                    if model.paused { Text(verbatim: model.state.paused).font(.caption2.weight(.semibold)).foregroundStyle(.secondary) }
                }
                .padding(.trailing, 4).padding(.top, 4)
            }
        }
    }

    public struct ExpandedBottom: View {
        let model: OwnWingLiveModel
        public init(model: OwnWingLiveModel) { self.model = model }
        public var body: some View {
            VStack(alignment: .leading, spacing: 10) {
                OwnWingLiveTitles(model: model)
                OwnWingLiveProgress(model: model)
                if !model.activity.actions.isEmpty { OwnWingLiveButtons(model: model, compact: true) }
            }
            .padding(.horizontal, 4)
        }
    }
}
