package app.ownwing.notes.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import app.ownwing.app.AppModel
import app.ownwing.app.Nav
import app.ownwing.core.FoundTarget
import app.ownwing.core.HomeReturn
import app.ownwing.core.ModuleID
import app.ownwing.core.t
import app.ownwing.notes.NotesView
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.LoadingState
import app.ownwing.ui.OwnWingFab
import app.ownwing.ui.OwnWingNavigationBar
import app.ownwing.ui.OwnWingSnackbarHost
import app.ownwing.ui.PushedTopBar
import app.ownwing.ui.rememberOwnWingSnackbar
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.delay

private enum class NotesTab(val view: NotesView) {
    NOTES(NotesView.ALL), RECENT(NotesView.RECENT), SHARED(NotesView.SHARED), TRASH(NotesView.TRASH);

    val label: String get() = when (this) {
        NOTES -> t("android.notes.tab.notes", "Notes"); RECENT -> t("android.notes.tab.recent", "Recent")
        SHARED -> t("android.notes.tab.shared", "Shared"); TRASH -> t("android.notes.tab.trash", "Trash")
    }
    fun icon(selected: Boolean): ImageVector = when (this) {
        NOTES -> if (selected) Sym.StickyNote2Fill else Sym.StickyNote2
        RECENT -> if (selected) Sym.HistoryFill else Sym.History
        SHARED -> if (selected) Sym.GroupsFill else Sym.Groups
        TRASH -> if (selected) Sym.DeleteFill else Sym.Delete
    }
}

/** How a screen moves in Notes. */
class NotesNav(val push: (NotesRoute) -> Unit, val pop: () -> Unit, val exit: () -> Unit, val search: () -> Unit, val open: (String) -> Unit)

/** Windows this wide (dp) get a navigation rail and the list beside the open note. */
const val NotesWideDp = 600

/**
 * Notes on Android, the iPhone module's twin: Notes (places as chips), Recent, Shared and Trash as the navigation
 * bar's places (a rail from 600 dp, with the list on the left and the editor on the right), search, a note's
 * rich-text editor pushed on top. Orange is Notes' seed: the scheme does the rest.
 */
@Composable
fun NotesApp(app: AppModel, nav: Nav) {
    val ctl = remember { NotesController.of(app) }
    var tab by remember { mutableStateOf(NotesTab.NOTES) }
    val stacks = remember { NotesTab.entries.associateWith { mutableStateListOf<NotesRoute>(NotesRoute.Root) } }
    var searching by remember { mutableStateOf(false) }
    var place by remember { mutableStateOf<NotesPlace>(NotesPlace.View(NotesView.ALL)) }
    val stack = stacks.getValue(tab)
    val connected = app.connected[ModuleID.NOTES] == true
    val wide = LocalConfiguration.current.screenWidthDp >= NotesWideDp
    val snackbar = rememberOwnWingSnackbar()

    fun open(id: String) {
        // a note chosen beside another one replaces it: the pane shows one
        if (stack.lastOrNull() is NotesRoute.Note) stack[stack.lastIndex] = NotesRoute.Note(id) else stack.add(NotesRoute.Note(id))
    }
    // a note Home opened: going back from it goes back to Home (the iPhone's `NotesModel.homeReturn`); another tab lets it go
    val homeReturn = remember { HomeReturn() }
    val homeDepth = stacks.getValue(NotesTab.NOTES).size - 1
    /** One step back from what Home opened: true when that goes Home instead. */
    fun backHome(): Boolean = (tab == NotesTab.NOTES && homeReturn.moved(stacks.getValue(NotesTab.NOTES).size - 2)).also { if (it) nav.pop() }
    LaunchedEffect(homeDepth) { if (homeReturn.moved(homeDepth)) nav.pop() }
    LaunchedEffect(tab) { if (tab != NotesTab.NOTES) homeReturn.clear() }
    val notesNav = NotesNav({ if (it is NotesRoute.Note) open(it.id) else stack.add(it) }, { if (stack.size > 1) { if (!backHome()) stack.removeAt(stack.lastIndex) } else nav.pop() }, nav.pop, { searching = true }, ::open)
    val parentOf = { p: NotesPlace -> (p as? NotesPlace.Folder)?.let { f -> ctl.folders.firstOrNull { it.id == f.id }?.parent?.let { id -> ctl.folders.firstOrNull { it.id == id } } } }
    BackHandler {
        when {
            ctl.sheet != null -> ctl.sheet = null
            stack.size > 1 -> if (!backHome()) stack.removeAt(stack.lastIndex)
            searching -> searching = false
            tab == NotesTab.NOTES && place != NotesPlace.View(NotesView.ALL) -> place = parentOf(place)?.let { NotesPlace.Folder(it.id, it.name) } ?: NotesPlace.View(NotesView.ALL)
            // a tab's first screen: Home, as from the iPhone's left-edge swipe
            else -> nav.pop()
        }
    }
    LaunchedEffect(connected) { if (connected) ctl.start() }
    // a Home hit: the note, open on the Notes tab (the iPhone's `NotesModel.open(note:)`, the web's `/note/<id>`)
    LaunchedEffect(connected, app.pendingFound) {
        val to = app.pendingFound as? FoundTarget.Note ?: return@LaunchedEffect
        if (!connected) return@LaunchedEffect
        app.pendingFound = null
        ctl.sheet = null; searching = false; tab = NotesTab.NOTES
        stacks.getValue(NotesTab.NOTES).let { s -> while (s.size > 1) s.removeAt(s.lastIndex); s.add(NotesRoute.Note(to.id)) }
        homeReturn.open(1)
    }
    // edits made offline go when the server answers again
    LaunchedEffect(connected) { while (connected) { delay(20_000); if (ctl.outbox.count > 0) ctl.flush() } }
    LaunchedEffect(ctl.toast) { ctl.toast?.let { snackbar.show(it.text, it.undo); ctl.toast = null } }

    val host: @Composable () -> Unit = { OwnWingSnackbarHost(snackbar) }
    val detailRoute = stack.lastOrNull()?.takeIf { it is NotesRoute.Note || it === NotesRoute.Settings }
    val newNote: () -> Unit = { ctl.launch { open(ctl.newNote((place as? NotesPlace.Folder)?.id.takeIf { tab == NotesTab.NOTES })) } }

    CompositionLocalProvider(LocalAttachments provides { id -> ctl.api.attachment(id) }) {
        if (!connected) {
            Scaffold(containerColor = MaterialTheme.colorScheme.surface, topBar = { PushedTopBar(t("android.notes.title", "Notes"), nav.pop) }) { pad ->
                Column(Modifier.padding(pad).padding(24.dp)) {
                    val err = app.connectErrors[ModuleID.NOTES]
                    if (err != null) ErrorBanner(err) else LoadingState()
                }
            }
        } else NotesShell(
            wide = wide, tab = tab.ordinal, onTab = { i ->
                val next = NotesTab.entries[i]
                if (tab == next) while (stacks.getValue(next).size > 1) stacks.getValue(next).removeAt(stacks.getValue(next).lastIndex)
                tab = next; searching = false
            },
            showBar = detailRoute == null && !searching, newNote = newNote,
            list = {
                if (searching) NotesSearchScreen(ctl, NotesNav({ stack.add(it) }, { searching = false }, nav.pop, {}) { id -> searching = false; tab = NotesTab.NOTES; stacks.getValue(NotesTab.NOTES).let { s -> if (s.lastOrNull() is NotesRoute.Note) s[s.lastIndex] = NotesRoute.Note(id) else s.add(NotesRoute.Note(id)) } })
                else NotesBrowseScreen(ctl, if (tab == NotesTab.NOTES) place else NotesPlace.View(tab.view), { place = it }, tab == NotesTab.NOTES, notesNav, (detailRoute as? NotesRoute.Note)?.id, showFab = !wide, snackbarHost = host)
            },
            detail = detailRoute?.let { r -> { when (r) {
                is NotesRoute.Note -> NoteEditorScreen(ctl, r.id, notesNav, host.takeIf { !wide } ?: {})
                NotesRoute.Settings -> NotesSettingsScreen(ctl, notesNav)
                else -> {}
            } } },
        )
    }
}

/**
 * The frame: the navigation bar under the list on a phone (hidden while a note is open), a rail with the
 * "New note" button on a wide window and the list on the left, the open note on the right. Stateless.
 */
@Composable
fun NotesShell(wide: Boolean, tab: Int, onTab: (Int) -> Unit, showBar: Boolean, newNote: (() -> Unit)?, list: @Composable () -> Unit, detail: (@Composable () -> Unit)?) {
    val c = MaterialTheme.colorScheme
    val tabs = NotesTab.entries
    if (wide) {
        Row(Modifier.fillMaxSize().background(c.surface).windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom))) {
            NavigationRail(
                containerColor = c.surface, windowInsets = WindowInsets.statusBars,
                header = { if (newNote != null) OwnWingFab(t("android.notes.new_note", "New note"), Sym.Edit, newNote, expanded = false, modifier = Modifier.testTag("notes.new")) },
            ) {
                for (tb in tabs) NavigationRailItem(tab == tb.ordinal, { onTab(tb.ordinal) }, { Icon(tb.icon(tab == tb.ordinal), null) }, label = { Text(tb.label) }, modifier = Modifier.testTag("notes.tab.${tb.name.lowercase()}"))
            }
            Box(Modifier.width(400.dp).fillMaxHeight()) { list() }
            VerticalDivider(color = c.outlineVariant)
            Box(Modifier.weight(1f).fillMaxHeight()) { if (detail != null) detail() else NothingOpen() }
        }
    } else {
        Scaffold(
            containerColor = c.surface, contentWindowInsets = WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom),
            bottomBar = {
                if (showBar) OwnWingNavigationBar {
                    for (tb in tabs) NavigationBarItem(tab == tb.ordinal, { onTab(tb.ordinal) }, { Icon(tb.icon(tab == tb.ordinal), null) }, label = { Text(tb.label) }, modifier = Modifier.testTag("notes.tab.${tb.name.lowercase()}"))
                }
            },
        ) { pad -> Box(Modifier.padding(pad).fillMaxSize()) { if (detail != null) detail() else list() } }
    }
}
