import SwiftUI
import Charts

/// A small line for tiles: no axes, just the shape.
public struct Sparkline: View {
    let values: [Double]
    let tint: Color
    let fill: Bool
    public init(_ values: [Double], tint: Color, fill: Bool = true) { self.values = values; self.tint = tint; self.fill = fill }
    public var body: some View {
        Chart {
            ForEach(Array(values.enumerated()), id: \.offset) { i, v in
                LineMark(x: .value("i", i), y: .value("v", v))
                    .interpolationMethod(.monotone)
                    .foregroundStyle(tint)
                    .lineStyle(StrokeStyle(lineWidth: 2, lineCap: .round))
                if fill {
                    AreaMark(x: .value("i", i), y: .value("v", v))
                        .interpolationMethod(.monotone)
                        .foregroundStyle(LinearGradient(colors: [tint.opacity(0.28), tint.opacity(0)], startPoint: .top, endPoint: .bottom))
                }
            }
        }
        .chartXAxis(.hidden)
        .chartYAxis(.hidden)
        .chartLegend(.hidden)
    }
}

/// A usage bar (3–6pt pill): storage, memory, budgets.
public struct UsageBar: View {
    let fraction: Double
    let tint: Color
    let track: Color
    let height: CGFloat
    public init(_ fraction: Double, tint: Color, track: Color = .gray.opacity(0.2), height: CGFloat = 6) {
        self.fraction = fraction; self.tint = tint; self.track = track; self.height = height
    }
    public var body: some View {
        GeometryReader { g in
            ZStack(alignment: .leading) {
                Capsule().fill(track)
                Capsule().fill(tint).frame(width: max(height, g.size.width * min(1, max(0, fraction))))
            }
        }
        .frame(height: height)
    }
}

/// Progress ring for the overview's rings (taxes covered, collected, billable).
public struct Ring: View {
    let fraction: Double
    let tint: Color
    let lineWidth: CGFloat
    public init(_ fraction: Double, tint: Color, lineWidth: CGFloat = 8) { self.fraction = fraction; self.tint = tint; self.lineWidth = lineWidth }
    public var body: some View {
        ZStack {
            Circle().stroke(tint.opacity(0.15), lineWidth: lineWidth)
            Circle().trim(from: 0, to: min(1, max(0, fraction)))
                .stroke(tint, style: StrokeStyle(lineWidth: lineWidth, lineCap: .round))
                .rotationEffect(.degrees(-90))
        }
    }
}
