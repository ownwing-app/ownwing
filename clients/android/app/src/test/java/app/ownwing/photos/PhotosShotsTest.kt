package app.ownwing.photos

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import app.cash.paparazzi.Paparazzi
import app.ownwing.photos.ui.AlbumBody
import app.ownwing.photos.ui.BackupPage
import app.ownwing.photos.ui.DeskContent
import app.ownwing.photos.ui.EditTool
import app.ownwing.photos.ui.EditorScreen
import app.ownwing.photos.ui.AlbumsContent
import app.ownwing.photos.ui.LibraryContent
import app.ownwing.photos.ui.MemoriesContent
import app.ownwing.photos.ui.PhotosRootScreen
import app.ownwing.photos.ui.PhotosScreen
import app.ownwing.photos.ui.PhotosTab
import app.ownwing.photos.ui.Selection
import app.ownwing.photos.ui.SelectionToolbar
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import app.ownwing.photos.ui.InfoContent
import app.ownwing.photos.ui.MapController
import app.ownwing.photos.ui.MoreContent
import app.ownwing.photos.ui.PhotoMoreContent
import app.ownwing.photos.ui.PhotoSheets
import app.ownwing.photos.ui.PlaceSheetContent
import app.ownwing.photos.ui.PlacesOverlay
import app.ownwing.photos.ui.SheetColumn
import app.ownwing.photos.ui.SheetRow
import app.ownwing.photos.ui.Viewer
import app.ownwing.photos.ui.ViewerRequest
import app.ownwing.photos.ui.countText
import com.android.resources.LayoutDirection as ResDirection
import org.junit.Rule
import org.junit.Test

/** The scenes: one composable each, taken by the test classes below in each appearance. */
object PhotosScenes {
    @Composable
    fun Library(picked: Boolean = false) {
        val model = PhotosShots.model()
        val items = remember2 { PhotosShots.items() }
        val memories = remember2 { PhotosShots.decode<MemoryFeed>("memories_feed.json") }
        val selection = remember2 { Selection().also { if (picked) it.ids.addAll(listOf(2L, 3L, 6L)) } }
        PhotosShots.Shell(PhotosTab.LIBRARY) {
            PhotosRootScreen("Library", subtitle = countText(items.size), selection = selection, toolbar = { SelectionToolbar(model, selection) }) {
                LibraryContent(model, items, selection, PhotosShots.dayLabels(), memories, LibrarySpace.PERSONAL, false, {}, { _, _, _ -> }, {})
            }
        }
    }

    @Composable
    fun Memories() {
        val model = PhotosShots.model()
        val feed = remember2 { PhotosShots.decode<MemoryFeed>("memories_feed.json") }
        PhotosShots.Shell(PhotosTab.MEMORIES) { PhotosRootScreen("Memories") { MemoriesContent(model, feed, {}) } }
    }

    @Composable
    fun Albums() {
        val model = PhotosShots.model()
        val albums = remember2 { PhotosShots.decode<List<Album>>("albums.json") + listOf(Album(7, "Birthday", count = 120, cover = "00ab12cd34ef5679"), Album(8, "Trip to Gaspé", count = 311, cover = "00ab12cd34ef567a")) }
        PhotosScreen("Albums", {}) { AlbumsContent(model, albums, emptyList(), {}) }
    }

    @Composable
    fun EmptyAlbum() {
        val model = PhotosShots.model()
        PhotosScreen("Empty album", {}) { AlbumBody(model, emptyList(), Selection(), { _, _, _ -> }) }
    }

    @Composable
    fun Desk() {
        val model = PhotosShots.model()
        val status = remember2 { PhotosShots.decode<SorterStatus>("sorter.json") }
        val review = remember2 { PhotosShots.items(12) }
        PhotosScreen("Desk", {}) { DeskContent(model, status, null, review, Selection(), 3, {}, {}) }
    }

    @Composable
    fun Backup() {
        val model = PhotosShots.model()
        val devices = remember2 { listOf(BackupDevice(1, "Pixel 9", "Pixel 9", backed_up = 1204), BackupDevice(2, "Old tablet", "Old tablet", paused = true, backed_up = 88)) }
        PhotosScreen("Backup", {}) {
            BackupPage(
                model, BackupSettings(enabled = true), "Backing up…", "1,204 backed up · 12/4/26, 9:41 AM", true, 0.42f, "IMG_2041.jpg", "3 photos will be tried again",
                true, 2, devices, {}, {}, {}, {}, {}, {}, {},
            )
        }
    }

    /** A backup under way: Bill, the number that is home and the pieces that are in, above the settings. */
    @Composable
    fun BackupHome() {
        val model = PhotosShots.model()
        PhotosScreen("Backup", {}) {
            BackupPage(
                model, BackupSettings(enabled = true), "Backing up…", "", true, 0.4f, "IMG_2041.jpg", null,
                true, 0, emptyList(), {}, {}, {}, {}, {}, {}, {}, home = 48 to 120,
            )
        }
    }

    /** Backup is off: the red card with its fix, above the settings. */
    @Composable
    fun BackupOff() {
        val model = PhotosShots.model()
        val settings = BackupSettings()
        PhotosScreen("Backup", {}) {
            BackupPage(
                model, settings, "Backup is off", "", false, null, null, null,
                true, 0, emptyList(), {}, {}, {}, {}, {}, {}, {},
                alert = BackupAlert.of(settings, BackupGate.Off, null, null, 0), onFix = {},
            )
        }
    }

    @Composable
    fun Editor() {
        val model = PhotosShots.model()
        EditorScreen(model, 1, {}, previewBase = PhotosShots.placeholder("editor"), previewEdit = EditTool.EXPOSURE.with(PhotoEdit(), 0.35))
    }

    @Composable
    fun ViewerScene() {
        val model = PhotosShots.model()
        val items = remember2 { PhotosShots.items() }
        Viewer(model, ViewerRequest(items, 2), {}, {})
    }

    /** A bottom sheet drawn in place (a sheet's own window isn't part of a snapshot): the scrim, the surface, the handle, the content. */
    @Composable
    private fun SheetFrame(behind: @Composable () -> Unit, content: @Composable () -> Unit) {
        androidx.compose.foundation.layout.Box(androidx.compose.ui.Modifier.fillMaxSize()) {
            behind()
            androidx.compose.foundation.layout.Box(androidx.compose.ui.Modifier.fillMaxSize().background(androidx.compose.ui.graphics.Color.Black.copy(alpha = 0.32f)))
            androidx.compose.foundation.layout.Column(
                androidx.compose.ui.Modifier.align(androidx.compose.ui.Alignment.BottomCenter).fillMaxWidth().clip(androidx.compose.material3.MaterialTheme.shapes.extraLarge.copy(bottomStart = androidx.compose.foundation.shape.CornerSize(0.dp), bottomEnd = androidx.compose.foundation.shape.CornerSize(0.dp)))
                    .background(androidx.compose.material3.MaterialTheme.colorScheme.surfaceContainerLow),
                horizontalAlignment = androidx.compose.ui.Alignment.CenterHorizontally,
            ) {
                BottomSheetDefaults.DragHandle()
                content()
            }
        }
    }

    @Composable
    fun MoreSheet() {
        val model = PhotosShots.model()
        val items = remember2 { PhotosShots.items(3) }
        SheetFrame({ ViewerScene() }) { SheetColumn("More") { PhotoMoreContent(model, items, remember2 { PhotoSheets() }, {}, extra = {
            SheetRow(app.ownwing.ui.symbols.Sym.PhotoAlbum, "Add to album") {}
            SheetRow(app.ownwing.ui.symbols.Sym.RotateRight, "Rotate right") {}
        }) } }
    }

    @Composable
    fun InfoSheet() {
        val a = remember2 { PhotosShots.decode<Asset>("asset.json") }
        SheetFrame({ ViewerScene() }) { androidx.compose.foundation.layout.Column(androidx.compose.ui.Modifier.padding(horizontal = 16.dp).padding(bottom = 24.dp)) { InfoContent(a, "", {}, {}) } }
    }

    @Composable
    fun PlacesScene() {
        val model = PhotosShots.model()
        val items = remember2 { PhotosShots.items(18) }
        val c = androidx.compose.material3.MaterialTheme.colorScheme
        PhotosScreen("Places", {}) {
            SheetFrame({
                androidx.compose.foundation.layout.Box(androidx.compose.ui.Modifier.fillMaxSize().background(c.surfaceContainerHighest)) {
                    PlacesOverlay(1204, MapController())
                }
            }) { PlaceSheetContent(model, items, 18, {}, { _, _ -> }) }
        }
    }

    @Composable
    fun More() {
        PhotosShots.Shell(PhotosTab.MORE) { PhotosRootScreen("More") { MoreContent {} } }
    }
}

@Composable
private fun <T> remember2(calc: () -> T): T = androidx.compose.runtime.remember(calculation = calc)

@Composable
private fun Rtl(content: @Composable () -> Unit) = CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl, content = content)

class PhotosLightShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = PhotosShots.phone, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun library() = paparazzi.snapshot("library_light") { PhotosShots.Frame("light") { PhotosScenes.Library() } }
    @Test fun memories() = paparazzi.snapshot("memories_light") { PhotosShots.Frame("light") { PhotosScenes.Memories() } }
    @Test fun albums() = paparazzi.snapshot("albums_light") { PhotosShots.Frame("light") { PhotosScenes.Albums() } }
    @Test fun selection() = paparazzi.snapshot("selection_light") { PhotosShots.Frame("light") { PhotosScenes.Library(picked = true) } }
    @Test fun emptyAlbum() = paparazzi.snapshot("empty_album_light") { PhotosShots.Frame("light") { PhotosScenes.EmptyAlbum() } }
    @Test fun viewer() = paparazzi.snapshot("viewer_light") { PhotosShots.Frame("light") { PhotosScenes.ViewerScene() } }
    @Test fun desk() = paparazzi.snapshot("desk_light") { PhotosShots.Frame("light") { PhotosScenes.Desk() } }
    @Test fun backup() = paparazzi.snapshot("backup_light") { PhotosShots.Frame("light") { PhotosScenes.Backup() } }
    @Test fun backupHome() = paparazzi.snapshot("backup_home_light") { PhotosShots.Frame("light") { PhotosScenes.BackupHome() } }
    @Test fun backupOff() = paparazzi.snapshot("backup_off_light") { PhotosShots.Frame("light") { PhotosScenes.BackupOff() } }
    @Test fun editor() = paparazzi.snapshot("editor_light") { PhotosShots.Frame("light") { PhotosScenes.Editor() } }
    @Test fun moreSheet() = paparazzi.snapshot("more_sheet_light") { PhotosShots.Frame("light") { PhotosScenes.MoreSheet() } }
    @Test fun infoSheet() = paparazzi.snapshot("info_sheet_light") { PhotosShots.Frame("light") { PhotosScenes.InfoSheet() } }
    @Test fun places() = paparazzi.snapshot("places_light") { PhotosShots.Frame("light") { PhotosScenes.PlacesScene() } }
    @Test fun moreTab() = paparazzi.snapshot("more_tab_light") { PhotosShots.Frame("light") { PhotosScenes.More() } }
}

class PhotosDarkShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = PhotosShots.phone, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)
    @Test fun library() = paparazzi.snapshot("library_dark") { PhotosShots.Frame("dark") { PhotosScenes.Library() } }
    @Test fun memories() = paparazzi.snapshot("memories_dark") { PhotosShots.Frame("dark") { PhotosScenes.Memories() } }
    @Test fun albums() = paparazzi.snapshot("albums_dark") { PhotosShots.Frame("dark") { PhotosScenes.Albums() } }
    @Test fun selection() = paparazzi.snapshot("selection_dark") { PhotosShots.Frame("dark") { PhotosScenes.Library(picked = true) } }
    @Test fun emptyAlbum() = paparazzi.snapshot("empty_album_dark") { PhotosShots.Frame("dark") { PhotosScenes.EmptyAlbum() } }
    @Test fun viewer() = paparazzi.snapshot("viewer_dark") { PhotosShots.Frame("dark") { PhotosScenes.ViewerScene() } }
    @Test fun desk() = paparazzi.snapshot("desk_dark") { PhotosShots.Frame("dark") { PhotosScenes.Desk() } }
    @Test fun backup() = paparazzi.snapshot("backup_dark") { PhotosShots.Frame("dark") { PhotosScenes.Backup() } }
    @Test fun backupHome() = paparazzi.snapshot("backup_home_dark") { PhotosShots.Frame("dark") { PhotosScenes.BackupHome() } }
    @Test fun backupOff() = paparazzi.snapshot("backup_off_dark") { PhotosShots.Frame("dark") { PhotosScenes.BackupOff() } }
    @Test fun editor() = paparazzi.snapshot("editor_dark") { PhotosShots.Frame("dark") { PhotosScenes.Editor() } }
    @Test fun moreSheet() = paparazzi.snapshot("more_sheet_dark") { PhotosShots.Frame("dark") { PhotosScenes.MoreSheet() } }
    @Test fun infoSheet() = paparazzi.snapshot("info_sheet_dark") { PhotosShots.Frame("dark") { PhotosScenes.InfoSheet() } }
    @Test fun places() = paparazzi.snapshot("places_dark") { PhotosShots.Frame("dark") { PhotosScenes.PlacesScene() } }
    @Test fun moreTab() = paparazzi.snapshot("more_tab_dark") { PhotosShots.Frame("dark") { PhotosScenes.More() } }
}

class PhotosLargeFontShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = PhotosShots.phone.copy(fontScale = 2f), theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun library() = paparazzi.snapshot("library_font200") { PhotosShots.Frame("light") { PhotosScenes.Library() } }
    @Test fun albums() = paparazzi.snapshot("albums_font200") { PhotosShots.Frame("light") { PhotosScenes.Albums() } }
    @Test fun selection() = paparazzi.snapshot("selection_font200") { PhotosShots.Frame("light") { PhotosScenes.Library(picked = true) } }
    @Test fun desk() = paparazzi.snapshot("desk_font200") { PhotosShots.Frame("light") { PhotosScenes.Desk() } }
    @Test fun backup() = paparazzi.snapshot("backup_font200") { PhotosShots.Frame("light") { PhotosScenes.Backup() } }
}

class PhotosArabicShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = PhotosShots.phone.copy(locale = "ar", layoutDirection = ResDirection.RTL), theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun library() = paparazzi.snapshot("library_arabic_rtl") { Rtl { PhotosShots.Frame("light") { PhotosScenes.Library() } } }
    @Test fun albums() = paparazzi.snapshot("albums_arabic_rtl") { Rtl { PhotosShots.Frame("light") { PhotosScenes.Albums() } } }
    @Test fun backup() = paparazzi.snapshot("backup_arabic_rtl") { Rtl { PhotosShots.Frame("light") { PhotosScenes.Backup() } } }
    @Test fun selection() = paparazzi.snapshot("selection_arabic_rtl") { Rtl { PhotosShots.Frame("light") { PhotosScenes.Library(picked = true) } } }
}

class PhotosWideShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = PhotosShots.wide, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun library() = paparazzi.snapshot("library_wide") { PhotosShots.Frame("light") { PhotosScenes.Library() } }
    @Test fun albums() = paparazzi.snapshot("albums_wide") { PhotosShots.Frame("light") { PhotosScenes.Albums() } }
    @Test fun desk() = paparazzi.snapshot("desk_wide") { PhotosShots.Frame("light") { PhotosScenes.Desk() } }
}
