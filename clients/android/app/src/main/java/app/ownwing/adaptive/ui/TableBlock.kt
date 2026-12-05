@file:OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)

package app.ownwing.adaptive.ui

import android.content.Context
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.CollectionInfo
import androidx.compose.ui.semantics.CollectionItemInfo
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.collectionInfo
import androidx.compose.ui.semantics.collectionItemInfo
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import app.ownwing.adaptive.TableMath
import app.ownwing.adaptive.TableWidths
import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.doc.JsonValues
import app.ownwing.adaptive.expr.Values
import app.ownwing.core.t
import org.json.JSONObject

/** The widths people chose for the tables, per device (README § 4.9): kept in the app's preferences, gone on sign-out. */
object TableWidthsStore {
    private const val FILE = "adaptive-table-widths"
    @Volatile private var cached: TableWidths? = null

    @Synchronized fun get(c: Context): TableWidths = cached ?: run {
        val raw = c.getSharedPreferences(FILE, Context.MODE_PRIVATE).getString("widths", null)
        val m = LinkedHashMap<String, Double>()
        try { raw?.let { val o = JSONObject(it); for (k in o.keys()) m[k] = o.getDouble(k) } } catch (_: Exception) {}
        TableWidths(m).also { cached = it }
    }

    @Synchronized fun save(c: Context) {
        val w = get(c)
        c.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putString("widths", JSONObject(w.snapshot() as Map<*, *>).toString()).apply()
    }

    @Synchronized fun clear(c: Context) {
        cached = TableWidths()
        c.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().clear().apply()
    }
}

private class Col(val id: String, val title: String, val raw: Map<*, *>) {
    val format: String = (raw["format"] as? String) ?: "text"
    val fixed: Double? = (raw["width"] as? Double)?.coerceIn(20.0, 2000.0)
    val minWidth: Double = (raw["minWidth"] as? Double) ?: 80.0
    val numeric = format in setOf("number", "currency", "percent", "duration")
    val align: String = (raw["align"] as? String)?.takeIf { it in setOf("start", "center", "end") } ?: if (numeric) "end" else "start"
    val sortable = raw["sortable"] == true
}

private class TRow(val key: Any?, val item: Any?, val index: Int)

private fun columnsOf(b: Block): List<Col> {
    val seen = HashSet<String>()
    return (b["columns"] as? List<*>).orEmpty().take(50).mapNotNull { c ->
        val m = c as? Map<*, *> ?: return@mapNotNull null
        val id = m["id"] as? String ?: return@mapNotNull null
        if (!seen.add(id)) null else Col(id, (m["title"] as? String) ?: id, m)
    }
}

/** A cell's text through the helpers of § 8.4 (a null is empty; a failing format shows the raw value). */
private fun formatCell(ctx: Ctx, col: Col, value: Any?): String {
    if (value == null) return ""
    val c = col.raw
    fun opts(vararg extra: Pair<String, Any?>): Map<String, Any?> {
        val o = LinkedHashMap<String, Any?>()
        for ((k, v) in extra) o[k] = v
        ctx.v(c["decimals"])?.let { o["decimals"] = it }
        ctx.v(c["sign"])?.let { o["sign"] = it }
        return o
    }
    val src: String; val extra: Map<String, Any?>
    when (col.format) {
        "number" -> { src = "formatNumber(v, o)"; extra = mapOf("v" to value, "o" to opts()) }
        "currency" -> { src = "formatNumber(v, o)"; extra = mapOf("v" to value, "o" to opts("style" to "currency", "currency" to ctx.v(c["currency"]))) }
        "percent" -> { src = "formatNumber(v, o)"; extra = mapOf("v" to value, "o" to opts("style" to "percent")) }
        "date" -> { src = "formatDate(v, s)"; extra = mapOf("v" to value, "s" to (ctx.v(c["dateStyle"]) ?: "date")) }
        "datetime" -> { src = "formatDate(v, s)"; extra = mapOf("v" to value, "s" to (ctx.v(c["dateStyle"]) ?: "datetime")) }
        "duration" -> { src = "formatDuration(v, s)"; extra = mapOf("v" to value, "s" to (ctx.v(c["durationFormat"]) ?: "auto")) }
        else -> return Values.str(value)
    }
    return (ctx.eval(src, extra) as? String) ?: Values.str(value)
}

private fun alignOf(a: String) = when (a) { "center" -> TextAlign.Center; "end" -> TextAlign.End; else -> TextAlign.Start }

/** `table` (README § 4.9): sticky header, sticky first column, sortable and resizable, selectable, a footer; under 600 dp its `compact` template. */
@Composable
fun TableBlock(b: Block, ctx: Ctx) {
    val cols = remember(b) { columnsOf(b) }
    if (cols.isEmpty()) return
    val rowsV = ctx.p(b, "rows") as? List<*> ?: emptyList<Any?>()
    // the rows in source order, a repeated key dropped
    val keyExpr = b["key"]
    val seen = ArrayList<Any?>()
    val rows = ArrayList<TRow>()
    rowsV.forEachIndexed { i, item ->
        val key = ctx.child("item" to item, "index" to i.toDouble()).v(keyExpr)
        if (seen.none { Values.equal(it, key) }) { seen += key; rows += TRow(key, item, i) }
    }
    val sortPath = b["sort"] as? String
    var localSort by remember { mutableStateOf<Pair<String?, String>>(null to "asc") }
    val st = if (sortPath != null) readPath(ctx.model.state, sortPath) as? Map<*, *> else null
    val by = if (sortPath != null) st?.get("by") as? String else localSort.first
    val dir = if (sortPath != null) (st?.get("dir") as? String ?: "asc") else localSort.second
    val sortCol = cols.firstOrNull { it.id == by }
    val ordered: List<TRow> = if (sortCol == null) rows else {
        val ex = sortCol.raw["sortValue"] ?: sortCol.raw["value"]
        val keys = rows.map { r -> ctx.child("item" to r.item, "index" to r.index.toDouble()).v(ex) }
        TableMath.order(keys, dir == "desc").map { rows[it] }
    }
    val onSort: (String) -> Unit = { id ->
        val (nb, nd) = TableMath.nextSort(by, dir, id)
        if (sortPath != null) ctx.model.state.set(sortPath, linkedMapOf<String, Any?>("by" to nb, "dir" to nd)) else localSort = nb to nd
    }
    val selection = (b["selection"] as? String)?.takeIf { it == "single" || it == "multi" }
    val selPath = b["selected"] as? String
    val selected = (if (selection != null && selPath != null) readPath(ctx.model.state, selPath) as? List<*> else null).orEmpty()
    val toggle: (Any?) -> Unit = { key ->
        if (selPath != null) {
            val on = selected.any { Values.equal(it, key) }
            ctx.model.state.set(selPath, if (selection == "single") listOf(key) else if (on) selected.filterNot { Values.equal(it, key) } else selected + listOf(key))
        }
    }
    val model = TableModel(b, ctx, cols, ordered, rows, by, dir, onSort, selection, selected, toggle)
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        if (maxWidth < 600.dp && b.block("compact") != null) CompactTable(model) else GridTable(model, maxWidth.value.toDouble())
    }
}

private class TableModel(
    val b: Block, val ctx: Ctx, val cols: List<Col>, val ordered: List<TRow>, val source: List<TRow>, val by: String?, val dir: String, val onSort: (String) -> Unit,
    val selection: String?, val selected: List<*>, val toggle: (Any?) -> Unit,
) {
    val rowActions = b["rowActions"] as? List<*>
    val footer = b["footer"] as? Map<*, *>
    fun rowCtx(r: TRow) = ctx.child("item" to r.item, "index" to r.index.toDouble(), "event" to linkedMapOf("key" to r.key, "item" to r.item, "index" to r.index.toDouble()))
    fun isSelected(r: TRow) = selected.any { Values.equal(it, r.key) }
    /** `item` is the first row, so a column's `currency` (an expression on `item`) still has an answer */
    fun footerCtx() = ctx.child("rows" to source.map { it.item }, "item" to source.firstOrNull()?.item)
    fun footerText(c: Col): String? {
        val cells = footer?.get("cells") as? Map<*, *> ?: return null
        val e = cells[c.id] ?: return null
        val fc = footerCtx()
        return formatCell(fc, c, fc.v(e))
    }
    fun footerLabel(): String? = footer?.get("label")?.let { ctx.v(it) as? String }
}

// --- narrow: the `compact` template -------------------------------------------------------------

@Composable
private fun CompactTable(m: TableModel) {
    val p = palette()
    val template = m.b.block("compact")!!
    val actions = (m.rowActions ?: emptyList<Any?>()).filterIsInstance<Map<*, *>>()
    val swipe = actions.filter { it["divider"] != true }.take(4)
    var sortMenu by remember { mutableStateOf(false) }
    val sortable = m.cols.filter { it.sortable }
    Column(Modifier.fillMaxWidth()) {
        if (sortable.isNotEmpty()) Box {
            TextButton({ sortMenu = true }) { Icon(AdaptiveIcons.of("sort"), null, Modifier.size(18.dp)); Spacer(Modifier.width(6.dp)); Text(t("android.adaptive.sort", "Sort")) }
            DropdownMenu(sortMenu, { sortMenu = false }) {
                for (c in sortable) androidx.compose.material3.DropdownMenuItem(
                    text = { Text(c.title + (if (m.by == c.id) (if (m.dir == "desc") "  ↓" else "  ↑") else "")) },
                    onClick = { m.onSort(c.id); sortMenu = false },
                )
            }
        }
        if (m.ordered.isEmpty()) m.b.block("empty")?.let { RenderBlock(it, m.ctx) }
        else Column(Modifier.fillMaxWidth().clip(androidx.compose.foundation.shape.RoundedCornerShape(20.dp)), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            m.ordered.forEachIndexed { i, r ->
                androidx.compose.runtime.key(r.key) {
                    val rc = m.rowCtx(r)
                    val raw = LinkedHashMap<String, Any?>(template.raw)
                    if (m.selection == null && raw["onTap"] == null && m.b["onRowTap"] != null) raw["onTap"] = m.b["onRowTap"]
                    if (m.selection == "single" && m.isSelected(r)) raw["accessory"] = "check"
                    if (swipe.isNotEmpty()) raw["swipe"] = swipe
                    if (!m.rowActions.isNullOrEmpty()) raw["menu"] = m.rowActions
                    if (m.selection != null) raw.remove("onTap")
                    // the group's tiles: this wrapper is the tile, the row inside it draws no tile of its own
                    Row(Modifier.fillMaxWidth().clip(androidx.compose.foundation.shape.RoundedCornerShape(4.dp)).background(p.surfaceContainer).let { if (m.selection != null) it.clickable { m.toggle(r.key) } else it }, verticalAlignment = Alignment.CenterVertically) {
                        if (m.selection == "multi") Checkbox(m.isSelected(r), { m.toggle(r.key) }, Modifier.padding(start = 4.dp))
                        Box(Modifier.weight(1f)) {
                            androidx.compose.runtime.CompositionLocalProvider(LocalRowSegment provides RowSegment(androidx.compose.ui.graphics.RectangleShape, Color.Transparent)) { RenderBlock(Block(raw), rc) }
                        }
                    }
                }
            }
        }
        val fcells = m.footer?.get("cells") as? Map<*, *>
        if (fcells != null) Column(Modifier.fillMaxWidth().padding(top = 8.dp).clip(androidx.compose.foundation.shape.RoundedCornerShape(20.dp)).background(p.surfaceContainerHigh)) {
            for (c in m.cols) { val txt = m.footerText(c) ?: continue
                Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp)) {
                    Text(c.title, color = p.onSurface, style = androidx.compose.material3.MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
                    Text(txt, color = p.onSurface, style = androidx.compose.material3.MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"))
                } }
        }
    }
}

// --- wide: the grid -----------------------------------------------------------------------------

@Composable
private fun GridTable(m: TableModel, available: Double) {
    val p = palette()
    val context = LocalContext.current
    val density = LocalDensity.current
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val compactDensity = (m.b["density"] as? String) == "compact"
    val rowH = if (compactDensity) 32.dp else 44.dp
    val textStyle = TextStyle(fontSize = if (compactDensity) 13.sp else 15.sp)
    val tableId = m.b["id"] as? String
    val resizable = m.b["resizable"] != false
    val store = remember { TableWidthsStore.get(context) }
    fun keyOf(c: Col) = TableWidths.key(m.ctx.model.ext.id, m.ctx.model.path, tableId ?: "", c.id)
    val over = remember(m.cols) { mutableStateMapOf<String, Double>().also { o -> if (tableId != null) for (c in m.cols) store.get(keyOf(c))?.let { o[c.id] = it } } }
    val selW = if (m.selection != null) 44.0 else 0.0
    val actW = if (!m.rowActions.isNullOrEmpty()) 44.0 else 0.0
    val widths = TableMath.widths(m.cols.map { it.fixed }, m.cols.map { it.minWidth }, m.cols.map { over[it.id] }, available - selW - actW)
    val total = selW + widths.sum() + actW
    val hs = rememberScrollState()
    val line = Tokens.color("line", p, null)!!
    val surface = p.surfaceContainer
    val headerBg = Tokens.color("surface2", p, null)!!
    val stickyW = (selW + widths[0]).dp
    val height = (m.b["height"] as? Double)?.dp
    val stickyHeader = m.b["stickyHeader"] != false
    val ctx = m.ctx

    @Composable fun Line(h: androidx.compose.ui.unit.Dp, bg: Color, modifier: Modifier, sticky: @Composable () -> Unit, rest: @Composable () -> Unit) {
        Row(modifier.fillMaxWidth().height(h).background(bg)) {
            Row(Modifier.width(stickyW).fillMaxHeight().zIndex(1f).background(bg).drawWithContent {
                drawContent()
                // a shadow where the scrolling columns slide under the sticky one
                if (hs.value > 0) {
                    val w = 6.dp.toPx()
                    val x = if (rtl) 0f else size.width
                    val shade = listOf(Color(0x26000000), Color.Transparent)
                    drawRect(Brush.horizontalGradient(if (rtl) shade.reversed() else shade, startX = if (rtl) -w else x, endX = if (rtl) 0f else x + w), Offset(if (rtl) -w else x, 0f), androidx.compose.ui.geometry.Size(w, size.height))
                }
            }, verticalAlignment = Alignment.CenterVertically) { sticky() }
            Row(Modifier.weight(1f).fillMaxHeight().horizontalScroll(hs), verticalAlignment = Alignment.CenterVertically) { rest() }
        }
    }

    @Composable fun Cell(c: Col, i: Int, content: @Composable () -> Unit) {
        Box(Modifier.width(widths[i].dp).fillMaxHeight().padding(horizontal = 12.dp), contentAlignment = when (c.align) { "center" -> Alignment.Center; "end" -> Alignment.CenterEnd; else -> Alignment.CenterStart }) { content() }
    }

    @Composable fun HeaderCell(c: Col, i: Int) {
        val sorted = m.by == c.id
        Box(Modifier.width(widths[i].dp).fillMaxHeight()) {
            Row(
                Modifier.fillMaxHeight().fillMaxWidth().let { if (c.sortable) it.clickable { m.onSort(c.id) } else it }.padding(start = 12.dp, end = 12.dp)
                    .semantics { heading(); if (sorted) stateDescription = if (m.dir == "desc") t("android.adaptive.sorted_desc", "sorted descending") else t("android.adaptive.sorted_asc", "sorted ascending") },
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = when (c.align) { "center" -> Arrangement.Center; "end" -> Arrangement.End; else -> Arrangement.Start },
            ) {
                Text(c.title, color = Tokens.color("ink2", p, null)!!, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                if (sorted) Icon(AdaptiveIcons.of(if (m.dir == "desc") "chevronDown" else "chevronUp"), null, Modifier.size(16.dp), tint = Tokens.color("ink2", p, null)!!)
            }
            if (resizable) Box(
                Modifier.align(Alignment.CenterEnd).width(24.dp).fillMaxHeight()
                    .pointerInput(c.id) {
                        detectHorizontalDragGestures(onDragEnd = { if (tableId != null) { over[c.id]?.let { w -> store.set(keyOf(c), w); TableWidthsStore.save(context) } } }) { _, dx ->
                            val cur = over[c.id] ?: widths[i]
                            over[c.id] = TableMath.clampWidth(cur + dx / density.density * (if (rtl) -1 else 1), c.minWidth)
                        }
                    }
                    .pointerInput(c.id) { detectTapGestures(onDoubleTap = { over.remove(c.id); if (tableId != null) { store.remove(keyOf(c)); TableWidthsStore.save(context) } }) },
                contentAlignment = Alignment.CenterEnd,
            ) { Box(Modifier.width(1.dp).fillMaxHeight(0.5f).background(line)) }
        }
    }

    @Composable fun Header() {
        Line(rowH, headerBg, Modifier,
            sticky = { if (m.selection != null) Spacer(Modifier.width(44.dp)); HeaderCell(m.cols[0], 0) },
            rest = { for (i in 1 until m.cols.size) HeaderCell(m.cols[i], i); if (actW > 0) Spacer(Modifier.width(actW.dp)) })
    }

    @Composable fun Footer() {
        if (m.footer == null) return
        val label = m.footerLabel()
        val body: @Composable (Col, Int) -> Unit = { c, i ->
            Cell(c, i) {
                val txt = m.footerText(c) ?: if (i == 0) label else null
                if (txt != null) Text(txt, style = textStyle.copy(fontWeight = FontWeight.SemiBold, fontFeatureSettings = if (c.numeric) "tnum" else null), color = p.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis, textAlign = alignOf(c.align))
            }
        }
        Column {
            HorizontalDivider(color = line)
            Line(rowH, headerBg, Modifier,
                sticky = { if (m.selection != null) Spacer(Modifier.width(44.dp)); body(m.cols[0], 0) },
                rest = { for (i in 1 until m.cols.size) body(m.cols[i], i); if (actW > 0) Spacer(Modifier.width(actW.dp)) })
        }
    }

    @Composable fun DataRow(r: TRow, position: Int) {
        val rc = m.rowCtx(r)
        val sel = m.isSelected(r)
        var menu by remember { mutableStateOf(false) }
        val actions = flatMenu(m.rowActions ?: emptyList<Any?>(), rc)
        val tap = m.b["onRowTap"]
        val texts = m.cols.map { c -> formatCell(rc, c, rc.v(c.raw["value"])) }
        Box {
            Line(rowH, if (sel) p.primaryContainer else surface,
                Modifier.semantics(mergeDescendants = true) {
                    collectionItemInfo = CollectionItemInfo(position, 1, 0, m.cols.size)
                    if (m.selection != null) stateDescription = if (sel) t("android.adaptive.selected", "selected") else t("android.adaptive.not_selected", "not selected")
                    if (actions.isNotEmpty()) customActions = actions.map { (l, act) -> CustomAccessibilityAction(l) { rc.run(act); true } }
                }.combinedClickable(onClick = { if (m.selection != null) m.toggle(r.key) else if (tap != null) rc.run(tap) }, onLongClick = { if (!m.rowActions.isNullOrEmpty()) menu = true }),
                sticky = {
                    if (m.selection != null) Box(Modifier.width(44.dp), contentAlignment = Alignment.Center) {
                        if (m.selection == "multi") Checkbox(sel, { m.toggle(r.key) })
                        else if (sel) Icon(AdaptiveIcons.of("check"), null, Modifier.size(20.dp), tint = AccentTextFor(ctx)) }
                    CellText(m.cols[0], 0, texts[0], widths, textStyle, p.onSurface)
                },
                rest = {
                    for (i in 1 until m.cols.size) CellText(m.cols[i], i, texts[i], widths, textStyle, p.onSurface)
                    if (actW > 0) IconButton({ menu = true }, Modifier.size(44.dp)) { Icon(AdaptiveIcons.of("more"), t("android.adaptive.row_actions", "Actions"), tint = Tokens.color("ink2", p, null)!!) }
                })
            DropdownMenu(menu, { menu = false }) { MenuItems(m.rowActions ?: emptyList<Any?>(), rc) { menu = false } }
        }
    }

    val infoMod = Modifier.fillMaxWidth().semantics { collectionInfo = CollectionInfo(m.ordered.size, m.cols.size) }
    if (height != null) {
        Column(infoMod.height(height)) {
            LazyColumn(Modifier.weight(1f)) {
                if (stickyHeader) stickyHeader { Header() } else item { Header() }
                if (m.ordered.isEmpty()) item { m.b.block("empty")?.let { RenderBlock(it, ctx) } }
                items(m.ordered.size, key = { m.ordered[it].key.let { k -> if (k is String || k is Number) k else it } }) { i -> DataRow(m.ordered[i], i); HorizontalDivider(thickness = 0.5.dp, color = line) }
            }
            Footer()
        }
    } else {
        // in the screen's own scroll: the header and the footer pin to the screen's viewport
        val vp = LocalScreenViewport.current
        var top by remember { mutableFloatStateOf(0f) }
        var h by remember { mutableFloatStateOf(0f) }
        val headerPx = with(density) { rowH.toPx() }
        val footerPx = if (m.footer != null) headerPx + 1f else 0f
        Column(infoMod.onGloballyPositioned { top = it.positionInWindow().y; h = it.size.height.toFloat() }) {
            Box(Modifier.zIndex(1f).graphicsLayer { translationY = if (stickyHeader && vp != null) (vp.top - top).coerceIn(0f, Math.max(0f, h - headerPx - footerPx)) else 0f }) { Header() }
            if (m.ordered.isEmpty()) m.b.block("empty")?.let { RenderBlock(it, ctx) }
            m.ordered.forEachIndexed { i, r -> androidx.compose.runtime.key(r.key) { DataRow(r, i); HorizontalDivider(thickness = 0.5.dp, color = line) } }
            Box(Modifier.zIndex(1f).graphicsLayer { translationY = if (vp != null) (vp.bottom - (top + h)).coerceIn(-Math.max(0f, h - headerPx - footerPx), 0f).coerceAtMost(0f) else 0f }) { Footer() }
        }
    }
}

@Composable
private fun AccentTextFor(ctx: Ctx): Color { val p = palette(); return p.primary }

@Composable
private fun CellText(c: Col, i: Int, text: String, widths: List<Double>, style: TextStyle, color: Color) {
    Box(Modifier.width(widths[i].dp).fillMaxHeight().padding(horizontal = 12.dp), contentAlignment = when (c.align) { "center" -> Alignment.Center; "end" -> Alignment.CenterEnd; else -> Alignment.CenterStart }) {
        Text(text, style = style.copy(fontFeatureSettings = if (c.numeric) "tnum" else null), color = color, maxLines = 1, overflow = TextOverflow.Ellipsis, textAlign = alignOf(c.align))
    }
}
