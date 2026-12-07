import SwiftUI

/// The segmented control, the same on the web, the iPhone and Android (ownwing-design tokens.md § The segmented
/// control): a 40 pt capsule track, a 4 pt inset on every side of the selected pill (32 pt, its radius the
/// track's minus the inset), equal segments, centred labels, the pill sliding between them. Use it for every
/// 2–5-way choice instead of `.pickerStyle(.segmented)`, whose 2 pt inset can't be changed.
public struct SegmentedPicker<Value: Hashable>: View {
    private let title: String
    @Binding private var selection: Value
    private let options: [(value: Value, label: String)]
    @Namespace private var pill
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @ScaledMetric(relativeTo: .subheadline) private var fontSize: CGFloat = 14

    /// [title] is what VoiceOver says for the group; [options] are the values and their labels, in order.
    public init(_ title: String, selection: Binding<Value>, options: [(Value, String)]) {
        self.title = title
        _selection = selection
        self.options = options.map { (value: $0.0, label: $0.1) }
    }

    public var body: some View {
        #if os(macOS)
        // the Mac's own segmented control (22 pt, the system's look), with the same options and words
        Picker(title, selection: $selection) {
            ForEach(Array(options.enumerated()), id: \.offset) { _, option in
                Text(option.label).tag(option.value)
            }
        }
        .pickerStyle(.segmented)
        .labelsHidden()
        .accessibilityLabel(title)
        #else
        HStack(spacing: 0) {
            ForEach(Array(options.enumerated()), id: \.offset) { _, option in
                segment(option.value, option.label)
            }
        }
        .padding(Metrics.segmentInset)
        .frame(minHeight: Metrics.segmentHeight)
        .background(Self.track, in: Capsule())
        .accessibilityElement(children: .contain)
        .accessibilityLabel(title)
        #endif
    }

    private func segment(_ value: Value, _ label: String) -> some View {
        let on = value == selection
        return Button {
            guard !on else { return }
            Haptics.selection()
            withAnimation(reduceMotion ? nil : .snappy(duration: 0.2)) { selection = value }
        } label: {
            Text(verbatim: label)
                .font(.system(size: fontSize, weight: on ? .semibold : .medium))
                .foregroundStyle(on ? Palette.ink : Palette.ink2)
                .lineLimit(1)
                .truncationMode(.tail)
                .multilineTextAlignment(.center)
                .padding(.horizontal, Space.md)
                .frame(maxWidth: .infinity, minHeight: Metrics.segmentHeight - 2 * Metrics.segmentInset)
                .background {
                    if on {
                        Capsule()
                            .fill(Self.pillFill)
                            .shadow(color: .black.opacity(0.08), radius: 2, y: 1)
                            .matchedGeometryEffect(id: "pill", in: pill)
                    }
                }
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }

    /// the track: the system's tertiary fill, readable on the grouped grey, a card and the dark editor alike
    static var track: Color { Color(light: 0x767680, lightOpacity: 0.12, dark: 0x767680, darkOpacity: 0.24) }
    /// the selected pill: white, a lifted grey in dark
    static var pillFill: Color { Color(light: 0xFFFFFF, dark: 0x636366) }
}
