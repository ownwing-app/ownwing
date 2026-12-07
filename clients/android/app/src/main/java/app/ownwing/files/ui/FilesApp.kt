package app.ownwing.files.ui

import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.ExperimentalSharedTransitionApi
import androidx.compose.animation.SharedTransitionLayout
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.ownwing.app.AppModel
import app.ownwing.app.Nav
import app.ownwing.core.ModuleID
import app.ownwing.core.t
import app.ownwing.files.FilesCrumb
import app.ownwing.files.FilesFormat
import app.ownwing.files.FilesNode
import app.ownwing.files.FilesSpace
import app.ownwing.ui.EmptyState
import app.ownwing.ui.OwnWingNavigationBar
import app.ownwing.ui.OwnWingSnackbarHost
import app.ownwing.ui.rememberOwnWingSnackbar
import app.ownwing.ui.symbols.Sym
import app.ownwing.core.FoundTarget
import app.ownwing.core.HomeReturn
import kotlinx.coroutines.delay

private enum class FilesTab { DRIVE, SHARED, RECENT, STARRED }

private class ViewerState(val items: List<FilesNode>, val index: Int, val space: FilesSpace, val role: String)

/**
 * Files on Android, the iPhone module's twin, in Material 3 Expressive: My Drive, Shared, Recent and Starred
 * as a navigation bar (a rail from 600 dp, the viewer beside the list from 840 dp), search, the Trash, Vault,
 * Links and Settings pushed on top, the viewer over everything on a phone, and the same calls
 * (packages/contracts/files/README.md). Uploads and the share target live in [FilesController].
 */
@OptIn(ExperimentalSharedTransitionApi::class)
@Composable
fun FilesApp(app: AppModel, nav: Nav) {
    val ctl = remember { FilesController.of(app) }
    var tab by remember { mutableStateOf(FilesTab.DRIVE) }
    val stacks = remember { FilesTab.entries.associateWith { t -> mutableStateListOf<FilesRoute>(if (t == FilesTab.DRIVE) FilesRoute.Folder(null, "") else FilesRoute.Root) } }
    var viewer by remember { mutableStateOf<ViewerState?>(null) }
    var searching by remember { mutableStateOf(false) }
    val stack = stacks.getValue(tab)
    val connected = app.connected[ModuleID.FILES] == true
    val width = LocalConfiguration.current.screenWidthDp
    val wide = width >= 600
    val sideBySide = width >= 840
    val snackbar = rememberOwnWingSnackbar()

    // the system's pickers
    var target by remember { mutableStateOf<Triple<Int?, String, FilesSpace>?>(null) }
    var toSave by remember { mutableStateOf<Pair<List<FilesNode>, FilesSpace>?>(null) }
    val pickFiles = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris -> target?.let { ctl.uploadUris(uris, it.first, it.second, it.third) } }
    val pickTree = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri: Uri? -> if (uri != null) target?.let { ctl.uploadTree(uri, it.first, it.second, it.third) } }
    val create = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("*/*")) { uri: Uri? -> if (uri != null) toSave?.let { ctl.saveTo(it.first, uri, it.second) } }
    SideEffect {
        ctl.pickFiles = { parent, name, space -> target = Triple(parent, name, space); pickFiles.launch(arrayOf("*/*")) }
        ctl.pickTree = { parent, name, space -> target = Triple(parent, name, space); pickTree.launch(null) }
        ctl.createDoc = { nodes, space ->
            toSave = nodes to space
            create.launch(if (nodes.size == 1 && !nodes[0].folder) nodes[0].name else (if (nodes.size == 1) nodes[0].name else "Files") + ".zip")
        }
    }

    // a folder or a file Home opened: going back from it goes back to Home (the iPhone's `FilesModel.homeReturn`)
    val homeReturn = remember { HomeReturn() }
    /** How deep My Drive is for [homeReturn]: its folders, and the viewer over them (another tab lets it go). */
    fun homeDepth() = stacks.getValue(FilesTab.DRIVE).size - 1 + (if (viewer != null) 1 else 0)
    /** One step back from what Home opened: true when that goes Home instead. */
    fun backHome(): Boolean = (tab == FilesTab.DRIVE && homeReturn.moved(homeDepth() - 1)).also { if (it) nav.pop() }
    LaunchedEffect(homeDepth()) { if (tab == FilesTab.DRIVE && homeReturn.moved(homeDepth())) nav.pop() }
    LaunchedEffect(tab) { if (tab != FilesTab.DRIVE) homeReturn.clear() }
    fun closeViewer() { if (!backHome()) viewer = null }

    val filesNav = FilesNav(
        push = { stack.add(it) },
        pop = { if (stack.size > 1) { if (!backHome()) stack.removeAt(stack.lastIndex) } else nav.pop() },
        toCrumb = { c: FilesCrumb ->
            val i = stack.indexOfLast { it is FilesRoute.Folder && it.id == c.id }
            if (i >= 0) while (stack.size > i + 1) stack.removeAt(stack.lastIndex)
            else if (c.id == 1 && tab == FilesTab.DRIVE) while (stack.size > 1) stack.removeAt(stack.lastIndex)
            else stack.add(FilesRoute.Folder(c.id, c.name, (stack.lastOrNull() as? FilesRoute.Folder)?.space ?: FilesSpace.Own))
        },
        view = { items, index, space, role -> viewer = ViewerState(items, index, space, role) },
        search = { searching = true },
        exit = nav.pop,
    )

    BackHandler {
        when {
            ctl.sheet != null -> ctl.sheet = null
            viewer != null -> closeViewer()
            searching -> searching = false
            stack.size > 1 -> if (!backHome()) stack.removeAt(stack.lastIndex)
            // a tab's first screen: Home, as from the iPhone's left-edge swipe
            else -> nav.pop()
        }
    }

    // a Home hit or Today line opens Files at it: the folder in My Drive, the file in the viewer over it
    LaunchedEffect(connected, app.pendingFound) {
        val to = app.pendingFound as? FoundTarget.Drive ?: return@LaunchedEffect
        if (!connected) return@LaunchedEffect
        app.pendingFound = null
        tab = FilesTab.DRIVE; searching = false
        val drive = stacks.getValue(FilesTab.DRIVE)
        while (drive.size > 1) drive.removeAt(drive.lastIndex)
        if (to.folder != 1) drive.add(FilesRoute.Folder(to.folder, to.folderName))
        homeReturn.open(drive.size - 1 + (if (to.file != null) 1 else 0))
        val file = to.file ?: return@LaunchedEffect
        val items = try { ctl.api.children(if (to.folder == 1) null else to.folder).items.filter { !it.folder } }
            catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (_: Exception) { emptyList() }
        val i = items.indexOfFirst { it.id == file }
        if (i >= 0) viewer = ViewerState(items, i, FilesSpace.Own, "owner")
        else {
            // the file isn't there any more: the folder is what Home opened
            homeReturn.open(drive.size - 1)
            homeReturn.moved(drive.size - 1)
        }
    }

    // the server's own changes (a folder changed, a share came or went): lists reload
    LaunchedEffect(connected) {
        while (connected) {
            try { ctl.api.listen { type, _, _ -> ctl.changed++; type != "shared" } } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (_: Exception) {}
            delay(5000)
        }
    }

    // what happened, as a snackbar with Undo while it can be undone
    val toast = ctl.toast
    LaunchedEffect(toast?.id) { if (toast != null) snackbar.show(toast.text, if (toast.undo != null) ({ ctl.undo(toast) }) else null) }

    val places = listOf(
        Triple(FilesTab.DRIVE, Sym.FolderFill to Sym.Folder, t("android.files.my_drive", "My Drive")),
        Triple(FilesTab.SHARED, Sym.GroupFill to Sym.Group, t("android.files.tab.shared", "Shared")),
        Triple(FilesTab.RECENT, Sym.HistoryFill to Sym.History, t("android.files.recent", "Recent")),
        Triple(FilesTab.STARRED, Sym.StarFill to Sym.Star, t("android.files.starred", "Starred")),
    )
    fun choose(t: FilesTab) {
        val st = stacks.getValue(t)
        while (st.size > 1) st.removeAt(st.lastIndex)
        tab = t; searching = false
    }

    SharedTransitionLayout {
    CompositionLocalProvider(LocalFilesTransition provides FilesTransition(this, viewer?.let { it.items.getOrNull(it.index)?.id })) {
    Scaffold(
        containerColor = MaterialTheme.colorScheme.surface,
        contentWindowInsets = WindowInsets(0),
        snackbarHost = { OwnWingSnackbarHost(snackbar) },
        bottomBar = {
            if (!wide) OwnWingNavigationBar {
                for ((t, icons, label) in places) NavigationBarItem(tab == t && !searching, { choose(t) }, { Icon(if (tab == t && !searching) icons.first else icons.second, null) }, label = { PlaceLabel(label) }, modifier = Modifier.testTag("files.tab.${t.name.lowercase()}"))
            }
        },
    ) { inner ->
        Row(Modifier.fillMaxSize().padding(inner)) {
            if (wide) NavigationRail(containerColor = MaterialTheme.colorScheme.surface) {
                Box(Modifier.weight(1f))
                for ((t, icons, label) in places) NavigationRailItem(tab == t && !searching, { choose(t) }, { Icon(if (tab == t && !searching) icons.first else icons.second, null) }, label = { PlaceLabel(label) }, modifier = Modifier.testTag("files.tab.${t.name.lowercase()}"))
                Box(Modifier.weight(1f))
            }
            Box(Modifier.let { if (sideBySide) it.width(412.dp) else it.weight(1f) }.fillMaxSize()) {
                if (!connected) {
                    ConnectPage(ctl, app.connectErrors[ModuleID.FILES], nav.pop)
                } else if (searching) SearchScreen(ctl, FilesNav({ searching = false; tab = FilesTab.DRIVE; stacks.getValue(FilesTab.DRIVE).add(it) }, { searching = false }, filesNav.toCrumb, filesNav.view, filesNav.search, filesNav.exit))
                else Place(ctl, tab, stack, filesNav)
                UploadPill(ctl, Modifier.align(Alignment.BottomCenter).padding(start = 16.dp, end = 16.dp, bottom = 96.dp))
            }
            if (sideBySide) Box(Modifier.weight(1f).fillMaxSize().padding(end = 16.dp, top = 8.dp, bottom = 8.dp).clip(MaterialTheme.shapes.extraLarge).background(MaterialTheme.colorScheme.surfaceContainerLow)) {
                val v = viewer
                if (v == null) EmptyState(Sym.Folder, t("android.files.title", "Files"))
                else key(v) { ViewerScreen(ctl, v.items, v.index, v.space, v.role, pane = true) { closeViewer() } }
            }
        }
    }
    // the viewer over everything on a phone; the picture grows out of its row or cell and back
    if (!sideBySide) {
        var last by remember { mutableStateOf<ViewerState?>(null) }
        if (viewer != null) last = viewer
        AnimatedVisibility(viewer != null, enter = fadeIn(), exit = fadeOut()) {
            last?.let { v -> CompositionLocalProvider(LocalViewerVisibility provides this) { ViewerScreen(ctl, v.items, v.index, v.space, v.role) { closeViewer() } } }
        }
    }
    }
    }
    FilesSheetHost(ctl, filesNav)
    if (ctl.showUploads) UploadSheet(ctl)
}

/** A place's label on the navigation bar or rail: one line (an ellipsis rather than a wrap) and the text no bigger than 1.3 times, so 200 % font scale still fits four places. */
@Composable
fun PlaceLabel(text: String) {
    val d = LocalDensity.current
    CompositionLocalProvider(LocalDensity provides Density(d.density, minOf(d.fontScale, 1.3f))) {
        Text(text, maxLines = 1, overflow = TextOverflow.Ellipsis, softWrap = false)
    }
}

/** The page the tab's stack is on. */
@Composable
private fun Place(ctl: FilesController, tab: FilesTab, stack: List<FilesRoute>, nav: FilesNav) {
    when (val r = stack.last()) {
        is FilesRoute.Folder -> FolderScreen(ctl, r, nav, root = stack.size == 1 && tab == FilesTab.DRIVE)
        FilesRoute.Trash -> NodeListScreen(ctl, t("android.files.tab.trash", "Trash"), "trash", nav, nav.pop, t("android.files.empty.trash", "The trash is empty."))
        FilesRoute.Root -> when (tab) {
            FilesTab.SHARED -> SharedScreen(ctl, nav)
            FilesTab.RECENT -> NodeListScreen(ctl, t("android.files.recent", "Recent"), "recent", nav, null, t("android.files.nothing_here", "Nothing yet."))
            else -> NodeListScreen(ctl, t("android.files.starred", "Starred"), "starred", nav, null, t("android.files.empty.starred", "Star a file or folder to keep it here."))
        }
        FilesRoute.Settings -> FilesSettingsScreen(ctl, nav)
        FilesRoute.Vault -> VaultScreen(ctl, nav)
        FilesRoute.Links -> LinksScreen(ctl, nav)
        FilesRoute.Ask -> AskScreen(ctl, nav)
        FilesRoute.Tidy -> TidyScreen(ctl, nav)
        FilesRoute.AISettings -> AISettingsScreen(ctl, nav)
    }
}

/** What is uploading, over the list: a card with a wavy progress; tap for the queue. */
@Composable
private fun UploadPill(ctl: FilesController, modifier: Modifier = Modifier) {
    val p = MaterialTheme.colorScheme
    val active = ctl.uploads.filter { it.state == UploadJob.State.WAITING || it.state == UploadJob.State.SENDING }
    val failed = ctl.uploads.count { it.state == UploadJob.State.FAILED }
    if (active.isEmpty() && failed == 0) return
    val bad = active.isEmpty()
    Row(
        modifier.fillMaxWidth().clip(MaterialTheme.shapes.largeIncreased).background(if (bad) p.errorContainer else p.secondaryContainer).clickable { ctl.showUploads = true }.padding(16.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Icon(Sym.CloudUpload, null, tint = if (bad) p.onErrorContainer else p.onSecondaryContainer)
        val total = active.sumOf { it.size }
        val sent = active.sumOf { it.sent }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(
                if (active.isNotEmpty()) t("android.files.uploading", "Uploading {count, plural, one {# file} other {# files}}", mapOf("count" to active.size)) else t("android.files.upload_failed", "{count, plural, one {# upload} other {# uploads}} failed", mapOf("count" to failed)),
                color = if (bad) p.onErrorContainer else p.onSecondaryContainer, style = MaterialTheme.typography.titleSmall,
            )
            if (active.isNotEmpty() && total > 0) LinearWavyProgressIndicator(progress = { (sent.toFloat() / total).coerceIn(0f, 1f) }, modifier = Modifier.fillMaxWidth())
        }
    }
}

/** The upload queue: each file with its progress, Cancel while it runs. */
@Composable
private fun UploadSheet(ctl: FilesController) {
    val p = MaterialTheme.colorScheme
    val close = { ctl.showUploads = false }
    ModalBottomSheet(onDismissRequest = close, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = false)) {
        Column(Modifier.fillMaxWidth().navigationBarsPadding().padding(horizontal = 24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(t("android.files.uploads", "Uploads"), style = MaterialTheme.typography.titleLarge, color = p.onSurface)
            if (ctl.uploads.isEmpty()) Text(t("android.files.uploads.none", "Nothing is uploading."), color = p.onSurfaceVariant)
            LazyColumn(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                items(ctl.uploads.toList()) { j ->
                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text(j.name, color = p.onSurface, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                Text(j.error ?: when (j.state) {
                                    UploadJob.State.DONE -> t("android.files.uploads.done", "Done")
                                    UploadJob.State.CANCELLED -> t("android.files.uploads.cancelled", "Cancelled")
                                    else -> "${FilesFormat.size(j.sent)} / ${FilesFormat.size(j.size)} · ${j.destination}"
                                }, color = if (j.error != null) p.error else p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
                            }
                            if (j.state == UploadJob.State.WAITING || j.state == UploadJob.State.SENDING) TextButton(onClick = { ctl.cancel(j) }) { Text(t("android.files.cancel", "Cancel")) }
                        }
                        if (j.state == UploadJob.State.SENDING && j.size > 0) LinearWavyProgressIndicator(progress = { (j.sent.toFloat() / j.size).coerceIn(0f, 1f) }, modifier = Modifier.fillMaxWidth())
                    }
                }
            }
            TextButton(onClick = { ctl.uploads.removeAll { it.state == UploadJob.State.FAILED || it.state == UploadJob.State.DONE || it.state == UploadJob.State.CANCELLED }; close() }, modifier = Modifier.align(Alignment.End)) { Text(t("android.files.done", "Done")) }
        }
    }
}
