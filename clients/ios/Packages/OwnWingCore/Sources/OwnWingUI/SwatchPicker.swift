import SwiftUI
import OwnWingCore

/// The colours to pick from (`PickedColors`), as a row of circles.
public struct SwatchPicker: View {
    @Binding var color: String
    public init(color: Binding<String>) { _color = color }
    public var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 10) {
                ForEach(PickedColors.all, id: \.self) { hex in
                    let on = color.lowercased() == hex
                    Button { color = hex } label: {
                        Circle().fill(Color(css: hex) ?? .clear).frame(width: 34, height: 34)
                            .overlay { if on { Image(systemName: "checkmark").font(.system(size: 14, weight: .bold)).foregroundStyle(Brand.night) } }
                            .padding(.vertical, 5)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(hex)
                    .accessibilityAddTraits(on ? .isSelected : [])
                }
            }
        }
    }
}
