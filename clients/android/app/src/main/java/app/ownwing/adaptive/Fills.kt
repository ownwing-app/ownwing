package app.ownwing.adaptive

/** Fills: colours and gradients (packages/contracts/ui/README.md § 3): validity, and the ink rule. Pure, held to `fills` in vectors.json. */
object Fills {
    val TOKEN_NAMES = setOf(
        "accent", "accentSoft", "ink", "ink2", "ink3", "canvas", "surface", "surface2", "surface3", "line", "lineStrong",
        "primary", "primaryInk", "danger", "success", "warning", "clear",
        "red", "orange", "yellow", "green", "mint", "teal", "cyan", "blue", "indigo", "purple", "pink", "brown", "gray",
    )

    /** red, green, blue (0–255) and alpha (0–1) */
    data class Rgba(val r: Double, val g: Double, val b: Double, val a: Double)

    const val INK_THRESHOLD = 0.179

    enum class Ink(val ink: String, val ink2: String, val ink3: String) {
        Light("#FFFFFF", "#FFFFFFCC", "#FFFFFF99"),
        Dark("#000000", "#000000B3", "#0000008C"),
    }

    private val HEX = Regex("^#([0-9A-Fa-f]{6})([0-9A-Fa-f]{2})?$")

    fun parseHex(s: String): Rgba? {
        val m = HEX.matchEntire(s) ?: return null
        val n = m.groupValues[1].toInt(16)
        val a = if (m.groupValues[2].isNotEmpty()) m.groupValues[2].toInt(16) / 255.0 else 1.0
        return Rgba(((n shr 16) and 255).toDouble(), ((n shr 8) and 255).toDouble(), (n and 255).toDouble(), a)
    }

    fun isColorValue(v: Any?): Boolean = v is String && (v in TOKEN_NAMES || parseHex(v) != null)

    class Check(val ok: Boolean, val error: String? = null)
    private val OK = Check(true)
    private fun no(e: String) = Check(false, e)

    private fun num(v: Any?) = v is Double && v.isFinite()

    const val PATTERN_GAP = 6.0
    fun patternWidthDefault(kind: Any?) = if (kind == "dots") 2.0 else 1.5

    private fun checkPattern(p: Any?): Check {
        if (p !is Map<*, *>) return no("a pattern fill is {pattern: {kind, color, ...}}")
        for (k in p.keys) if (k !in setOf("kind", "color", "background", "angle", "gap", "width")) return no("$k isn't a pattern property")
        if (p["kind"] != "stripes" && p["kind"] != "dots" && p["kind"] != "grid") return no("kind is stripes, dots or grid")
        if (!isColorValue(p["color"])) return no("a pattern's color is a token or #RRGGBB[AA], never a gradient")
        if (p.containsKey("background") && !isColorValue(p["background"])) return no("a pattern's background is a token or #RRGGBB[AA]")
        if (p.containsKey("angle")) { val a = p["angle"]; if (!(num(a) && Math.abs(a as Double) <= 3600)) return no("angle is a number from -3600 to 3600") }
        if (p.containsKey("gap")) { val g = p["gap"]; if (!(num(g) && (g as Double) >= 2 && g <= 64)) return no("gap is from 2 to 64") }
        val gap = (p["gap"] as? Double) ?: PATTERN_GAP
        if (p.containsKey("width")) { val w = p["width"]; if (!(num(w) && (w as Double) >= 0.5 && w <= gap)) return no("width is from 0.5 to the gap") }
        return OK
    }

    /** An evaluated fill: a colour, or `{gradient: {...}}`; a renderer draws nothing for one that isn't ok. */
    fun check(v: Any?): Check {
        if (v is String) return if (isColorValue(v)) OK else no("not a colour token or #RRGGBB[AA]")
        if (v !is Map<*, *>) return no("not a colour or a gradient")
        if (v.size == 1 && v.containsKey("pattern")) return checkPattern(v["pattern"])
        val g = v["gradient"]
        if (v.size != 1 || g !is Map<*, *>) return no("a gradient fill is {gradient: {...}}")
        val kind = g["kind"]
        if (kind != "linear" && kind != "radial") return no("kind is linear or radial")
        val allowed = if (kind == "linear") setOf("kind", "angle", "stops") else setOf("kind", "center", "radius", "stops")
        for (k in g.keys) if (k !in allowed) return no("$k doesn't go with $kind")
        if (g.containsKey("angle")) { val a = g["angle"]; if (!(num(a) && Math.abs(a as Double) <= 3600)) return no("angle is a number from -3600 to 3600") }
        if (g.containsKey("radius")) { val r = g["radius"]; if (!(num(r) && (r as Double) > 0 && r <= 4)) return no("radius is above 0 and at most 4") }
        if (g.containsKey("center")) {
            val c = g["center"]
            if (c !is Map<*, *> || c.keys.any { it != "x" && it != "y" } || listOf("x", "y").any { k -> c.containsKey(k) && !(num(c[k]) && (c[k] as Double) in 0.0..1.0) }) return no("center is {x, y} from 0 to 1")
        }
        val stops = g["stops"] as? List<*>
        if (stops == null || stops.size < 2 || stops.size > 8) return no("a gradient has 2 to 8 stops")
        var last = 0.0
        for (s in stops) {
            if (s !is Map<*, *> || s.keys.any { it != "color" && it != "at" }) return no("a stop is {color, at}")
            if (!isColorValue(s["color"])) return no("a stop's color is a token or #RRGGBB[AA]")
            val at = s["at"]
            if (!(num(at) && (at as Double) in 0.0..1.0)) return no("a stop's at is from 0 to 1")
            if (at < last) return no("stops go in order of at")
            last = at
        }
        return OK
    }

    fun relativeLuminance(r: Double, g: Double, b: Double): Double {
        fun lin(c: Double): Double { val x = c / 255; return if (x <= 0.04045) x / 12.92 else Math.pow((x + 0.055) / 1.055, 2.4) }
        return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
    }

    /** A colour with alpha below 1 is mixed over [backdrop] first. */
    fun colorLuminance(c: Rgba, backdrop: Rgba): Double {
        fun mix(x: Double, y: Double) = x * c.a + y * (1 - c.a)
        return relativeLuminance(mix(c.r, backdrop.r), mix(c.g, backdrop.g), mix(c.b, backdrop.b))
    }

    /** The average luminance along the stops (a solid colour is a one-colour gradient); null when a colour can't be resolved or the fill is invalid. */
    fun luminance(fill: Any?, resolve: (String) -> Rgba?, backdrop: Rgba): Double? {
        if (!check(fill).ok) return null
        if (fill is String) return resolve(fill)?.let { colorLuminance(it, backdrop) }
        if ((fill as Map<*, *>).containsKey("pattern")) {
            val bg = resolve((fill["pattern"] as Map<*, *>)["background"] as? String ?: "clear") ?: return null
            return colorLuminance(bg, backdrop)
        }
        val stops = ((fill as Map<*, *>)["gradient"] as Map<*, *>)["stops"] as List<*>
        val ats = ArrayList<Double>(); val ls = ArrayList<Double>()
        for (s in stops) {
            s as Map<*, *>
            val c = resolve(s["color"] as String) ?: return null
            ats += s["at"] as Double; ls += colorLuminance(c, backdrop)
        }
        var sum = ats[0] * ls[0]
        for (i in 0 until stops.size - 1) sum += (ats[i + 1] - ats[i]) * ((ls[i] + ls[i + 1]) / 2)
        sum += (1 - ats.last()) * ls.last()
        return sum
    }

    fun inkOn(fill: Any?, resolve: (String) -> Rgba?, backdrop: Rgba): Ink? = luminance(fill, resolve, backdrop)?.let { if (it > INK_THRESHOLD) Ink.Dark else Ink.Light }

    fun isGradient(v: Any?): Boolean = v is Map<*, *> && v.containsKey("gradient")
    fun isPattern(v: Any?): Boolean = v is Map<*, *> && v.containsKey("pattern")

    /** Stops for a renderer that blends straight alpha: where two neighbours differ in alpha, steps in between that
     * interpolate with alpha premultiplied (what CSS does), so a fade to transparent doesn't turn grey. */
    fun premultipliedStops(stops: List<Pair<Double, Rgba>>, steps: Int = 16): List<Pair<Double, Rgba>> {
        val out = ArrayList<Pair<Double, Rgba>>()
        for (i in stops.indices) {
            out += stops[i]
            if (i + 1 >= stops.size) break
            val (at0, c0) = stops[i]; val (at1, c1) = stops[i + 1]
            if (Math.abs(c0.a - c1.a) < 1e-4 || at1 <= at0) continue
            for (k in 1 until steps) {
                val t = k.toDouble() / steps
                val a = c0.a + (c1.a - c0.a) * t
                val pr = c0.r * c0.a + (c1.r * c1.a - c0.r * c0.a) * t
                val pg = c0.g * c0.a + (c1.g * c1.a - c0.g * c0.a) * t
                val pb = c0.b * c0.a + (c1.b * c1.a - c0.b * c0.a) * t
                out += (at0 + (at1 - at0) * t) to (if (a > 1e-6) Rgba(pr / a, pg / a, pb / a, a) else Rgba(c0.r, c0.g, c0.b, 0.0))
            }
        }
        return out
    }

    /** The two ends of a linear gradient's line in a [w] x [h] box (README § 3): through the middle, `|w sin a| + |h cos a|` long;
     * the angle mirrors as `360 - angle` in right-to-left. Returns x0, y0, x1, y1. */
    fun linearLine(angle: Double, w: Double, h: Double, rtl: Boolean): DoubleArray {
        val a = Math.toRadians(if (rtl) 360 - angle else angle)
        val dx = Math.sin(a); val dy = -Math.cos(a)
        val len = Math.abs(w * dx) + Math.abs(h * dy)
        val cx = w / 2; val cy = h / 2
        return doubleArrayOf(cx - dx * len / 2, cy - dy * len / 2, cx + dx * len / 2, cy + dy * len / 2)
    }
}
