import SwiftUI

/// One of the design's drawings: an app's logo, a bird, the house. `Drawings.swift` is generated from
/// docs/brand/system; an extension writes its own the same way. One shape a line, painted in order:
/// `fill|stroke|width|rule|part|jointX|jointY|clip|path`. Colours are RRGGBB (empty: none), `rule` is `e` for
/// even-odd, paths are absolute M L C Q Z. A `part` moves about its joint (`eye` blinks, `wing` waves).
public struct Drawing: Sendable {
    public struct Shape: Sendable {
        let fill: Color?
        let stroke: Color?
        let width: CGFloat
        let evenOdd: Bool
        let part: String
        let joint: CGPoint
        let clip: Path?
        let path: Path
    }

    /// What it is drawn in: its own units.
    public let box: CGRect
    public let shapes: [Shape]

    public init(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat, _ lines: String) {
        self.init(box: CGRect(x: x, y: y, width: w, height: h), shapes: lines.split(separator: "\n").compactMap(Self.shape))
    }

    init(box: CGRect, shapes: [Shape]) { self.box = box; self.shapes = shapes }

    var moves: Bool { shapes.contains { $0.part == "eye" || $0.part == "wing" } }

    private static func shape(_ line: Substring) -> Shape? {
        let f = line.split(separator: "|", omittingEmptySubsequences: false).map(String.init)
        guard f.count == 9 else { return nil }
        func number(_ s: String) -> CGFloat { CGFloat(Double(s) ?? 0) }
        func color(_ s: String) -> Color? { UInt32(s, radix: 16).map { Color(hex: $0) } }
        return Shape(fill: color(f[0].trimmingCharacters(in: .whitespaces)), stroke: color(f[1]), width: number(f[2]), evenOdd: f[3] == "e", part: f[4],
                     joint: CGPoint(x: number(f[5]), y: number(f[6])), clip: f[7].isEmpty ? nil : path(f[7]), path: path(f[8]))
    }

    /// Absolute M L C Q Z, numbers apart by spaces.
    static func path(_ d: String) -> Path {
        var p = Path()
        var command: UInt8 = 0
        var n: [CGFloat] = []
        var digits: [UInt8] = []
        func flush() {
            guard !digits.isEmpty else { return }
            n.append(CGFloat(Double(String(decoding: digits, as: UTF8.self)) ?? 0))
            digits.removeAll(keepingCapacity: true)
        }
        func at(_ i: Int) -> CGPoint { CGPoint(x: n[i], y: n[i + 1]) }
        func draw() {
            flush()
            switch command {
            case UInt8(ascii: "M"): if n.count >= 2 { p.move(to: at(0)) }
            case UInt8(ascii: "L"): for i in stride(from: 0, to: n.count - 1, by: 2) { p.addLine(to: at(i)) }
            case UInt8(ascii: "C"): for i in stride(from: 0, to: n.count - 5, by: 6) { p.addCurve(to: at(i + 4), control1: at(i), control2: at(i + 2)) }
            case UInt8(ascii: "Q"): for i in stride(from: 0, to: n.count - 3, by: 4) { p.addQuadCurve(to: at(i + 2), control: at(i)) }
            case UInt8(ascii: "Z"): p.closeSubpath()
            default: break
            }
            n.removeAll(keepingCapacity: true)
        }
        for c in d.utf8 {
            switch c {
            case UInt8(ascii: "A")...UInt8(ascii: "Z"): draw(); command = c
            case UInt8(ascii: " "), UInt8(ascii: ","): flush()
            default: digits.append(c)
            }
        }
        draw()
        return p
    }
}

/// A drawing at a size: `width` or `height` (the other follows), or as large as fits. `alive`: a bird
/// blinks and gives a small wave now and then; still with animations off or under a UI test.
public struct DrawingView: View {
    let drawing: Drawing
    var width: CGFloat?
    var height: CGFloat?
    var alive: Bool
    @Environment(\.ownwingReducedMotion) private var reduced
    @State private var lid: CGFloat = 1
    @State private var wave: CGFloat = 0

    public init(_ drawing: Drawing, width: CGFloat? = nil, height: CGFloat? = nil, alive: Bool = false) {
        self.drawing = drawing; self.width = width; self.height = height; self.alive = alive
    }

    public var body: some View {
        DrawingCanvas(drawing: drawing, lid: lid, wave: wave)
            .aspectRatio(drawing.box.width / drawing.box.height, contentMode: .fit)
            .frame(width: width, height: height)
            .accessibilityHidden(true)
            .task(id: alive && !reduced) {
                guard alive, !reduced, drawing.moves, !OwnWingMotion.still else { return }
                await live()
            }
    }

    private func live() async {
        while !Task.isCancelled {
            try? await Task.sleep(for: .seconds(.random(in: 2.4...5)))
            if Task.isCancelled { break }
            withAnimation(.easeIn(duration: 0.08)) { lid = 0.08 }
            try? await Task.sleep(for: .milliseconds(110))
            withAnimation(.easeOut(duration: 0.12)) { lid = 1 }
            guard Bool.random() else { continue }
            try? await Task.sleep(for: .milliseconds(500))
            withAnimation(.easeInOut(duration: 0.22)) { wave = -7 }
            try? await Task.sleep(for: .milliseconds(230))
            withAnimation(.spring(duration: 0.5, bounce: 0.42)) { wave = 0 }
        }
        lid = 1; wave = 0
    }
}

private struct DrawingCanvas: View, Animatable {
    let drawing: Drawing
    var lid: CGFloat
    var wave: CGFloat

    var animatableData: AnimatablePair<CGFloat, CGFloat> {
        get { AnimatablePair(lid, wave) }
        set { lid = newValue.first; wave = newValue.second }
    }

    var body: some View {
        Canvas { context, size in
            let k = min(size.width / drawing.box.width, size.height / drawing.box.height)
            context.translateBy(x: (size.width - drawing.box.width * k) / 2, y: (size.height - drawing.box.height * k) / 2)
            context.scaleBy(x: k, y: k)
            context.translateBy(x: -drawing.box.minX, y: -drawing.box.minY)
            for s in drawing.shapes {
                var c = context
                if s.part == "eye", lid != 1 {
                    c.translateBy(x: s.joint.x, y: s.joint.y); c.scaleBy(x: 1, y: lid); c.translateBy(x: -s.joint.x, y: -s.joint.y)
                } else if s.part == "wing", wave != 0 {
                    c.translateBy(x: s.joint.x, y: s.joint.y); c.rotate(by: .degrees(wave)); c.translateBy(x: -s.joint.x, y: -s.joint.y)
                }
                if let clip = s.clip { c.clip(to: clip) }
                if let fill = s.fill { c.fill(s.path, with: .color(fill), style: FillStyle(eoFill: s.evenOdd)) }
                if let stroke = s.stroke, s.width > 0 { c.stroke(s.path, with: .color(stroke), style: StrokeStyle(lineWidth: s.width, lineCap: .round, lineJoin: .round)) }
            }
        }
    }
}
