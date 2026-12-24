import SwiftUI

/// A page with nothing to list: empty, done, locked, offline. A bird stands on the edge of the app's paint, a
/// straight floor; under it one line, one sentence and what to do (docs/brand/system/book/4-flock.md).
public struct Moment<Actions: View>: View {
    let bird: Drawing
    let title: String
    let message: String?
    /// where the floor is, from the top of the screen (0…1), and how tall the bird is on it
    var floor: CGFloat
    var birdHeight: CGFloat
    let actions: Actions
    @Environment(\.room) private var room
    @Environment(\.colorScheme) private var scheme

    public init(_ bird: Drawing, title: String, message: String? = nil, floor: CGFloat = 0.46, height: CGFloat = 210, @ViewBuilder actions: () -> Actions) {
        self.bird = bird; self.title = title; self.message = message; self.floor = floor; self.birdHeight = height; self.actions = actions()
    }

    public var body: some View {
        GeometryReader { g in
            let top = g.safeAreaInsets.top, level = (g.size.height + top + g.safeAreaInsets.bottom) * floor - top
            ZStack(alignment: .top) {
                VStack(spacing: 0) {
                    (scheme == .dark ? Brand.dusk : Brand.blueSoft).frame(height: level + top)
                    room.paint
                }
                .ignoresSafeArea()
                ScrollView {
                    VStack(spacing: 0) {
                        // the feet a little under the paint's edge
                        DrawingView(bird, height: birdHeight, alive: true)
                            .padding(.horizontal, 24)
                            .frame(maxWidth: .infinity)
                            .frame(height: max(0, level + 26), alignment: .bottom)
                        MomentWords(title: title, message: message) { actions }
                            .padding(.top, 26)
                            .padding(.bottom, 24)
                    }
                    .frame(maxWidth: .infinity)
                }
                .scrollBounceBehavior(.basedOnSize)
            }
        }
        .quietRoom()
    }
}

public extension Moment where Actions == EmptyView {
    init(_ bird: Drawing, title: String, message: String? = nil, floor: CGFloat = 0.46, height: CGFloat = 210) {
        self.init(bird, title: title, message: message, floor: floor, height: height) { EmptyView() }
    }
}

struct MomentWords<Actions: View>: View {
    let title: String
    let message: String?
    var small = false
    @ViewBuilder let actions: Actions
    @Environment(\.room) private var room
    var body: some View {
        VStack(spacing: small ? 6 : 8) {
            Text(title).typeface(small ? .title : .moment).accessibilityAddTraits(.isHeader)
            if let message { Text(message).font(small ? .subheadline : .body) }
            VStack(spacing: 12) { actions }.padding(.top, small ? 10 : 16)
        }
        .multilineTextAlignment(.center)
        .foregroundStyle(room.on)
        .frame(maxWidth: 420)
        .padding(.horizontal, 28)
    }
}

/// The same inside a page that has other things on it, or a sheet: a card with its own floor.
public struct MessageView: View {
    let bird: Drawing
    let title: String
    let message: String?
    let action: (label: String, run: () -> Void)?
    @Environment(\.room) private var room
    @Environment(\.colorScheme) private var scheme
    public init(_ bird: Drawing, title: String, message: String? = nil, action: (label: String, run: () -> Void)? = nil) {
        self.bird = bird; self.title = title; self.message = message; self.action = action
    }
    public var body: some View {
        VStack(spacing: 0) {
            DrawingView(bird, height: 116, alive: true)
                .offset(y: 13)
                .frame(maxWidth: .infinity)
                .padding(.top, 24)
                .background(scheme == .dark ? Brand.dusk : Brand.blueSoft)
                .zIndex(1)
            MomentWords(title: title, message: message, small: true) {
                if let action { Button(action.label, action: action.run).buttonStyle(.room(.ink, small: true)) }
            }
            .padding(.top, 30)
            .padding(.bottom, 24)
            .frame(maxWidth: .infinity)
            .background(room.paint)
        }
        .clipShape(RoundedRectangle(cornerRadius: Metrics.cardRadius))
    }
}
