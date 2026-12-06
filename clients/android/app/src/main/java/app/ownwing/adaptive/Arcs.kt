package app.ownwing.adaptive

/** SVG elliptical arcs as cubic Béziers (SVG 2 Implementation Notes B.2.4), at most 90° per curve (README § 4.12.4). Pure, tested. */
object Arcs {
    /** One cubic: two control points then the end point. */
    class Cubic(val x1: Double, val y1: Double, val x2: Double, val y2: Double, val x: Double, val y: Double)

    /** The curves of the arc from (x0, y0) to (x, y). An empty list when the points coincide (no arc), null for a line (a zero radius). */
    fun cubics(x0: Double, y0: Double, rxIn: Double, ryIn: Double, rotation: Double, large: Boolean, sweep: Boolean, x: Double, y: Double): List<Cubic>? {
        if (x0 == x && y0 == y) return emptyList()
        var rx = Math.abs(rxIn); var ry = Math.abs(ryIn)
        if (rx == 0.0 || ry == 0.0) return null
        val phi = Math.toRadians(rotation % 360.0)
        val cosP = Math.cos(phi); val sinP = Math.sin(phi)
        val dx2 = (x0 - x) / 2; val dy2 = (y0 - y) / 2
        val x1p = cosP * dx2 + sinP * dy2
        val y1p = -sinP * dx2 + cosP * dy2
        val lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry)
        if (lambda > 1) { val s = Math.sqrt(lambda); rx *= s; ry *= s }
        val num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p
        val den = rx * rx * y1p * y1p + ry * ry * x1p * x1p
        var coef = if (den == 0.0) 0.0 else Math.sqrt(Math.max(0.0, num / den))
        if (large == sweep) coef = -coef
        val cxp = coef * (rx * y1p / ry)
        val cyp = coef * -(ry * x1p / rx)
        val cx = cosP * cxp - sinP * cyp + (x0 + x) / 2
        val cy = sinP * cxp + cosP * cyp + (y0 + y) / 2
        val theta1 = Math.atan2((y1p - cyp) / ry, (x1p - cxp) / rx)
        val theta2 = Math.atan2((-y1p - cyp) / ry, (-x1p - cxp) / rx)
        var delta = theta2 - theta1
        if (sweep && delta < 0) delta += 2 * Math.PI
        if (!sweep && delta > 0) delta -= 2 * Math.PI
        val n = Math.max(1, Math.ceil(Math.abs(delta) / (Math.PI / 2) - 1e-9).toInt())
        val step = delta / n
        val t = 4.0 / 3.0 * Math.tan(step / 4)
        val out = ArrayList<Cubic>(n)
        var a = theta1
        for (i in 0 until n) {
            val b = a + step
            val cosA = Math.cos(a); val sinA = Math.sin(a); val cosB = Math.cos(b); val sinB = Math.sin(b)
            // endpoints and tangents on the unit circle, then scaled, rotated and moved
            fun px(ux: Double, uy: Double) = cosP * rx * ux - sinP * ry * uy + cx
            fun py(ux: Double, uy: Double) = sinP * rx * ux + cosP * ry * uy + cy
            val last = i == n - 1
            out += Cubic(
                px(cosA - t * sinA, sinA + t * cosA), py(cosA - t * sinA, sinA + t * cosA),
                px(cosB + t * sinB, sinB - t * cosB), py(cosB + t * sinB, sinB - t * cosB),
                if (last) x else px(cosB, sinB), if (last) y else py(cosB, sinB),
            )
            a = b
        }
        return out
    }
}
