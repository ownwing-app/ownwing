package app.ownwing.files.ui

import app.ownwing.app.NotificationsBell
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.material3.CardDefaults
import androidx.compose.ui.layout.ContentScale
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FloatingToolbarDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.HorizontalFloatingToolbar
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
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
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.ownwing.core.ModuleID
import app.ownwing.core.t
import app.ownwing.files.FilesCrumb
import app.ownwing.files.FilesListing
import app.ownwing.files.FilesNode
import app.ownwing.files.FilesRules
import app.ownwing.files.FilesSpace
import app.ownwing.ui.EmptyState
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.LoadingState
import app.ownwing.ui.ModuleAccountMenu
import app.ownwing.ui.OwnWingFabMenu
import app.ownwing.ui.FabAction
import app.ownwing.ui.OwnWingRefresh
import app.ownwing.ui.OwnWingSearchBar
import app.ownwing.ui.PushedTopBar
import app.ownwing.ui.RootTopBar
import app.ownwing.ui.rememberRootScrollBehavior
import app.ownwing.ui.symbols.Sym

/** Where Files is. */
sealed interface FilesRoute {
    /** A folder (id null: the space's root) in My Drive, a shared item or the family space. */
    data class Folder(val id: Int?, val name: String, val space: FilesSpace = FilesSpace.Own, val role: String = "owner") : FilesRoute
    data object Trash : FilesRoute
    data object Settings : FilesRoute
    /** A tab other than My Drive: its own list. */
    data object Root : FilesRoute
    data object Vault : FilesRoute
    data object Links : FilesRoute
    data object Ask : FilesRoute
    data object Tidy : FilesRoute
    data object AISettings : FilesRoute
}

/** How a screen moves in Files. */
class FilesNav(
    val push: (FilesRoute) -> Unit,
    val pop: () -> Unit,
    val toCrumb: (FilesCrumb) -> Unit,
    /** Opens the viewer on [items] at [index]. */
    val view: (items: List<FilesNode>, index: Int, space: FilesSpace, role: String) -> Unit,
    val search: () -> Unit,
    val exit: () -> Unit,
)

/** The change a row's menu offers. */
class Act(val label: String, val icon: ImageVector, val danger: Boolean = false, val run: () -> Unit)

/** What a menu offers for one item, by where it is (own drive, shared, trash) and what the person may do. */
fun actionsFor(ctl: FilesController, n: FilesNode, space: FilesSpace, canEdit: Boolean, trash: Boolean): List<Act> {
    val a = mutableListOf<Act>()
    if (trash) {
        a += Act(t("android.files.menu.restore", "Restore"), Sym.SettingsBackupRestore) { ctl.restore(listOf(n)) }
        a += Act(t("android.files.swipe.delete", "Delete for good"), Sym.DeleteForever, true) { ctl.sheet = FilesSheet.ConfirmPurge(listOf(n)) }
        return a
    }
    val fixed = FilesRules.fixed(n)
    a += Act(t("android.files.menu.details", "Details"), Sym.Info) { ctl.sheet = FilesSheet.Details(n, space) }
    a += Act(if (n.folder) t("android.files.menu.download_zip", "Download as ZIP") else t("android.files.menu.download", "Download"), Sym.Download) { ctl.createDoc(listOf(n), space) }
    if (!n.folder) {
        a += Act(t("android.files.menu.share_file", "Send to another app"), Sym.Share) { ctl.shareFile(n, space) }
    }
    if (space.own && !n.vault) {
        a += Act(t("android.files.menu.share", "Share with people…"), Sym.PersonAdd) { ctl.sheet = FilesSheet.Share(n) }
        a += Act(if (n.starred) t("android.files.menu.unstar", "Unstar") else t("android.files.menu.star", "Star"), if (n.starred) Sym.StarFill else Sym.Star) { ctl.star(listOf(n), !n.starred) }
    }
    if (canEdit && !fixed) {
        a += Act(t("android.files.menu.rename", "Rename"), Sym.DriveFileRenameOutline) { ctl.sheet = FilesSheet.Rename(n, space) }
    }
    if (space.own && !n.vault) {
        if (!fixed) a += Act(t("android.files.menu.move", "Move to…"), Sym.DriveFileMove) { ctl.sheet = FilesSheet.Move(listOf(n), false) }
        a += Act(t("android.files.menu.copy", "Make a copy in…"), Sym.ContentCopy) { ctl.sheet = FilesSheet.Move(listOf(n), true) }
        if (n.folder) a += Act(t("android.files.menu.colour", "Colour and emoji"), Sym.Palette) { ctl.sheet = FilesSheet.Colour(n) }
    }
    if (canEdit && !fixed) a += Act(t("android.files.swipe.trash", "Move to trash"), Sym.Delete, true) { ctl.trash(listOf(n), space) }
    return a
}

/** The open place is a folder: loads it, then draws [FolderContent]. */
@Composable
fun FolderScreen(ctl: FilesController, route: FilesRoute.Folder, nav: FilesNav, root: Boolean) {
    val key = "folder:${route.space.key}:${route.id}"
    val state = rememberLoad(ctl, key) {
        if (route.space.own) {
            val l = ctl.api.children(route.id)
            l to (if (l.folder.readonly) "viewer" else "owner")
        } else {
            val l = ctl.api.sharedChildren(route.space.key!!, route.id)
            FilesListing(l.folder, l.path, l.items, l.total) to l.role
        }
    }
    val listing = state.value?.first
    val role = state.value?.second ?: route.role
    val canEdit = role != "viewer" && listing?.folder?.readonly != true
    val title = when {
        route.id == null && route.space.own -> t("android.files.my_drive", "My Drive")
        listing != null && listing.folder.name.isNotEmpty() && route.id != null -> listing.folder.name
        else -> route.name
    }
    val parentId = listing?.folder?.id ?: route.id
    val rootBar = root && route.space.own
    val me = if (rootBar) rememberLoad(ctl, "me") { ctl.api.me() } else null
    val fabActions = buildList {
        add(FabAction(t("android.files.new.upload_files", "Upload files"), Sym.UploadFile) { ctl.pickFiles(parentId, title, route.space) })
        add(FabAction(t("android.files.new.upload_folder", "Upload a folder"), Sym.CloudUpload) { ctl.pickTree(parentId, title, route.space) })
        add(FabAction(t("android.files.sheet.new_folder", "New folder"), Sym.CreateNewFolder) { ctl.sheet = FilesSheet.NewFolder(parentId?.takeIf { route.id != null || !route.space.own } ?: parentId, route.space) })
        if (route.space.own) add(FabAction(t("android.files.new.scan", "Scan documents"), Sym.DocumentScanner) { ctl.sheet = FilesSheet.Scan(parentId, title) })
    }
    FolderContent(
        ctl, nav, key, route.space, title, rootBar, root, listing, state, canEdit, me?.value?.storage,
        open = { n, list -> if (n.vault) nav.push(FilesRoute.Vault) else if (n.folder) nav.push(FilesRoute.Folder(n.id, n.name, route.space, role)) else nav.view(list.filter { !it.folder }, list.filter { !it.folder }.indexOfFirst { it.id == n.id }.coerceAtLeast(0), route.space, role) },
        fabActions = fabActions,
        onAsk = { nav.push(FilesRoute.Ask) }, onTidy = { nav.push(FilesRoute.Tidy) }, onTrash = { nav.push(FilesRoute.Trash) },
    )
}

/**
 * A folder as the person sees it, from loaded data: the large title and search bar with the storage card on the
 * drive's root, a pushed bar with the crumbs in a folder, the list or grid, the selection bar and toolbar, and the
 * FAB menu. [initialSelected] and [initialMenu] start it selecting or with the FAB menu open (the screenshots).
 */
@Composable
fun FolderContent(
    host: FilesHost, nav: FilesNav, stateKey: Any, space: FilesSpace, title: String, rootBar: Boolean, root: Boolean,
    listing: FilesListing?, state: Loaded<*>?, canEdit: Boolean, storage: app.ownwing.files.FilesMe.Storage?,
    open: (FilesNode, List<FilesNode>) -> Unit, fabActions: List<FabAction>,
    onAsk: () -> Unit = {}, onTidy: () -> Unit = {}, onTrash: () -> Unit = {},
    initialSelected: Set<Int> = emptySet(), initialMenu: Boolean = false,
    account: @Composable () -> Unit = { NotificationsBell(ModuleID.FILES.id); ModuleAccountMenu(settings = { nav.push(FilesRoute.Settings) }) },
) {
    var selecting by remember(stateKey) { mutableStateOf(initialSelected.isNotEmpty()) }
    var selected by remember(stateKey) { mutableStateOf(initialSelected) }
    var menu by remember { mutableStateOf(false) }
    var newMenu by remember { mutableStateOf(initialMenu) }
    val items = listing?.items?.let { FilesRules.sorted(it, host.sortKey, host.sortReversed, true) }
    val c = MaterialTheme.colorScheme
    val scroll = rememberRootScrollBehavior()
    val fab = rememberFabScroll()
    LaunchedEffect(selecting) { if (selecting) fab.show() }

    Box(Modifier.fillMaxSize().nestedScroll(fab).let { if (rootBar && !selecting) it.nestedScroll(scroll.nestedScrollConnection) else it }) {
        Column(Modifier.fillMaxSize()) {
            if (selecting) {
                SelectionTopBar(selected.size, { selecting = false; selected = emptySet() }) {
                    TextButton(onClick = { selected = if (selected.size == items?.size) emptySet() else items?.map { it.id }?.toSet() ?: emptySet() }) { Text(t("android.files.select_all", "Select all")) }
                }
            } else {
                val more: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {
                    Box {
                        IconButton(onClick = { menu = true }, modifier = Modifier.testTag("files.menu")) { Icon(Sym.MoreVert, t("android.files.more", "More")) }
                        DropdownMenu(menu, { menu = false }) { MoreMenu(host, root = rootBar, selectable = !items.isNullOrEmpty(), onSelect = { selecting = true; menu = false }, onTrash = { menu = false; onTrash() }, onAsk = { menu = false; onAsk() }, onTidy = { menu = false; onTidy() }, onDismiss = { menu = false }, onFolder = listing?.folder?.takeIf { it.id != 1 && !it.vault }) }
                    }
                }
                if (rootBar) RootTopBar(
                    title, scrollBehavior = scroll,
                    navigationIcon = { IconButton(nav.exit) { Icon(Sym.ArrowBack, t("android.files.back", "Back")) } },
                    actions = { more(); account() },
                ) else PushedTopBar(title, if (root) nav.exit else nav.pop, actions = more)
            }
            NodeCollection(
                host, items, space, canEdit, state, trash = false,
                empty = t("android.files.empty_folder", "This folder is empty."),
                selecting = selecting, selected = selected, onSelected = { selected = it },
                open = open,
                modifier = Modifier.weight(1f),
                header = if (selecting) null else ({
                    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        if (rootBar) {
                            Box {
                                OwnWingSearchBar("", {}, t("android.files.search.prompt_words", "Names and words in your drive"))
                                Box(Modifier.matchParentSize().clip(CircleShape).clickable(onClick = nav.search))
                            }
                            storage?.let { StorageCard(it) }
                        }
                        listing?.path?.takeIf { it.size > 1 }?.let { Crumbs(it, space, nav) }
                        listing?.folder?.app?.let { AppNote(it, listing.folder.readonly) }
                        if (!items.isNullOrEmpty()) ListHeader(host)
                    }
                }),
                emptyIcon = Sym.FolderOpen,
                emptyAction = if (canEdit && listing != null) fabActions.firstOrNull()?.let { it.text to it.onClick } else null,
            )
        }
        if (selecting && selected.isNotEmpty()) SelectionBar(host, items.orEmpty().filter { it.id in selected }, space, canEdit, trash = false, Modifier.align(Alignment.BottomCenter)) { selecting = false; selected = emptySet() }
        if (canEdit && !selecting && listing != null) {
            if (newMenu) Box(Modifier.fillMaxSize().background(c.scrim.copy(alpha = 0.32f)).clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) { newMenu = false })
            OwnWingFabMenu(
                newMenu, { newMenu = it }, fabActions, Sym.Add,
                modifier = Modifier.align(Alignment.BottomEnd).padding(16.dp).testTag("files.new")
                    .animateFabVisibility(fab.visible || newMenu),
            )
        }
    }
}

@Composable
private fun SelectionTopBar(count: Int, close: () -> Unit, actions: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {}) {
    TopAppBar(
        title = { Text(t("android.files.selected", "{count, plural, one {# selected} other {# selected}}", mapOf("count" to count))) },
        navigationIcon = { IconButton(close) { Icon(Sym.Close, t("android.files.cancel", "Cancel")) } },
        actions = actions,
        colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.secondaryContainer),
    )
}

/** The drive's storage: used of total, a wavy progress, and what is in files and in the trash. */
@Composable
fun StorageCard(s: app.ownwing.files.FilesMe.Storage) {
    val c = MaterialTheme.colorScheme
    val (used, of) = FilesRules.storageLine(s)
    Column(Modifier.fillMaxWidth().clip(MaterialTheme.shapes.largeIncreased).background(c.surfaceContainer).padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(verticalAlignment = Alignment.Bottom) {
            Text(t("android.files.settings.storage", "Storage"), style = MaterialTheme.typography.titleMedium, color = c.onSurface, modifier = Modifier.weight(1f))
            Text(t("android.files.storage.of", "{used} of {total}", mapOf("used" to app.ownwing.files.FilesFormat.size(used), "total" to app.ownwing.files.FilesFormat.size(of))), style = MaterialTheme.typography.labelLarge, color = c.onSurfaceVariant)
        }
        LinearWavyProgressIndicator(progress = { if (of > 0) (used.toFloat() / of).coerceIn(0f, 1f) else 0f }, modifier = Modifier.fillMaxWidth())
        Text(t("android.files.storage.meter", "{files} in files, {trash} in the trash", mapOf("files" to app.ownwing.files.FilesFormat.size(s.used), "trash" to app.ownwing.files.FilesFormat.size(s.trash))), style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant)
    }
}

/**
 * The list header, as in Google Drive: the sort as a text button ("Name ↑", opening [SortSheetContent]) at the start and
 * the list or grid toggle at the end.
 */
@Composable
fun ListHeader(ctl: FilesHost, modifier: Modifier = Modifier) {
    var sort by remember { mutableStateOf(false) }
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        TextButton(onClick = { sort = true }, modifier = Modifier.testTag("files.sort")) {
            Text(sortName(ctl.sortKey))
            Icon(if (sortAscending(ctl.sortKey, ctl.sortReversed)) Sym.ArrowUpward else Sym.ArrowDownward, null, Modifier.padding(start = 6.dp).size(18.dp))
        }
        Box(Modifier.weight(1f))
        IconButton(onClick = { ctl.chooseView(!ctl.viewGrid) }, modifier = Modifier.testTag("files.view")) {
            Icon(if (ctl.viewGrid) Sym.ViewList else Sym.GridView, if (ctl.viewGrid) t("android.files.view.to_list", "List view") else t("android.files.view.to_grid", "Grid view"))
        }
    }
    if (sort) ModalBottomSheet(onDismissRequest = { sort = false }, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        SortSheetContent(ctl) { sort = false }
    }
}

/** Whether the list reads A to Z, oldest or smallest first: Modified and Size start newest and largest first ([FilesRules.sorted]). */
fun sortAscending(key: FilesRules.SortKey, reversed: Boolean): Boolean = when (key) {
    FilesRules.SortKey.MODIFIED, FilesRules.SortKey.SIZE -> reversed
    else -> !reversed
}

/** The sort sheet: Name, Modified, Size (Kind, Starred) with a check on the one in use; picking it again flips the direction, shown as an arrow. */
@Composable
fun SortSheetContent(ctl: FilesHost, dismiss: () -> Unit) {
    val p = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().navigationBarsPadding().padding(bottom = 16.dp)) {
        Text(t("android.files.sort.title", "Sort by"), style = MaterialTheme.typography.titleLarge, color = p.onSurface, modifier = Modifier.padding(start = 24.dp, end = 24.dp, bottom = 8.dp))
        for (k in FilesRules.SortKey.entries) {
            val on = ctl.sortKey == k
            ListItem(
                modifier = Modifier.clickable { ctl.sortBy(k); if (!on) dismiss() },
                headlineContent = { Text(sortName(k), color = if (on) p.primary else p.onSurface) },
                leadingContent = { Icon(if (on) Sym.Check else Sym.Sort, null, tint = if (on) p.primary else Color.Transparent) },
                trailingContent = if (on) ({ Icon(if (sortAscending(k, ctl.sortReversed)) Sym.ArrowUpward else Sym.ArrowDownward, if (sortAscending(k, ctl.sortReversed)) t("android.files.sort.ascending", "Ascending") else t("android.files.sort.descending", "Descending"), tint = p.primary, modifier = Modifier.size(20.dp)) }) else null,
                colors = ListItemDefaults.colors(containerColor = Color.Transparent),
            )
        }
    }
}

@Composable
fun MenuItem(text: String, icon: ImageVector, danger: Boolean = false, onClick: () -> Unit) {
    val p = MaterialTheme.colorScheme
    DropdownMenuItem(text = { Text(text, color = if (danger) p.error else p.onSurface) }, leadingIcon = { Icon(icon, null, tint = if (danger) p.error else p.onSurfaceVariant) }, onClick = onClick)
}

@Composable
private fun MoreMenu(ctl: FilesHost, root: Boolean, selectable: Boolean, onSelect: () -> Unit, onTrash: () -> Unit, onAsk: () -> Unit, onTidy: () -> Unit, onDismiss: () -> Unit, onFolder: FilesNode?) {
    val p = MaterialTheme.colorScheme
    if (selectable) MenuItem(t("android.files.select", "Select"), Sym.CheckCircle) { onSelect() }
    if (onFolder != null) {
        MenuItem(t("android.files.folder.download", "Download this folder (ZIP)"), Sym.Download) { onDismiss(); ctl.createDoc(listOf(onFolder), FilesSpace.Own) }
        MenuItem(t("android.files.folder.details", "Folder details"), Sym.Info) { onDismiss(); ctl.sheet = FilesSheet.Details(onFolder) }
    }
    if (root) {
        MenuItem(t("android.files.ask.title", "Ask your files"), Sym.AutoAwesome) { onAsk() }
        MenuItem(t("android.files.tidy.title", "Tidy up"), Sym.CleaningServices) { onTidy() }
        MenuItem(t("android.files.tab.trash", "Trash"), Sym.Delete) { onTrash() }
    }
}

@Composable
private fun Crumbs(path: List<FilesCrumb>, space: FilesSpace, nav: FilesNav) {
    val p = MaterialTheme.colorScheme
    LazyRow(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        itemsIndexed(path) { i, c ->
            val last = i == path.lastIndex
            Text(
                if (c.id == 1 && space.own) t("android.files.my_drive", "My Drive") else c.name,
                color = if (last) p.onSurface else p.primary, style = MaterialTheme.typography.labelLarge,
                modifier = Modifier.clip(MaterialTheme.shapes.small).let { if (last) it else it.clickable { nav.toCrumb(c) } }.padding(horizontal = 6.dp, vertical = 6.dp),
            )
            if (!last) Icon(Sym.KeyboardArrowRight, null, tint = p.outline, modifier = Modifier.size(18.dp))
        }
    }
}

/**
 * Items as a list (rows with a type tile, a segmented group) or a grid of thumbnails, pull to refresh,
 * long press to select, each row's `⋮` opening its actions sheet. [header] scrolls with the items.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun NodeCollection(
    ctl: FilesHost, items: List<FilesNode>?, space: FilesSpace, canEdit: Boolean, state: Loaded<*>?, trash: Boolean, empty: String,
    selecting: Boolean, selected: Set<Int>, onSelected: (Set<Int>) -> Unit, open: (FilesNode, List<FilesNode>) -> Unit,
    modifier: Modifier = Modifier, showWhere: Boolean = false, grid: Boolean = ctl.viewGrid && !trash,
    header: (@Composable () -> Unit)? = null, emptyIcon: ImageVector = Sym.FolderOpen, emptyAction: Pair<String, () -> Unit>? = null,
) {
    when {
        state?.error != null && items == null -> ErrorBanner(state.error, modifier.padding(16.dp))
        items == null -> LoadingState(modifier.fillMaxSize())
        else -> {
            fun click(n: FilesNode) { if (selecting) onSelected(if (n.id in selected) selected - n.id else selected + n.id) else open(n, items) }
            fun long(n: FilesNode) { if (!selecting) onSelected(setOf(n.id)) }
            var pulled by remember { mutableStateOf(false) }
            var sawLoad by remember { mutableStateOf(false) }
            LaunchedEffect(pulled, state?.loading) {
                if (pulled && state?.loading == true) sawLoad = true
                if (pulled && sawLoad && state?.loading == false) { pulled = false; sawLoad = false }
            }
            OwnWingRefresh(pulled, { if (state != null) { pulled = true; ctl.changed++ } }, modifier) {
                if (items.isEmpty()) Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
                    header?.invoke()
                    EmptyState(emptyIcon, empty, action = emptyAction, modifier = Modifier.padding(top = 32.dp))
                } else if (grid) {
                    LazyVerticalGrid(GridCells.Adaptive(160.dp), Modifier.fillMaxSize().testTag("files.grid"), contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = ctl.listBottom), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        if (header != null) item(span = { GridItemSpan(maxLineSpan) }) { header() }
                        items(items, key = { it.id }) { n ->
                            NodeCard(ctl, n, space, canEdit, trash, selecting, n.id in selected, onClick = { click(n) }, onLong = { long(n) })
                        }
                    }
                } else {
                    LazyColumn(Modifier.fillMaxSize().testTag("files.list"), contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = ctl.listBottom), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        if (header != null) item { Box(Modifier.padding(bottom = 12.dp)) { header() } }
                        itemsIndexed(items, key = { _, n -> n.id }) { i, n ->
                            NodeRow(ctl, n, space, canEdit, trash, selecting, n.id in selected, showWhere, segmentShape(i, items.size), onClick = { click(n) }, onLong = { long(n) })
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun NodeRow(ctl: FilesHost, n: FilesNode, space: FilesSpace, canEdit: Boolean, trash: Boolean, selecting: Boolean, selected: Boolean, showWhere: Boolean, shape: androidx.compose.ui.graphics.Shape, onClick: () -> Unit, onLong: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val bg by animateColorAsState(if (selected) p.secondaryContainer else p.surfaceContainer, label = "row")
    Row(
        Modifier.fillMaxWidth().clip(shape).background(bg).combinedClickable(onClick = onClick, onLongClick = onLong).padding(start = 16.dp, end = 4.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        if (selected) Box(Modifier.size(40.dp).clip(CircleShape).background(p.primary), contentAlignment = Alignment.Center) { Icon(Sym.Check, null, tint = p.onPrimary) }
        else NodeGlyph(ctl, n, space)
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(n.name, color = p.onSurface, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                if (n.readonly && n.parent == 1) Icon(Sym.Lock, t("android.files.row.managed_by_its_app", "Managed by its app"), tint = p.outline, modifier = Modifier.size(14.dp))
                if (n.vault) Icon(Sym.Lock, t("android.files.vault", "Vault"), tint = p.outline, modifier = Modifier.size(14.dp))
                if (n.sensitive.isNotEmpty()) SensitiveMark(n.sensitive)
                if (n.byMeaning) MeaningMark()
            }
            val where = if (showWhere) FilesRules.whereLabel(n, true) else null
            Text(listOfNotNull(n.subtitle(), where).joinToString(" · "), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (n.snippet != null) SnippetText(n.snippet)
            else if (n.tags.isNotEmpty()) Chips(n.tags.take(2), Modifier.padding(top = 4.dp))
        }
        if (n.starred && !trash) Icon(Sym.StarFill, t("android.files.menu.star", "Star"), tint = p.tertiary, modifier = Modifier.size(20.dp))
        if (!selecting) IconButton(onClick = { ctl.sheet = FilesSheet.Actions(n, space, canEdit, trash) }) { Icon(Sym.MoreVert, t("android.files.more", "More"), tint = p.onSurfaceVariant) }
        else Box(Modifier.size(12.dp))
    }
}

/**
 * A grid cell, as in Drive: an outlined M3 card. A folder is one line (its glyph, the name, `⋮`); a file is its picture (or its
 * kind's tonal tile with the symbol) over a row with a small kind glyph, the name and `⋮`.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun NodeCard(ctl: FilesHost, n: FilesNode, space: FilesSpace, canEdit: Boolean, trash: Boolean, selecting: Boolean, selected: Boolean, onClick: () -> Unit, onLong: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val bg by animateColorAsState(if (selected) p.secondaryContainer else p.surfaceContainerLow, label = "card")
    val shape = MaterialTheme.shapes.medium
    OutlinedCard(
        Modifier.clip(shape).combinedClickable(onClick = onClick, onLongClick = onLong), shape = shape,
        colors = CardDefaults.outlinedCardColors(containerColor = bg),
        border = BorderStroke(if (selected) 2.dp else 1.dp, if (selected) p.primary else p.outlineVariant),
    ) {
        if (!n.folder) {
            val tone = typeTone(n.kind)
            val img = rememberNodeThumb(ctl, n, space, large = true)
            Box(Modifier.fillMaxWidth().aspectRatio(1.4f).padding(8.dp).clip(MaterialTheme.shapes.small).background(tone.container), contentAlignment = Alignment.Center) {
                if (img != null) Image(img, null, contentScale = ContentScale.Crop, modifier = Modifier.fillMaxSize().fileThumbTransition(n))
                else Icon(n.kind.icon(), null, tint = tone.content, modifier = Modifier.size(40.dp))
                if (selected) Box(Modifier.align(Alignment.TopStart).padding(6.dp).size(24.dp).clip(CircleShape).background(p.primary), contentAlignment = Alignment.Center) { Icon(Sym.Check, null, tint = p.onPrimary, modifier = Modifier.size(18.dp)) }
            }
        }
        Row(Modifier.padding(start = 12.dp, top = if (n.folder) 4.dp else 0.dp, bottom = if (n.folder) 4.dp else 2.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            if (n.folder) NodeGlyph(ctl, n, space, 24.dp, iconSize = 24.dp)
            else Icon(n.kind.icon(), null, tint = typeTone(n.kind).content, modifier = Modifier.size(20.dp))
            Text(n.name, color = p.onSurface, style = MaterialTheme.typography.labelLarge, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            if (n.starred && !trash) Icon(Sym.StarFill, t("android.files.menu.star", "Star"), tint = p.tertiary, modifier = Modifier.size(18.dp))
            if (!selecting) IconButton(onClick = { ctl.sheet = FilesSheet.Actions(n, space, canEdit, trash) }, modifier = Modifier.size(40.dp)) { Icon(Sym.MoreVert, t("android.files.more", "More"), tint = p.onSurfaceVariant) }
            else Box(Modifier.size(12.dp))
        }
    }
}

/** What a selection can do, in a floating toolbar: Share, Move, Delete and More (in the trash: Restore, Delete for good). */
@Composable
fun SelectionBar(ctl: FilesHost, nodes: List<FilesNode>, space: FilesSpace, canEdit: Boolean, trash: Boolean, modifier: Modifier = Modifier, done: () -> Unit) {
    val p = MaterialTheme.colorScheme
    var more by remember { mutableStateOf(false) }
    Box(modifier.fillMaxWidth().navigationBarsPadding().padding(bottom = 16.dp), contentAlignment = Alignment.Center) {
        HorizontalFloatingToolbar(expanded = true, colors = FloatingToolbarDefaults.vibrantFloatingToolbarColors()) {
            @Composable fun Btn(icon: ImageVector, label: String, danger: Boolean = false, run: () -> Unit) =
                IconButton(onClick = { run() }) { Icon(icon, label) }
            if (trash) {
                Btn(Sym.SettingsBackupRestore, t("android.files.menu.restore", "Restore")) { ctl.restore(nodes); done() }
                Btn(Sym.DeleteForever, t("android.files.swipe.delete", "Delete for good"), true) { ctl.sheet = FilesSheet.ConfirmPurge(nodes); done() }
            } else {
                val one = nodes.singleOrNull()
                if (one != null) Btn(Sym.Share, t("android.files.menu.share", "Share with people…")) {
                    if (space.own && !one.vault) ctl.sheet = FilesSheet.Share(one) else if (!one.folder) ctl.shareFile(one, space)
                    done()
                }
                if (space.own && nodes.none { FilesRules.fixed(it) }) Btn(Sym.DriveFileMove, t("android.files.menu.move", "Move to…")) { ctl.sheet = FilesSheet.Move(nodes, false); done() }
                if (canEdit && nodes.none { FilesRules.fixed(it) }) Btn(Sym.Delete, t("android.files.swipe.trash", "Move to trash"), true) { ctl.trash(nodes, space); done() }
                Box {
                    Btn(Sym.MoreVert, t("android.files.more", "More")) { more = true }
                    DropdownMenu(more, { more = false }) {
                        MenuItem(t("android.files.menu.download", "Download"), Sym.Download) { more = false; ctl.createDoc(nodes, space); done() }
                        if (space.own) {
                            val all = nodes.all { it.starred }
                            MenuItem(if (all) t("android.files.menu.unstar", "Unstar") else t("android.files.menu.star", "Star"), if (all) Sym.StarFill else Sym.Star) { more = false; ctl.star(nodes, !all); done() }
                        }
                        if (one != null) MenuItem(t("android.files.menu.details", "Details"), Sym.Info) { more = false; ctl.sheet = FilesSheet.Details(one, space); done() }
                    }
                }
            }
        }
    }
}

/** Recent, Starred (root tabs, with the large title) and the Trash (pushed): a plain list. */
@Composable
fun NodeListScreen(ctl: FilesController, title: String, kind: String, nav: FilesNav, onBack: (() -> Unit)?, empty: String) {
    val state = rememberLoad(ctl, "list:$kind") { when (kind) { "recent" -> ctl.api.recent(); "starred" -> ctl.api.starred(); else -> ctl.api.trash() } }
    var selecting by remember(kind) { mutableStateOf(false) }
    var selected by remember(kind) { mutableStateOf(setOf<Int>()) }
    val trash = kind == "trash"
    val items = state.value
    val p = MaterialTheme.colorScheme
    val scroll = rememberRootScrollBehavior()
    val rootBar = onBack == null
    Box(Modifier.fillMaxSize().let { if (rootBar && !selecting) it.nestedScroll(scroll.nestedScrollConnection) else it }) {
        Column(Modifier.fillMaxSize()) {
            val select: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {
                if (!items.isNullOrEmpty()) IconButton({ selecting = true }) { Icon(Sym.CheckCircle, t("android.files.select", "Select")) }
            }
            when {
                selecting -> SelectionTopBar(selected.size, { selecting = false; selected = emptySet() }) {
                    TextButton(onClick = { selected = if (selected.size == items?.size) emptySet() else items?.map { it.id }?.toSet() ?: emptySet() }) { Text(t("android.files.select_all", "Select all")) }
                }
                rootBar -> RootTopBar(title, scrollBehavior = scroll, actions = {
                    IconButton(nav.search) { Icon(Sym.Search, t("android.files.search", "Search")) }
                    select()
                    NotificationsBell(ModuleID.FILES.id)
                    ModuleAccountMenu(settings = { nav.push(FilesRoute.Settings) })
                })
                else -> PushedTopBar(title, onBack) {
                    select()
                    if (trash && !items.isNullOrEmpty()) TextButton(onClick = { ctl.sheet = FilesSheet.ConfirmEmptyTrash }) { Text(t("android.files.empty_action", "Empty"), color = p.error) }
                }
            }
            NodeCollection(
                ctl, items, FilesSpace.Own, true, state, trash, empty, selecting, selected, { selected = it },
                open = { n, list -> if (trash) ctl.sheet = FilesSheet.Details(n) else if (n.folder) nav.push(FilesRoute.Folder(n.id, n.name)) else nav.view(list.filter { !it.folder }, list.filter { !it.folder }.indexOfFirst { it.id == n.id }.coerceAtLeast(0), FilesSpace.Own, "owner") },
                modifier = Modifier.weight(1f), showWhere = true, grid = false,
                emptyIcon = when (kind) { "starred" -> Sym.Star; "trash" -> Sym.Delete; else -> Sym.FolderOpen },
            )
        }
        if (selecting && selected.isNotEmpty()) SelectionBar(ctl, items.orEmpty().filter { it.id in selected }, FilesSpace.Own, true, trash, Modifier.align(Alignment.BottomCenter)) { selecting = false; selected = emptySet() }
    }
}
