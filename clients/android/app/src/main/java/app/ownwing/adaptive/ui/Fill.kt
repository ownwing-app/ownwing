package app.ownwing.adaptive.ui

import androidx.compose.foundation.background
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.LinearGradientShader
import androidx.compose.ui.graphics.RadialGradientShader
import androidx.compose.ui.graphics.Shader
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.TileMode
import app.ownwing.adaptive.Fills
import androidx.compose.material3.ColorScheme
import app.ownwing.adaptive.doc.Block

/** The ink the current region takes (README § 3, the ink rule): set by a block or button whose `background` is a gradient; null otherwise. */
val LocalInk = compositionLocalOf<Fills.Ink?> { null }

fun Color.toRgba() = Fills.Rgba(red * 255.0, green * 255.0, blue * 255.0, alpha.toDouble())
private fun Fills.Rgba.toColor() = Color((r / 255).toFloat().coerceIn(0f, 1f), (g / 255).toFloat().coerceIn(0f, 1f), (b / 255).toFloat().coerceIn(0f, 1f), a.toFloat().coerceIn(0f, 1f))

/** A gradient with its stops resolved in the current appearance, drawn as a Compose shader sized to the box it fills. */
class GradientBrush(
    private val linear: Boolean, private val angle: Double, private val cx: Double, private val cy: Double, private val radius: Double,
    private val stops: List<Pair<Double, Fills.Rgba>>, private val rtl: Boolean, private val box: Size? = null,
) : ShaderBrush() {
    private val colors = stops.map { it.second.toColor() }
    private val ats = stops.map { it.first.toFloat() }

    /** The same gradient over [size] whatever the draw scope's size is (a mark's own box). */
    fun over(size: Size) = GradientBrush(linear, angle, cx, cy, radius, stops, rtl, size)

    override fun createShader(size: Size): Shader {
        val s = box ?: size
        val w = s.width.toDouble(); val h = s.height.toDouble()
        if (linear) {
            val l = Fills.linearLine(angle, w, h, rtl)
            return LinearGradientShader(Offset(l[0].toFloat(), l[1].toFloat()), Offset(l[2].toFloat(), l[3].toFloat()), colors, ats, TileMode.Clamp)
        }
        val x = (if (rtl) 1 - cx else cx) * w
        return RadialGradientShader(Offset(x.toFloat(), (cy * h).toFloat()), Math.max(1e-3, radius * Math.max(w, h)).toFloat(), colors, ats, TileMode.Clamp)
    }
}

/** A fill as drawn: a colour or a gradient. */
class ResolvedFill(val solid: Color?, val gradient: GradientBrush?, private val raw: Any?, private val p: ColorScheme, private val accent: Color?, val pattern: PatternPaint? = null) {
    val isGradient get() = gradient != null
    val isPattern get() = pattern != null
    /** One colour for what can't take a gradient (a legend swatch, the chart's points): the solid, or the first stop. */
    val color: Color get() = solid ?: pattern?.color ?: firstStop
    private var firstStop: Color = Color.Transparent
    fun brush(box: Size? = null): Brush = if (gradient != null) (if (box != null) gradient.over(box) else gradient) else SolidColor(solid ?: Color.Transparent)

    /** Which ink the gradient asks for (the ink rule), else null. */
    fun ink(): Fills.Ink? {
        if (gradient == null && pattern == null) return null
        val backdrop = (Tokens.color("surface", p, accent) ?: Color.White).toRgba()
        return Fills.inkOn(raw, { s -> Tokens.color(s, p, accent)?.toRgba() }, backdrop)
    }
    internal fun withFirst(c: Color) = also { firstStop = c }
}

/** An evaluated fill value (README § 3): a colour (token or hex) or `{gradient}`; null (draw nothing) for anything else. */
fun resolveFill(v: Any?, p: ColorScheme, accent: Color?, rtl: Boolean): ResolvedFill? {
    if (v is String) return Tokens.color(v, p, accent)?.let { ResolvedFill(it, null, v, p, accent) }
    if (!Fills.check(v).ok) return null
    if (Fills.isPattern(v)) {
        val pt = (v as Map<*, *>)["pattern"] as Map<*, *>
        val kind = pt["kind"] as String
        val paint = PatternPaint(
            kind, Tokens.color(pt["color"], p, accent) ?: return null, Tokens.color(pt["background"] ?: "clear", p, accent) ?: Color.Transparent,
            (pt["angle"] as? Double) ?: 45.0, ((pt["gap"] as? Double) ?: Fills.PATTERN_GAP).toFloat(), ((pt["width"] as? Double) ?: Fills.patternWidthDefault(kind)).toFloat(), rtl,
        )
        return ResolvedFill(null, null, v, p, accent, paint)
    }
    val g = (v as Map<*, *>)["gradient"] as Map<*, *>
    val stops = (g["stops"] as List<*>).map { s -> s as Map<*, *>; (s["at"] as Double) to (Tokens.color(s["color"], p, accent) ?: return null).toRgba() }
    val linear = g["kind"] == "linear"
    val center = g["center"] as? Map<*, *>
    val brush = GradientBrush(
        linear, (g["angle"] as? Double) ?: 180.0, (center?.get("x") as? Double) ?: 0.5, (center?.get("y") as? Double) ?: 0.5, (g["radius"] as? Double) ?: 0.5,
        Fills.premultipliedStops(stops), rtl,
    )
    return ResolvedFill(null, brush, v, p, accent).withFirst(stops[0].second.toColor())
}

fun Ctx.fill(b: Block, key: String, pal: ColorScheme, rtl: Boolean): ResolvedFill? = if (b.has(key)) resolveFill(this.p(b, key), pal, host.accent, rtl) else null

fun Modifier.fillBackground(f: ResolvedFill, shape: Shape): Modifier = when {
    f.solid != null -> background(f.solid, shape)
    f.pattern != null -> drawBehind {
        val outline = shape.createOutline(size, layoutDirection, this)
        val path = Path().apply { when (outline) { is Outline.Rounded -> addRoundRect(outline.roundRect); is Outline.Rectangle -> addRect(outline.rect); is Outline.Generic -> addPath(outline.path) } }
        drawPattern(f.pattern, path, androidx.compose.ui.geometry.Rect(Offset.Zero, size))
    }
    else -> background(f.brush(), shape)
}

/** A pattern fill (README § 3): its look, resolved in the current appearance. Angle 0 is toward the top, clockwise; mirrored in right-to-left. */
class PatternPaint(val kind: String, val color: Color, val background: Color, val angle: Double, val gap: Float, val width: Float, val rtl: Boolean)

/** Draws [p] clipped to [clip], anchored to the top-start corner of [bounds] (mirrored in right-to-left), at the device's resolution. */
fun DrawScope.drawPattern(p: PatternPaint, clip: Path, bounds: androidx.compose.ui.geometry.Rect) {
    val d = density
    clipPath(clip) {
        if (p.background.alpha > 0f) drawRect(p.background, bounds.topLeft, bounds.size)
        withTransform({ if (p.rtl) scale(-1f, 1f, bounds.center) }) {
            val gap = p.gap * d; val w = p.width * d
            val ox = bounds.left; val oy = bounds.top
            val bw = bounds.width; val bh = bounds.height
            fun lines(angle: Double) {
                val a = Math.toRadians(angle)
                val dx = Math.sin(a).toFloat(); val dy = (-Math.cos(a)).toFloat()
                val nx = -dy; val ny = dx
                // the box's corners along the normal, relative to its top-start corner
                val ts = listOf(0f, bw * nx, bh * ny, bw * nx + bh * ny)
                val lo = Math.floor((ts.min() / gap).toDouble()).toInt() - 1
                val hi = Math.ceil((ts.max() / gap).toDouble()).toInt() + 1
                val len = Math.hypot(bw.toDouble(), bh.toDouble()).toFloat() * 2
                for (k in lo..hi) {
                    val t = (k + 0.5f) * gap
                    val cx = ox + nx * t; val cy = oy + ny * t
                    // a point on this line nearest the box's centre, so the segment spans it
                    val mx = bw / 2; val my = bh / 2
                    val along = (mx - nx * t) * dx + (my - ny * t) * dy
                    val px = cx + dx * along; val py = cy + dy * along
                    drawLine(p.color, Offset(px - dx * len, py - dy * len), Offset(px + dx * len, py + dy * len), strokeWidth = w)
                }
            }
            when (p.kind) {
                "stripes" -> lines(p.angle)
                "grid" -> { lines(p.angle); lines(p.angle + 90) }
                else -> {
                    val cols = Math.ceil((bw / gap).toDouble()).toInt(); val rows = Math.ceil((bh / gap).toDouble()).toInt()
                    for (i in 0 until cols) for (j in 0 until rows) drawCircle(p.color, w / 2, Offset(ox + (i + 0.5f) * gap, oy + (j + 0.5f) * gap))
                }
            }
        }
    }
}

/** The colour scheme with `ink`, `ink2` and `ink3` replaced where a gradient region has chosen its ink. */
fun ColorScheme.withInk(ink: Fills.Ink?): ColorScheme {
    if (ink == null) return this
    fun hex(s: String) = Tokens.color(s, this, null)!!
    return copy(onSurface = hex(ink.ink), onSurfaceVariant = hex(ink.ink2), outline = hex(ink.ink3))
}

/** The ink on an accent-filled control (README § 2 `accent`, § 3): black above the 0.179 luminance threshold, else white. */
fun inkOnAccent(accent: Color): Color = if (Fills.relativeLuminance(accent.red * 255.0, accent.green * 255.0, accent.blue * 255.0) > Fills.INK_THRESHOLD) Color.Black else Color.White
