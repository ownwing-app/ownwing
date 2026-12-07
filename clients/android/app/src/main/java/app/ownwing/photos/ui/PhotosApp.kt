package app.ownwing.photos.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import app.ownwing.app.AppModel
import app.ownwing.app.Nav
import app.ownwing.app.sentence
import app.ownwing.core.ApiClient
import app.ownwing.core.FoundTarget
import app.ownwing.core.ModuleID
import app.ownwing.core.isUnauthorized
import app.ownwing.core.t
import app.ownwing.photos.Album
import app.ownwing.photos.FolderJump as FolderJumpRules
import app.ownwing.photos.LibrarySpace
import app.ownwing.photos.Person
import app.ownwing.photos.PhotosAPI
import app.ownwing.photos.PhotosSession
import app.ownwing.photos.TimelineItem
import app.ownwing.photos.TimelineParser
import app.ownwing.photos.TimelineQuery
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.LoadingState
import app.ownwing.ui.OwnWingNavigationBar
import app.ownwing.ui.OwnWingSnackbar
import app.ownwing.ui.OwnWingSnackbarHost
import app.ownwing.ui.PushedTopBar
import app.ownwing.ui.rememberOwnWingSnackbar
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** What Photos on screen shares: the signed-in API, the library switch, a counter that says "reload". */
class PhotosModel(
    val api: PhotosAPI, val client: ApiClient, val scope: CoroutineScope, val snackbar: OwnWingSnackbar,
    private val unauthorized: () -> Unit = {},
) {

    var space by mutableStateOf(LibrarySpace.PERSONAL)
    var session by mutableStateOf<PhotosSession?>(null)
    /** Bumped after every change, so lists load again. */
    var version by mutableIntStateOf(0)
    /** Grid zoom: index into [COLUMNS]. */
    var zoom by mutableIntStateOf(1)
    /** How long the trash keeps files (Settings), for the Trash page's note. */
    var trashDays by mutableIntStateOf(30)

    val inFamily: Boolean get() = session?.family == true
    fun bump() { version++ }

    /** A snackbar; with [undoBatch] it offers Undo. */
    fun say(text: String, undoBatch: String? = null) { snackbar.show(text, undoBatch?.let { b -> { undo(b) } }) }

    /** A failure: a 401 hands Photos back to OwnWing to reconnect; anything else is said. */
    fun fail(e: Throwable) {
        if (e.isUnauthorized) unauthorized() else say(e.sentence)
    }

    /** Runs a change in the background; says what went wrong. */
    fun act(block: suspend () -> Unit) {
        scope.launch { try { block() } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { fail(e) } }
    }

    fun undo(batch: String) { act { batch.split(',').reversed().forEach { api.undo(it) }; bump(); say(t("android.photos.undone", "Undone")) } }

    companion object { val COLUMNS = listOf(6, 4, 3, 2) }
}

/** Where Photos is, besides its tabs. */
sealed interface PhotosPlace {
    data class Collection(val title: String, val query: TimelineQuery, val note: String? = null) : PhotosPlace
    data class AlbumPage(val album: Album) : PhotosPlace
    data class SharedPage(val id: Long, val name: String) : PhotosPlace
    data class PersonPage(val person: Person) : PhotosPlace
    data class FolderPage(val path: String) : PhotosPlace
    data class SearchPage(val q: String = "") : PhotosPlace
    data object Albums : PhotosPlace
    data object Places : PhotosPlace
    data object Settings : PhotosPlace
    data object Backup : PhotosPlace
    data object FreeUp : PhotosPlace
    data object Family : PhotosPlace
    data class Editor(val id: Long) : PhotosPlace
    data object Desk : PhotosPlace
    data object Similar : PhotosPlace
    data class Review(val start: Long? = null, val prefill: Boolean = false) : PhotosPlace
    /** A tap on a folder crumb: back to that folder when it is on the stack, else it takes the folders' place. */
    data class FolderJump(val path: String) : PhotosPlace
    data object DeletedInPhotos : PhotosPlace
}

/** A photo opened full screen: the list it came from and where in it; [home]: opened from Home, so closing it goes back to Home. */
class ViewerRequest(val items: List<TimelineItem>, val index: Int, val sharedAlbum: Long? = null, val origin: androidx.compose.ui.geometry.Rect? = null, val home: Boolean = false)

/** Where the tapped grid cell is (in the window), so the viewer opens out of it and closes back into it. */
class OpenOrigin {
    var rect: androidx.compose.ui.geometry.Rect? = null
    fun take(): androidx.compose.ui.geometry.Rect? = rect.also { rect = null }
}

val LocalOpenOrigin = androidx.compose.runtime.compositionLocalOf { OpenOrigin() }

enum class PhotosTab { HOME, LIBRARY, MEMORIES, PEOPLE, MORE }

/** The module's places: the tabs of the navigation bar (a rail from 600 dp). */
private class TabSpec(val tab: PhotosTab, val filled: ImageVector, val outlined: ImageVector, val label: String)

@Composable
private fun tabSpecs() = listOf(
    TabSpec(PhotosTab.HOME, Sym.HomeFill, Sym.Home, t("android.photos.tab.home", "Home")),
    TabSpec(PhotosTab.LIBRARY, Sym.PhotoLibraryFill, Sym.PhotoLibrary, t("android.photos.tab.library", "Library")),
    TabSpec(PhotosTab.MEMORIES, Sym.MovieFill, Sym.Movie, t("android.photos.tab.memories", "Memories")),
    TabSpec(PhotosTab.PEOPLE, Sym.GroupFill, Sym.Group, t("android.photos.tab.people", "People")),
    TabSpec(PhotosTab.MORE, Sym.MoreHorizFill, Sym.MoreHoriz, t("android.photos.tab.more", "More")),
)

/** From this width the tabs sit in a rail at the start instead of a bar at the bottom. */
const val RAIL_FROM_DP = 600

/**
 * Photos on Android (the iPhone's `PhotosApp`): Home, Library, Memories, People and More, the
 * viewer, albums (shared ones too), Places, search, trash, Settings and the phone backup, from the
 * same endpoints the web and the iPhone use (packages/contracts/photos/README.md). Material 3 Expressive:
 * a navigation bar (a rail on a wide window), snackbars from the module's one host, the viewer
 * black over everything and opened from its grid cell by a shared-element transition.
 */
@Composable
fun PhotosApp(app: AppModel, nav: Nav) {
    val scope = rememberCoroutineScope()
    val snackbar = rememberOwnWingSnackbar()
    val model = remember(snackbar) {
        PhotosModel(app.photos, app.client(ModuleID.PHOTOS), scope, snackbar) { app.handleUnauthorized(ModuleID.PHOTOS) }
    }
    val startCtx = androidx.compose.ui.platform.LocalContext.current
    var tab by remember { mutableStateOf(if (PhotosPrefs.start(startCtx) == "library") PhotosTab.LIBRARY else PhotosTab.HOME) }
    val stack = remember { mutableStateListOf<PhotosPlace>() }
    var viewer by remember { mutableStateOf<ViewerRequest?>(null) }
    val connected = app.connected[ModuleID.PHOTOS] == true

    LaunchedEffect(connected) {
        if (connected) {
            runCatching { model.session = model.api.session() }.onFailure { model.fail(it) }
            runCatching { model.trashDays = model.api.settings().trash_days }
        }
    }
    LaunchedEffect(connected, app.pendingPhotosPerson) {
        val person = app.pendingPhotosPerson
        if (connected && person != null) { app.pendingPhotosPerson = null; stack.clear(); stack.add(PhotosPlace.PersonPage(person)) }
    }
    // a Home hit: the photo itself in the viewer, by its id, and closing it goes back to Home (the iPhone's
    // `PhotosModel.foundPhoto`); a hit with no photo opens its search
    LaunchedEffect(connected, app.pendingFound) {
        val to = app.pendingFound as? FoundTarget.Photo ?: return@LaunchedEffect
        if (!connected) return@LaunchedEffect
        app.pendingFound = null
        val id = to.photo
        if (id == null) { stack.clear(); stack.add(PhotosPlace.SearchPage(to.query)); return@LaunchedEffect }
        try { viewer = ViewerRequest(listOf(TimelineParser.record(model.api.asset(id))), 0, home = true) }
        catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { model.fail(e) }
    }
    /** Closes the viewer: back to Home when Home opened it. */
    fun closeViewer() { if (viewer?.home == true) nav.pop() else viewer = null }
    BackHandler {
        when {
            viewer != null -> closeViewer()
            stack.isNotEmpty() -> stack.removeAt(stack.lastIndex)
            // a tab's first screen: Home, as from the iPhone's left-edge swipe
            else -> nav.pop()
        }
    }
    val origin = remember { OpenOrigin() }
    val open: (List<TimelineItem>, Int, Long?) -> Unit = { items, i, shared -> viewer = ViewerRequest(items, i, shared, origin.take()) }
    fun push(pl: PhotosPlace) {
        if (pl is PhotosPlace.FolderJump) {
            val plan = FolderJumpRules.plan(stack.map { (it as? PhotosPlace.FolderPage)?.path }, pl.path)
            while (stack.size > plan.keep) stack.removeAt(stack.lastIndex)
            if (plan.push) stack.add(PhotosPlace.FolderPage(pl.path))
        } else stack.add(pl)
    }
    val pop = { stack.removeAt(stack.lastIndex); Unit }
    val showTabs = stack.isEmpty()
    val rail = LocalConfiguration.current.screenWidthDp >= RAIL_FROM_DP

    CompositionLocalProvider(LocalPhotosPush provides ::push, LocalOpenOrigin provides origin) {
        Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface)) {
            Row(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))) {
                if (showTabs && rail) PhotosRail(tab) { tab = it }
                Column(Modifier.weight(1f)) {
                    Box(Modifier.weight(1f).then(if (showTabs && !rail) Modifier else Modifier.windowInsetsPadding(WindowInsets.navigationBars))) {
                        if (!connected) {
                            Column(Modifier.fillMaxSize()) {
                                PushedTopBar(t("android.photos.title", "Photos"), nav.pop)
                                val err = app.connectErrors[ModuleID.PHOTOS]
                                Column(Modifier.padding(16.dp)) {
                                    if (err != null) ErrorBanner(err) else LoadingState()
                                }
                            }
                        } else when (val place = stack.lastOrNull()) {
                            null -> when (tab) {
                                PhotosTab.HOME -> HomeScreen(model, open, ::push)
                                PhotosTab.LIBRARY -> LibraryScreen(model, open, ::push)
                                PhotosTab.MEMORIES -> MemoriesScreen(model, open, ::push)
                                PhotosTab.PEOPLE -> PeopleScreen(model, ::push)
                                PhotosTab.MORE -> MoreScreen(model, ::push)
                            }
                            is PhotosPlace.Collection -> CollectionScreen(model, place.title, place.query, place.note, open, pop)
                            is PhotosPlace.AlbumPage -> AlbumScreen(model, place.album, open, pop)
                            is PhotosPlace.SharedPage -> SharedAlbumScreen(model, place.id, place.name, open, pop)
                            is PhotosPlace.PersonPage -> PersonScreen(model, place.person, open, pop)
                            is PhotosPlace.FolderPage -> FolderScreen(model, place.path, open, ::push, pop)
                            is PhotosPlace.SearchPage -> SearchScreen(model, place.q, open, pop)
                            PhotosPlace.Albums -> AlbumsScreen(model, ::push, pop)
                            PhotosPlace.Places -> PlacesScreen(model, open, ::push, pop)
                            PhotosPlace.Settings -> PhotosSettingsScreen(model, ::push, pop)
                            PhotosPlace.Backup -> BackupScreen(model, ::push, pop)
                            PhotosPlace.FreeUp -> FreeUpScreen(model, pop)
                            PhotosPlace.Family -> FamilyRulesScreen(model, pop)
                            is PhotosPlace.Editor -> EditorScreen(model, place.id, pop)
                            PhotosPlace.Desk -> DeskScreen(model, ::push, pop)
                            PhotosPlace.Similar -> SimilarScreen(model, open, pop)
                            is PhotosPlace.Review -> ReviewScreen(model, place.start, place.prefill, pop)
                            PhotosPlace.DeletedInPhotos -> DeletedInPhotosScreen(model, pop)
                            is PhotosPlace.FolderJump -> Unit
                        }
                        OwnWingSnackbarHost(snackbar, Modifier.align(Alignment.BottomCenter))
                    }
                    if (showTabs && !rail) PhotosNavigationBar(tab) { tab = it }
                }
            }
            viewer?.let { v -> Viewer(model, v, onClose = ::closeViewer, push = { viewer = null; push(it) }) }
        }
    }
}

@Composable
fun PhotosNavigationBar(current: PhotosTab, select: (PhotosTab) -> Unit) {
    OwnWingNavigationBar {
        for (s in tabSpecs()) NavigationBarItem(
            selected = s.tab == current, onClick = { select(s.tab) },
            icon = { Icon(if (s.tab == current) s.filled else s.outlined, null) }, label = { Text(s.label, maxLines = 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis) },
            modifier = Modifier.testTag("photos.tab.${s.tab.name.lowercase()}"),
        )
    }
}

@Composable
fun PhotosRail(current: PhotosTab, select: (PhotosTab) -> Unit) {
    NavigationRail {
        Column(Modifier.fillMaxHeight(), verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally) {
            for (s in tabSpecs()) NavigationRailItem(
                selected = s.tab == current, onClick = { select(s.tab) },
                icon = { Icon(if (s.tab == current) s.filled else s.outlined, null) }, label = { Text(s.label) },
                modifier = Modifier.testTag("photos.tab.${s.tab.name.lowercase()}"),
            )
        }
    }
}

/** A pushed Photos screen's bar: back, a start-aligned title, actions at the end. */
@Composable
fun PhotosBar(title: String, onBack: (() -> Unit)?, actions: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {}) =
    PushedTopBar(title, onBack, actions = actions)

/** Loads something from Photos (again when [key] or the library's version changes); shows its error. */
@Composable
fun <T> Loaded(model: PhotosModel, key: Any?, load: suspend () -> T, content: @Composable (T) -> Unit) {
    var value by remember(key) { mutableStateOf<T?>(null) }
    var error by remember(key) { mutableStateOf<String?>(null) }
    var loaded by remember(key) { mutableStateOf(false) }
    LaunchedEffect(key, model.version) {
        try { value = load(); error = null; loaded = true }
        catch (e: kotlinx.coroutines.CancellationException) { throw e }
        catch (e: Exception) { error = e.sentence; if (e.isUnauthorized) model.fail(e) }
    }
    val v = value
    when {
        loaded && v != null -> content(v)
        error != null -> ErrorBanner(error!!, Modifier.padding(16.dp))
        else -> LoadingState(Modifier.fillMaxSize())
    }
}
