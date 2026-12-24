import SwiftUI

/// The segmented control, the same on the web, the iPhone and Android: a well, equal segments, and the open one in
/// the app's paint, sliding between them. Use it for every 2 to 5 way choice instead of `.pickerStyle(.segmented)`.
public struct SegmentedPicker<Value: Hashable>: View {
    private let title: String
    @Binding private var selection: Value
    private let options: [(value: Value, label: String)]
    @Namespace private var pill
    @Environment(\.room) private var room

    /// [title] is what VoiceOver says for the group; [options] are the values and their labels, in order.
    public init(_ title: String, selection: Binding<Value>, options: [(Value, String)]) {
        self.title = title
        _selection = selection
        self.options = options.map { (value: $0.0, label: $0.1) }
    }

    public var body: some View {
        HStack(spacing: 0) {
            ForEach(Array(options.enumerated()), id: \.offset) { _, option in
                segment(option.value, option.label)
            }
        }
        .padding(Metrics.segmentInset)
        .frame(minHeight: Metrics.segmentHeight)
        .background(Brand.well, in: Capsule())
        // several words share one line: they stop growing here, and a long press shows them large
        .dynamicTypeSize(...DynamicTypeSize.xLarge)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(title)
    }

    private func segment(_ value: Value, _ label: String) -> some View {
        let on = value == selection
        return Button {
            guard !on else { return }
            Haptics.selection()
            withAnimation(OwnWingMotion.everyday) { selection = value }
        } label: {
            Text(verbatim: label)
                .typeface(.label)
                .foregroundStyle(on ? room.on : Brand.ink2)
                .lineLimit(1)
                .minimumScaleFactor(0.7)
                .multilineTextAlignment(.center)
                .padding(.horizontal, Space.sm)
                .frame(maxWidth: .infinity, minHeight: Metrics.segmentHeight - 2 * Metrics.segmentInset)
                .background {
                    if on {
                        Capsule()
                            .fill(room.paint)
                            .matchedGeometryEffect(id: "pill", in: pill)
                    }
                }
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .accessibilityShowsLargeContentViewer { Text(verbatim: label) }
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
}
