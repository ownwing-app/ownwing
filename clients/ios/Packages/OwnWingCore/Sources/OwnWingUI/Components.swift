import SwiftUI
import OwnWingCore

/// A card on the sheet.
public struct Card<Content: View>: View {
    let padding: CGFloat
    let content: Content
    public init(padding: CGFloat = Metrics.cardPadding, @ViewBuilder content: () -> Content) {
        self.padding = padding
        self.content = content()
    }
    public var body: some View {
        content
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(padding)
            .background(Palette.card, in: RoundedRectangle(cornerRadius: Metrics.cardRadius))
    }
}

/// The one card a page paints in its app's colour.
public struct PaintCard<Content: View>: View {
    @Environment(\.room) private var room
    let content: Content
    public init(@ViewBuilder content: () -> Content) { self.content = content() }
    public var body: some View {
        content
            .foregroundStyle(room.on)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(Metrics.cardPadding)
            .background(room.paint, in: RoundedRectangle(cornerRadius: Metrics.cardRadius))
    }
}

/// A figure: its icon and label, the number big, and what it means under it.
public struct StatTile: View {
    let symbol: String
    let label: String
    let value: String
    let delta: Delta?
    let note: String?

    public struct Delta {
        public let text: String
        public let good: Bool
        public init(_ text: String, good: Bool) { self.text = text; self.good = good }
    }

    public init(symbol: String, label: String, value: String, delta: Delta? = nil, note: String? = nil) {
        self.symbol = symbol; self.label = label; self.value = value; self.delta = delta; self.note = note
    }

    public var body: some View {
        Card {
            VStack(alignment: .leading, spacing: 10) {
                HStack(spacing: 10) {
                    IconChip(symbol)
                    Text(label).font(.subheadline.weight(.medium)).foregroundStyle(Brand.ink2)
                }
                Text(value).typeface(.number(28)).monospacedDigit()
                    .foregroundStyle(Palette.label)
                    .lineLimit(1)
                    .minimumScaleFactor(0.6)
                if delta != nil || note != nil {
                    HStack(spacing: 6) {
                        if let delta { Chip(delta.text, tint: delta.good ? Palette.success : Palette.danger) }
                        if let note { Text(note).font(.caption).foregroundStyle(Palette.label2) }
                    }
                }
            }
        }
    }
}

/// A small word about a thing: a tag, a state. In the app's colour, or a state's own (`tint`).
public struct Chip: View {
    let text: String
    let tint: Color?
    @Environment(\.room) private var room
    public init(_ text: String, tint: Color? = nil) { self.text = text; self.tint = tint }
    public var body: some View {
        Text(text)
            .typeface(.number(13))
            .padding(.horizontal, 10)
            .frame(minHeight: 26)
            .foregroundStyle(tint ?? room.text)
            .background(tint == Palette.danger ? Brand.dangerSoft : tint == nil ? room.soft : Brand.well, in: Capsule())
    }
}

/// A choice in a row of them: quiet, or in the app's paint when it is on.
public struct ChoiceChip: ButtonStyle {
    let on: Bool
    @Environment(\.room) private var room
    public init(on: Bool) { self.on = on }
    public func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .typeface(.chip)
            .lineLimit(1)
            .padding(.horizontal, 14)
            .frame(minHeight: 36)
            .foregroundStyle(on ? room.on : Brand.ink2)
            .background(on ? room.paint : Brand.well, in: Capsule())
            .contentShape(Capsule().inset(by: -4))
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .animation(OwnWingMotion.everyday, value: configuration.isPressed)
    }
}

public struct SectionTitle: View {
    let title: String
    let trailing: String?
    public init(_ title: String, trailing: String? = nil) { self.title = title; self.trailing = trailing }
    public var body: some View {
        HStack(alignment: .firstTextBaseline) {
            Text(title).typeface(.number(22)).foregroundStyle(Palette.label).accessibilityAddTraits(.isHeader)
            Spacer()
            if let trailing { Text(trailing).font(.footnote).foregroundStyle(Palette.label2) }
        }
        .padding(.top, 8)
    }
}

/// Anything tapped gives a little.
public struct PressStyle: ButtonStyle {
    public init() {}
    public func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .animation(OwnWingMotion.everyday, value: configuration.isPressed)
    }
}

/// OwnWing's buttons: capsules in Gabarito. A page has one `main`; what stands beside it is `quiet`; a floor page's is `ink`.
public struct RoomButtonStyle: ButtonStyle {
    public enum Kind: Sendable { case main, quiet, ink, danger }
    let kind: Kind
    let wide: Bool
    let small: Bool
    @Environment(\.room) private var room
    @Environment(\.isEnabled) private var enabled
    public init(_ kind: Kind = .main, wide: Bool = false, small: Bool = false) { self.kind = kind; self.wide = wide; self.small = small }

    var colors: (text: Color, ground: Color) {
        switch kind {
        case .main: (room.on, room.paint)
        case .quiet: (room.text, room.soft)
        case .ink: (Brand.onInk, Brand.ink)
        case .danger: (Brand.danger, Brand.dangerSoft)
        }
    }
    public func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .typeface(small ? .label : .button)
            .multilineTextAlignment(.center)
            .padding(.horizontal, small ? 16 : 24)
            .padding(.vertical, 4)
            .frame(minWidth: kind == .ink && !small ? 200 : nil, maxWidth: wide ? .infinity : nil, minHeight: small ? 44 : Metrics.controlHeight)
            .foregroundStyle(colors.text)
            .background(colors.ground, in: Capsule())
            .opacity(enabled ? 1 : 0.45)
            .contentShape(Capsule())
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .animation(OwnWingMotion.everyday, value: configuration.isPressed)
    }
}

public extension ButtonStyle where Self == RoomButtonStyle {
    /// The page's main button, as wide as the page.
    static var primary: RoomButtonStyle { RoomButtonStyle(.main, wide: true) }
    /// The second choice under it.
    static var secondary: RoomButtonStyle { RoomButtonStyle(.quiet, wide: true) }
    /// A small quiet capsule.
    static var pill: RoomButtonStyle { RoomButtonStyle(.quiet, small: true) }
    static func room(_ kind: RoomButtonStyle.Kind, wide: Bool = false, small: Bool = false) -> RoomButtonStyle { RoomButtonStyle(kind, wide: wide, small: small) }
}

/// A field on the sheet: 52 high, an edge, the page's own ground.
public struct FieldShell: ViewModifier {
    var focused: Bool
    @Environment(\.room) private var room
    public func body(content: Content) -> some View {
        content
            .font(.body)
            .padding(.horizontal, 16)
            .frame(minHeight: Metrics.controlHeight)
            .background(Brand.surface, in: RoundedRectangle(cornerRadius: Metrics.fieldRadius))
            .overlay(RoundedRectangle(cornerRadius: Metrics.fieldRadius).strokeBorder(focused ? room.text : Brand.edge, lineWidth: focused ? 2 : 1.5))
    }
}

public extension View {
    func fieldShell(focused: Bool = false) -> some View { modifier(FieldShell(focused: focused)) }
}

/// A search field on the ground or the sheet: a well, 44 high.
public struct SearchWell: ViewModifier {
    public func body(content: Content) -> some View {
        content.font(.body).padding(.horizontal, 14).frame(minHeight: 44).background(Brand.well, in: Capsule())
    }
}
public extension View { func searchWell() -> some View { modifier(SearchWell()) } }

/// Something for a moment at the bottom of the screen: a line on the bar's ink, and what can be done about it.
public struct ToastBar<Trailing: View>: View {
    let text: String
    let symbol: String?
    let trailing: Trailing
    public init(_ text: String, symbol: String? = nil, @ViewBuilder trailing: () -> Trailing) { self.text = text; self.symbol = symbol; self.trailing = trailing() }
    public var body: some View {
        HStack(spacing: 12) {
            if let symbol { Image(systemName: symbol).font(.system(size: 17, weight: .semibold)) }
            Text(text).font(.subheadline.weight(.semibold)).fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            trailing
        }
        .foregroundStyle(Brand.onBar)
        .padding(.leading, 20).padding(.trailing, 8).padding(.vertical, 8)
        .frame(minHeight: 52)
        .background(Brand.bar, in: RoundedRectangle(cornerRadius: 26))
        .floats()
    }
}

/// The white button on a toast.
public struct ToastButtonStyle: ButtonStyle {
    public init() {}
    public func makeBody(configuration: Configuration) -> some View {
        configuration.label.typeface(.chip).padding(.horizontal, 14).frame(minHeight: 36)
            .foregroundStyle(Brand.night).background(.white, in: Capsule())
            .contentShape(Capsule().inset(by: -4))
            .opacity(configuration.isPressed ? 0.8 : 1)
    }
}

/// A thin banner for "showing old data because the server didn't answer".
public struct ErrorBanner: View {
    let error: APIError
    let retry: (() -> Void)?
    public init(_ error: APIError, retry: (() -> Void)? = nil) { self.error = error; self.retry = retry }
    public var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Palette.warning)
            Text(error.localizedDescription).font(.footnote).foregroundStyle(Palette.label)
            Spacer(minLength: 0)
            if let retry { Button(t("ios.ui.retry", "Retry"), action: retry).font(.display(.chip)).foregroundStyle(Palette.label) }
        }
        .padding(14)
        .background(Brand.goldSoft, in: RoundedRectangle(cornerRadius: Metrics.fieldRadius))
    }
}

/// Renders a `Loadable`: skeleton first, cached value while refreshing, honest error otherwise.
public struct LoadableView<Value, Content: View>: View {
    let state: Loadable<Value>
    let retry: () -> Void
    let content: (Value) -> Content
    public init(_ state: Loadable<Value>, retry: @escaping () -> Void, @ViewBuilder content: @escaping (Value) -> Content) {
        self.state = state; self.retry = retry; self.content = content
    }
    public var body: some View {
        if let v = state.value {
            VStack(spacing: Metrics.gap) {
                if let e = state.error { ErrorBanner(e, retry: retry) }
                content(v)
            }
        } else if let e = state.error {
            MessageView(e.isUnauthorized ? .luna : .owenSleep, title: e.isUnauthorized ? t("ios.ui.signed_out", "Signed out") : t("ios.ui.couldnt_load", "Couldn't load"), message: e.localizedDescription, action: (t("ios.ui.try_again", "Try again"), retry))
        } else {
            VStack(spacing: Metrics.gap) {
                ForEach(0..<3, id: \.self) { _ in
                    RoundedRectangle(cornerRadius: Metrics.cardRadius).fill(Palette.card).frame(height: 110)
                }
            }
            .redacted(reason: .placeholder)
        }
    }
}

/// The sheet behind an app's page.
public struct ShellBackground: ViewModifier {
    public func body(content: Content) -> some View {
        content.background(Palette.bg.ignoresSafeArea())
    }
}

public extension View {
    func shellBackground() -> some View { modifier(ShellBackground()) }
}
