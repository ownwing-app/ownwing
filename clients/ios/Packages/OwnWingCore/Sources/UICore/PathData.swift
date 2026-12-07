import Foundation

/// SVG path data as the `path` block takes it (packages/contracts/ui/README.md § 4.2): `M L H V C Q Z` and, from revision 3, `A`,
/// absolute and relative. Parsed into absolute segments in the path's own units; each arc becomes cubic Béziers by SVG 2's
/// Implementation Notes B.2.4 (endpoint to centre parameterisation, radii scaled up when too small, at most 90° a curve),
/// because SwiftUI's `addArc` takes a centre, not endpoints.
public enum UIPathData {
    public struct Point: Equatable, Sendable { public var x: Double, y: Double
        public init(_ x: Double, _ y: Double) { self.x = x; self.y = y } }

    public enum Segment: Equatable, Sendable {
        case move(Point)
        case line(Point)
        case quad(Point, control: Point)
        case cubic(Point, c1: Point, c2: Point)
        case close
    }

    public static func parse(_ d: String) -> [Segment] {
        let b = Array(d.utf8)
        var i = 0
        func ws() { while i < b.count, b[i] == 0x20 || b[i] == 0x2C || b[i] == 0x09 || b[i] == 0x0A || b[i] == 0x0D { i += 1 } }
        func isLetter(_ c: UInt8) -> Bool { (c >= 0x41 && c <= 0x5A) || (c >= 0x61 && c <= 0x7A) }
        func number() -> Double? {
            ws()
            let start = i
            if i < b.count, b[i] == 0x2B || b[i] == 0x2D { i += 1 }
            var digits = 0
            while i < b.count, b[i] >= 0x30, b[i] <= 0x39 { i += 1; digits += 1 }
            if i < b.count, b[i] == 0x2E { i += 1; while i < b.count, b[i] >= 0x30, b[i] <= 0x39 { i += 1; digits += 1 } }
            guard digits > 0 else { i = start; return nil }
            if i < b.count, b[i] == 0x65 || b[i] == 0x45 {
                var j = i + 1
                if j < b.count, b[j] == 0x2B || b[j] == 0x2D { j += 1 }
                var ed = 0
                while j < b.count, b[j] >= 0x30, b[j] <= 0x39 { j += 1; ed += 1 }
                if ed > 0 { i = j }
            }
            return Double(String(decoding: b[start..<i], as: UTF8.self))
        }
        func flag() -> Bool? {
            ws()
            guard i < b.count, b[i] == 0x30 || b[i] == 0x31 else { return nil }
            defer { i += 1 }
            return b[i] == 0x31
        }
        var out: [Segment] = []
        var cmd: UInt8 = 0
        var cur = Point(0, 0), start = Point(0, 0)
        ws()
        while i < b.count {
            if isLetter(b[i]) { cmd = b[i]; i += 1 } else if cmd == 0 { return out }
            let rel = cmd >= 0x61
            let up = rel ? cmd - 0x20 : cmd
            let ox = rel ? cur.x : 0, oy = rel ? cur.y : 0
            switch up {
            case 0x4D: // M
                guard let x = number(), let y = number() else { return out }
                cur = Point(ox + x, oy + y); start = cur; out.append(.move(cur)); cmd = rel ? 0x6C : 0x4C
            case 0x4C: // L
                guard let x = number(), let y = number() else { return out }
                cur = Point(ox + x, oy + y); out.append(.line(cur))
            case 0x48: // H
                guard let x = number() else { return out }
                cur = Point(ox + x, cur.y); out.append(.line(cur))
            case 0x56: // V
                guard let y = number() else { return out }
                cur = Point(cur.x, oy + y); out.append(.line(cur))
            case 0x43: // C
                guard let a = number(), let bb = number(), let c = number(), let e = number(), let x = number(), let y = number() else { return out }
                out.append(.cubic(Point(ox + x, oy + y), c1: Point(ox + a, oy + bb), c2: Point(ox + c, oy + e))); cur = Point(ox + x, oy + y)
            case 0x51: // Q
                guard let a = number(), let bb = number(), let x = number(), let y = number() else { return out }
                out.append(.quad(Point(ox + x, oy + y), control: Point(ox + a, oy + bb))); cur = Point(ox + x, oy + y)
            case 0x41: // A
                guard let rx = number(), let ry = number(), let rot = number(), let large = flag(), let sweep = flag(), let x = number(), let y = number() else { return out }
                let end = Point(ox + x, oy + y)
                out.append(contentsOf: arc(from: cur, rx: rx, ry: ry, rotation: rot, large: large, sweep: sweep, to: end))
                cur = end
            case 0x5A: // Z
                out.append(.close); cur = start
                ws()
                if i < b.count, !isLetter(b[i]) { return out }
            default: return out
            }
            ws()
        }
        return out
    }

    /// One elliptical arc as cubic Béziers (B.2.4 and its radius correction B.2.5): none for identical end points, a line for a zero radius.
    public static func arc(from p0: Point, rx rx0: Double, ry ry0: Double, rotation: Double, large: Bool, sweep: Bool, to p1: Point) -> [Segment] {
        if p0 == p1 { return [] }
        var rx = abs(rx0), ry = abs(ry0)
        if rx == 0 || ry == 0 { return [.line(p1)] }
        let phi = (rotation.truncatingRemainder(dividingBy: 360)) * Double.pi / 180
        let cosP = cos(phi), sinP = sin(phi)
        // step 1: (x1', y1')
        let dx2 = (p0.x - p1.x) / 2, dy2 = (p0.y - p1.y) / 2
        let x1p = cosP * dx2 + sinP * dy2
        let y1p = -sinP * dx2 + cosP * dy2
        // radius correction
        let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry)
        if lambda > 1 { let s = lambda.squareRoot(); rx *= s; ry *= s }
        // step 2: the centre in the rotated frame
        let rx2 = rx * rx, ry2 = ry * ry
        let num = rx2 * ry2 - rx2 * y1p * y1p - ry2 * x1p * x1p
        let den = rx2 * y1p * y1p + ry2 * x1p * x1p
        var coef = den == 0 ? 0 : (max(0, num) / den).squareRoot()
        if large == sweep { coef = -coef }
        let cxp = coef * (rx * y1p / ry)
        let cyp = coef * -(ry * x1p / rx)
        // step 3: the centre
        let cx = cosP * cxp - sinP * cyp + (p0.x + p1.x) / 2
        let cy = sinP * cxp + cosP * cyp + (p0.y + p1.y) / 2
        // step 4: start angle and extent
        func angle(_ ux: Double, _ uy: Double, _ vx: Double, _ vy: Double) -> Double {
            let dot = ux * vx + uy * vy
            let len = (ux * ux + uy * uy).squareRoot() * (vx * vx + vy * vy).squareRoot()
            var a = acos(max(-1, min(1, dot / len)))
            if ux * vy - uy * vx < 0 { a = -a }
            return a
        }
        let theta1 = angle(1, 0, (x1p - cxp) / rx, (y1p - cyp) / ry)
        var delta = angle((x1p - cxp) / rx, (y1p - cyp) / ry, (-x1p - cxp) / rx, (-y1p - cyp) / ry)
        if !sweep && delta > 0 { delta -= 2 * Double.pi } else if sweep && delta < 0 { delta += 2 * Double.pi }
        // at most 90° a curve
        let n = max(1, Int((abs(delta) / (Double.pi / 2) - 1e-9).rounded(.up)))
        let step = delta / Double(n)
        let t = 4.0 / 3.0 * tan(step / 4)
        var out: [Segment] = []
        var a = theta1
        func point(_ ang: Double) -> Point {
            let x = rx * cos(ang), y = ry * sin(ang)
            return Point(cosP * x - sinP * y + cx, sinP * x + cosP * y + cy)
        }
        func deriv(_ ang: Double) -> Point {
            let x = -rx * sin(ang), y = ry * cos(ang)
            return Point(cosP * x - sinP * y, sinP * x + cosP * y)
        }
        for k in 0..<n {
            let b = a + step
            let s = point(a), e = k == n - 1 ? p1 : point(b)
            let ds = deriv(a), de = deriv(b)
            out.append(.cubic(e, c1: Point(s.x + t * ds.x, s.y + t * ds.y), c2: Point(e.x - t * de.x, e.y - t * de.y)))
            a = b
        }
        return out
    }
}
