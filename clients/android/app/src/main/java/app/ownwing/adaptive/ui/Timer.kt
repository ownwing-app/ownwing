package app.ownwing.adaptive.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Alignment
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.repeatOnLifecycle
import app.ownwing.ui.BrandFont
import app.ownwing.adaptive.Durations
import app.ownwing.adaptive.TimerMath
import app.ownwing.adaptive.TimerSpec
import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.expr.CldrHolder
import app.ownwing.adaptive.expr.instantMillis
import app.ownwing.core.t
import kotlinx.coroutines.delay

/**
 * `timer` (README § 4.7): the text is computed from the device's clock at each tick, never counted up, so there is no drift.
 * A `LaunchedEffect` sleeps to the next whole wall-clock second at which the text changes (while the app is on screen); the
 * inputs are expressions, read again when composing, so a data refresh is picked up at once.
 */
@Composable
fun TimerBlock(b: Block, ctx: Ctx) {
    val p = palette()
    val env = ctx.model.env
    val locale = env["locale"] as? String ?: "en-US"
    val cldr = CldrHolder.cldr ?: return
    val countdown = b.has("until")
    val spec = TimerSpec(
        countdown = countdown,
        at = instantMillis(ctx.p(b, if (countdown) "until" else "since"), env),
        running = if (b.has("running")) ctx.bool(b, "running", true) else true,
        base = ctx.num(b, "base") ?: 0.0,
    )
    val format = ctx.str(b, "format")?.takeIf { it in Durations.FORMATS } ?: "auto"
    val preview = isPreview()
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    if (preview) now = Fixed.now(env["now"])
    val specNow by rememberUpdatedState(spec)
    val lifecycle = if (preview) null else LocalLifecycleOwner.current.lifecycle
    if (lifecycle != null) LaunchedEffect(spec, format, lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (true) {
                val t = System.currentTimeMillis()
                now = t
                val next = TimerMath.nextChange(specNow, t, format) ?: break
                delay(Math.max(1L, next - System.currentTimeMillis()))
            }
        }
    }
    val text = TimerMath.text(spec, now, format, locale, cldr) ?: ""
    val base = Tokens.text(ctx.str(b, "style"))
    val density = LocalDensity.current
    // revision 4: `size` in points (8–400), in place of the style's; Dynamic Type doesn't scale it
    val size = ctx.num(b, "size")?.takeIf { it.isFinite() }?.coerceIn(8.0, 400.0)
    val style = base.copy(
        color = ctx.textColor(b, "color", p, p.onSurface)!!,
        // digits at a size of their own are a big number: Gabarito, as on the web and the iPhone
        fontFamily = if (size != null) BrandFont.display else base.fontFamily,
        fontWeight = if (size != null) FontWeight.ExtraBold else Tokens.weight(ctx.p(b, "weight")) ?: base.fontWeight,
        fontFeatureSettings = "tnum",
        fontSize = if (size != null) (size / density.fontScale).sp else base.fontSize,
        lineHeight = if (size != null) (size * 1.15 / density.fontScale).sp else base.lineHeight,
    )
    val align = when (ctx.str(b, "align")) { "center" -> TextAlign.Center; "end" -> TextAlign.End; else -> TextAlign.Start }
    val label = ((b["a11y"] as? Map<*, *>)?.get("label"))?.let { ctx.v(it) as? String }
    val valueOverride = ((b["a11y"] as? Map<*, *>)?.get("value"))?.let { ctx.v(it) as? String }
    // one element, never a live region: read when focused. Its words are made when the accessibility tree asks (from the clock then, not from state).
    val reader = Modifier.semantics(mergeDescendants = true) {
        val at = System.currentTimeMillis()
        val shown = TimerMath.shown(specNow, at, format)
        val words = valueOverride ?: spoken(shown, locale)
        val paused = if (specNow.running) null else t("android.adaptive.timer_paused", "paused")
        contentDescription = listOfNotNull(label, words, paused).joinToString(", ")
    }
    val ring = b["ring"] as? Map<*, *>
    if (ring != null) {
        RingTimer(b, ctx, ring, spec, now, text, style, reader)
        return
    }
    // it takes the width only to align inside it: at the start it wraps its text, so a row's other blocks (an accessory's buttons) keep their room
    val wide = if (align == TextAlign.Start) Modifier else Modifier.fillMaxWidth()
    if (size != null) {
        // big digits shrink to fit the block's width, never below 30 %
        BoxWithConstraints(wide.then(reader)) {
            Text(text, style = fitted(text, style, constraints.maxWidth), textAlign = align, maxLines = 1, softWrap = false, modifier = wide.clearAndSetSemantics { })
        }
        return
    }
    Box(wide.then(reader)) {
        Text(text, style = style, textAlign = align, maxLines = 1, modifier = wide.clearAndSetSemantics { })
    }
}

/** [style] made smaller when [text] is wider than [maxWidth] px (never below 30 %). */
@Composable
private fun fitted(text: String, style: TextStyle, maxWidth: Int): TextStyle {
    if (maxWidth == Constraints.Infinity || maxWidth <= 0 || text.isEmpty()) return style
    val measurer = rememberTextMeasurer()
    val w = remember(text.length, style, measurer) { measurer.measure(text.replace(Regex("\\d"), "0"), style, maxLines = 1, softWrap = false).size.width }
    if (w <= maxWidth) return style
    val k = (maxWidth.toFloat() / w).coerceIn(0.3f, 1f)
    return style.copy(fontSize = style.fontSize * k, lineHeight = if (style.lineHeight.isSp) style.lineHeight * k else style.lineHeight)
}

/**
 * Revision 4's `ring` (README § 4.7): an arc around the digits from 12 o'clock, clockwise, with round caps over its track;
 * the block is square (its `width` or `height` when given, else the smaller of the space offered and 280 points).
 */
@Composable
private fun RingTimer(b: Block, ctx: Ctx, ring: Map<*, *>, spec: TimerSpec, now: Long, text: String, style: TextStyle, reader: Modifier) {
    val p = palette()
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val total = ctx.v(ring["total"]) as? Double
    val show = ctx.v(ring["show"]) as? String
    val stroke = ((ctx.v(ring["width"]) as? Double)?.takeIf { it.isFinite() } ?: 8.0).coerceIn(1.0, 40.0)
    val fill = resolveFill(ctx.v(ring["color"]) ?: "accent", p, ctx.host.accent, rtl) ?: resolveFill("accent", p, ctx.host.accent, rtl)!!
    val track = Tokens.color(ctx.v(ring["track"]), p, ctx.host.accent) ?: Tokens.color("surface3", p, ctx.host.accent)!!
    val fraction = TimerMath.ringFraction(spec, now, total, show)
    val given = (ctx.p(b, "width") as? Double) ?: (ctx.p(b, "height") as? Double)
    BoxWithConstraints(reader, contentAlignment = Alignment.Center) {
        val offered = listOf(maxWidth, maxHeight).filter { it != Dp.Infinity }.minOrNull() ?: 280.dp
        val side = given?.dp ?: minOf(offered, 280.dp)
        Box(Modifier.size(side), contentAlignment = Alignment.Center) {
            Canvas(Modifier.fillMaxSize()) {
                val w = stroke.dp.toPx()
                val inset = w / 2
                val arcSize = Size(size.width - w, size.height - w)
                val topLeft = Offset(inset, inset)
                drawArc(track, 0f, 360f, false, topLeft, arcSize, style = Stroke(w))
                if (fraction > 0) {
                    // clockwise from 12 o'clock, in both reading directions (a clock's hand)
                    drawArc(fill.brush(size), -90f, (360 * fraction).toFloat(), false, topLeft, arcSize, style = Stroke(w, cap = StrokeCap.Round))
                }
            }
            // the digits sit in the middle, inside the ring (the inscribed square's width)
            val inner = with(LocalDensity.current) { ((side - stroke.dp * 2) * 0.78f).roundToPx() }
            Text(text, style = fitted(text, style, inner), textAlign = TextAlign.Center, maxLines = 1, softWrap = false, modifier = Modifier.clearAndSetSemantics { })
        }
    }
}

internal object Fixed {
    fun now(x: Any?): Long = (app.ownwing.adaptive.expr.Dates.parse(x) as? app.ownwing.adaptive.expr.Dates.Parsed.Instant)?.ms ?: System.currentTimeMillis()
}

/** "1 hour, 5 minutes, 9 seconds" in the person's language (ICU's WIDE measure format). */
private fun spoken(ms: Double, locale: String): String {
    val secs = Math.floor(Math.max(0.0, ms) / 1000).toLong()
    return CldrHolder.cldr?.spokenDuration(secs / 3600, (secs / 60) % 60, secs % 60, locale) ?: ""
}
