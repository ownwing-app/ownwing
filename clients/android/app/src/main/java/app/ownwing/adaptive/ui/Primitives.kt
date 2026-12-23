package app.ownwing.adaptive.ui

import android.graphics.BitmapFactory
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.scale
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.net.Transport
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

@Composable
fun TextBlock(b: Block, ctx: Ctx) {
    val p = palette()
    val text = ctx.str(b, "text") ?: ""
    val base = Tokens.text(ctx.str(b, "style"))
    val color = ctx.textColor(b, "color", p, p.onSurface)!!
    val weight = Tokens.weight(ctx.p(b, "weight")) ?: base.fontWeight
    val align = when (ctx.str(b, "align")) { "center" -> TextAlign.Center; "end" -> TextAlign.End; else -> TextAlign.Start }
    val lines = ctx.num(b, "lines")?.toInt()?.takeIf { it > 0 } ?: Int.MAX_VALUE
    val style = base.copy(
        color = color, fontWeight = weight,
        fontStyle = if (ctx.bool(b, "italic")) androidx.compose.ui.text.font.FontStyle.Italic else null,
        textDecoration = if (ctx.bool(b, "strike")) TextDecoration.LineThrough else null,
        fontFeatureSettings = if (ctx.bool(b, "monospacedDigits")) "tnum" else null,
    )
    val count = ctx.p(b, "count") as? Map<*, *>
    val t: @Composable () -> Unit = {
        if (count != null) CountingText(count, ctx, style.copy(fontFeatureSettings = "tnum"), align, lines)
        else Text(text, style = style, textAlign = align, maxLines = lines, overflow = TextOverflow.Ellipsis)
    }
    if (ctx.bool(b, "selectable")) SelectionContainer { t() } else t()
}

@Composable
fun IconBlock(b: Block, ctx: Ctx) {
    val p = palette()
    val name = ctx.str(b, "name")
    val size = (ctx.num(b, "size") ?: 20.0).dp
    val color = ctx.textColor(b, "color", p, p.onSurface)!!
    val label = ctx.str(b, "label")
    val dir = LocalLayoutDirection.current
    val mod = Modifier.size(size).let { if (label != null) it.semantics { contentDescription = label } else it }
    Icon(AdaptiveIcons.of(name), contentDescription = null, tint = color, modifier = if (AdaptiveIcons.mirrors(name) && dir == LayoutDirection.Rtl) mod.scale(-1f, 1f) else mod)
}

@Composable
fun ShapeBlock(b: Block, ctx: Ctx, modifier: Modifier) {
    val p = palette()
    val kind = ctx.str(b, "shape") ?: "rect"
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val fill = ctx.fill(b, "fill", p, rtl)
    val stroke = ctx.color(b, "stroke", p)
    val sw = (ctx.num(b, "strokeWidth") ?: 1.0).dp
    val shape = when (kind) {
        "circle" -> CircleShape
        "capsule" -> RoundedCornerShape(percent = 50)
        "rounded" -> RoundedCornerShape(Tokens.radius(ctx.p(b, "radius")) ?: 14.dp)
        else -> androidx.compose.ui.graphics.RectangleShape
    }
    val dash = (ctx.p(b, "dash") as? List<*>)?.mapNotNull { (it as? Double)?.toFloat() }
    var m = modifier.fillMaxSize()
    if (fill != null) m = m.fillBackground(fill, shape)
    if (stroke != null && dash.isNullOrEmpty()) m = m.border(sw, stroke, shape)
    if (stroke != null && !dash.isNullOrEmpty()) {
        m = m.androidx_drawDash(stroke, sw, dash, shape)
    }
    Box(m)
}

private fun Modifier.androidx_drawDash(color: Color, width: Dp, dash: List<Float>, shape: androidx.compose.ui.graphics.Shape): Modifier = this.then(
    Modifier.drawWithContentCompat { size, density ->
        val outline = shape.createOutline(size, LayoutDirection.Ltr, density)
        val path = Path().apply { when (outline) { is androidx.compose.ui.graphics.Outline.Rounded -> addRoundRect(outline.roundRect); is androidx.compose.ui.graphics.Outline.Rectangle -> addRect(outline.rect); is androidx.compose.ui.graphics.Outline.Generic -> addPath(outline.path) } }
        drawPath(path, color, style = Stroke(width.toPx(), pathEffect = PathEffect.dashPathEffect(dash.map { it * density.density }.toFloatArray())))
    },
)

private fun Modifier.drawWithContentCompat(block: androidx.compose.ui.graphics.drawscope.DrawScope.(androidx.compose.ui.geometry.Size, androidx.compose.ui.unit.Density) -> Unit): Modifier =
    this.drawBehind { block(this, size, this) }

/** `path`: SVG path commands `M L H V C Q A Z`, absolute and relative, scaled from `viewBox` to the frame. */
@Composable
fun PathBlock(b: Block, ctx: Ctx, modifier: Modifier) {
    val p = palette()
    val d = ctx.str(b, "d") ?: return
    val vb = (ctx.p(b, "viewBox") as? List<*>)?.mapNotNull { it as? Double }
    if (vb == null || vb.size < 2 || vb[0] <= 0 || vb[1] <= 0) return
    val fill = ctx.fill(b, "fill", p, LocalLayoutDirection.current == LayoutDirection.Rtl)
    val stroke = ctx.color(b, "stroke", p)
    val sw = (ctx.num(b, "strokeWidth") ?: 1.0).toFloat()
    val path = remember(d) { SvgPath.parse(d) }
    val w = ctx.p(b, "width") as? Double
    val h = ctx.p(b, "height") as? Double
    val mod = if (w == null && h == null) modifier.size(vb[0].dp, vb[1].dp) else modifier
    Canvas(mod) {
        val sx = size.width / vb[0].toFloat()
        val sy = size.height / vb[1].toFloat()
        val s = Math.min(sx, sy)
        withTransform({ scale(s, s, androidx.compose.ui.geometry.Offset.Zero) }) {
            if (fill?.pattern != null) {
                // the pattern at the device's resolution, clipped to the scaled outline
                val scaled = Path().apply { addPath(path); transform(androidx.compose.ui.graphics.Matrix().apply { scale(1f, 1f) }) }
                withTransform({ scale(1f / s, 1f / s, androidx.compose.ui.geometry.Offset.Zero) }) {
                    val moved = Path().apply { addPath(scaled); transform(androidx.compose.ui.graphics.Matrix().apply { scale(s, s) }) }
                    drawPattern(fill.pattern, moved, androidx.compose.ui.geometry.Rect(androidx.compose.ui.geometry.Offset.Zero, androidx.compose.ui.geometry.Size(vb[0].toFloat() * s, vb[1].toFloat() * s)))
                }
            } else if (fill != null) drawPath(path, fill.brush(androidx.compose.ui.geometry.Size(vb[0].toFloat(), vb[1].toFloat())))
            if (stroke != null) drawPath(path, stroke, style = Stroke(sw))
        }
    }
}

object SvgPath {
    private val NUM = Regex("[-+]?(?:\\d+\\.?\\d*|\\.\\d+)(?:[eE][-+]?\\d+)?")

    /** The path data's tokens: commands and numbers; an arc's two flags are single characters (`a1 1 0 01 2 3`). */
    private fun scan(d: String): List<String> {
        val out = ArrayList<String>(); var i = 0; var argIndex = 0; var arc = false
        while (i < d.length) {
            val c = d[i]
            if (c.isWhitespace() || c == ',') { i++; continue }
            if (c.isLetter()) { out += c.toString(); arc = c == 'A' || c == 'a'; argIndex = 0; i++; continue }
            if (arc && argIndex % 7 in 3..4) { if (c == '0' || c == '1') { out += c.toString(); i++; argIndex++; continue } else break }
            val m = NUM.matchAt(d, i) ?: break
            out += m.value; i += m.value.length; argIndex++
        }
        return out
    }

    fun parse(d: String): Path {
        val out = Path()
        val tokens = scan(d)
        var i = 0
        var cx = 0.0; var cy = 0.0; var sx = 0.0; var sy = 0.0
        var cmd = 'M'
        fun num(): Double = tokens.getOrNull(i++)?.toDoubleOrNull() ?: 0.0
        while (i < tokens.size) {
            if (tokens[i][0].isLetter()) cmd = tokens[i++][0]
            val rel = cmd.isLowerCase()
            val ox = if (rel) cx else 0.0
            val oy = if (rel) cy else 0.0
            when (cmd.uppercaseChar()) {
                'M' -> { cx = ox + num(); cy = oy + num(); sx = cx; sy = cy; out.moveTo(cx.toFloat(), cy.toFloat()); cmd = if (rel) 'l' else 'L' }
                'L' -> { cx = ox + num(); cy = oy + num(); out.lineTo(cx.toFloat(), cy.toFloat()) }
                'H' -> { cx = ox + num(); out.lineTo(cx.toFloat(), cy.toFloat()) }
                'V' -> { cy = oy + num(); out.lineTo(cx.toFloat(), cy.toFloat()) }
                'C' -> { val x1 = ox + num(); val y1 = oy + num(); val x2 = ox + num(); val y2 = oy + num(); cx = ox + num(); cy = oy + num(); out.cubicTo(x1.toFloat(), y1.toFloat(), x2.toFloat(), y2.toFloat(), cx.toFloat(), cy.toFloat()) }
                'Q' -> { val x1 = ox + num(); val y1 = oy + num(); cx = ox + num(); cy = oy + num(); out.quadraticTo(x1.toFloat(), y1.toFloat(), cx.toFloat(), cy.toFloat()) }
                'A' -> {
                    val rx = num(); val ry = num(); val rot = num(); val large = num() != 0.0; val sweep = num() != 0.0
                    val x = ox + num(); val y = oy + num()
                    val curves = app.ownwing.adaptive.Arcs.cubics(cx, cy, rx, ry, rot, large, sweep, x, y)
                    if (curves == null) out.lineTo(x.toFloat(), y.toFloat())
                    else for (c in curves) out.cubicTo(c.x1.toFloat(), c.y1.toFloat(), c.x2.toFloat(), c.y2.toFloat(), c.x.toFloat(), c.y.toFloat())
                    cx = x; cy = y
                }
                'Z' -> { out.close(); cx = sx; cy = sy }
                else -> i++
            }
        }
        return out
    }
}

/** `image`: from the extension (a path, with the session) or an `https://` address; a placeholder icon until it is there. */
@Composable
fun ImageBlock(b: Block, ctx: Ctx, modifier: Modifier) {
    val p = palette()
    val src = ctx.str(b, "src")
    val alt = ctx.str(b, "alt")
    val decorative = ctx.bool(b, "decorative")
    val fit = if (ctx.str(b, "fit") == "fit") ContentScale.Fit else ContentScale.Crop
    val bmp = rememberImage(src, ctx.host.transport)
    val sem = if (decorative || alt == null) Modifier else Modifier.semantics { contentDescription = alt }
    val shown = bmp
    if (shown != null) Image(shown, contentDescription = null, contentScale = fit, modifier = modifier.then(sem))
    else Box(modifier.then(sem).background(Tokens.color("surface2", p, null)!!), contentAlignment = androidx.compose.ui.Alignment.Center) {
        Icon(AdaptiveIcons.of(ctx.str(b, "placeholder") ?: "image"), null, tint = Tokens.color("ink3", p, null)!!)
    }
}

object ImageLoader {
    private val cache = object : android.util.LruCache<String, androidx.compose.ui.graphics.ImageBitmap>(48) {}

    fun cached(src: String): androidx.compose.ui.graphics.ImageBitmap? = cache.get(src)

    suspend fun load(src: String, t: Transport): androidx.compose.ui.graphics.ImageBitmap? {
        cache.get(src)?.let { return it }
        return withContext(Dispatchers.IO) {
            try {
                val bytes = if (src.startsWith("/")) t.bytes(src) else if (src.startsWith("https://")) app.ownwing.core.Http.client.newCall(okhttp3.Request.Builder().url(src).build()).execute().use { it.body?.bytes() } else null
                bytes?.let { decode(it) }?.also { cache.put(src, it) }
            } catch (_: Exception) { null }
        }
    }

    private fun decode(bytes: ByteArray): androidx.compose.ui.graphics.ImageBitmap? {
        val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, o)
        var sample = 1
        while (o.outWidth / sample > 2048 || o.outHeight / sample > 2048) sample *= 2
        val d = BitmapFactory.Options().apply { inSampleSize = sample }
        return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, d)?.asImageBitmap()
    }
}

/** An image of the extension (or an `https://` address): at once when it was loaded before, else null until it is. */
@Composable
fun rememberImage(src: String?, transport: Transport): androidx.compose.ui.graphics.ImageBitmap? {
    var bmp by remember(src) { mutableStateOf(src?.let { ImageLoader.cached(it) }) }
    androidx.compose.runtime.LaunchedEffect(src) { bmp = if (src.isNullOrEmpty()) null else ImageLoader.load(src, transport) }
    return bmp
}
