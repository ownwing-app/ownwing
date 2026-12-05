package app.ownwing

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import app.ownwing.core.OwnWingJson
import app.ownwing.files.FilesKind
import app.ownwing.files.FilesListing
import app.ownwing.files.FilesMe
import app.ownwing.files.FilesNode
import app.ownwing.files.FilesPeople
import app.ownwing.files.FilesRules
import app.ownwing.files.FilesSharing
import app.ownwing.files.FilesSpace
import app.ownwing.files.ui.DetailsHeader
import app.ownwing.files.ui.FilesHost
import app.ownwing.files.ui.FilesNav
import app.ownwing.files.ui.FilesSheet
import app.ownwing.files.ui.FolderContent
import app.ownwing.files.ui.Loaded
import app.ownwing.files.ui.PlaceLabel
import app.ownwing.files.ui.SaveSheetContent
import app.ownwing.files.ui.SortSheetContent
import app.ownwing.files.ui.NodeCollection
import app.ownwing.files.ui.Section
import app.ownwing.files.ui.ShareBody
import app.ownwing.files.ui.TagsGroup
import app.ownwing.files.ui.TopBar
import app.ownwing.files.ui.VaultLocked
import app.ownwing.files.ui.ViewerChrome
import app.ownwing.ui.Avatar
import app.ownwing.ui.FabAction
import app.ownwing.ui.OwnWingNavigationBar
import app.ownwing.ui.OwnWingTheme
import app.ownwing.ui.symbols.Sym
import com.android.resources.LayoutDirection
import kotlinx.coroutines.Job
import org.junit.Rule
import org.junit.Test
import java.io.File

/** A host with nothing behind it: the lists draw from the fixtures and every action does nothing. */
private class PreviewHost(override val viewGrid: Boolean = false) : FilesHost {
    override fun chooseView(grid: Boolean) {}
    override val sortKey = FilesRules.SortKey.NAME
    override val sortReversed = false
    override fun sortBy(key: FilesRules.SortKey) {}
    override var sheet: FilesSheet? = null
    override var changed = 0
    override suspend fun thumbnail(n: FilesNode, size: String, space: FilesSpace) = ByteArray(0)
    override var createDoc: (List<FilesNode>, FilesSpace) -> Unit = { _, _ -> }
    override fun trash(nodes: List<FilesNode>, space: FilesSpace): Job = Job()
    override fun restore(nodes: List<FilesNode>): Job = Job()
    override fun star(nodes: List<FilesNode>, on: Boolean): Job = Job()
    override fun shareFile(n: FilesNode, space: FilesSpace): Job = Job()
}

/** Files' screens as still pictures (`app/src/test/snapshots/images/app.ownwing_FilesShots*`): fixtures of packages/contracts/files/ plus a few files of each kind. */
object FilesShots {
    val phone: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenHeight = 2300)
    /** 840 dp wide: the rail, the list and the viewer side by side. */
    val wide: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenWidth = 1500, screenHeight = 2310, orientation = com.android.resources.ScreenOrientation.LANDSCAPE)

    init { app.ownwing.core.I18n.formatter = { pattern, vars -> com.ibm.icu.text.MessageFormat(pattern, java.util.Locale.ENGLISH).format(vars) } }

    private fun fixture(path: String): String = File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", path).readText()
    private inline fun <reified T> load(path: String): T = OwnWingJson.decodeFromString(fixture(path))

    private fun file(id: Int, name: String, kind: FilesKind, size: Long, starred: Boolean = false, tags: List<String> = emptyList()) =
        FilesNode(id = id, parent = 1, name = name, kind = kind, size = size, mtime = 1796287159367, added = 1796287159367, starred = starred, tags = tags, mime = when (kind) { FilesKind.PDF -> "application/pdf"; FilesKind.IMAGE -> "image/jpeg"; else -> "" })

    private val children: FilesListing = load<FilesListing>("files/children.json").let { l ->
        l.copy(items = l.items.filter { it.folder }.take(4) + listOf(
            file(40, "Lease agreement.pdf", FilesKind.PDF, 482_000, starred = true, tags = listOf("home", "legal")),
            file(41, "Budget 2026.xlsx", FilesKind.SHEET, 96_000),
            file(42, "Trip itinerary.docx", FilesKind.DOC, 38_000),
            file(43, "IMG_2041.jpg", FilesKind.IMAGE, 3_400_000),
            file(44, "Holiday clip.mp4", FilesKind.VIDEO, 84_000_000),
            file(45, "Voice note.m4a", FilesKind.AUDIO, 1_200_000),
            file(46, "backup.zip", FilesKind.ARCHIVE, 220_000_000),
            file(47, "notes.txt", FilesKind.TEXT, 2_000),
        ))
    }
    private val storage: FilesMe.Storage = load<FilesMe>("files/me.json").storage!!.copy(used = 412_000_000_000, trash = 3_000_000_000, quota = 1_000_000_000_000)
    private val nav = FilesNav({}, {}, {}, { _, _, _, _ -> }, {}, {})
    private val fab = listOf(
        FabAction("Upload files", Sym.Folder) {}, FabAction("Upload a folder", Sym.Folder) {},
        FabAction("New folder", Sym.Folder) {}, FabAction("Scan documents", Sym.Folder) {},
    )

    @Composable private fun Avatar32() = Avatar("Alice Martin", "a", 32.dp)

    @Composable
    private fun Page(content: @Composable () -> Unit) = Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) { content() }

    @Composable
    private fun Places(arabic: Boolean) {
        OwnWingNavigationBar {
            NavigationBarItem(true, {}, { Icon(Sym.Folder, null) }, label = { PlaceLabel(if (arabic) "مساحتي" else "My Drive") })
            NavigationBarItem(false, {}, { Icon(Sym.Group, null) }, label = { PlaceLabel(if (arabic) "المشاركة" else "Shared") })
            NavigationBarItem(false, {}, { Icon(Sym.History, null) }, label = { PlaceLabel(if (arabic) "الأخيرة" else "Recent") })
            NavigationBarItem(false, {}, { Icon(Sym.Star, null) }, label = { PlaceLabel(if (arabic) "المميزة" else "Starred") })
        }
    }

    @Composable
    fun Drive(grid: Boolean = false, selected: Set<Int> = emptySet(), menu: Boolean = false, arabic: Boolean = false) = Page {
        Column {
            Box(Modifier.weight(1f)) {
                FolderContent(
                    PreviewHost(grid), nav, "drive", FilesSpace.Own, if (arabic) "مساحتي" else "My Drive", rootBar = true, root = true,
                    listing = children, state = null, canEdit = true, storage = storage, open = { _, _ -> }, fabActions = fab,
                    initialSelected = selected, initialMenu = menu, account = { Avatar32() },
                )
            }
            Places(arabic)
        }
    }

    @Composable
    fun Empty() = Page {
        Column {
            Box(Modifier.weight(1f)) {
                FolderContent(
                    PreviewHost(), nav, "empty", FilesSpace.Own, "Trip to the coast", rootBar = false, root = false,
                    listing = children.copy(items = emptyList(), folder = children.folder.copy(name = "Trip to the coast", id = 9)), state = null, canEdit = true, storage = null,
                    open = { _, _ -> }, fabActions = fab,
                )
            }
            Places(false)
        }
    }

    /** The sort sheet's content, as it opens from the header's "Name ↑". */
    @Composable
    fun SortSheet() = Page { Column(Modifier.padding(top = 24.dp)) { SortSheetContent(PreviewHost(), {}) } }

    /** "Save to OwnWing" in the share sheet. */
    @Composable
    fun SaveSheet() = Page {
        Column(Modifier.padding(top = 24.dp)) { SaveSheetContent(listOf("IMG_2041.jpg", "Lease agreement.pdf", "Voice note.m4a"), "My Drive", connected = true, error = null, onChange = {}, onSave = {}, onCancel = {}) }
    }

    @Composable
    fun Viewer() {
        Box(Modifier.fillMaxSize().background(Color.Black)) {
            Box(Modifier.fillMaxSize().background(Brush.linearGradient(listOf(Color(0xFF3B6EA8), Color(0xFFE9A15B), Color(0xFF2B2140)))))
            ViewerChrome("IMG_2041.jpg", "3 / 12", starred = true, canStar = true, editing = false, onBack = {}, onStar = {}, onDetails = {}, onSend = {}, onDownload = {}) {}
        }
    }

    @Composable
    fun Details() = Page {
        val node = children.items.first { it.name.endsWith(".pdf") }
        Column(Modifier.padding(horizontal = 16.dp, vertical = 24.dp)) {
            DetailsHeader(PreviewHost(), node, FilesSpace.Own, "My Drive › Documents", null)
            TagsGroup(node.tags, "", {}, {}, {})
            Section("Sharing") { FilledTonalButton({}, Modifier.fillMaxWidth()) { Icon(Sym.PersonAdd, null); Text("  Share with people…") } }
        }
    }

    @Composable
    fun Share() = Page {
        val node = children.items.first { it.name.endsWith(".pdf") }.copy(id = 2)
        ShareBody(node, load<FilesSharing>("files/sharing.json").let { it.copy(grants = it.grants + it.grants.first().copy(id = "x", grantee = it.grants.first().grantee.copy(sub = "u_other", name = "omar"))) }, load<FilesPeople>("files/people.json").copy(people = listOf(app.ownwing.files.FilesPerson("u_x", "lina", "Lina Haddad", true), app.ownwing.files.FilesPerson("u_y", "omar2", "Omar Khaled", true))), null, { _, _ -> }, {}, { _, _ -> }, {}, {})
    }

    @Composable
    fun Vault() = Page { Column { TopBar("Vault", {}); VaultLocked(true, false, emptyList(), {}, {}, Modifier.weight(1f)) } }

    @Composable
    fun WidePane() = Page {
        Row(Modifier.fillMaxSize()) {
            NavigationRail(containerColor = MaterialTheme.colorScheme.surface) {
                Box(Modifier.weight(1f))
                NavigationRailItem(true, {}, { Icon(Sym.Folder, null) }, label = { Text("My Drive") })
                NavigationRailItem(false, {}, { Icon(Sym.Group, null) }, label = { Text("Shared") })
                NavigationRailItem(false, {}, { Icon(Sym.History, null) }, label = { Text("Recent") })
                NavigationRailItem(false, {}, { Icon(Sym.Star, null) }, label = { Text("Starred") })
                Box(Modifier.weight(1f))
            }
            Box(Modifier.width(412.dp).fillMaxSize()) {
                FolderContent(PreviewHost(), nav, "wide", FilesSpace.Own, "My Drive", rootBar = true, root = true, listing = children, state = null, canEdit = true, storage = storage, open = { _, _ -> }, fabActions = fab, account = { Avatar32() })
            }
            Box(Modifier.weight(1f).fillMaxSize().padding(end = 16.dp, top = 8.dp, bottom = 8.dp).clip(MaterialTheme.shapes.extraLarge).background(Color.Black)) { Viewer() }
        }
    }
}

@Composable
private fun Rtl(content: @Composable () -> Unit) =
    androidx.compose.runtime.CompositionLocalProvider(androidx.compose.ui.platform.LocalLayoutDirection provides androidx.compose.ui.unit.LayoutDirection.Rtl, content = content)

class FilesLightShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = FilesShots.phone, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun drive() = paparazzi.snapshot("drive_light") { OwnWingTheme("light", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Drive() } }
    @Test fun grid() = paparazzi.snapshot("grid_light") { OwnWingTheme("light", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Drive(grid = true) } }
    @Test fun selection() = paparazzi.snapshot("selection_light") { OwnWingTheme("light", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Drive(selected = setOf(40, 41)) } }
    @Test fun fabMenu() = paparazzi.snapshot("fab_menu_light") { OwnWingTheme("light", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Drive(menu = true) } }
    @Test fun empty() = paparazzi.snapshot("empty_light") { OwnWingTheme("light", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Empty() } }
    @Test fun sortSheet() = paparazzi.snapshot("sort_sheet_light") { OwnWingTheme("light", module = app.ownwing.core.ModuleID.FILES) { FilesShots.SortSheet() } }
    @Test fun saveSheet() = paparazzi.snapshot("save_sheet_light") { OwnWingTheme("light", module = app.ownwing.core.ModuleID.FILES) { FilesShots.SaveSheet() } }
    @Test fun viewer() = paparazzi.snapshot("viewer_light") { OwnWingTheme("light", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Viewer() } }
    @Test fun details() = paparazzi.snapshot("details_light") { OwnWingTheme("light", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Details() } }
    @Test fun share() = paparazzi.snapshot("share_light") { OwnWingTheme("light", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Share() } }
    @Test fun vault() = paparazzi.snapshot("vault_light") { OwnWingTheme("light", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Vault() } }
}

class FilesDarkShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = FilesShots.phone, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)
    @Test fun sortSheet() = paparazzi.snapshot("sort_sheet_dark") { OwnWingTheme("dark", module = app.ownwing.core.ModuleID.FILES) { FilesShots.SortSheet() } }
    @Test fun drive() = paparazzi.snapshot("drive_dark") { OwnWingTheme("dark", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Drive() } }
    @Test fun grid() = paparazzi.snapshot("grid_dark") { OwnWingTheme("dark", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Drive(grid = true) } }
    @Test fun selection() = paparazzi.snapshot("selection_dark") { OwnWingTheme("dark", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Drive(selected = setOf(40, 41)) } }
    @Test fun details() = paparazzi.snapshot("details_dark") { OwnWingTheme("dark", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Details() } }
    @Test fun vault() = paparazzi.snapshot("vault_dark") { OwnWingTheme("dark", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Vault() } }
}

class FilesLargeFontShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = FilesShots.phone.copy(fontScale = 2f), theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun drive() = paparazzi.snapshot("drive_font200") { OwnWingTheme("light", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Drive() } }
    @Test fun grid() = paparazzi.snapshot("grid_font200") { OwnWingTheme("light", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Drive(grid = true) } }
}

class FilesArabicShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = FilesShots.phone.copy(locale = "ar", layoutDirection = LayoutDirection.RTL), theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun drive() = paparazzi.snapshot("drive_arabic_rtl") { Rtl { OwnWingTheme("light", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Drive(arabic = true) } } }
    @Test fun grid() = paparazzi.snapshot("grid_arabic_rtl") { Rtl { OwnWingTheme("light", module = app.ownwing.core.ModuleID.FILES) { FilesShots.Drive(grid = true, arabic = true) } } }
}

class FilesWideShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = FilesShots.wide, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun pane() = paparazzi.snapshot("wide_840") { OwnWingTheme("light", module = app.ownwing.core.ModuleID.FILES) { FilesShots.WidePane() } }
}
