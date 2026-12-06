@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

package app.ownwing.adaptive.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import app.ownwing.ui.isDark
import com.materialkolor.hct.Hct
import androidx.compose.ui.graphics.toArgb
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.background
import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.expr.Dates
import app.ownwing.adaptive.expr.Evaluator
import app.ownwing.adaptive.expr.Values

private class Pt(val x: Any?, val xv: Double, val y: Double, val series: String)

/**
 * The series colours when the document names none: the scheme's primary, tertiary and secondary, then the primary's hue
 * turned in steps of 60 degrees at a mid tone (readable on `surface` in light and dark).
 */
private fun schemeSeries(p: androidx.compose.material3.ColorScheme, i: Int): Color {
    val base = listOf(p.primary, p.tertiary, p.secondary)
    if (i < base.size) return base[i]
    val h = Hct.fromInt(p.primary.toArgb())
    return Color(Hct.from((h.hue + 60.0 * (i - 2)) % 360.0, 48.0, if (p.isDark) 75.0 else 45.0).toInt())
}

/** A bar whose top corners are round (the bottom stays on the baseline, so stacked segments meet). */
private fun barPath(x: Float, top: Float, w: Float, h: Float, r: Float, roundTop: Boolean = true): Path {
    val c = if (roundTop) CornerRadius(Math.min(r, Math.min(w / 2, h))) else CornerRadius.Zero
    return Path().apply { addRoundRect(RoundRect(x, top, x + w, top + h, c, c, CornerRadius.Zero, CornerRadius.Zero)) }
}

/** `chart`: line, bar, area and pie drawn on a `Canvas` (README § 4.3). */
@Composable
fun ChartBlock(b: Block, ctx: Ctx) {
    val p = palette()
    val kind = ctx.str(b, "kind") ?: "line"
    val data = ctx.p(b, "data") as? List<*> ?: emptyList<Any?>()
    val xType = if (!b.has("x")) "number" else ctx.str(b, "xType") ?: "category"
    val stacked = ctx.bool(b, "stacked")
    val legend = ctx.bool(b, "legend")
    val compact = ctx.bool(b, "compact")
    val height = (ctx.num(b, "height") ?: if (compact) 40.0 else 220.0).dp
    val colorNames: List<Any?>? = (ctx.p(b, "colors") as? List<*>)?.filter { it is String || it is Map<*, *> }?.takeIf { it.isNotEmpty() }
    val rtl = androidx.compose.ui.platform.LocalLayoutDirection.current == androidx.compose.ui.unit.LayoutDirection.Rtl
    val yFormat = ctx.p(b, "yFormat") as? Map<*, *>
    val label = ((b["a11y"] as? Map<*, *>)?.get("label"))?.let { ctx.v(it) as? String }
    val axisInk = p.onSurfaceVariant
    val line = p.outlineVariant
    val measurer = rememberTextMeasurer()
    val density = LocalDensity.current

    val cats = ArrayList<Any?>()
    val series = ArrayList<String>()
    val pts = ArrayList<Pt>()
    data.forEachIndexed { i, item ->
        val c = ctx.child("item" to item, "index" to i.toDouble())
        val x = if (b.has("x")) c.v(b["x"]) else i.toDouble()
        val y = (c.v(b["y"]) as? Double) ?: return@forEachIndexed
        val s = b["series"]?.let { c.v(it) }?.let { Values.str(it) } ?: ""
        if (s !in series) series.add(s)
        val xv = when (xType) {
            "date" -> (Dates.parse(x) as? Dates.Parsed.Date)?.f?.let { Dates.daysFromCivil(it.y, it.mo, it.d).toDouble() }
                ?: (Dates.parse(x) as? Dates.Parsed.Local)?.f?.let { Dates.daysFromCivil(it.y, it.mo, it.d).toDouble() }
                ?: (Dates.parse(x) as? Dates.Parsed.Instant)?.ms?.let { it / 86400000.0 } ?: 0.0
            "number" -> (x as? Double) ?: 0.0
            else -> { val k = cats.indexOfFirst { Values.equal(it, x) }; if (k >= 0) k.toDouble() else { cats.add(x); (cats.size - 1).toDouble() } }
        }
        pts.add(Pt(x, xv, y, s))
    }
    fun fillOf(i: Int): ResolvedFill = (colorNames?.let { resolveFill(it[i % it.size], p, ctx.host.accent, rtl) })
        ?: schemeSeries(p, i).let { ResolvedFill(it, null, "accent", p, ctx.host.accent) }
    fun colorOf(i: Int) = fillOf(i).color
    fun DrawScope.fillPath(path: Path, f: ResolvedFill, alpha: Float = 1f, style: androidx.compose.ui.graphics.drawscope.DrawStyle = Fill) {
        if (f.solid != null) { drawPath(path, f.solid.copy(alpha = f.solid.alpha * alpha), style = style); return }
        if (f.pattern != null) {
            if (style is Stroke) drawPath(path, f.pattern.color, style = style)
            else drawPattern(f.pattern, path, path.getBounds())
            return
        }
        val bb = path.getBounds()
        val moved = Path().apply { addPath(path, Offset(-bb.left, -bb.top)) }
        translate(bb.left, bb.top) { drawPath(moved, f.brush(Size(Math.max(1f, bb.width), Math.max(1f, bb.height))), style = style) }
    }
    fun fmt(v: Double): String {
        if (yFormat == null) return Values.str(v)
        val r = Evaluator.evaluate("formatNumber(v, o)", mapOf("v" to v, "o" to yFormat), ctx.model.env)
        return r.value as? String ?: Values.str(v)
    }
    fun fmtX(x: Any?): String = when (xType) {
        "date" -> (Evaluator.evaluate("formatDate(v, 'dayMonth')", mapOf("v" to x), ctx.model.env).value as? String) ?: Values.str(x)
        else -> Values.str(x)
    }
    val desc = (label ?: "") + ": " + pts.take(12).joinToString(", ") { fmtX(it.x) + " " + fmt(it.y) }
    val sem = Modifier.semantics { contentDescription = desc }
    val ink = MaterialTheme.typography.labelSmall.copy(color = axisInk)

    Column(sem, verticalArrangement = Arrangement.spacedBy(if (compact) 0.dp else 8.dp)) {
        if (kind == "gauge") { GaugeChart(b, ctx, height, ::fillOf, ::fmt); return@Column }
        if (kind == "pie" || kind == "donut") {
            val totals = LinkedHashMap<String, Double>()
            for (pt in pts) totals[Values.str(pt.x)] = (totals[Values.str(pt.x)] ?: 0.0) + Math.max(0.0, pt.y)
            val sum = totals.values.sum()
            val inner = if (kind == "donut") ((ctx.num(b, "innerRadius") ?: 0.6).coerceIn(0.0, 0.9)).toFloat() else 0f
            val centerText = if (kind == "donut") ctx.str(b, "centerText") else null
            val dir = if (rtl) -1f else 1f
            val names = totals.keys.toList()
            val sweeps = totals.values.map { if (sum > 0) (it / sum * 360).toFloat() else 0f }
            var sel by remember(pts) { mutableStateOf<Int?>(null) }
            // the block's `height` (the frame's too) holds the legend as well: the pie gives it room
            val plotH = if (legend && !compact) (height - 36.dp - 20.dp * ((totals.size - 1) / 3)).coerceAtLeast(60.dp) else height
            Box(Modifier.fillMaxWidth().height(plotH), contentAlignment = Alignment.Center) {
                Canvas(Modifier.fillMaxWidth().height(plotH).let { m ->
                    if (compact) m else m.pointerInput(sweeps, inner, rtl) {
                        detectTapGestures { pos ->
                            val d = Math.min(size.width, size.height).toFloat()
                            val dx = pos.x - size.width / 2f; val dy = pos.y - size.height / 2f
                            val dist = Math.hypot(dx.toDouble(), dy.toDouble()).toFloat()
                            if (dist > d / 2 || dist < d / 2 * inner) { sel = null; return@detectTapGestures }
                            var ang = Math.toDegrees(Math.atan2(dy.toDouble(), dx.toDouble())).toFloat() + 90f
                            if (dir < 0) ang = -ang
                            ang = ((ang % 360f) + 360f) % 360f
                            var acc = 0f; var hit: Int? = null
                            sweeps.forEachIndexed { i, w -> if (hit == null && ang >= acc && ang < acc + w) hit = i; acc += w }
                            sel = if (hit == sel) null else hit
                        }
                    }
                }) {
                    val d = Math.min(size.width, size.height)
                    val tl = Offset((size.width - d) / 2, (size.height - d) / 2)
                    val r = d / 2; val ri = r * inner
                    val c = Offset(size.width / 2, size.height / 2)
                    var start = -90f
                    if (sum <= 0.0 && inner > 0f) {
                        drawCircle(p.surfaceContainerHighest, (r + ri) / 2, c, style = Stroke(r - ri))
                    }
                    sweeps.forEachIndexed { i, sweep ->
                        val f = fillOf(i)
                        val alpha = if (sel != null && sel != i) 0.4f else 1f
                        val a0 = start * dir
                        if (inner > 0f) {
                            // a ring of round-capped arcs with a gap between them (M3's donut)
                            val sw = r - ri; val rm = (r + ri) / 2
                            val rect = androidx.compose.ui.geometry.Rect(c.x - rm, c.y - rm, c.x + rm, c.y + rm)
                            val gapDeg = Math.toDegrees((3.dp.toPx() / rm).toDouble()).toFloat()
                            val capDeg = Math.toDegrees((sw / 2 / rm).toDouble()).toFloat()
                            val full = sweep >= 359.99f
                            val round = !full && sweep > 2 * capDeg + gapDeg + 4f
                            val from = if (full) 0f else if (round) gapDeg / 2 + capDeg else gapDeg / 2
                            val span = if (full) 359.99f else if (round) sweep - gapDeg - 2 * capDeg else Math.max(0.5f, sweep - gapDeg)
                            val path = Path().apply { arcTo(rect, (start + from) * dir, span * dir, true) }
                            fillPath(path, f, alpha, Stroke(sw, cap = if (round) StrokeCap.Round else StrokeCap.Butt))
                        } else if (sweep > 0f) {
                            val path = Path().apply {
                                moveTo(c.x, c.y)
                                arcTo(androidx.compose.ui.geometry.Rect(tl, Size(d, d)), a0, sweep * dir, false)
                                close()
                            }
                            fillPath(path, f, alpha)
                            if (!compact && sweeps.size > 1) drawPath(path, p.surface, style = Stroke(width = 2.dp.toPx(), join = androidx.compose.ui.graphics.StrokeJoin.Round))
                        }
                        start += sweep
                    }
                }
                if (!centerText.isNullOrEmpty() && sel == null) Text(centerText, color = p.onSurface, style = MaterialTheme.typography.titleMedium, maxLines = 2, textAlign = androidx.compose.ui.text.style.TextAlign.Center, modifier = Modifier.fillMaxWidth(inner.coerceAtLeast(0.3f) * 0.8f))
                sel?.let { i -> if (i in names.indices) Tooltip(names[i] + "  " + fmt(totals.values.elementAt(i)), Modifier.align(Alignment.TopCenter)) }
            }
            if (legend && !compact) LegendRow(names) { colorOf(it) }
            return@Column
        }
        val ys = pts.map { it.y }
        var lo = (ctx.num(b, "yMin")) ?: if (compact && kind != "bar") (ys.minOrNull() ?: 0.0) else if (kind == "line") (ys.minOrNull() ?: 0.0).coerceAtMost(0.0).let { Math.min(it, ys.minOrNull() ?: 0.0) } else 0.0
        var hi = (ctx.num(b, "yMax")) ?: run {
            if (stacked && kind == "bar") {
                val sums = HashMap<Double, Double>()
                for (pt in pts) sums[pt.xv] = (sums[pt.xv] ?: 0.0) + pt.y
                sums.values.maxOrNull() ?: 1.0
            } else ys.maxOrNull() ?: 1.0
        }
        if (hi <= lo) hi = lo + 1
        val step = niceStep((hi - lo) / 4)
        if (!compact) {
            if (ctx.num(b, "yMax") == null) hi = Math.ceil(hi / step) * step
            if (ctx.num(b, "yMin") == null) lo = Math.floor(lo / step) * step
        }
        val ticks = generateSequence(lo) { it + step }.takeWhile { it <= hi + 1e-9 }.toList()
        val xs = pts.map { it.xv }
        val xmin = xs.minOrNull() ?: 0.0
        val xmax = xs.maxOrNull() ?: 1.0
        val ordered = kind != "bar" && xType != "category"
        // a bar chart gives each distinct x its own slot, in order, whatever its type (a date's bars too, as on the web)
        val barXs = if (kind == "bar" && xType != "category") pts.map { it.xv }.distinct().sorted() else emptyList()
        val n = Math.max(1, if (barXs.isNotEmpty()) barXs.size else cats.size)
        var sel by remember(pts) { mutableStateOf<Int?>(null) }
        var box by remember { mutableStateOf(IntSize.Zero) }
        val dp = density.density
        // the plot's geometry for a canvas of [size]: shared by the drawing, the tap and the tooltip
        fun geo(size: Size): Geo {
            val labelW = if (compact) 0 else ticks.maxOfOrNull { measurer.measure(fmt(it), ink).size.width } ?: 0
            val padL = if (compact) 2 * dp else labelW + 8 * dp; val padB = if (compact) 2 * dp else 20 * dp; val padT = if (compact) 2 * dp else 6 * dp; val padR = if (compact) 2 * dp else 8 * dp
            return Geo(padL, padT, size.width - padL - padR, size.height - padB - padT, padB)
        }
        fun yPix(g: Geo, v: Double) = (g.padT + g.h - ((v - lo) / (hi - lo) * g.h)).toFloat()
        fun xPix(g: Geo, xv: Double): Float = if (xType == "category") (g.padL + g.w * (xv + 0.5) / n).toFloat() else if (barXs.isNotEmpty()) (g.padL + g.w * (barXs.indexOf(xv) + 0.5) / n).toFloat() else if (xmax == xmin) (g.padL + g.w / 2).toFloat() else (g.padL + g.w * (xv - xmin) / (xmax - xmin)).toFloat()
        // the stacked segment that tops each column (only it has round corners)
        val topOfStack = HashMap<Double, Pt>().also { m -> for (pt in pts) m[pt.xv] = pt }
        Box(Modifier.fillMaxWidth().height(height).onSizeChanged { box = it }) {
        Canvas(Modifier.fillMaxSize().let { m ->
            if (compact) m else m.pointerInput(pts, ticks, kind) {
                detectTapGestures { pos ->
                    val g = geo(Size(size.width.toFloat(), size.height.toFloat()))
                    var best = -1; var bd = Float.MAX_VALUE
                    pts.forEachIndexed { i, q ->
                        val dd = Math.abs(xPix(g, q.xv) - pos.x) + Math.abs(yPix(g, if (stacked) q.y else q.y) - pos.y) * 0.02f
                        if (dd < bd) { bd = dd; best = i }
                    }
                    sel = if (best < 0 || best == sel) null else best
                }
            }
        }) {
            val g = geo(size)
            if (!compact) for (tk in ticks) {
                drawLine(line, Offset(g.padL, yPix(g, tk)), Offset(size.width - 8 * dp, yPix(g, tk)), 1.dp.toPx())
                val tl = measurer.measure(fmt(tk), ink)
                drawText(tl, topLeft = Offset(g.padL - 6.dp.toPx() - tl.size.width, yPix(g, tk) - tl.size.height / 2f))
            }
            // x labels: as many as fit
            val xl: List<Pair<Double, Any?>> = if (xType == "category") cats.mapIndexed { i, c -> i.toDouble() to c } else pts.sortedBy { it.xv }.distinctBy { it.xv }.map { it.xv to it.x }
            val every = Math.max(1, Math.ceil(xl.size / 6.0).toInt())
            if (!compact) xl.forEachIndexed { i, (xv, x) ->
                if (i % every != 0) return@forEachIndexed
                val tl = measurer.measure(fmtX(x), ink)
                drawText(tl, topLeft = Offset(Math.max(0f, Math.min(size.width - tl.size.width, xPix(g, xv) - tl.size.width / 2f)), size.height - g.padB + 4.dp.toPx()))
            }
            val selX = sel?.let { pts[it].xv }
            if (kind == "bar") {
                val groups = if (stacked) 1 else Math.max(1, series.size)
                val slot = g.w / n
                val gap = if (groups > 1) 2.dp.toPx() else 0f
                val bw = (slot * 0.7f) / groups
                val stackBase = HashMap<Double, Double>()
                for (pt in pts) {
                    val si = series.indexOf(pt.series)
                    val x0 = xPix(g, pt.xv) - (slot * 0.7f) / 2 + (if (stacked) 0f else si * bw)
                    val base = if (stacked) (stackBase[pt.xv] ?: 0.0) else 0.0
                    val top = yPix(g, base + pt.y); val bottom = yPix(g, base)
                    val bh = Math.max(0f, bottom - top - (if (stacked && base > 0) 2.dp.toPx() else 0f))
                    val roundTop = !stacked || topOfStack[pt.xv] === pt
                    val alpha = if (selX != null && selX != pt.xv) 0.4f else 1f
                    fillPath(barPath(x0 + gap / 2, top, Math.max(1f, bw - gap), bh, 6.dp.toPx(), roundTop), fillOf(si), alpha)
                    if (stacked) stackBase[pt.xv] = base + pt.y
                }
            } else {
                if (selX != null && !compact) { val x = xPix(g, selX); drawLine(p.outline, Offset(x, g.padT), Offset(x, g.padT + g.h), 1.dp.toPx()) }
                series.forEachIndexed { si, s ->
                    val sp = pts.filter { it.series == s }.let { if (ordered || xType != "category") it.sortedBy { q -> q.xv } else it }
                    if (sp.isEmpty()) return@forEachIndexed
                    val path = Path(); val fill = Path()
                    sp.forEachIndexed { i, q -> val x = xPix(g, q.xv); val y = yPix(g, q.y); if (i == 0) { path.moveTo(x, y); fill.moveTo(x, yPix(g, Math.max(lo, 0.0))); fill.lineTo(x, y) } else { path.lineTo(x, y); fill.lineTo(x, y) } }
                    if (kind == "area") { fill.lineTo(xPix(g, sp.last().xv), yPix(g, Math.max(lo, 0.0))); fill.close(); fillPath(fill, fillOf(si), if (fillOf(si).isGradient) 1f else 0.22f) }
                    fillPath(path, fillOf(si), style = Stroke(3.dp.toPx(), cap = StrokeCap.Round, join = androidx.compose.ui.graphics.StrokeJoin.Round))
                    if (sp.size <= 40 && !compact) for (q in sp) drawCircle(colorOf(si), 3.5.dp.toPx(), Offset(xPix(g, q.xv), yPix(g, q.y)))
                    if (!compact) sp.firstOrNull { it === sel?.let { k -> pts[k] } }?.let { q ->
                        drawCircle(p.surface, 7.dp.toPx(), Offset(xPix(g, q.xv), yPix(g, q.y)))
                        drawCircle(colorOf(si), 5.dp.toPx(), Offset(xPix(g, q.xv), yPix(g, q.y)))
                    }
                }
            }
        }
        sel?.let { k ->
            val q = pts[k]
            val g = geo(Size(box.width.toFloat(), box.height.toFloat()))
            val px = xPix(g, q.xv); val py = yPix(g, if (stacked) q.y else q.y)
            val text = (if (q.series.isNotEmpty()) q.series + ", " else "") + fmtX(q.x) + "  " + fmt(q.y)
            var tip by remember { mutableStateOf(IntSize.Zero) }
            Tooltip(text, Modifier.onSizeChanged { tip = it }.offset { IntOffset((px - tip.width / 2f).toInt().coerceIn(0, Math.max(0, box.width - tip.width)), (py - tip.height - 10 * dp).toInt().coerceAtLeast(0)) })
        }
        }
        if (!compact && (legend && series.size > 1 || legend && series.size == 1 && series[0].isNotEmpty())) LegendRow(series) { colorOf(it) }
    }
}

private class Geo(val padL: Float, val padT: Float, val w: Float, val h: Float, val padB: Float)

/** The selected value, in a tonal container (M3's plain tooltip in the scheme's secondary pair). */
@Composable
private fun Tooltip(text: String, modifier: Modifier) {
    val p = MaterialTheme.colorScheme
    Surface(modifier, shape = MaterialTheme.shapes.small, color = p.secondaryContainer, contentColor = p.onSecondaryContainer, shadowElevation = 2.dp) {
        Text(text, style = MaterialTheme.typography.labelLarge, modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp), maxLines = 1)
    }
}

@Composable
private fun LegendRow(names: List<String>, color: (Int) -> Color) {
    val p = palette()
    FlowRow(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        names.forEachIndexed { i, n ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                androidx.compose.foundation.layout.Box(Modifier.size(10.dp).background(color(i), CircleShape))
                Spacer(Modifier.width(6.dp))
                Text(n, color = p.onSurfaceVariant, style = MaterialTheme.typography.labelMedium)
            }
        }
    }
}

private fun niceStep(raw: Double): Double {
    if (raw <= 0) return 1.0
    val e = Math.floor(Math.log10(raw))
    val f = raw / Math.pow(10.0, e)
    val nf = if (f <= 1) 1.0 else if (f <= 2) 2.0 else if (f <= 5) 5.0 else 10.0
    return nf * Math.pow(10.0, e)
}

/** `chart` kind `gauge` (README § 4.12.4): one value on an arc of 180, 270 or 360 degrees, a track, round caps, a label. */
@Composable
private fun GaugeChart(b: Block, ctx: Ctx, diameter: androidx.compose.ui.unit.Dp, fillOf: (Int) -> ResolvedFill, fmt: (Double) -> String) {
    val p = palette()
    val rtl = androidx.compose.ui.platform.LocalLayoutDirection.current == androidx.compose.ui.unit.LayoutDirection.Rtl
    val diameter = if (ctx.num(b, "height") == null) 160.dp else diameter
    val min = ctx.num(b, "min") ?: 0.0
    val max = (ctx.num(b, "max") ?: 1.0).let { if (it <= min) min + 1 else it }
    val value = (ctx.num(b, "value") ?: min).coerceIn(min, max)
    val frac = ((value - min) / (max - min)).toFloat()
    val arc = when (ctx.num(b, "arc")?.toInt()) { 270 -> 270; 360 -> 360; else -> 180 }
    val fill = (if (b.has("color")) ctx.fill(b, "color", p, rtl) else null) ?: fillOf(0)
    val track = Tokens.color("surface2", p, null)!!
    val lw = (ctx.num(b, "lineWidth") ?: (diameter.value * 0.12)).dp
    val label = ctx.str(b, "label")
    val center = ctx.str(b, "centerText") ?: fmt(value)
    val ink = Tokens.color("ink", p, null)!!
    val ink2 = Tokens.color("ink2", p, null)!!
    val boxH = if (arc == 180) diameter / 2 + lw / 2 + 2.dp else diameter
    androidx.compose.foundation.layout.Box(Modifier.fillMaxWidth().height(boxH), contentAlignment = Alignment.TopCenter) {
        androidx.compose.foundation.layout.Box(Modifier.size(diameter, boxH), contentAlignment = if (arc == 180) Alignment.BottomCenter else Alignment.Center) {
            Canvas(Modifier.size(diameter, boxH)) {
                val w = lw.toPx()
                val d = diameter.toPx() - w
                val tl = Offset(w / 2, w / 2)
                val start = when (arc) { 180 -> 180f; 270 -> 135f; else -> -90f }
                val sweep = arc.toFloat()
                val dir = if (rtl && arc == 360) -1f else 1f
                val st = Stroke(w, cap = StrokeCap.Round)
                drawArc(track, start * dir, sweep * dir, false, tl, Size(d, d), style = st)
                if (frac > 0f) {
                    val path = Path().apply { arcTo(androidx.compose.ui.geometry.Rect(tl, Size(d, d)), start * dir, sweep * frac * dir, true) }
                    if (fill.solid != null) drawPath(path, fill.solid, style = st)
                    else if (fill.pattern != null) drawPath(path, fill.pattern.color, style = st)
                    else drawPath(path, fill.brush(Size(diameter.toPx(), diameter.toPx())), style = st)
                }
            }
            Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.padding(bottom = if (arc == 180) 4.dp else 0.dp)) {
                Text(center, color = ink, style = androidx.compose.material3.MaterialTheme.typography.headlineSmall, maxLines = 1)
                if (!label.isNullOrEmpty()) Text(label, color = ink2, fontSize = 12.sp, maxLines = 1)
            }
        }
    }
}
