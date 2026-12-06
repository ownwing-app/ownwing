package app.ownwing.notes.ui

import android.graphics.BitmapFactory
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.lazy.staggeredgrid.LazyVerticalStaggeredGrid
import androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridState
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridItemSpan
import androidx.compose.foundation.lazy.staggeredgrid.rememberLazyStaggeredGridState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.material3.AssistChip
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.ownwing.core.t
import app.ownwing.notes.NotesFolder
import app.ownwing.notes.NotesSummary
import app.ownwing.notes.NotesTag
import app.ownwing.notes.NotesView
import app.ownwing.ui.EmptyState
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.LoadingState
import app.ownwing.ui.OwnWingFab
import app.ownwing.ui.OwnWingRefresh
import app.ownwing.ui.OwnWingSearchBar
import app.ownwing.ui.RootTopBar
import app.ownwing.ui.SectionHeader
import app.ownwing.ui.rememberFabExpanded
import app.ownwing.ui.rememberRootScrollBehavior
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Where a note's pictures come from (the signed-in session); none in a screenshot, where they are grey tiles. */
val LocalAttachments = staticCompositionLocalOf<(suspend (String) -> ByteArray)?> { null }

private object AttachmentCache { val cache = android.util.LruCache<String, ImageBitmap>(80) }

/** A note's picture (an attachment), fetched with the session and decoded small. */
@Composable
fun Attachment(id: String, modifier: Modifier = Modifier, fit: ContentScale = ContentScale.Crop, maxPx: Int = 600) {
    val load = LocalAttachments.current
    var img by remember(id) { mutableStateOf<ImageBitmap?>(runCatching { AttachmentCache.cache.get(id) }.getOrNull()) }
    LaunchedEffect(id) {
        if (img == null && load != null) img = runCatching {
            withContext(Dispatchers.Default) {
                val bytes = load(id)
                val b = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                BitmapFactory.decodeByteArray(bytes, 0, bytes.size, b)
                var s = 1
                while (b.outWidth / (s * 2) >= maxPx) s *= 2
                BitmapFactory.decodeByteArray(bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = s })?.asImageBitmap()
            }
        }.getOrNull()?.also { AttachmentCache.cache.put(id, it) }
    }
    val shown = img
    if (shown != null) Image(shown, null, contentScale = fit, modifier = modifier)
    else Box((if (fit == ContentScale.FillWidth) modifier.height(180.dp) else modifier).background(MaterialTheme.colorScheme.surfaceContainerHighest), contentAlignment = Alignment.Center) {
        Icon(Sym.Image, null, tint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.5f), modifier = Modifier.size(28.dp))
    }
}

/** Lets a row of chips run to the screen's edges inside a padded list: it grows by [by] on both sides. */
fun Modifier.bleed(by: Dp): Modifier = layout { measurable, constraints ->
    val px = by.roundToPx()
    val wider = constraints.copy(minWidth = constraints.maxWidth + 2 * px, maxWidth = constraints.maxWidth + 2 * px)
    val p = measurable.measure(wider)
    layout(constraints.maxWidth, p.height) { p.placeRelative(-px, 0) }
}

/** A segmented list's corner for row [i] of [n]: 20 dp on the group's outer corners, 4 dp between rows. */
fun segment(i: Int, n: Int): Shape {
    val top = if (i == 0) 20.dp else 4.dp
    val bottom = if (i == n - 1) 20.dp else 4.dp
    return RoundedCornerShape(topStart = top, topEnd = top, bottomStart = bottom, bottomEnd = bottom)
}

/** A tag on a card: a small tonal pill. */
@Composable
fun TagPill(tag: String) {
    val c = MaterialTheme.colorScheme
    Text("#$tag", style = MaterialTheme.typography.labelMedium, color = c.onSecondaryContainer, maxLines = 1, overflow = TextOverflow.Ellipsis,
        modifier = Modifier.clip(CircleShape).background(c.secondaryContainer).padding(horizontal = 10.dp, vertical = 3.dp))
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TagRow(tags: List<String>) {
    if (tags.isEmpty()) return
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        for (tg in tags.take(3)) TagPill(tg)
        if (tags.size > 3) Text("+${tags.size - 3}", style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 3.dp))
    }
}

private fun NotesSummary.shownTitle() = title.ifEmpty { t("android.notes.untitled", "New note") }

/** A note in the grid: `surfaceContainerLow`, the `large` shape, its picture, title, the first lines, a pin, its tags. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun NoteCard(n: NotesSummary, open: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier, menu: @Composable (dismiss: () -> Unit) -> Unit = {}) {
    val c = MaterialTheme.colorScheme
    var menuOpen by remember { mutableStateOf(false) }
    val color by animateColorAsState(if (open) c.secondaryContainer else c.surfaceContainerLow, label = "card")
    Box(modifier.fillMaxWidth()) {
        Column(
            Modifier.fillMaxWidth().clip(MaterialTheme.shapes.large).background(color).border(1.dp, c.outlineVariant.copy(alpha = if (open) 0f else 0.6f), MaterialTheme.shapes.large)
                .combinedClickable(onClick = onClick, onLongClick = { menuOpen = true }),
        ) {
            n.thumb?.let { Attachment(it, Modifier.fillMaxWidth().height(112.dp)) }
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(verticalAlignment = Alignment.Top, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(n.shownTitle(), style = MaterialTheme.typography.titleMedium, color = if (open) c.onSecondaryContainer else c.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                    if (n.pinned) Icon(Sym.PushPinFill, t("android.notes.view.pinned", "Pinned"), tint = c.primary, modifier = Modifier.size(18.dp))
                }
                if (n.locked) Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Icon(Sym.Lock, null, tint = c.onSurfaceVariant, modifier = Modifier.size(16.dp))
                    Text(t("android.notes.locked_snippet", "Locked"), style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant)
                } else if (n.snippet.isNotEmpty()) Text(n.snippet, style = MaterialTheme.typography.bodyMedium, color = if (open) c.onSecondaryContainer else c.onSurfaceVariant, maxLines = 6, overflow = TextOverflow.Ellipsis)
                TagRow(n.tags)
                if (n.owner != null) Text(t("android.notes.shared_by", "Shared by {name}", mapOf("name" to n.owner.name)), style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant)
                else Text(whenOf(n.updatedAt), style = MaterialTheme.typography.labelSmall, color = c.onSurfaceVariant)
            }
        }
        androidx.compose.material3.DropdownMenu(menuOpen, { menuOpen = false }) { menu { menuOpen = false } }
    }
}

/** A note in the list: a segmented tile (20 dp outer corners, 4 dp inner), title, snippet, tags, its picture, a `⋮` menu. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun NoteListItem(n: NotesSummary, index: Int, count: Int, open: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier, menu: @Composable (dismiss: () -> Unit) -> Unit = {}) {
    val c = MaterialTheme.colorScheme
    var menuOpen by remember { mutableStateOf(false) }
    val color by animateColorAsState(if (open) c.secondaryContainer else c.surfaceContainerLow, label = "item")
    Row(
        modifier.fillMaxWidth().clip(segment(index, count)).background(color).combinedClickable(onClick = onClick, onLongClick = { menuOpen = true })
            .padding(start = 16.dp, end = 4.dp, top = 12.dp, bottom = 12.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (n.locked) Icon(Sym.Lock, t("android.notes.locked_snippet", "Locked"), tint = c.onSurfaceVariant, modifier = Modifier.size(18.dp))
                Text(n.shownTitle(), style = MaterialTheme.typography.titleMedium, color = c.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                if (n.pinned) Icon(Sym.PushPinFill, t("android.notes.view.pinned", "Pinned"), tint = c.primary, modifier = Modifier.size(18.dp))
            }
            val line = listOfNotNull(whenOf(n.updatedAt), if (n.locked) null else n.snippet.takeIf { it.isNotEmpty() }).joinToString("  ")
            Text(line, style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant, maxLines = 2, overflow = TextOverflow.Ellipsis)
            TagRow(n.tags)
            if (n.owner != null) Text(t("android.notes.shared_by", "Shared by {name}", mapOf("name" to n.owner.name)), style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant)
        }
        n.thumb?.let { Attachment(it, Modifier.size(56.dp).clip(MaterialTheme.shapes.medium)) }
        Box {
            IconButton(onClick = { menuOpen = true }) { Icon(Sym.MoreVert, t("android.notes.more", "More"), tint = c.onSurfaceVariant) }
            androidx.compose.material3.DropdownMenu(menuOpen, { menuOpen = false }) { menu { menuOpen = false } }
        }
    }
}

/** What a screen of notes shows. */
class BrowseUi(
    val title: String,
    val place: NotesPlace,
    val notes: List<NotesSummary>?,
    val error: String? = null,
    val gallery: Boolean = true,
    /** Notes' own first tab: the search bar, the places as chips, the folder you are in. */
    val home: Boolean = false,
    val folders: List<NotesFolder> = emptyList(),
    val tags: List<NotesTag> = emptyList(),
    val trash: Boolean = false,
    val trashNote: String? = null,
    val trashDays: Int = 30,
    val pending: Int = 0,
    val canAdd: Boolean = true,
    val showFab: Boolean = true,
    /** the note open beside the list (wide windows) */
    val open: String? = null,
    val refreshing: Boolean = false,
)

/** What the person can do on it. */
class BrowseActions(
    val open: (NotesSummary) -> Unit = {},
    val newNote: () -> Unit = {},
    val setPlace: (NotesPlace) -> Unit = {},
    val toggleGallery: () -> Unit = {},
    val search: () -> Unit = {},
    val emptyTrash: () -> Unit = {},
    val newFolder: (parent: String?) -> Unit = {},
    val refresh: () -> Unit = {},
    val noteMenu: @Composable (NotesSummary, dismiss: () -> Unit) -> Unit = { _, _ -> },
    val folderMenu: @Composable (NotesFolder, dismiss: () -> Unit) -> Unit = { _, _ -> },
    val account: @Composable () -> Unit = {},
)

/** The words of an empty place: the iPhone's title and text. */
@Composable
private fun EmptyPlace(ui: BrowseUi, a: BrowseActions) {
    val (icon, title, text) = when {
        ui.trash -> Triple(Sym.Folder, t("android.notes.nothing.trash", "The trash is empty"), t("android.notes.nothing.trash_text", "Deleted notes stay here for {days, plural, one {# day} other {# days}}.", mapOf("days" to ui.trashDays)))
        ui.place is NotesPlace.View && ui.place.view == NotesView.PINNED -> Triple(Sym.PushPin, t("android.notes.nothing.pinned", "No pinned notes"), t("android.notes.nothing.pinned_text", "Pin a note to keep it at the top."))
        ui.place is NotesPlace.View && ui.place.view == NotesView.LOCKED -> Triple(Sym.Lock, t("android.notes.nothing.locked", "No locked notes"), t("android.notes.nothing.locked_text", "Lock a note from its menu to keep it behind your fingerprint or face unlock."))
        ui.place is NotesPlace.View && ui.place.view == NotesView.SHARED -> Triple(Sym.Folder, t("android.notes.nothing.shared", "Nothing shared with you"), t("android.notes.nothing.shared_text", "Notes and folders others share with you show here."))
        else -> Triple(Sym.Edit, t("android.notes.nothing.notes", "No notes yet"), t("android.notes.nothing.notes_text", "Tap the pencil to write one."))
    }
    EmptyState(icon, title, text, Modifier.padding(top = 24.dp), action = if (ui.canAdd && !ui.trash && !(ui.place is NotesPlace.View && ui.place.view in listOf(NotesView.PINNED, NotesView.LOCKED, NotesView.SHARED))) t("android.notes.new_note", "New note") to a.newNote else null)
}

/** Places as chips: All, Pinned, Locked, the top folders, the tags, and New folder. */
@Composable
private fun PlaceChips(ui: BrowseUi, a: BrowseActions) {
    val place = ui.place
    // a nested folder highlights its top-level ancestor
    fun top(id: String): String { var f = ui.folders.firstOrNull { it.id == id }; while (f?.parent != null) f = ui.folders.firstOrNull { it.id == f!!.parent }; return f?.id ?: id }
    val inFolder = (place as? NotesPlace.Folder)?.let { top(it.id) }
    @Composable fun chip(selected: Boolean, label: String, icon: ImageVector?, onClick: () -> Unit) = FilterChip(
        selected, onClick, { Text(label) },
        leadingIcon = { if (selected) Icon(Sym.Check, null, Modifier.size(18.dp)) else if (icon != null) Icon(icon, null, Modifier.size(18.dp)) },
    )
    val tops = ui.folders.filter { it.parent == null }.sortedBy { it.name.lowercase() }
    val chipsState = rememberLazyListState()
    // the chosen place comes into view when it is picked from elsewhere (back from a nested folder, a tag)
    val index = when (place) {
        NotesPlace.View(NotesView.ALL) -> 0; NotesPlace.View(NotesView.PINNED) -> 1; NotesPlace.View(NotesView.LOCKED) -> 2
        is NotesPlace.Folder -> 3 + tops.indexOfFirst { it.id == inFolder }.coerceAtLeast(0)
        is NotesPlace.Tag -> 3 + tops.size + ui.tags.indexOfFirst { it.tag == place.tag }.coerceAtLeast(0)
        else -> 0
    }
    LaunchedEffect(index) { chipsState.animateScrollToItem(index) }
    LazyRow(Modifier.bleed(16.dp), chipsState, contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        item { chip(place == NotesPlace.View(NotesView.ALL), t("android.notes.view.all", "All notes"), null) { a.setPlace(NotesPlace.View(NotesView.ALL)) } }
        item { chip(place == NotesPlace.View(NotesView.PINNED), t("android.notes.view.pinned", "Pinned"), Sym.PushPin) { a.setPlace(NotesPlace.View(NotesView.PINNED)) } }
        item { chip(place == NotesPlace.View(NotesView.LOCKED), t("android.notes.view.locked", "Locked"), Sym.Lock) { a.setPlace(NotesPlace.View(NotesView.LOCKED)) } }
        for (f in tops) item(key = "f:${f.id}") {
            chip(inFolder == f.id, f.name, Sym.Folder) { a.setPlace(NotesPlace.Folder(f.id, f.name)) }
        }
        for (tg in ui.tags) item(key = "t:${tg.tag}") { chip(place == NotesPlace.Tag(tg.tag), "#${tg.tag}", null) { a.setPlace(NotesPlace.Tag(tg.tag)) } }
        item { AssistChip({ a.newFolder(null) }, { Text(t("android.notes.new_folder", "New folder")) }, leadingIcon = { Icon(Sym.CreateNewFolder, null, Modifier.size(18.dp)) }) }
    }
}

/** The folder you are in: its name and who shares it, a `⋮` menu, and its subfolders as chips. */
@Composable
private fun FolderHeader(ui: BrowseUi, a: BrowseActions) {
    val c = MaterialTheme.colorScheme
    val place = ui.place as? NotesPlace.Folder ?: return
    val f = ui.folders.firstOrNull { it.id == place.id }
    var menu by remember { mutableStateOf(false) }
    val subs = ui.folders.filter { it.parent == place.id }.sortedBy { it.name.lowercase() }
    Column(Modifier.fillMaxWidth().padding(top = 4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Icon(Sym.Folder, null, tint = c.primary, modifier = Modifier.size(24.dp))
            Column(Modifier.weight(1f)) {
                Text(place.name, style = MaterialTheme.typography.titleLarge, color = c.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
                if (f?.owner != null) Text(t("android.notes.shared_by", "Shared by {name}", mapOf("name" to f.owner.name)), style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant)
            }
            if (f != null) Box {
                IconButton({ menu = true }) { Icon(Sym.MoreVert, t("android.notes.more", "More"), tint = c.onSurfaceVariant) }
                androidx.compose.material3.DropdownMenu(menu, { menu = false }) { a.folderMenu(f) { menu = false } }
            }
        }
        if (subs.isNotEmpty()) LazyRow(Modifier.bleed(16.dp), contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (s in subs) item(key = s.id) { AssistChip({ a.setPlace(NotesPlace.Folder(s.id, s.name)) }, { Text(s.name) }, leadingIcon = { Icon(Sym.Folder, null, Modifier.size(18.dp)) }) }
        }
    }
}

@Composable
private fun BrowseHeader(ui: BrowseUi, a: BrowseActions) {
    val c = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (ui.home) {
            val hint = t("android.notes.search_prompt", "Search your notes")
            Box(Modifier.padding(top = 4.dp)) {
                OwnWingSearchBar("", {}, hint)
                Box(Modifier.matchParentSize().semantics { role = Role.Button; contentDescription = hint }.clickable(onClick = a.search))
            }
            PlaceChips(ui, a)
            FolderHeader(ui, a)
        }
        if (ui.pending > 0) Text(
            t("android.notes.waiting", "{count, plural, one {# change is} other {# changes are}} waiting for your server.", mapOf("count" to ui.pending)),
            style = MaterialTheme.typography.labelLarge, color = c.onSecondaryContainer,
            modifier = Modifier.clip(CircleShape).background(c.secondaryContainer).padding(horizontal = 14.dp, vertical = 8.dp),
        )
        ui.trashNote?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant) }
    }
}

/** True while the grid scrolls up or sits at the top (the FAB shows its label then). */
@Composable
private fun rememberGridFabExpanded(state: LazyStaggeredGridState): Boolean {
    var previousIndex by remember(state) { mutableIntStateOf(state.firstVisibleItemIndex) }
    var previousOffset by remember(state) { mutableIntStateOf(state.firstVisibleItemScrollOffset) }
    val expanded by remember(state) {
        derivedStateOf {
            val up = if (previousIndex != state.firstVisibleItemIndex) previousIndex > state.firstVisibleItemIndex else previousOffset >= state.firstVisibleItemScrollOffset
            previousIndex = state.firstVisibleItemIndex
            previousOffset = state.firstVisibleItemScrollOffset
            up
        }
    }
    return expanded
}

/**
 * A screen of notes (Notes' tabs): the large top bar, then a staggered grid of cards or a list, under it the
 * search bar and places on Notes' first tab, the "New note" FAB that shrinks on scroll, pull to refresh.
 * Stateless: [ui] is what to draw and [a] what the touches do, so a screenshot can draw it from fixtures.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun NotesBrowseContent(ui: BrowseUi, a: BrowseActions, modifier: Modifier = Modifier, navigationIcon: @Composable () -> Unit = {}, snackbarHost: @Composable () -> Unit = {}) {
    val c = MaterialTheme.colorScheme
    val scroll = rememberRootScrollBehavior()
    val gridState = rememberLazyStaggeredGridState()
    val listState = rememberLazyListState()
    val showGrid = ui.gallery && !ui.trash
    val gridExpanded = rememberGridFabExpanded(gridState)
    val listExpanded = rememberFabExpanded(listState)
    val notes = ui.notes
    val sections = remember(notes, ui.place) {
        if (notes != null && ui.place == NotesPlace.View(NotesView.ALL) && notes.any { it.pinned } && notes.any { !it.pinned }) notes.filter { it.pinned } to notes.filter { !it.pinned } else null
    }
    Scaffold(
        modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = {
            RootTopBar(ui.title, scrollBehavior = scroll, navigationIcon = navigationIcon, actions = {
                if (ui.trash) { if (!notes.isNullOrEmpty()) TextButton(a.emptyTrash) { Text(t("android.notes.empty_action", "Empty"), color = c.error) } }
                else IconButton(a.toggleGallery) {
                    Icon(if (ui.gallery) Sym.ViewAgenda else Sym.GridView, t("android.notes.view_toggle", "List or gallery"))
                }
                a.account()
            })
        },
        floatingActionButton = { if (ui.showFab && ui.canAdd && !ui.trash) OwnWingFab(t("android.notes.new_note", "New note"), Sym.Edit, a.newNote, if (showGrid) gridExpanded else listExpanded) },
        snackbarHost = snackbarHost, containerColor = c.surface, contentWindowInsets = WindowInsets(0),
    ) { pad ->
        OwnWingRefresh(ui.refreshing, a.refresh, Modifier.padding(pad).fillMaxSize()) {
            val header: @Composable () -> Unit = { BrowseHeader(ui, a) }
            val body: @Composable () -> Unit = {
                when {
                    notes == null -> if (ui.error != null) ErrorBanner(ui.error, Modifier.padding(vertical = 12.dp)) else LoadingState(Modifier.padding(top = 48.dp))
                    notes.isEmpty() -> EmptyPlace(ui, a)
                }
            }
            if (showGrid) LazyVerticalStaggeredGrid(
                StaggeredGridCells.Adaptive((160 * androidx.compose.ui.platform.LocalDensity.current.fontScale.coerceAtLeast(1f)).dp), Modifier.fillMaxSize(), gridState,
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 104.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp), verticalItemSpacing = 12.dp,
            ) {
                item(key = "header", span = StaggeredGridItemSpan.FullLine) { header() }
                if (notes.isNullOrEmpty()) item(key = "body", span = StaggeredGridItemSpan.FullLine) { body() }
                else if (sections != null) {
                    item(key = "h:pinned", span = StaggeredGridItemSpan.FullLine) { SectionHeader(t("android.notes.view.pinned", "Pinned"), Modifier.padding(start = 0.dp)) }
                    items(sections.first.size, key = { sections.first[it].id }) { i -> val n = sections.first[i]; NoteCard(n, n.id == ui.open, { a.open(n) }, menu = { d -> a.noteMenu(n, d) }) }
                    item(key = "h:others", span = StaggeredGridItemSpan.FullLine) { SectionHeader(t("android.notes.others", "Others"), Modifier.padding(start = 0.dp)) }
                    items(sections.second.size, key = { sections.second[it].id }) { i -> val n = sections.second[i]; NoteCard(n, n.id == ui.open, { a.open(n) }, menu = { d -> a.noteMenu(n, d) }) }
                } else items(notes.size, key = { notes[it].id }) { i -> val n = notes[i]; NoteCard(n, n.id == ui.open, { a.open(n) }, menu = { d -> a.noteMenu(n, d) }) }
            } else LazyColumn(Modifier.fillMaxSize(), listState, contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 104.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                item(key = "header") { Column(Modifier.padding(bottom = 10.dp)) { header() } }
                if (notes.isNullOrEmpty()) item(key = "body") { body() }
                else itemsIndexed(notes, key = { _, n -> n.id }) { i, n -> NoteListItem(n, i, notes.size, n.id == ui.open, { a.open(n) }, menu = { d -> a.noteMenu(n, d) }) }
            }
        }
    }
}

/** The round checkbox of a checklist: an outline that fills in `primary` with a spring and draws its tick. */
@Composable
fun RoundCheck(checked: Boolean, onChange: (Boolean) -> Unit, enabled: Boolean, label: String, modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    val spec = MaterialTheme.motionScheme.fastEffectsSpec<Color>()
    val fill by animateColorAsState(if (checked) c.primary else Color.Transparent, spec, label = "fill")
    val edge by animateColorAsState(if (checked) c.primary else c.outline, spec, label = "edge")
    val tick by animateFloatAsState(if (checked) 1f else 0f, MaterialTheme.motionScheme.fastSpatialSpec(), label = "tick")
    Box(
        modifier.size(40.dp).semantics { role = Role.Checkbox; contentDescription = label; stateDescription = if (checked) "✓" else "" }
            .clickable(enabled = enabled, role = Role.Checkbox, onClick = { onChange(!checked) }),
        contentAlignment = Alignment.Center,
    ) {
        Box(Modifier.size(22.dp).clip(CircleShape).background(fill).border(2.dp, edge, CircleShape), contentAlignment = Alignment.Center) {
            if (tick > 0.01f) Icon(Sym.Check, null, tint = c.onPrimary, modifier = Modifier.size(16.dp).scale(tick))
        }
    }
}

/** A note's blank page while no note is open beside the list (wide windows). */
@Composable
fun NothingOpen(modifier: Modifier = Modifier) {
    Box(modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface), contentAlignment = Alignment.Center) {
        EmptyState(Sym.Edit, t("android.notes.select", "Select a note"), t("android.notes.select_text", "Pick one from the list, or write a new one."))
    }
}

