import SwiftUI
import OwnWingUI
import OwnWingCore

/// Photos' type scale (the web's sizes, weights and tracking; SF instead of Geist).
enum PhotosType {
    private static let mac = AppleDevice.isMac
    /// page title: 30/650, −0.03em (the Mac's page title, 22)
    static let title = Font.system(size: mac ? 22 : 30, weight: .bold)
    static let titleTracking: CGFloat = mac ? -0.4 : -0.9
    /// Home greeting
    static let greeting = Font.system(size: Metrics.type(52), weight: .heavy)
    /// section: 21/640 (the Mac's section, 17)
    static let section = Font.system(size: mac ? 17 : 21, weight: .semibold)
    /// dateline: 17/620
    static let dateline = Font.system(size: Metrics.type(17), weight: .semibold)
    /// body: the Mac's 13
    static let body = Font.system(size: mac ? 13 : 15)
    /// secondary: the Mac's 11
    static let meta = Font.system(size: mac ? 11 : 13).monospacedDigit()
    static let label = Font.system(size: mac ? 11 : 12.5, weight: .semibold)
    /// a control's words: the Mac's push button, 13
    static let control = Font.system(size: mac ? 13 : 14.5, weight: .medium)
}

/// The web's PageHead: a big title, a note under it, actions on the right.
struct PageHead<Actions: View>: View {
    let title: String
    var note: String?
    @ViewBuilder var actions: Actions

    init(_ title: String, note: String? = nil, @ViewBuilder actions: () -> Actions = { EmptyView() }) {
        self.title = title; self.note = note; self.actions = actions()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(title)
                .font(PhotosType.title)
                .tracking(PhotosType.titleTracking)
                .foregroundStyle(PhotosTokens.ink)
                .accessibilityAddTraits(.isHeader)
            if let note {
                Text(note).font(PhotosType.body).foregroundStyle(PhotosTokens.ink2).lineSpacing(3).fixedSize(horizontal: false, vertical: true)
            }
            actions
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, Metrics.gutter)
        // the Mac: clear of the toolbar, as a window's content starts
        .padding(.top, AppleDevice.isMac ? 14 : 4)
    }
}

/// A section title with an optional link on the right ("Library →", "See all").
struct SectionHead<Trailing: View>: View {
    let title: String
    @ViewBuilder var trailing: Trailing
    init(_ title: String, @ViewBuilder trailing: () -> Trailing = { EmptyView() }) {
        self.title = title; self.trailing = trailing()
    }
    var body: some View {
        HStack(alignment: .firstTextBaseline) {
            Text(title).font(PhotosType.section).tracking(AppleDevice.isMac ? -0.2 : -0.4).foregroundStyle(PhotosTokens.ink)
            Spacer()
            trailing.font(.subheadline.weight(.medium)).foregroundStyle(PhotosTokens.ink2)
        }
        .padding(.horizontal, Metrics.gutter)
    }
}

/// Pills: black (primary), white (secondary), ghost, danger (red on pale red), alarm (pale on red,
/// a warning card's one fix). Press scale 0.97 (the web's .pressable).
struct PhotosButtonStyle: ButtonStyle {
    enum Kind { case primary, secondary, ghost, danger, alarm, accent }
    var kind: Kind = .secondary
    var compact = false
    @Environment(\.photos) private var style
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(PhotosType.control)
            .lineLimit(1)
            .padding(.horizontal, AppleDevice.isMac ? (compact ? 10 : 14) : (compact ? 12 : 16))
            .frame(minHeight: AppleDevice.isMac ? (compact ? 22 : 28) : (compact ? 34 : 44))
            .foregroundStyle(fg)
            .background(bg, in: Capsule())
            .overlay { if kind == .secondary { Capsule().strokeBorder(PhotosTokens.line) } }
            // a disabled button reads as one (it looked active before)
            .opacity(isEnabled ? 1 : 0.38)
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .animation(.spring(response: 0.2, dampingFraction: 1), value: configuration.isPressed)
            .contentShape(Capsule())
    }

    var fg: Color {
        switch kind {
        case .primary: return PhotosTokens.primaryInk
        case .secondary, .ghost: return PhotosTokens.ink
        case .danger: return PhotosTokens.danger
        case .alarm: return PhotosTokens.dangerSoft
        case .accent: return style.accent.ink
        }
    }

    var bg: AnyShapeStyle {
        switch kind {
        case .primary: return AnyShapeStyle(PhotosTokens.primary)
        case .secondary: return AnyShapeStyle(PhotosTokens.surface)
        case .ghost: return AnyShapeStyle(Color.clear)
        case .danger: return AnyShapeStyle(PhotosTokens.dangerSoft)
        case .alarm: return AnyShapeStyle(PhotosTokens.danger)
        case .accent: return AnyShapeStyle(style.accent.accent)
        }
    }
}

extension ButtonStyle where Self == PhotosButtonStyle {
    static var photosPrimary: PhotosButtonStyle { PhotosButtonStyle(kind: .primary) }
    static var photosSecondary: PhotosButtonStyle { PhotosButtonStyle(kind: .secondary) }
    static var photosGhost: PhotosButtonStyle { PhotosButtonStyle(kind: .ghost) }
    static var photosDanger: PhotosButtonStyle { PhotosButtonStyle(kind: .danger) }
    static func photos(_ kind: PhotosButtonStyle.Kind, compact: Bool = false) -> PhotosButtonStyle { PhotosButtonStyle(kind: kind, compact: compact) }
}

/// A rounded white card on the shell (the Mac's card: radius 12).
struct PhotosCard<Content: View>: View {
    var padding: CGFloat = AppleDevice.isMac ? Metrics.cardPadding : 16
    @ViewBuilder var content: Content
    var body: some View {
        content
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(padding)
            .background(PhotosTokens.surface, in: RoundedRectangle(cornerRadius: AppleDevice.isMac ? Metrics.cardRadius : PhotosTokens.rCard, style: .continuous))
    }
}

/// A search/topic chip.
struct PhotosChip: View {
    let text: String
    var selected = false
    var action: () -> Void
    var body: some View {
        Button(action: action) {
            Text(text)
                .font(.system(size: Metrics.type(14), weight: .medium))
                .padding(.horizontal, AppleDevice.isMac ? 10 : 14)
                .frame(minHeight: AppleDevice.isMac ? 24 : 36)
                .foregroundStyle(selected ? PhotosTokens.primaryInk : PhotosTokens.ink)
                .background(selected ? AnyShapeStyle(PhotosTokens.primary) : AnyShapeStyle(.regularMaterial), in: Capsule())
        }
        .buttonStyle(.plain)
    }
}

/// "Nothing here" with the web's copy.
struct PhotosEmpty: View {
    let text: String
    var symbol = "photo.on.rectangle"
    var body: some View {
        VStack(spacing: 12) {
            Image(systemName: symbol).font(.system(size: Metrics.type(30), weight: .light)).foregroundStyle(PhotosTokens.ink3)
            Text(text).font(PhotosType.body).foregroundStyle(PhotosTokens.ink2).multilineTextAlignment(.center)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 48)
        .padding(.horizontal, 32)
    }
}

/// Shimmering placeholder blocks while a page loads (the web's skeleton.tsx).
struct Skeleton: View {
    var height: CGFloat = 120
    var radius: CGFloat = PhotosTokens.rCard
    @State private var phase = false
    var body: some View {
        RoundedRectangle(cornerRadius: radius, style: .continuous)
            .fill(PhotosTokens.tileEmpty)
            .frame(height: height)
            .opacity(phase ? 0.55 : 1)
            .animation(.easeInOut(duration: 0.9).repeatForever(autoreverses: true), value: phase)
            .onAppear { phase = true }
    }
}

extension View {
    /// The shell background behind every Photos page.
    func photosPage() -> some View {
        background(PhotosTokens.shell.ignoresSafeArea())
    }
}
