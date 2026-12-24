import SwiftUI

/// An amount that can be counted, as a row of plain bars: `done` of `total` (at most fourteen; more is a `Meter`).
public struct Steps: View {
    let done: Int
    let total: Int
    var tint: Color?
    var track: Color
    @Environment(\.room) private var room

    public init(done: Int, total: Int, tint: Color? = nil, track: Color = Brand.surface) { self.done = done; self.total = max(1, total); self.tint = tint; self.track = track }

    public var body: some View {
        HStack(spacing: total > 8 ? 4 : 6) {
            ForEach(0..<total, id: \.self) { i in
                Capsule().fill(i < done ? tint ?? room.paint : track)
            }
        }
        .frame(height: 10)
        .animation(OwnWingMotion.landing, value: done)
        .accessibilityHidden(true)
    }
}

/// An amount that isn't counted: a plain bar on its track.
public struct Meter: View {
    let fraction: Double
    var tint: Color?
    var track: Color
    var height: CGFloat
    @Environment(\.room) private var room
    public init(_ fraction: Double, tint: Color? = nil, track: Color = Brand.line, height: CGFloat = 14) { self.fraction = fraction; self.tint = tint; self.track = track; self.height = height }
    public var body: some View {
        GeometryReader { g in
            ZStack(alignment: .leading) {
                Capsule().fill(track)
                Capsule().fill(tint ?? room.paint).frame(width: fraction <= 0 ? 0 : max(height, g.size.width * min(1, fraction)))
            }
        }
        .frame(height: height)
        .accessibilityHidden(true)
    }
}
