import SwiftUI
import OwnWingUI
import OwnWingCore

/// Photos' type: Gabarito for its headings, the system's for reading.
enum PhotosType {
    static let section = Font.display(.heading)
    static let dateline = Font.display(.heading)
    static let body = Font.subheadline
    static let meta = Font.footnote.monospacedDigit()
    static let label = Font.display(.chip)
    static let control = Font.display(.label)
}

/// The head of a page: names it in the top row, then a note about it and its actions.
struct PageHead<Actions: View>: View {
    let title: String
    var note: String?
    @ViewBuilder var actions: Actions

    init(_ title: String, note: String? = nil, @ViewBuilder actions: () -> Actions = { EmptyView() }) {
        self.title = title; self.note = note; self.actions = actions()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            if let note {
                Text(note).font(PhotosType.body).foregroundStyle(Brand.ink2).fixedSize(horizontal: false, vertical: true)
            }
            actions
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, Metrics.gutter)
        .names(page: title)
    }
}

/// A section title with an optional link on the right ("Library", "See all").
struct SectionHead<Trailing: View>: View {
    let title: String
    @ViewBuilder var trailing: Trailing
    @Environment(\.photos) private var style
    init(_ title: String, @ViewBuilder trailing: () -> Trailing = { EmptyView() }) {
        self.title = title; self.trailing = trailing()
    }
    var body: some View {
        HStack(alignment: .firstTextBaseline) {
            Text(title).typeface(.heading).foregroundStyle(Palette.label).accessibilityAddTraits(.isHeader)
            Spacer()
            trailing.font(PhotosType.control).foregroundStyle(style.room.text)
        }
        .padding(.horizontal, Metrics.gutter)
    }
}

/// Photos' buttons: the ink (primary), the well (secondary), bare (ghost), danger (red on pale red), alarm (a
/// warning card's one fix) and the room's own paint (accent).
struct PhotosButtonStyle: ButtonStyle {
    enum Kind { case primary, secondary, ghost, danger, alarm, accent }
    var kind: Kind = .secondary
    var compact = false
    @Environment(\.photos) private var style
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(compact ? PhotosType.label : PhotosType.control)
            .lineLimit(1)
            .padding(.horizontal, compact ? 14 : 18)
            .frame(minHeight: compact ? 36 : 44)
            .foregroundStyle(fg)
            .background(bg, in: Capsule())
            .opacity(isEnabled ? 1 : 0.4)
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .animation(OwnWingMotion.everyday, value: configuration.isPressed)
            .contentShape(Capsule().inset(by: compact ? -4 : 0))
    }

    var fg: Color {
        switch kind {
        case .primary: return Brand.onInk
        case .secondary, .ghost: return Palette.label
        case .danger: return Palette.danger
        case .alarm: return Brand.dangerSoft
        case .accent: return style.room.on
        }
    }

    var bg: Color {
        switch kind {
        case .primary: return Brand.ink
        case .secondary: return Brand.well
        case .ghost: return .clear
        case .danger: return Brand.dangerSoft
        case .alarm: return Palette.danger
        case .accent: return style.room.paint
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

/// A card on the sheet, in the well.
struct PhotosCard<Content: View>: View {
    var padding: CGFloat = 16
    @ViewBuilder var content: Content
    var body: some View {
        content
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(padding)
            .background(Palette.card2, in: RoundedRectangle(cornerRadius: Metrics.cardRadius))
    }
}

/// A search/topic chip.
struct PhotosChip: View {
    let text: String
    var selected = false
    var action: () -> Void
    var body: some View {
        Button(text, action: action).buttonStyle(ChoiceChip(on: selected))
    }
}

/// Nothing here yet: a bird and a line saying what will be.
struct PhotosEmpty: View {
    let text: String
    var bird: Drawing = .owen
    var body: some View {
        MessageView(bird, title: text)
            .padding(.horizontal, Metrics.gutter)
    }
}

/// Shimmering placeholder blocks while a page loads (the web's skeleton.tsx).
struct Skeleton: View {
    var height: CGFloat = 120
    var radius: CGFloat = Metrics.cardRadius
    @State private var phase = false
    var body: some View {
        RoundedRectangle(cornerRadius: radius)
            .fill(Brand.well)
            .frame(height: height)
            .opacity(phase ? 0.55 : 1)
            .animation(.easeInOut(duration: 0.9).repeatForever(autoreverses: true), value: phase)
            .onAppear { phase = true }
    }
}

extension View {
    /// A Photos page on its sheet: the large title on the first page of a place, in the top row on the next ones.
    func photosPage() -> some View { modifier(PhotosPage()) }
}

private struct PhotosPage: ViewModifier {
    @Environment(\.photosRoot) private var root
    @ViewBuilder func body(content: Content) -> some View {
        let page = content.contentMargins(.top, 18, for: .scrollContent).background(Palette.bg.ignoresSafeArea())
        if root { page.roomTitle() } else { page.navigationBarTitleDisplayMode(.inline) }
    }
}
