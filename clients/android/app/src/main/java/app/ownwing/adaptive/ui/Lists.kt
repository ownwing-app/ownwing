package app.ownwing.adaptive.ui

import androidx.compose.ui.draw.clip
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.heading
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.expr.Values
import app.ownwing.core.t
import app.ownwing.ui.SettingsIcon
import app.ownwing.ui.IconTile
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingRefresh
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingTile
import app.ownwing.ui.SectionHeader
import app.ownwing.ui.segmentShape
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.toShape
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.graphics.Shape
import kotlinx.coroutines.launch

private enum class Pos { Only, First, Middle, Last }

private sealed interface Entry {
    val key: Any
    class Header(val text: String, override val key: Any) : Entry
    class Footer(val text: String, override val key: Any) : Entry
    class Item(val slot: Slot, val pos: Pos, override val key: Any) : Entry
    class Plain(val slot: Slot, override val key: Any) : Entry
    /** Between two groups when the second has no header to make the space. */
    class Gap(override val key: Any) : Entry
}

private fun entries(children: List<Block>, ctx: Ctx): List<Entry> {
    val out = ArrayList<Entry>()
    val slots = expand(children, ctx)
    var run = ArrayList<Slot>()
    fun flush() {
        run.forEachIndexed { i, s -> out.add(Entry.Item(s, if (run.size == 1) Pos.Only else if (i == 0) Pos.First else if (i == run.lastIndex) Pos.Last else Pos.Middle, s.key)) }
        run = ArrayList()
    }
    for (s in slots) {
        if (s.block.type == "section") {
            flush()
            if (s.ctx.p(s.block, "if") == false) continue
            val header = s.ctx.str(s.block, "header")
            val rows = expand(s.block.blocks("children"), s.ctx, "${s.key}/")
            if (header != null) out.add(Entry.Header(header, "h:${s.key}")) else if (out.isNotEmpty() && rows.isNotEmpty()) out.add(Entry.Gap("g:${s.key}"))
            rows.forEachIndexed { i, r -> out.add(Entry.Item(r, if (rows.size == 1) Pos.Only else if (i == 0) Pos.First else if (i == rows.lastIndex) Pos.Last else Pos.Middle, r.key)) }
            s.ctx.str(s.block, "footer")?.let { out.add(Entry.Footer(it, "f:${s.key}")) }
        } else if (s.block.type == "row" || s.block.type == "field") run.add(s)
        else { flush(); out.add(Entry.Plain(s, s.key)) }
    }
    flush()
    return out
}

/** How the rows of a list or section are tiled: the shape of this row's tile and its colour (null: `surfaceContainer`; plain lists: transparent). */
internal class RowSegment(val shape: Shape, val container: Color?)

/** A row on its own (outside a list or a section) is a lone tile with the group's outer corners. */
internal val LocalRowSegment = compositionLocalOf { RowSegment(segmentShape(true, true), null) }

/** `list` and `settings`: segmented groups of rows (README § 4.3), plain for `style: plain`; lazy unless it sits in a vertical scroll. */
@Composable
fun ListBlock(b: Block, ctx: Ctx, settings: Boolean, modifier: Modifier = Modifier) {
    val style = ctx.str(b, "style") ?: "insetGrouped"
    val list = entries(b.blocks("children"), ctx)
    val unbounded = LocalUnbounded.current
    val plain = style == "plain"
    // in a page's own scroll it stands on the page's edges, as on the web: the margin around it is there already
    val inset = if (plain || unbounded) 0.dp else 16.dp
    val onRefresh = b["onRefresh"]
    val onEnd = b["onEnd"]
    val scope = rememberCoroutineScope()
    var refreshing by remember { mutableStateOf(false) }
    val state = rememberLazyListState(initialFirstVisibleItemIndex = if (LocalStartAtEnd.current) (list.size - 1).coerceAtLeast(0) else 0)
    if (!unbounded) RegisterLazy(ctx, state) { id -> list.indexOfFirst { e -> val sl = when (e) { is Entry.Item -> e.slot; is Entry.Plain -> e.slot; else -> null }; sl != null && sl.ctx.p(sl.block, "id") == id }.takeIf { it >= 0 } }
    if (onEnd != null && !unbounded) LaunchedEffect(list.size) {
        snapshotFlow { val l = state.layoutInfo; (l.visibleItemsInfo.lastOrNull()?.index ?: -1) >= l.totalItemsCount - 2 && l.totalItemsCount > 0 }.collect { near -> if (near) ctx.run(onEnd) }
    }
    val content: @Composable (Entry, Boolean) -> Unit = { e, first -> EntryView(e, ctx, settings, plain, inset, first) }
    val body: @Composable () -> Unit = {
        if (unbounded) Column(Modifier.fillMaxWidth().padding(vertical = 8.dp)) { list.forEachIndexed { i, e -> key(e.key) { content(e, i == 0) } } }
        else LazyColumn(Modifier.fillMaxSize(), state = state, contentPadding = PaddingValues(vertical = 8.dp)) {
            items(list.size, key = { list[it].key }) { content(list[it], it == 0) }
        }
    }
    CompositionLocalProviderUnbounded {
        if (onRefresh != null) OwnWingRefresh(refreshing = refreshing, onRefresh = { refreshing = true; scope.launch { ctx.runner().run(onRefresh); waitForSources(ctx); refreshing = false } }, modifier = modifier) { body() }
        else Box(modifier) { body() }
    }
}

@Composable
private fun CompositionLocalProviderUnbounded(content: @Composable () -> Unit) = content()

@Composable
private fun EntryView(e: Entry, ctx: Ctx, settings: Boolean, plain: Boolean, inset: Dp, first: Boolean) {
    when (e) {
        is Entry.Header -> SectionHeader(e.text, Modifier.padding(horizontal = inset, vertical = 0.dp).padding(top = if (first) 0.dp else 16.dp).headingSemantics())
        is Entry.Footer -> Text(e.text, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(start = inset + 16.dp, end = inset + 16.dp, top = 8.dp, bottom = 4.dp))
        is Entry.Plain -> RenderBlock(e.slot.block, e.slot.ctx, Modifier.fillMaxWidth().padding(horizontal = inset))
        is Entry.Gap -> Spacer(Modifier.height(24.dp))
        is Entry.Item -> {
            val firstOf = e.pos == Pos.First || e.pos == Pos.Only
            val lastOf = e.pos == Pos.Last || e.pos == Pos.Only
            val seg = if (plain) RowSegment(androidx.compose.ui.graphics.RectangleShape, Color.Transparent) else RowSegment(segmentShape(firstOf, lastOf), null)
            Box(Modifier.fillMaxWidth().padding(horizontal = inset).padding(bottom = if (lastOf || plain) 0.dp else 2.dp)) {
                CompositionLocalProvider(LocalSettingsRows provides settings, LocalRowSegment provides seg) {
                    if (e.slot.block.type == "row") RenderBlock(e.slot.block, e.slot.ctx, Modifier.fillMaxWidth())
                    else OwnWingTile(shape = seg.shape, container = seg.container ?: MaterialTheme.colorScheme.surfaceContainer) { RenderBlock(e.slot.block, e.slot.ctx, Modifier.fillMaxWidth()) }
                }
            }
        }
    }
}

internal val LocalSettingsRows = androidx.compose.runtime.compositionLocalOf { false }

private fun Modifier.headingSemantics(): Modifier = this.semantics { heading() }

/** `row` (README § 4.3): an [OwnWingRow], its tile shaped by the list or section around it. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RowBlock(b: Block, ctx: Ctx) {
    val p = palette()
    val chips = LocalSettingsRows.current
    val seg = LocalRowSegment.current
    val accent = ctx.host.accent ?: p.primary
    val title = ctx.str(b, "title")
    val subtitle = ctx.str(b, "subtitle")?.takeIf { it.isNotEmpty() }
    val value = ctx.str(b, "value")?.takeIf { it.isNotEmpty() }
    val icon = ctx.str(b, "icon")
    val image = ctx.str(b, "image")
    val badge = ctx.str(b, "badge")
    val accessory = ctx.str(b, "accessory") ?: "none"
    val destructive = ctx.str(b, "role") == "destructive"
    val iconColor = ctx.color(b, "iconColor", p, if (destructive) p.error else accent)!!
    val tappable = b["onTap"] != null
    val leadingBlock = b.block("leading")
    val contentBlock = b.block("content")
    val trailingBlock = b.block("trailing")

    val leadingUi: (@Composable () -> Unit)? = when {
        // a block where the icon or image would be: at most 40 x 40, clipped
        leadingBlock != null -> { { Box(Modifier.sizeIn(maxWidth = 40.dp, maxHeight = 40.dp).clipToBounds()) { RenderBlock(leadingBlock, ctx) } } }
        image != null -> { {
            Box(Modifier.size(40.dp).clip(CircleShape).background(p.surfaceContainerHighest), contentAlignment = Alignment.Center) {
                val bmp = rememberImage(image, ctx.host.transport)
                if (bmp != null) androidx.compose.foundation.Image(bmp, null, contentScale = androidx.compose.ui.layout.ContentScale.Crop, modifier = Modifier.fillMaxSize())
                else Icon(AdaptiveIcons.of("person"), null, tint = p.onSurfaceVariant)
            }
        } }
        // a settings-like row's circle and a content row's tile: the document's colour as a tonal pair, never a saturated fill with a white glyph
        icon != null && chips -> { { val (c, on) = tonal(iconColor); SettingsIcon(AdaptiveIcons.of(icon), c, on) } }
        icon != null && (b.has("iconColor") || destructive) -> { { val (c, on) = tonal(iconColor); IconTile(AdaptiveIcons.of(icon), container = c, content = on) } }
        icon != null -> { { IconTile(AdaptiveIcons.of(icon), container = p.primaryContainer, content = p.onPrimaryContainer) } }
        else -> null
    }
    // a trailing block, a badge, the accessory's check or info (a chevron draws nothing on Android: the ripple says it opens)
    val showAccessory = accessory == "check" || accessory == "info"
    val trailingUi: (@Composable () -> Unit)? = if (trailingBlock != null || badge != null || showAccessory) { {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (trailingBlock != null) RenderBlock(trailingBlock, ctx)
            if (badge != null) { val (bc, bon) = tonal(accent); Box(Modifier.background(bc, RoundedCornerShape(50)).padding(horizontal = 8.dp, vertical = 2.dp)) { Text(badge, color = bon, style = MaterialTheme.typography.labelMedium) } }
            if (showAccessory) Icon(AdaptiveIcons.of(accessory), null, Modifier.size(24.dp), tint = p.primary)
        }
    } } else null

    val swipe = (b["swipe"] as? List<*>)?.mapNotNull { it as? Map<*, *> } ?: emptyList()
    val lead = (b["leadingSwipe"] as? List<*>)?.mapNotNull { it as? Map<*, *> } ?: emptyList()
    val container = seg.container ?: p.surfaceContainer
    val row: @Composable (Modifier) -> Unit = { m ->
        OwnWingRow(
            title = title ?: "", value = if (trailingBlock == null) value else null, supporting = if (contentBlock == null) subtitle else null,
            icon = leadingUi, titleColor = if (destructive) p.error else null,
            onClick = if (tappable) ({ ctx.run(b["onTap"]) }) else null,
            trailing = trailingUi, modifier = m, shape = seg.shape, container = container,
            content = contentBlock?.let { cb -> { RenderBlock(cb, ctx) } },
        )
    }
    if (swipe.isEmpty() && lead.isEmpty()) { row(Modifier.fillMaxWidth()); return }
    val state = rememberSwipeToDismissBoxState(confirmValueChange = { v ->
        val actions = when (v) { SwipeToDismissBoxValue.EndToStart -> swipe; SwipeToDismissBoxValue.StartToEnd -> lead; else -> emptyList() }
        actions.firstOrNull()?.let { ctx.run(it["action"]) }
        false
    })
    SwipeToDismissBox(
        state = state,
        modifier = Modifier.clip(seg.shape),
        enableDismissFromStartToEnd = lead.isNotEmpty(),
        enableDismissFromEndToStart = swipe.isNotEmpty(),
        backgroundContent = {
            val acts = when (state.dismissDirection) { SwipeToDismissBoxValue.StartToEnd -> lead; else -> swipe }
            val a = acts.firstOrNull()
            val tint = if (a?.get("role") == "destructive") p.error else Tokens.color(ctx.v(a?.get("tint")), p, accent) ?: accent
            if (state.dismissDirection != SwipeToDismissBoxValue.Settled) Row(Modifier.fillMaxSize().background(tint).padding(horizontal = 24.dp), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = if (state.dismissDirection == SwipeToDismissBoxValue.StartToEnd) Arrangement.Start else Arrangement.End) {
                (a?.get("icon") as? String)?.let { Icon(AdaptiveIcons.of(it), ctx.v(a["label"]) as? String, tint = inkOnAccent(tint)) }
            }
        },
    ) { row(Modifier.fillMaxWidth()) }
}

/** `detail`: a header (a shaped icon or the photo, the title in `headlineMedium`), a segmented group of label/value fields, then any sections (README § 4.3). */
@Composable
fun DetailBlock(b: Block, ctx: Ctx) {
    val p = palette()
    val accent = ctx.host.accent ?: p.primary
    val title = ctx.str(b, "title"); val subtitle = ctx.str(b, "subtitle")
    val icon = ctx.str(b, "icon"); val image = ctx.str(b, "image")
    val iconColor = ctx.color(b, "iconColor", p, accent)!!
    val fields = (b["fields"] as? List<*>)?.mapNotNull { it as? Map<*, *> }?.filter { f -> !f.containsKey("if") || Values.truthy(ctx.v(f["if"])) } ?: emptyList()
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Column(Modifier.fillMaxWidth().padding(bottom = 16.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (icon != null) {
                val tinted = b.has("iconColor")
                val (tonalC, tonalOn) = tonal(iconColor)
                Box(Modifier.size(96.dp).clip(MaterialShapes.Cookie9Sided.toShape()).background(if (tinted) tonalC else p.primaryContainer), contentAlignment = Alignment.Center) {
                    Icon(AdaptiveIcons.of(icon), null, Modifier.size(44.dp), tint = if (tinted) tonalOn else p.onPrimaryContainer)
                }
            }
            if (image != null) {
                val bmp = rememberImage(image, ctx.host.transport)
                bmp?.let { androidx.compose.foundation.Image(it, null, Modifier.size(96.dp).clip(MaterialShapes.Cookie9Sided.toShape()), contentScale = androidx.compose.ui.layout.ContentScale.Crop) }
            }
            if (title != null) Text(title, color = p.onSurface, style = MaterialTheme.typography.headlineMediumEmphasized, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
            if (!subtitle.isNullOrEmpty()) Text(subtitle, color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyLarge, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
        }
        if (fields.isNotEmpty()) OwnWingGroup {
            for (f in fields) {
                val label = ctx.v(f["label"])?.toString() ?: ""
                val v = ctx.v(f["value"])?.let { Values.str(it) } ?: ""
                val copyable = ctx.v(f["copyable"]) == true
                val tap = f["onTap"]
                OwnWingRow(
                    title = v, supporting = label.takeIf { it.isNotEmpty() }, titleColor = if (tap != null) p.primary else null,
                    onClick = if (tap != null) ({ ctx.run(tap) }) else null,
                    onLongClick = if (copyable) ({ ctx.host.copy(v).also { ctx.host.toast(t("android.adaptive.copied", "Copied"), "info") } }) else null,
                )
            }
        }
        for (s in expand(b.blocks("children"), ctx)) key(s.key) { SectionOrField(s.block, s.ctx) }
    }
}
