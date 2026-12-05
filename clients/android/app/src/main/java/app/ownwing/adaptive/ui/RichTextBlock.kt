package app.ownwing.adaptive.ui

import android.graphics.BitmapFactory
import android.util.Base64
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.adaptive.RichTexts
import app.ownwing.adaptive.RtBlock
import app.ownwing.adaptive.RtCell
import app.ownwing.adaptive.RtInline
import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.expr.CldrHolder
import app.ownwing.core.t
import androidx.compose.material3.ColorScheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * `richtext` (README § 4.10): drawn from the node tree as `AnnotatedString`s and Compose layouts; never HTML, never a WebView.
 * Every `href` and `src` is checked again here ([RichTexts.safeHref], [RichTexts.safeSrc]) whatever the validator said.
 */
@Composable
fun RichTextBlock(b: Block, ctx: Ctx) {
    val content = ctx.p(b, "content")
    val blocks = remember(content) { RichTexts.parse(content) }
    val selectable = if (b.has("selectable")) ctx.bool(b, "selectable", true) else true
    val maxW = when (val m = ctx.p(b, "maxWidth")) { is Double -> m.dp; "readable" -> Tokens.READABLE.dp; else -> Dp.Unspecified }
    val label = ((b["a11y"] as? Map<*, *>)?.get("label"))?.let { ctx.v(it) as? String }
    val env = RtEnv(ctx, palette())
    var shownLink by remember { mutableStateOf<String?>(null) }
    val body: @Composable () -> Unit = {
        Column(Modifier.widthIn(max = maxW).fillMaxWidth().let { if (label != null) it.semantics { contentDescription = label } else it }) {
            RtBlocks(blocks, env, 0) { shownLink = it }
        }
    }
    if (selectable) SelectionContainer { body() } else body()
    shownLink?.let { href ->
        val p = palette()
        AlertDialog(
            onDismissRequest = { shownLink = null },
            title = { Text(t("android.adaptive.link_address", "Link address")) },
            text = { Text(href, color = p.onSurface) },
            confirmButton = { TextButton({ if (RichTexts.safeHref(href)) ctx.host.open(href); shownLink = null }) { Text(t("android.adaptive.open", "Open")) } },
            dismissButton = { TextButton({ ctx.host.copy(href); shownLink = null }) { Text(t("android.adaptive.copy", "Copy")) } },
        )
    }
}

private class RtEnv(val ctx: Ctx, val p: ColorScheme) {
    val locale = ctx.model.env["locale"] as? String ?: "en-US"
}

@Composable
private fun RtBlocks(blocks: List<RtBlock>, env: RtEnv, depth: Int, ink2: Boolean = false, onLink: (String) -> Unit) {
    val p = env.p
    for (blk in blocks) when (blk) {
        is RtBlock.Paragraph -> RtText(blk.inline, env, "body", false, blk.align, ink2, onLink, Modifier.padding(bottom = 8.dp))
        is RtBlock.Heading -> RtText(blk.inline, env, when (blk.level) { 1 -> "title"; 2 -> "title2"; else -> "title3" }, true, blk.align, ink2, onLink, Modifier.padding(top = 16.dp, bottom = 8.dp))
        is RtBlock.BulletList -> blk.items.forEach { item -> RtItem(if (depth % 3 == 0) "•" else if (depth % 3 == 1) "◦" else "▪", item, env, depth, ink2, onLink) }
        is RtBlock.NumberedList -> blk.items.forEachIndexed { i, item -> RtItem(CldrHolder.cldr?.digits((blk.start + i).toLong(), 1, env.locale)?.plus(".") ?: "${blk.start + i}.", item, env, depth, ink2, onLink) }
        is RtBlock.Quote -> Row(Modifier.height(IntrinsicSize.Min).padding(bottom = 8.dp)) {
            Box(Modifier.width(4.dp).fillMaxHeight().background(p.primary, RoundedCornerShape(2.dp)))
            Column(Modifier.padding(start = 12.dp)) { RtBlocks(blk.blocks, env, depth + 1, true, onLink) }
        }
        RtBlock.Divider -> HorizontalDivider(Modifier.padding(vertical = 12.dp), color = Tokens.color("line", p, null)!!)
        is RtBlock.Image -> RtImage(blk, env)
        is RtBlock.Table -> RtTable(blk, env, ink2, onLink)
        is RtBlock.Spacer -> Spacer(Modifier.height(blk.size.dp))
    }
}

@Composable
private fun RtItem(marker: String, blocks: List<RtBlock>, env: RtEnv, depth: Int, ink2: Boolean, onLink: (String) -> Unit) {
    // a nested list sits inside its item, so the marker gutter (24 dp for a bullet, 28 for a number) is the indent per level
    Row {
        Text(marker, color = if (ink2) env.p.onSurfaceVariant else env.p.onSurface, fontSize = 16.sp, textAlign = TextAlign.End, modifier = Modifier.width(if (marker.length > 1 || marker[0].isDigit()) 28.dp else 24.dp).padding(end = 6.dp))
        Column(Modifier.weight(1f)) { RtBlocks(blocks, env, depth + 1, ink2, onLink) }
    }
}

private fun toAlign(a: String?) = when (a) { "center" -> TextAlign.Center; "end" -> TextAlign.End; "justify" -> TextAlign.Justify; else -> TextAlign.Start }

/** The runs of a paragraph as one string: marks as span styles, a link as a `LinkAnnotation` that checks its scheme again when tapped. */
private fun annotated(inline: List<RtInline>, env: RtEnv, onOpen: (String) -> Unit): AnnotatedString {
    val p = env.p
    val accent = p.primary
    val surface2 = p.surfaceContainerHigh
    return buildAnnotatedString {
        fun run(i: RtInline) {
            when (i) {
                RtInline.Br -> append('\n')
                is RtInline.Text -> {
                    val deco = listOfNotNull(if (i.underline) TextDecoration.Underline else null, if (i.strike) TextDecoration.LineThrough else null)
                    val style = SpanStyle(
                        fontWeight = if (i.bold) FontWeight.Bold else null, fontStyle = if (i.italic) FontStyle.Italic else null,
                        textDecoration = if (deco.isEmpty()) null else TextDecoration.combine(deco),
                        fontFamily = if (i.code) FontFamily.Monospace else null, fontSize = if (i.code) 16.sp else androidx.compose.ui.unit.TextUnit.Unspecified,
                        background = if (i.code) surface2 else Color.Unspecified,
                        color = i.color?.let { Tokens.color(it, p, env.ctx.host.accent) } ?: Color.Unspecified,
                    )
                    withStyle(style) { append(i.text) }
                }
                is RtInline.Link -> {
                    if (!RichTexts.safeHref(i.href)) { i.inline.forEach(::run); return }
                    withLink(LinkAnnotation.Clickable(i.href, TextLinkStyles(SpanStyle(color = accent, textDecoration = TextDecoration.Underline))) { if (RichTexts.safeHref(i.href)) onOpen(i.href) }) {
                        i.inline.forEach(::run)
                    }
                }
            }
        }
        inline.forEach(::run)
    }
}

@Composable
private fun RtText(inline: List<RtInline>, env: RtEnv, style: String, bold: Boolean, align: String?, ink2: Boolean, onLink: (String) -> Unit, modifier: Modifier) {
    val p = env.p
    val text = remember(inline, p) { annotated(inline, env) { env.ctx.host.open(it) } }
    var layout by remember { mutableStateOf<TextLayoutResult?>(null) }
    // M3's type scale: headings headlineSmall / titleLarge / titleMedium, body bodyLarge
    val base = when (style) {
        "title" -> MaterialTheme.typography.headlineSmall
        "title2" -> MaterialTheme.typography.titleLarge
        "title3" -> MaterialTheme.typography.titleMedium
        else -> MaterialTheme.typography.bodyLarge
    }
    Text(
        text, style = base.copy(color = if (ink2) p.onSurfaceVariant else p.onSurface, fontWeight = if (bold) FontWeight.Medium else base.fontWeight),
        textAlign = toAlign(align), onTextLayout = { layout = it },
        modifier = modifier.fillMaxWidth().pointerInput(text) {
            // the real address of a link, on a long press
            detectTapGestures(onLongPress = { pos ->
                val l = layout ?: return@detectTapGestures
                val off = l.getOffsetForPosition(pos)
                text.getLinkAnnotations(off, (off + 1).coerceAtMost(text.length)).firstOrNull()?.let { (it.item as? LinkAnnotation.Clickable)?.tag }?.let(onLink)
            })
        },
    )
}

@Composable
private fun RtImage(blk: RtBlock.Image, env: RtEnv) {
    val p = env.p
    val dataBmp by produceData(blk.src)
    val remote = if (blk.src.startsWith("/")) rememberImage(blk.src, env.ctx.host.transport) else null
    val bmp = dataBmp ?: remote
    val density = LocalDensity.current.density
    val sem = if (blk.decorative || blk.alt == null) Modifier else Modifier.semantics { contentDescription = blk.alt }
    val align = when (blk.align) { "center" -> Alignment.Center; "end" -> Alignment.CenterEnd; else -> Alignment.CenterStart }
    Box(Modifier.fillMaxWidth().padding(bottom = 8.dp), contentAlignment = align) {
        if (bmp != null) {
            val w = (blk.width ?: (bmp.width / density).toDouble()).dp
            Image(bmp, null, Modifier.then(sem).widthIn(max = w).width(w).heightIn(max = 4000.dp).clipSmall(), contentScale = ContentScale.Fit)
        } else Box(Modifier.then(sem).width((blk.width ?: 120.0).dp).height(((blk.width ?: 120.0) * 0.6).dp).background(p.surfaceContainerHigh, RoundedCornerShape(8.dp)))
    }
}

private fun Modifier.clipSmall() = this.clip(RoundedCornerShape(8.dp))

/** A `data:` image decoded off the main thread; null for any other source. */
@Composable
private fun produceData(src: String): androidx.compose.runtime.State<androidx.compose.ui.graphics.ImageBitmap?> {
    val st = remember(src) { mutableStateOf<androidx.compose.ui.graphics.ImageBitmap?>(null) }
    LaunchedEffect(src) {
        if (src.startsWith("data:") && RichTexts.safeSrc(src)) st.value = withContext(Dispatchers.Default) {
            try { Base64.decode(src.substringAfter(','), Base64.DEFAULT).let { BitmapFactory.decodeByteArray(it, 0, it.size) }?.asImageBitmap() } catch (_: Exception) { null }
        }
    }
    return st
}

@Composable
private fun RtTable(t: RtBlock.Table, env: RtEnv, ink2: Boolean, onLink: (String) -> Unit) {
    val p = env.p
    val line = Tokens.color("line", p, null)!!
    val surface2 = p.surfaceContainerHigh
    val all = listOfNotNull(t.header) + t.rows
    val cols = all.maxOfOrNull { it.size } ?: 0
    if (cols == 0) return
    // columns share the width by their content (a rough measure of the longest cell), then the table scrolls sideways
    val widths = (0 until cols).map { c -> (all.maxOf { r -> r.getOrNull(c)?.let { RichTexts.plain(it.inline).length } ?: 0 } * 8 + 20).coerceIn(64, 260).dp }
    Column(Modifier.padding(bottom = 8.dp).clip(MaterialTheme.shapes.large).border(1.dp, line, MaterialTheme.shapes.large).horizontalScroll(rememberScrollState())) {
        for ((ri, r) in all.withIndex()) {
            val header = t.header != null && ri == 0
            Row(Modifier.height(IntrinsicSize.Min)) {
                for (c in 0 until cols) {
                    val cell = r.getOrNull(c)
                    Box(Modifier.width(widths[c]).fillMaxHeight().border(0.5.dp, line).let { if (header) it.background(surface2) else it }.padding(horizontal = 8.dp, vertical = 6.dp)) {
                        if (cell != null) RtText(cell.inline, env, "callout", header, cell.align, ink2, onLink, Modifier)
                    }
                }
            }
        }
    }
}
