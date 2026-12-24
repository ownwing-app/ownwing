package app.ownwing.notes.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import app.ownwing.app.NotificationsBell
import app.ownwing.app.sentence
import app.ownwing.core.ModuleID
import app.ownwing.core.appLocale
import app.ownwing.core.isUnauthorized
import app.ownwing.core.t
import app.ownwing.notes.NotesFolder
import app.ownwing.notes.NotesRole
import app.ownwing.notes.NotesSummary
import app.ownwing.notes.NotesView
import app.ownwing.ui.Bird
import app.ownwing.ui.EmptyState
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.ModuleAccountMenu
import app.ownwing.ui.RoomPage
import app.ownwing.ui.onBarGround
import app.ownwing.ui.symbols.Sym
import java.text.DateFormat
import java.util.Calendar
import java.util.Date
import kotlinx.coroutines.launch

/** Dates the way the web writes them: "2:32 PM" today, "Nov 24" this year, "Nov 24, 2023" before. */
fun whenOf(ms: Long, now: Long = System.currentTimeMillis()): String {
    val d = Calendar.getInstance().apply { timeInMillis = ms }
    val n = Calendar.getInstance().apply { timeInMillis = now }
    return when {
        d.get(Calendar.YEAR) == n.get(Calendar.YEAR) && d.get(Calendar.DAY_OF_YEAR) == n.get(Calendar.DAY_OF_YEAR) -> DateFormat.getTimeInstance(DateFormat.SHORT).format(Date(ms))
        d.get(Calendar.YEAR) == n.get(Calendar.YEAR) -> java.text.SimpleDateFormat(android.text.format.DateFormat.getBestDateTimePattern(appLocale, "MMMd"), appLocale).format(Date(ms))
        else -> DateFormat.getDateInstance(DateFormat.MEDIUM).format(Date(ms))
    }
}

fun longWhen(ms: Long): String = DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(Date(ms))

class NotesLoaded<T>(val value: T?, val error: String?)

/** Loads something from Notes, again whenever [key] or the controller's changes move. */
@Composable
fun <T> rememberNotesLoad(ctl: NotesController, key: Any?, load: suspend () -> T): NotesLoaded<T> {
    var value by remember(key) { mutableStateOf<T?>(null) }
    var error by remember(key) { mutableStateOf<String?>(null) }
    LaunchedEffect(key, ctl.changed, ctl.app.connected[ModuleID.NOTES]) {
        try { value = load(); error = null } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) {
            error = e.sentence
            if (e.isUnauthorized) ctl.app.handleUnauthorized(ModuleID.NOTES)
        }
    }
    return NotesLoaded(value, error)
}

private fun placeTitle(p: NotesPlace): String = when (p) {
    is NotesPlace.View -> when (p.view) {
        NotesView.ALL -> t("android.notes.view.all", "All notes")
        NotesView.PINNED -> t("android.notes.view.pinned", "Pinned")
        NotesView.RECENT -> t("android.notes.view.recent", "Recent")
        NotesView.TRASH -> t("android.notes.view.trash", "Trash")
        NotesView.SHARED -> t("android.notes.view.shared", "Shared with you")
        NotesView.LOCKED -> t("android.notes.view.locked", "Locked")
    }
    is NotesPlace.Folder -> p.name
    is NotesPlace.Tag -> "#${p.tag}"
}

/**
 * One of Notes' tabs: Notes itself ([home]: search bar, the places as chips, folders) or Recent, Shared, Trash.
 * [place] is what is listed; on [home] the chips change it through [setPlace].
 */
@Composable
fun NotesBrowseScreen(ctl: NotesController, place: NotesPlace, setPlace: (NotesPlace) -> Unit, home: Boolean, nav: NotesNav, open: String?, showFab: Boolean, snackbarHost: @Composable () -> Unit = {}) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val state = rememberNotesLoad(ctl, "list:$place") {
        when (place) {
            is NotesPlace.View -> ctl.api.notes(place.view)
            is NotesPlace.Folder -> ctl.api.notes(NotesView.ALL, folder = place.id)
            is NotesPlace.Tag -> ctl.api.notes(NotesView.ALL, tag = place.tag)
        }
    }
    var refreshing by remember { mutableStateOf(false) }
    val trash = place is NotesPlace.View && place.view == NotesView.TRASH
    val folder = (place as? NotesPlace.Folder)?.let { f -> ctl.folders.firstOrNull { it.id == f.id } }
    // the folder you were in is gone (deleted here or elsewhere): back to all notes
    LaunchedEffect(place, ctl.folders, ctl.me) { if (place is NotesPlace.Folder && ctl.me != null && ctl.folders.none { it.id == place.id }) setPlace(NotesPlace.View(NotesView.ALL)) }
    val canAdd = !trash && !(place is NotesPlace.View && (place.view == NotesView.SHARED || place.view == NotesView.LOCKED)) && (folder?.roleKind?.canEdit ?: true)
    val days = ctl.me?.trashDays ?: 30
    val ui = BrowseUi(
        title = if (home) t("android.notes.tab.notes", "Notes") else placeTitle(place),
        place = place, notes = state.value, error = state.error, gallery = ctl.gallery, home = home,
        folders = ctl.folders, tags = ctl.tags, trash = trash, trashDays = days,
        trashNote = if (trash) t("android.notes.trash_note", "Notes are deleted for good {days, plural, one {# day} other {# days}} after they were trashed.", mapOf("days" to days)) else null,
        pending = ctl.pendingCount, canAdd = canAdd, showFab = showFab, open = open, refreshing = refreshing,
    )
    val actions = BrowseActions(
        open = { n -> if (!trash) nav.open(n.id) },
        newNote = { scope.launch { try { nav.open(ctl.newNote((place as? NotesPlace.Folder)?.id)) } catch (e: Exception) { ctl.fail(e) } } },
        setPlace = setPlace, toggleGallery = { ctl.chooseGallery(!ctl.gallery) }, search = nav.search,
        emptyTrash = { ctl.sheet = NotesSheet.ConfirmEmptyTrash },
        newFolder = { ctl.sheet = NotesSheet.NewFolder(it) },
        refresh = { scope.launch { refreshing = true; ctl.refresh().join(); refreshing = false } },
        noteMenu = { n, dismiss -> NoteMenu(ctl, n, trash, dismiss) },
        folderMenu = { f, dismiss -> FolderMenu(ctl, f, context, dismiss) { setPlace(it) } },
        account = { NotificationsBell(ModuleID.NOTES.id); ModuleAccountMenu(settings = { nav.push(NotesRoute.Settings) }) },
    )
    NotesBrowseContent(ui, actions, snackbarHost = snackbarHost)
}

@Composable
fun NoteMenuItem(text: String, icon: ImageVector, danger: Boolean = false, onClick: () -> Unit) {
    val p = MaterialTheme.colorScheme
    DropdownMenuItem(text = { Text(text, color = if (danger) p.error else p.onSurface) }, leadingIcon = { Icon(icon, null, tint = if (danger) p.error else p.onSurfaceVariant) }, onClick = onClick)
}

@Composable
private fun FolderMenu(ctl: NotesController, f: NotesFolder, context: android.content.Context, dismiss: () -> Unit, setPlace: (NotesPlace) -> Unit) {
    if (f.roleKind.canEdit) NoteMenuItem(t("android.notes.folder.new_inside", "New folder inside"), Sym.CreateNewFolder) { dismiss(); ctl.sheet = NotesSheet.NewFolder(f.id) }
    if (f.roleKind.canEdit) NoteMenuItem(t("android.notes.folder.rename", "Rename"), Sym.DriveFileRenameOutline) { dismiss(); ctl.sheet = NotesSheet.RenameFolder(f) }
    if (f.roleKind == NotesRole.OWNER) NoteMenuItem(t("android.notes.share", "Share…"), Sym.Share) { dismiss(); ctl.sheet = NotesSheet.Share(true, f.id, f.name) }
    NoteMenuItem(t("android.notes.folder.export_md", "Export as Markdown"), Sym.FileDownload) { dismiss(); exportFolder(ctl, context, f.id, app.ownwing.notes.NotesAPI.ExportFormat.MD, f.name) }
    NoteMenuItem(t("android.notes.folder.export_pdf", "Export as PDF"), Sym.PictureAsPdf) { dismiss(); exportFolder(ctl, context, f.id, app.ownwing.notes.NotesAPI.ExportFormat.PDF, f.name) }
    if (f.roleKind.canEdit) NoteMenuItem(t("android.notes.folder.delete", "Delete folder"), Sym.Delete, true) { dismiss(); ctl.sheet = NotesSheet.ConfirmDeleteFolder(f) }
}

@Composable
private fun NoteMenu(ctl: NotesController, n: NotesSummary, trash: Boolean, dismiss: () -> Unit) {
    if (trash) {
        NoteMenuItem(t("android.notes.menu.restore", "Restore"), Sym.SettingsBackupRestore) { dismiss(); ctl.restore(n) }
        NoteMenuItem(t("android.notes.menu.delete", "Delete for good"), Sym.DeleteForever, true) { dismiss(); ctl.purge(n) }
        return
    }
    val canEdit = n.roleKind.canEdit
    if (n.roleKind == NotesRole.OWNER) NoteMenuItem(if (n.pinned) t("android.notes.menu.unpin", "Unpin") else t("android.notes.menu.pin", "Pin"), Sym.PushPin) { dismiss(); ctl.setPinned(n, !n.pinned) }
    if (n.roleKind == NotesRole.OWNER) NoteMenuItem(t("android.notes.menu.move", "Move to…"), Sym.DriveFileMove) { dismiss(); ctl.sheet = NotesSheet.Move(n) }
    if (n.roleKind == NotesRole.OWNER && ctl.me?.canShare != false) NoteMenuItem(t("android.notes.share", "Share…"), Sym.Share) { dismiss(); ctl.sheet = NotesSheet.Share(false, n.id, n.title) }
    if (canEdit) NoteMenuItem(t("android.notes.menu.trash", "Move to trash"), Sym.Delete, true) { dismiss(); ctl.trash(n) }
}

/** Search the notes (names and words, `/api/search`): the search bar on top with a back arrow, the matches under it. */
@Composable
fun NotesSearchScreen(ctl: NotesController, nav: NotesNav) {
    val c = MaterialTheme.colorScheme
    var query by remember { mutableStateOf("") }
    var results by remember { mutableStateOf<List<app.ownwing.notes.NotesSearch.Item>?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
    LaunchedEffect(query) {
        val q = query.trim()
        if (q.isEmpty()) { results = null; return@LaunchedEffect }
        kotlinx.coroutines.delay(250)
        try { results = ctl.api.search(q).items; error = null } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { error = e.sentence }
    }
    NotesSearchContent(query, { query = it }, results, error, nav.pop, { nav.open(it) }, focus)
}

/** The search screen's picture: [results] null means nothing typed yet. */
@Composable
fun NotesSearchContent(query: String, onQuery: (String) -> Unit, results: List<app.ownwing.notes.NotesSearch.Item>?, error: String?, back: () -> Unit, open: (String) -> Unit, focus: FocusRequester = remember { FocusRequester() }) {
    val c = MaterialTheme.colorScheme
    RoomPage({
        Row(Modifier.fillMaxWidth().statusBarsPadding().padding(start = 4.dp, end = 16.dp, top = 8.dp, bottom = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(back) { Icon(Sym.ArrowBack, t("android.notes.back", "Back"), tint = onBarGround) }
            app.ownwing.ui.OwnWingSearchBar(query, onQuery, t("android.notes.search_prompt", "Search your notes"), Modifier.weight(1f).focusRequester(focus))
        }
    }) {
        error?.let { ErrorBanner(it, Modifier.padding(horizontal = 16.dp)) }
        when {
            results == null -> EmptyState(Bird.NothingFound, t("android.notes.search_prompt", "Search your notes"), t("android.notes.search_hint", "Search the titles and words of your notes."), Modifier.weight(1f))
            results.isEmpty() -> EmptyState(Bird.NothingFound, t("android.notes.search_none", "No matches"), modifier = Modifier.weight(1f))
            else -> LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                itemsIndexed(results, key = { _, i -> i.id }) { index, i ->
                    Column(
                        Modifier.fillMaxWidth().clip(segment(index, results.size)).background(c.surfaceContainer).clickable { open(i.id) }.heightIn(min = 72.dp).padding(horizontal = 16.dp, vertical = 12.dp),
                        verticalArrangement = Arrangement.Center,
                    ) {
                        Text(i.title.ifEmpty { t("android.notes.untitled", "New note") }, style = MaterialTheme.typography.titleMedium, color = c.onSurface, maxLines = 1)
                        i.subtitle?.takeIf { it.isNotEmpty() }?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant, maxLines = 2) }
                    }
                }
            }
        }
    }
}
