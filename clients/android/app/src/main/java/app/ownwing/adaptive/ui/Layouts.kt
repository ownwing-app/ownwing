package app.ownwing.adaptive.ui

import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.VerticalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.Measurable
import androidx.compose.ui.layout.Placeable
import androidx.compose.ui.layout.layoutId
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.expr.Values
import app.ownwing.adaptive.model.Warnings
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** A child of a container: a block with the names in scope for it (a `repeat` expanded into one per item). */
class Slot(val block: Block, val ctx: Ctx, val key: Any)

/** `repeat` replaced by its items' blocks in the parent (README § 4.2): one item, one child; equal keys: the second dropped; at most 5,000. */
fun expand(blocks: List<Block>, ctx: Ctx, prefix: String = "", out: MutableList<Slot> = ArrayList()): List<Slot> {
    blocks.forEachIndexed { i, b ->
        if (b.type == "repeat") {
            val items = ctx.p(b, "items") as? List<*> ?: emptyList<Any?>()
            val tpl = b.block("template") ?: return@forEachIndexed
            val asName = ctx.str(b, "as") ?: "item"
            val indexAs = ctx.str(b, "indexAs") ?: "index"
            val keys = HashSet<Any?>()
            for ((idx, item) in items.withIndex()) {
                if (idx >= 5000) break
                val c = ctx.child(asName to item, indexAs to idx.toDouble())
                val k = c.p(b, "key")
                if (!keys.add(Values.str(k))) { Warnings.sink("repeat: the key ${Values.str(k)} twice, the second item is dropped"); continue }
                expand(listOf(tpl), c, "$prefix$i/${Values.str(k)}/", out)
            }
        } else out.add(Slot(b, ctx, "$prefix$i"))
    }
    return out
}

/** A child's `grow`, through an `if` or `switch` to the branch it shows (README § 5.1). */
private fun growOf(s: Slot): Float = app.ownwing.adaptive.LayoutMath.grow(s.block) { b, k -> s.ctx.p(b, k) }
private fun isSpacer(s: Slot): Boolean = app.ownwing.adaptive.LayoutMath.shown(s.block) { b, k -> s.ctx.p(b, k) }?.type == "spacer"

private fun hAlign(v: String?): Alignment.Horizontal = when (v) { "center" -> Alignment.CenterHorizontally; "end" -> Alignment.End; else -> Alignment.Start }
private fun vAlign(v: String?): Alignment.Vertical = when (v) { "top" -> Alignment.Top; "bottom" -> Alignment.Bottom; "baseline", "center" -> Alignment.CenterVertically; else -> Alignment.CenterVertically }

fun boxAlign(v: String?): Alignment = when (v) {
    "topStart" -> Alignment.TopStart; "top" -> Alignment.TopCenter; "topEnd" -> Alignment.TopEnd
    "start" -> Alignment.CenterStart; "end" -> Alignment.CenterEnd
    "bottomStart" -> Alignment.BottomStart; "bottom" -> Alignment.BottomCenter; "bottomEnd" -> Alignment.BottomEnd
    else -> Alignment.Center
}

@Composable
fun VStack(b: Block, ctx: Ctx) {
    val spacing = ctx.space(b, "spacing", 8.dp)
    val align = ctx.str(b, "align") ?: "start"
    val slots = leavingSlots(expand(b.blocks("children"), ctx), ctx)
    val anyGrow = slots.any { growOf(it) > 0f }
    if (ctx.bool(b, "lazy")) {
        val ls = androidx.compose.foundation.lazy.rememberLazyListState()
        RegisterLazy(ctx, ls) { LazyScroll.indexOf(slots, it) }
        LazyColumn(state = ls, verticalArrangement = Arrangement.spacedBy(spacing), horizontalAlignment = hAlign(align)) {
            items(slots.size, key = { slots[it].key }) { i -> val s = slots[i]; RenderBlock(s.block, s.ctx, if (align == "stretch") Modifier.fillMaxWidth() else Modifier) }
        }
        return
    }
    Column(verticalArrangement = Arrangement.spacedBy(spacing), horizontalAlignment = hAlign(align)) {
        for (s in slots) key(s.key) { ColumnSlot(s, align, anyGrow) }
    }
}

@Composable
private fun ColumnScope.ColumnSlot(s: Slot, align: String, anyGrow: Boolean) {
    val g = growOf(s)
    var m: Modifier = Modifier
    if (g > 0f) m = m.weight(g)
    else if (isSpacer(s) && !anyGrow) m = m.weight(1f)
    when (s.ctx.str(s.block, "alignSelf") ?: align) {
        "stretch" -> m = m.fillMaxWidth()
        else -> m = m.align(hAlign(s.ctx.str(s.block, "alignSelf") ?: align))
    }
    RenderBlock(s.block, s.ctx, m)
}

@Composable
fun HStack(b: Block, ctx: Ctx) {
    val spacing = ctx.space(b, "spacing", 8.dp)
    val align = ctx.str(b, "align") ?: "center"
    val slots = leavingSlots(expand(b.blocks("children"), ctx), ctx)
    val anyGrow = slots.any { growOf(it) > 0f }
    if (ctx.bool(b, "lazy")) {
        LazyRow(horizontalArrangement = Arrangement.spacedBy(spacing), verticalAlignment = vAlign(align)) {
            items(slots.size, key = { slots[it].key }) { i -> val s = slots[i]; RenderBlock(s.block, s.ctx) }
        }
        return
    }
    Row(horizontalArrangement = Arrangement.spacedBy(spacing), verticalAlignment = vAlign(align)) {
        for (s in slots) key(s.key) { RowSlot(s, align, anyGrow) }
    }
}

@Composable
private fun RowScope.RowSlot(s: Slot, align: String, anyGrow: Boolean) {
    val g = growOf(s)
    var m: Modifier = Modifier
    if (g > 0f) m = m.weight(g)
    else if (isSpacer(s) && !anyGrow) m = m.weight(1f)
    val a = s.ctx.str(s.block, "alignSelf") ?: align
    m = if (a == "stretch") m.fillMaxHeight() else m.align(vAlign(a))
    RenderBlock(s.block, s.ctx, m)
}

@Composable
fun ZStack(b: Block, ctx: Ctx) {
    val slots = leavingSlots(expand(b.blocks("children"), ctx), ctx)
    Box(contentAlignment = boxAlign(ctx.str(b, "align"))) { for (s in slots) key(s.key) { RenderBlock(s.block, s.ctx) } }
}

/** The first child sizes the block; the rest are laid over it (README § 4.2). */
@Composable
fun Overlay(b: Block, ctx: Ctx) {
    val slots = leavingSlots(expand(b.blocks("children"), ctx), ctx)
    if (slots.isEmpty()) return
    val a = boxAlign(ctx.str(b, "align"))
    Box {
        key(slots[0].key) { RenderBlock(slots[0].block, slots[0].ctx) }
        for (s in slots.drop(1)) key(s.key) { Box(Modifier.matchParentSize(), contentAlignment = a) { RenderBlock(s.block, s.ctx) } }
    }
}

/** `absolute`: children at `frame.x, frame.y` from the top-start corner; `box` is its laid-out size (README § 5.3). */
@Composable
fun Absolute(b: Block, ctx: Ctx) {
    val density = LocalDensity.current.density
    val slots = leavingSlots(expand(b.blocks("children"), ctx), ctx)
    var coords by remember { mutableStateOf<androidx.compose.ui.layout.LayoutCoordinates?>(null) }
    val coordsState = remember { object : androidx.compose.runtime.State<androidx.compose.ui.layout.LayoutCoordinates?> { override val value get() = coords } }
    val content: @Composable () -> Unit = {
        CompositionLocalProvider(LocalAbsolute provides coordsState) {
            for (s in slots) key(s.key) {
                val c = s.ctx.inAbsolute(emptyMap())
                RenderBlock(s.block, c)
            }
        }
    }
    Layout(content = content, modifier = Modifier.onGloballyPositioned { coords = it }) { measurables, constraints ->
        val w = if (constraints.hasBoundedWidth) constraints.maxWidth else 0
        val h = if (constraints.hasBoundedHeight) constraints.maxHeight else 0
        val bw = w / density.toDouble()
        val bh = h / density.toDouble()
        val items = measurables.map { m ->
            val data = m.layoutId as? FrameData
            val fr = data?.frame?.invoke(bw, bh)
            val x = ((fr?.x ?: 0.0) * density).toInt()
            val y = ((fr?.y ?: 0.0) * density).toInt()
            val cw = fr?.width?.let { Math.max(0, (it * density).toInt()) }
            val ch = fr?.height?.let { Math.max(0, (it * density).toInt()) }
            val cons = Constraints(
                minWidth = cw ?: 0, maxWidth = cw ?: Constraints.Infinity,
                minHeight = ch ?: 0, maxHeight = ch ?: Constraints.Infinity,
            )
            Triple(m.measure(cons), IntOffsetZ(x, y, data?.z?.invoke() ?: 0f), 0)
        }
        val outW = if (constraints.hasBoundedWidth) w else (items.maxOfOrNull { it.second.x + it.first.width } ?: 0)
        val outH = if (constraints.hasBoundedHeight) h else (items.maxOfOrNull { it.second.y + it.first.height } ?: 0)
        layout(outW, outH) {
            for ((p, o, _) in items.sortedBy { it.second.z }) p.placeRelative(o.x, o.y)
        }
    }
}

private data class IntOffsetZ(val x: Int, val y: Int, val z: Float)

/** `grid`: columns (fixed or adaptive by a minimum width), spans, spacing; rows share any height the grid is given (CSS grid's stretch). */
@Composable
fun GridBlock(b: Block, ctx: Ctx) {
    val density = LocalDensity.current.density
    val slots = leavingSlots(expand(b.blocks("children"), ctx), ctx)
    val spacing = ctx.space(b, "spacing", 8.dp)
    val rowSpacing = Tokens.space(ctx.p(b, "rowSpacing")) ?: spacing
    val colsP = ctx.p(b, "columns")
    val minCol = ctx.num(b, "minColumnWidth") ?: 100.0
    val fixed = (colsP as? Double)?.toInt()?.coerceIn(1, 24)
    val content: @Composable () -> Unit = { for (s in slots) key(s.key) { RenderBlock(s.block, s.ctx, Modifier.layoutId(Math.max(1, (s.ctx.p(s.block, "span") as? Double)?.toInt() ?: 1))) } }
    Layout(content) { ms, c ->
        val gap = (spacing.toPx()).toInt()
        val rgap = (rowSpacing.toPx()).toInt()
        val width = if (c.hasBoundedWidth) c.maxWidth else (minCol * density).toInt() * (fixed ?: 2)
        val cols = fixed ?: Math.max(1, ((width + gap) / (((minCol * density).toInt()) + gap)))
        val colW = (width - gap * (cols - 1)) / cols
        // rows of children by spans
        val rows = ArrayList<MutableList<Pair<Measurable, Int>>>()
        var used = 0
        var cur = ArrayList<Pair<Measurable, Int>>()
        for (m in ms) {
            val span = Math.min(cols, (m.layoutId as? Int) ?: 1)
            if (used + span > cols && cur.isNotEmpty()) { rows.add(cur); cur = ArrayList(); used = 0 }
            cur.add(m to span); used += span
        }
        if (cur.isNotEmpty()) rows.add(cur)
        // a grid given more height than its rows need shares it between them (CSS grid's stretch): the natural heights come from the intrinsics, then each child is measured once
        val rowH: List<Int>? = if (c.hasBoundedHeight && c.minHeight > 0 && rows.isNotEmpty()) {
            val nat = rows.map { r -> r.maxOf { (m, span) -> m.minIntrinsicHeight(colW * span + gap * (span - 1)) } }
            val natural = nat.sum() + rgap * (rows.size - 1)
            if (c.minHeight > natural) nat.map { it + (c.minHeight - natural) / rows.size } else null
        } else null
        val measured = rows.mapIndexed { ri, r ->
            var col = 0
            r.map { (m, span) ->
                val w = colW * span + gap * (span - 1)
                val p = m.measure(if (rowH != null) Constraints.fixed(w, rowH[ri]) else Constraints(minWidth = w, maxWidth = w, minHeight = 0, maxHeight = Constraints.Infinity))
                val x = col * (colW + gap); col += span
                p to x
            }
        }
        val heights = measured.map { r -> r.maxOfOrNull { it.first.height } ?: 0 }
        val total = Math.max(heights.sum() + rgap * Math.max(0, rows.size - 1), if (c.hasBoundedHeight) c.minHeight else 0)
        layout(width, total) {
            var y = 0
            measured.forEachIndexed { i, r ->
                for ((p, x) in r) p.placeRelative(x, y)
                y += heights[i] + rgap
            }
        }
    }
}

@Composable
private fun Dp.toPx(): Float = value * LocalDensity.current.density

/** `scroll`: its children stacked on an axis; paged; lazy; pull to refresh; `onEnd`; `start` (README § 4.2, § 5.4). */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalFoundationApi::class)
@Composable
fun ScrollBlock(b: Block, ctx: Ctx, modifier: Modifier = Modifier) {
    val axis = ctx.str(b, "axis") ?: "vertical"
    val spacing = ctx.space(b, "spacing", 0.dp)
    val slots = leavingSlots(expand(b.blocks("children"), ctx), ctx)
    val density = LocalDensity.current.density
    val start = ctx.p(b, "start") as? Map<*, *>
    val paged = ctx.bool(b, "paged")
    val lazy = ctx.bool(b, "lazy")
    val onRefresh = b["onRefresh"]
    val axes = when (axis) { "horizontal" -> ScrollAxes.Horizontal; "both" -> ScrollAxes.Both; else -> ScrollAxes.Vertical }
    val sx = rememberScrollState(((start?.get("x") as? Double) ?: 0.0).times(density).toInt())
    val sy = rememberScrollState(((start?.get("y") as? Double) ?: 0.0).times(density).toInt())
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    var refreshing by remember { mutableStateOf(false) }
    val scrollHost = ctx.host as? ScrollTargets
    var viewport by remember { mutableStateOf(0) }
    androidx.compose.runtime.DisposableEffect(sy) { scrollHost?.register(sy, scope) { viewport }; onDispose { scrollHost?.unregister(sy) } }

    val body: @Composable () -> Unit = {
        CompositionLocalProvider(LocalScrollAxes provides axes, LocalUnbounded provides (axis != "horizontal")) {
            if (paged) {
                val state = rememberPagerState { slots.size }
                if (axis == "horizontal") HorizontalPager(state, Modifier.fillMaxWidth(), key = { slots[it].key }) { i -> RenderBlock(slots[i].block, slots[i].ctx, Modifier.fillMaxWidth()) }
                else VerticalPager(state, Modifier.fillMaxHeight(), key = { slots[it].key }) { i -> RenderBlock(slots[i].block, slots[i].ctx, Modifier.fillMaxHeight()) }
            } else when (axis) {
                "horizontal" -> if (lazy) LazyRow(horizontalArrangement = Arrangement.spacedBy(spacing)) { items(slots.size, key = { slots[it].key }) { RenderBlock(slots[it].block, slots[it].ctx) } }
                else Row(Modifier.horizontalScroll(sx), horizontalArrangement = Arrangement.spacedBy(spacing)) { for (s in slots) key(s.key) { RenderBlock(s.block, s.ctx) } }
                "both" -> Column(Modifier.onSizeChanged { viewport = it.height }.verticalScroll(sy).horizontalScroll(sx), verticalArrangement = Arrangement.spacedBy(spacing)) { for (s in slots) key(s.key) { RenderBlock(s.block, s.ctx) } }
                else -> if (lazy) { val ls = androidx.compose.foundation.lazy.rememberLazyListState(); RegisterLazy(ctx, ls) { LazyScroll.indexOf(slots, it) }
                  LazyColumn(Modifier.fillMaxWidth(), state = ls, verticalArrangement = Arrangement.spacedBy(spacing)) {
                    items(slots.size, key = { slots[it].key }) { i -> RenderBlock(slots[i].block, slots[i].ctx, Modifier.fillMaxWidth()) }
                } } else Column(Modifier.onSizeChanged { viewport = it.height }.verticalScroll(sy).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(spacing)) { for (s in slots) key(s.key) { RenderBlock(s.block, s.ctx) } }
            }
        }
    }
    val withEnd = b["onEnd"]
    if (withEnd != null && !lazy && axis == "vertical") {
        LaunchedEffect(sy.value, sy.maxValue) { if (sy.maxValue > 0 && sy.value >= sy.maxValue - 80) ctx.run(withEnd) }
    }
    if (onRefresh != null && axis == "vertical") {
        PullToRefreshBox(isRefreshing = refreshing, onRefresh = {
            refreshing = true
            scope.launch { ctx.runner().run(onRefresh); waitForSources(ctx); refreshing = false }
        }, modifier = modifier) { body() }
    } else Box(modifier) { body() }
}

/** The spinner stays until the sources are back (README § 6.3). */
suspend fun waitForSources(ctx: Ctx) {
    delay(150)
    var waited = 0
    while (waited < 10000 && ctx.model.isLoading()) { delay(100); waited += 100 }
}

/** True inside a vertical scroll: a `list` there is not lazy (a lazy list needs a bounded height). */
val LocalUnbounded = androidx.compose.runtime.compositionLocalOf { false }

/** What `scroll` actions need from the screen: the vertical scrolls, and where each `id` is. */
interface ScrollTargets {
    fun register(state: androidx.compose.foundation.ScrollState, scope: kotlinx.coroutines.CoroutineScope, viewport: () -> Int = { 0 })
    fun unregister(state: androidx.compose.foundation.ScrollState)
    /** A lazy list: its items that are not composed have no place to ask, so the list says which index an `id` is at. */
    fun registerLazy(state: androidx.compose.foundation.lazy.LazyListState, indexOf: (String) -> Int?, scope: kotlinx.coroutines.CoroutineScope)
    fun unregisterLazy(state: androidx.compose.foundation.lazy.LazyListState)
}

/** Where a lazy list puts the item a `scroll` action names: `anchor` start, center or end of the viewport (the item's own size when it is on screen). */
object LazyScroll {
    fun offset(anchor: String, viewport: Int, item: Int): Int = when (anchor) {
        "center" -> -(viewport - item) / 2
        "end" -> -(viewport - item)
        else -> 0
    }
    /** The index of the slot whose `id` is [id]. */
    fun indexOf(slots: List<Slot>, id: String): Int? = slots.indexOfFirst { s -> (s.ctx.p(s.block, "id") as? String) == id }.takeIf { it >= 0 }
}

/** Lets the screen's `scroll` actions reach a lazy list's items by `id`. */
@Composable
fun RegisterLazy(ctx: Ctx, state: androidx.compose.foundation.lazy.LazyListState, indexOf: (String) -> Int?) {
    val host = ctx.host as? ScrollTargets ?: return
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    val current = androidx.compose.runtime.rememberUpdatedState(indexOf)
    androidx.compose.runtime.DisposableEffect(state) { host.registerLazy(state, { current.value(it) }, scope); onDispose { host.unregisterLazy(state) } }
}

@Composable
fun SpacerBlock(b: Block, ctx: Ctx, modifier: Modifier) {
    val min = ctx.space(b, "min", 0.dp)
    Spacer(modifier.then(Modifier.width(min).height(min)))
}

@Composable
fun DividerBlock(b: Block, ctx: Ctx) {
    val p = palette()
    val c = ctx.color(b, "color", p, Tokens.color("line", p, null)!!)!!
    val inset = ctx.bool(b, "inset")
    HorizontalDivider(modifier = if (inset) Modifier.padding(start = 16.dp) else Modifier, thickness = 0.5.dp.coerceAtLeast(0.5.dp), color = c)
}
