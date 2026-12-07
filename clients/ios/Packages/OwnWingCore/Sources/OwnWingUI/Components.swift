import SwiftUI
import OwnWingCore

/// A white card on the grey shell.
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
            .background(Palette.surface, in: RoundedRectangle(cornerRadius: Metrics.cardRadius, style: .continuous))
    }
}

/// The one accent gradient card a screen gets.
public struct AccentCard<Content: View>: View {
    let style: ModuleStyle
    let content: Content
    public init(_ style: ModuleStyle, @ViewBuilder content: () -> Content) {
        self.style = style
        self.content = content()
    }
    public var body: some View {
        content
            .foregroundStyle(style.accentInk)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(Metrics.cardPadding)
            .background(style.gradient, in: RoundedRectangle(cornerRadius: Metrics.cardRadius, style: .continuous))
    }
}

/// Grey icon circle, label, big tabular figure, optional delta and note.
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
                HStack(spacing: 8) {
                    Image(systemName: symbol)
                        .font(.system(size: Metrics.type(13), weight: .semibold))
                        .frame(width: 30, height: 30)
                        .background(Palette.shell, in: Circle())
                        .foregroundStyle(Palette.ink2)
                    Text(label).font(.subheadline.weight(.medium)).foregroundStyle(Palette.ink2)
                }
                Text(value)
                    .font(.system(size: Metrics.type(28), weight: .semibold, design: .rounded))
                    .monospacedDigit()
                    .foregroundStyle(Palette.ink)
                    .lineLimit(1)
                    .minimumScaleFactor(0.6)
                if delta != nil || note != nil {
                    HStack(spacing: 6) {
                        if let delta { Chip(delta.text, tint: delta.good ? Palette.up : Palette.down) }
                        if let note { Text(note).font(.caption).foregroundStyle(Palette.ink3) }
                    }
                }
            }
        }
    }
}

/// A small coloured capsule: states (paid, overdue, running) and deltas.
public struct Chip: View {
    let text: String
    let tint: Color
    public init(_ text: String, tint: Color) { self.text = text; self.tint = tint }
    public var body: some View {
        Text(text)
            .font(.caption.weight(.semibold))
            .padding(.horizontal, 8)
            .padding(.vertical, 3)
            .foregroundStyle(tint)
            .background(tint.opacity(0.13), in: Capsule())
    }
}

public struct SectionTitle: View {
    let title: String
    let trailing: String?
    public init(_ title: String, trailing: String? = nil) { self.title = title; self.trailing = trailing }
    public var body: some View {
        HStack(alignment: .firstTextBaseline) {
            Text(title).font(.title3.weight(.semibold)).foregroundStyle(Palette.ink)
            Spacer()
            if let trailing { Text(trailing).font(.subheadline).foregroundStyle(Palette.ink3) }
        }
        .padding(.top, 8)
    }
}

/// The main action: filled with OwnWing's blue, full width, 50 pt, 14 radius (ownwing-design §
/// Sign-in), a Mac's large control (28, radius 6) on the Mac. Never black.
public struct PrimaryButtonStyle: ButtonStyle {
    @Environment(\.isEnabled) private var enabled
    public init() {}
    public func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.body.weight(.semibold))
            .padding(.horizontal, 20)
            .frame(minHeight: Metrics.controlHeight)
            .frame(maxWidth: .infinity)
            .foregroundStyle(Palette.primaryInk)
            .background(Palette.accent.opacity(!enabled ? 0.4 : configuration.isPressed ? 0.8 : 1), in: RoundedRectangle(cornerRadius: Metrics.controlRadius, style: .continuous))
            .scaleEffect(configuration.isPressed ? 0.98 : 1)
            .animation(.spring(duration: 0.2), value: configuration.isPressed)
    }
}

/// The second choice next to a primary button: the blue on a grey well, the same size.
public struct SecondaryButtonStyle: ButtonStyle {
    @Environment(\.isEnabled) private var enabled
    public init() {}
    public func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.body.weight(.semibold))
            .padding(.horizontal, 20)
            .frame(minHeight: Metrics.controlHeight)
            .frame(maxWidth: .infinity)
            .foregroundStyle(Palette.accentText.opacity(enabled ? 1 : 0.4))
            .background(Palette.card2.opacity(configuration.isPressed ? 0.6 : 1), in: RoundedRectangle(cornerRadius: Metrics.controlRadius, style: .continuous))
            .scaleEffect(configuration.isPressed ? 0.98 : 1)
            .animation(.spring(duration: 0.2), value: configuration.isPressed)
    }
}

public extension View {
    /// A screen's one main action: OwnWing's full-width 50 pt blue button on the iPhone (`PrimaryButtonStyle`); on the
    /// Mac the default push button (`.borderedProminent`, large, Return), at its own width (brand.md § 11).
    @ViewBuilder func primaryActionButton() -> some View {
        #if os(macOS)
        buttonStyle(.borderedProminent).controlSize(.large).keyboardShortcut(.defaultAction)
        #else
        buttonStyle(PrimaryButtonStyle())
        #endif
    }

    /// The second choice beside it: `SecondaryButtonStyle` on the iPhone, a large bordered push button on the Mac.
    @ViewBuilder func secondaryActionButton() -> some View {
        #if os(macOS)
        buttonStyle(.bordered).controlSize(.large)
        #else
        buttonStyle(SecondaryButtonStyle())
        #endif
    }
}

/// White capsule on the shell: secondary actions.
public struct PillButtonStyle: ButtonStyle {
    public init() {}
    public func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.subheadline.weight(.semibold))
            .padding(.horizontal, AppleDevice.isMac ? Space.md : Space.lg)
            .frame(minHeight: AppleDevice.isMac ? 24 : 36)
            .foregroundStyle(Palette.ink)
            .background(Palette.surface.opacity(configuration.isPressed ? 0.7 : 1), in: Capsule())
            .overlay(Capsule().stroke(Palette.line))
    }
}

/// Shown when a screen has nothing yet, or its server didn't answer.
public struct MessageView: View {
    let symbol: String
    let title: String
    let message: String?
    let action: (label: String, run: () -> Void)?
    public init(symbol: String, title: String, message: String? = nil, action: (label: String, run: () -> Void)? = nil) {
        self.symbol = symbol; self.title = title; self.message = message; self.action = action
    }
    public var body: some View {
        #if os(macOS)
        // the Mac's own empty state (brand.md § 11): its symbol, a 13 pt title and line, a push button
        ContentUnavailableView {
            Label(title, systemImage: symbol)
        } description: {
            if let message { Text(message) }
        } actions: {
            if let action { Button(action.label, action: action.run).buttonStyle(.bordered) }
        }
        .frame(maxWidth: .infinity)
        #else
        VStack(spacing: 12) {
            Image(systemName: symbol).font(.system(size: Metrics.type(34), weight: .light)).foregroundStyle(Palette.ink3)
            Text(title).font(.headline).foregroundStyle(Palette.ink)
            if let message { Text(message).font(.subheadline).foregroundStyle(Palette.ink2).multilineTextAlignment(.center) }
            if let action { Button(action.label, action: action.run).buttonStyle(PillButtonStyle()).padding(.top, 4) }
        }
        .padding(32)
        .frame(maxWidth: .infinity)
        #endif
    }
}

/// A thin banner for "showing old data because the server didn't answer".
public struct ErrorBanner: View {
    let error: APIError
    let retry: (() -> Void)?
    public init(_ error: APIError, retry: (() -> Void)? = nil) { self.error = error; self.retry = retry }
    public var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Palette.warning)
            Text(error.localizedDescription).font(.footnote).foregroundStyle(Palette.ink)
            Spacer(minLength: 0)
            if let retry { Button(t("ios.ui.retry", "Retry"), action: retry).font(.footnote.weight(.semibold)) }
        }
        .padding(12)
        .background(Palette.warning.opacity(0.12), in: RoundedRectangle(cornerRadius: Metrics.labRadius, style: .continuous))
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
            MessageView(symbol: e.isUnauthorized ? "person.crop.circle.badge.exclamationmark" : "wifi.exclamationmark", title: e.isUnauthorized ? t("ios.ui.signed_out", "Signed out") : t("ios.ui.couldnt_load", "Couldn't load"), message: e.localizedDescription, action: (t("ios.ui.try_again", "Try again"), retry))
        } else {
            VStack(spacing: Metrics.gap) {
                ForEach(0..<3, id: \.self) { _ in
                    RoundedRectangle(cornerRadius: Metrics.cardRadius, style: .continuous).fill(Palette.surface).frame(height: 110)
                }
            }
            .redacted(reason: .placeholder)
        }
    }
}

/// Grey shell background for module screens.
public struct ShellBackground: ViewModifier {
    public func body(content: Content) -> some View {
        content.background(Palette.shell.ignoresSafeArea())
    }
}

public extension View {
    func shellBackground() -> some View { modifier(ShellBackground()) }
}
