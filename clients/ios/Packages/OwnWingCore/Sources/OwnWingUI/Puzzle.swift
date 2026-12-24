import SwiftUI

/// A puzzle piece filling its frame; its knobs reach outside it. A side's edge is out (1), in (-1) or straight (0).
public struct PuzzlePiece: Shape {
    public struct Edges: Sendable, Equatable {
        var top = 0, right = 0, bottom = 0, left = 0
        public init(top: Int = 0, right: Int = 0, bottom: Int = 0, left: Int = 0) { self.top = top; self.right = right; self.bottom = bottom; self.left = left }
    }
    let edges: Edges
    /// the knob's radius, and half its neck
    var knob: CGFloat = 11
    var neck: CGFloat = 6.5

    public init(_ edges: Edges, knob: CGFloat = 11, neck: CGFloat = 6.5) {
        self.edges = edges; self.knob = knob; self.neck = neck
    }

    public func path(in r: CGRect) -> Path {
        var p = Path()
        let x = r.midX, y = r.midY
        p.move(to: CGPoint(x: r.minX, y: r.minY))
        joint(&p, edges.top, at: CGPoint(x: x, y: r.minY), along: CGVector(dx: 1, dy: 0))
        p.addLine(to: CGPoint(x: r.maxX, y: r.minY))
        joint(&p, edges.right, at: CGPoint(x: r.maxX, y: y), along: CGVector(dx: 0, dy: 1))
        p.addLine(to: CGPoint(x: r.maxX, y: r.maxY))
        joint(&p, edges.bottom, at: CGPoint(x: x, y: r.maxY), along: CGVector(dx: -1, dy: 0))
        p.addLine(to: CGPoint(x: r.minX, y: r.maxY))
        joint(&p, edges.left, at: CGPoint(x: r.minX, y: y), along: CGVector(dx: 0, dy: -1))
        p.closeSubpath()
        return p
    }

    /// The knob on an edge walked clockwise in the direction `along`: out of the piece, or into it.
    private func joint(_ p: inout Path, _ side: Int, at c: CGPoint, along d: CGVector) {
        guard side != 0 else { return }
        // outwards is to the left of the walk (y down)
        let out = CGVector(dx: d.dy, dy: -d.dx), s = CGFloat(side > 0 ? 1 : -1)
        let rise = (knob * knob - neck * neck).squareRoot()
        let centre = CGPoint(x: c.x + out.dx * rise * s, y: c.y + out.dy * rise * s)
        let a = CGPoint(x: c.x - d.dx * neck, y: c.y - d.dy * neck), b = CGPoint(x: c.x + d.dx * neck, y: c.y + d.dy * neck)
        p.addLine(to: a)
        let from = atan2(a.y - centre.y, a.x - centre.x), to = atan2(b.y - centre.y, b.x - centre.x)
        // SwiftUI's `clockwise` is in a y-up sense: false grows the angle on screen
        p.addArc(center: centre, radius: knob, startAngle: .radians(from), endAngle: .radians(to), clockwise: side < 0)
    }
}

/// An amount that can be counted, as a row of joined pieces: `done` of `total` (at most twelve; more is a `Meter`).
public struct PuzzleSteps: View {
    let done: Int
    let total: Int
    var width: CGFloat
    var height: CGFloat
    @Environment(\.room) private var room
    @Environment(\.colorScheme) private var scheme

    public init(done: Int, total: Int, width: CGFloat = 280, height: CGFloat = 34) { self.done = done; self.total = max(1, total); self.width = width; self.height = height }

    public var body: some View {
        let w = (width - 6) / CGFloat(total), knob = min(6, height * 0.18)
        ZStack(alignment: .topLeading) {
            // from the last to the first: each piece's knob lies over the next one
            ForEach((0..<total).reversed(), id: \.self) { i in
                let shape = PuzzlePiece(.init(right: i < total - 1 ? 1 : 0, left: i > 0 ? -1 : 0), knob: knob, neck: knob * 0.6)
                shape.fill(i < done ? (scheme == .dark ? room.piece : .white) : room.paint)
                    .overlay(shape.stroke(room.on, style: StrokeStyle(lineWidth: 3, lineCap: .round, lineJoin: .round)))
                    .frame(width: w, height: height)
                    .offset(x: 3 + w * CGFloat(i))
            }
        }
        .frame(width: width, height: height, alignment: .topLeading)
        .padding(.vertical, 2)
        .animation(OwnWingMotion.landing, value: done)
        .flipsForRightToLeftLayoutDirection(true)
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
