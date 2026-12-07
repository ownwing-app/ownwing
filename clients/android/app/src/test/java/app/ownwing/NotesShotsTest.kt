package app.ownwing

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import app.ownwing.core.ModuleID
import app.ownwing.core.OwnWingJson
import app.ownwing.notes.NotesBlock
import app.ownwing.notes.NotesFolder
import app.ownwing.notes.NotesFolders
import app.ownwing.notes.NotesList
import app.ownwing.notes.NotesNote
import app.ownwing.notes.NotesOwner
import app.ownwing.notes.NotesPeer
import app.ownwing.notes.NotesSearch
import app.ownwing.notes.NotesSummary
import app.ownwing.notes.NotesTag
import app.ownwing.notes.NotesVersions
import app.ownwing.notes.NotesView
import app.ownwing.notes.ui.BlockCursor
import app.ownwing.notes.ui.BrowseActions
import app.ownwing.notes.ui.BrowseUi
import app.ownwing.notes.ui.EditorChrome
import app.ownwing.notes.ui.EditorItem
import app.ownwing.notes.ui.EditorUi
import app.ownwing.notes.ui.NoEditorOps
import app.ownwing.notes.ui.NoteEditorContent
import app.ownwing.notes.ui.NoteEditorModel
import app.ownwing.notes.ui.NotesBrowseContent
import app.ownwing.notes.ui.NotesPlace
import app.ownwing.notes.ui.NotesSearchContent
import app.ownwing.notes.ui.NotesShell
import app.ownwing.notes.ui.VersionsContent
import app.ownwing.ui.Avatar
import app.ownwing.ui.OwnWingSnackbarHost
import app.ownwing.ui.OwnWingTheme
import app.ownwing.ui.rememberOwnWingSnackbar
import com.android.resources.LayoutDirection
import org.junit.Rule
import org.junit.Test
import java.io.File

/**
 * Notes as still pictures (`app/src/test/snapshots/images/`): the home grid and list, a folder, the editor with its
 * floating toolbar, a checklist, a locked note, version history, an empty place and search; light, dark, a 200 %
 * font, Arabic right to left and an 840 dp window with the list beside the editor. Fixtures: packages/contracts/notes/.
 */
object NotesShots {
    val phone: DeviceConfig = DeviceConfig.PIXEL_5
    /** 840 dp wide (Pixel 5's 440 dpi: 2.75 px per dp) */
    val wide: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenWidth = 2310, screenHeight = 1650, orientation = com.android.resources.ScreenOrientation.LANDSCAPE)

    private fun fixture(path: String): String = File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", "notes/$path").readText()
    private inline fun <reified T> decode(path: String): T = OwnWingJson.decodeFromString(fixture(path))

    val folders: List<NotesFolder> = decode<NotesFolders>("folders.json").folders
    private val fixtureNotes: List<NotesSummary> = decode<NotesList>("notes.json").notes.filter { it.trashedAt == null }
    val versions = decode<NotesVersions>("versions.json").versions
    val note: NotesNote = decode("note.json")
    val tags = listOf(NotesTag("baking", 2), NotesTag("dessert", 1), NotesTag("dinner", 1), NotesTag("lisbon", 1))

    private const val T = 1764640000000L
    private fun more(id: String, title: String, snippet: String, tags: List<String> = emptyList(), pinned: Boolean = false, thumb: String? = null, folder: String? = null) =
        NotesSummary(id = id, folder = folder, title = title, snippet = snippet, tags = tags, pinned = pinned, thumb = thumb, createdAt = T, updatedAt = T - id.hashCode().mod(900) * 1_000_000L, words = snippet.split(' ').size)

    /** The fixture's notes and a few more, so the grid has a rhythm. */
    val notes: List<NotesSummary> = fixtureNotes + listOf(
        more("n_1", "Weekend plan", "Saturday: farmers market at nine, then the long walk by the river if the weather holds. Sunday: dinner at Mira's, bring the wine and the lemon tart.", listOf("weekend")),
        more("n_2", "Reading list", "The Overstory, Braiding Sweetgrass, a book on bread.", listOf("books")),
        more("n_3", "Ideas for the shed", "Shelves along the north wall, a pegboard for the tools, paint the door.", listOf("home", "diy", "weekend", "garden")),
        more("n_4", "Birthday gifts", "Mira: the ceramic set. Dad: a good pair of gloves.", pinned = true),
    )

    private fun items(blocks: List<NotesBlock>) = blocks.mapIndexed { i, b -> EditorItem(i + 1L, b) }

    private val account: @Composable () -> Unit = { Box(Modifier.padding(end = 12.dp)) { Avatar("Alice Martin", "u_abcdefgh23", 32.dp) } }

    @Composable
    fun Home(gallery: Boolean = true, place: NotesPlace = NotesPlace.View(NotesView.ALL), list: List<NotesSummary> = notes, wide: Boolean = false, open: String? = null, empty: Boolean = false, arabic: Boolean = false) {
        val shown = when {
            empty -> emptyList()
            place is NotesPlace.Folder -> list.filter { it.folder == place.id }
            place == NotesPlace.View(NotesView.PINNED) -> list.filter { it.pinned }
            else -> list
        }
        val snackbar = rememberOwnWingSnackbar()
        NotesBrowseContent(
            BrowseUi(title = if (arabic) "الملاحظات" else "Notes", place = place, notes = shown, gallery = gallery, home = true, folders = folders, tags = tags, showFab = !wide, open = open, pending = if (place == NotesPlace.View(NotesView.ALL) && !gallery) 2 else 0),
            BrowseActions(account = account),
            snackbarHost = { OwnWingSnackbarHost(snackbar) },
        )
    }

    @Composable
    fun Editor(blocks: List<NotesBlock> = note.blocks, focus: Long? = 3, peers: Boolean = true, summary: NotesSummary = note.summary, wideFrame: Boolean = false) {
        val its = items(blocks)
        val ui = EditorUi(
            NoteEditorModel.Phase.READY, summary = summary, items = its, focused = focus,
            cursors = if (peers) listOf(BlockCursor(2L, 4, 12, "Sam Rivera", "#0090FF")) else emptyList(),
            peers = if (peers) listOf(NotesPeer("u_zyxwvuts76", "Sam Rivera", "#0090FF"), NotesPeer("u_mnopqrst45", "Kim Rivera", "#30A46C")) else emptyList(),
        )
        NoteEditorContent(ui, NoEditorOps, EditorChrome())
    }

    val checklist = listOf(
        NotesBlock.heading("Packing for Lisbon"),
        NotesBlock.paragraph("Flight on Friday morning, back on Tuesday."),
        NotesBlock.check("Passport and tickets", checked = true),
        NotesBlock.check("Charger and adapter", checked = true),
        NotesBlock.check("Walking shoes"),
        NotesBlock.check("Light jacket for the evenings"),
        NotesBlock.check("Sunscreen", indent = 1),
        NotesBlock.paragraph(""),
    )

    @Composable
    fun Locked() = NoteEditorContent(EditorUi(NoteEditorModel.Phase.LOCKED, summary = note.summary.copy(locked = true), menu = true), NoEditorOps, EditorChrome())

    @Composable
    fun Versions() = Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surfaceContainerLow) {
        VersionsContent(versions, null, versions[0].id, "Lemon tart\n\nPreheat the oven to 180°C. Lemons, butter, a pinch of salt. Recipe from the book. Don't open the oven.\n\n180°C · 25 min", {}, {}, {})
    }

    @Composable
    fun Search() = NotesSearchContent("tart", {}, listOf(NotesSearch.Item("n_q7s2u5w8y3", "Lemon tart", "Preheat the oven to 180°C."), NotesSearch.Item("n_x2z5b8d1f4", "Places to eat", "Pastéis de nata in Belém"), NotesSearch.Item("n_c5e8g1j4l7", "Door codes")), null, {}, {})

    @Composable
    fun Wide() = NotesShell(
        wide = true, tab = 0, onTab = {}, showBar = true, newNote = {},
        list = { Home(wide = true, open = note.id) },
        detail = { Editor() },
    )

    val arabicNotes = listOf(
        NotesSummary("a1", title = "قائمة التسوق", snippet = "حليب، بيض، ريحان لعشاء يوم الجمعة", tags = listOf("عشاء"), pinned = true, updatedAt = T, words = 8),
        NotesSummary("a2", title = "وصفة التارت", snippet = "سخّن الفرن إلى ١٨٠ درجة مئوية.", tags = listOf("حلويات"), updatedAt = T, words = 5, thumb = "a_x"),
        NotesSummary("a3", title = "أفكار للعطلة", snippet = "زيارة لشبونة في الربيع، ثم رحلة قصيرة إلى الجبل.", updatedAt = T, words = 9),
        NotesSummary("a4", title = "كتب للقراءة", snippet = "ثلاثية القاهرة، موسم الهجرة إلى الشمال.", updatedAt = T, words = 6),
    )
}

@Composable
private fun Rtl(content: @Composable () -> Unit) =
    CompositionLocalProvider(androidx.compose.ui.platform.LocalLayoutDirection provides androidx.compose.ui.unit.LayoutDirection.Rtl, content = content)

@Composable
private fun Notes(mode: String, content: @Composable () -> Unit) = OwnWingTheme(mode, module = ModuleID.NOTES) { Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) { content() } }

class NotesLightShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = NotesShots.phone, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun homeGrid() = paparazzi.snapshot("home_grid_light") { Notes("light") { NotesShots.Home() } }
    @Test fun homeList() = paparazzi.snapshot("home_list_light") { Notes("light") { NotesShots.Home(gallery = false) } }
    @Test fun folder() = paparazzi.snapshot("folder_light") { Notes("light") { NotesShots.Home(place = NotesPlace.Folder("f_k2m9q4w7x1", "Home"), list = NotesShots.notes.map { if (it.folder == "f_p8r3t6v2z5") it.copy(folder = "f_k2m9q4w7x1") else it }) } }
    @Test fun editor() = paparazzi.snapshot("editor_light") { Notes("light") { NotesShots.Editor() } }
    @Test fun checklist() = paparazzi.snapshot("checklist_light") { Notes("light") { NotesShots.Editor(NotesShots.checklist, focus = 5, peers = false, summary = NotesShots.note.summary.copy(title = "Packing for Lisbon", pinned = true)) } }
    @Test fun locked() = paparazzi.snapshot("locked_light") { Notes("light") { NotesShots.Locked() } }
    @Test fun versions() = paparazzi.snapshot("versions_light") { Notes("light") { NotesShots.Versions() } }
    @Test fun empty() = paparazzi.snapshot("empty_light") { Notes("light") { NotesShots.Home(empty = true) } }
    @Test fun search() = paparazzi.snapshot("search_light") { Notes("light") { NotesShots.Search() } }
}

class NotesDarkShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = NotesShots.phone, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)
    @Test fun homeGrid() = paparazzi.snapshot("home_grid_dark") { Notes("dark") { NotesShots.Home() } }
    @Test fun homeList() = paparazzi.snapshot("home_list_dark") { Notes("dark") { NotesShots.Home(gallery = false) } }
    @Test fun editor() = paparazzi.snapshot("editor_dark") { Notes("dark") { NotesShots.Editor() } }
    @Test fun checklist() = paparazzi.snapshot("checklist_dark") { Notes("dark") { NotesShots.Editor(NotesShots.checklist, focus = 5, peers = false) } }
    @Test fun locked() = paparazzi.snapshot("locked_dark") { Notes("dark") { NotesShots.Locked() } }
    @Test fun versions() = paparazzi.snapshot("versions_dark") { Notes("dark") { NotesShots.Versions() } }
    @Test fun empty() = paparazzi.snapshot("empty_dark") { Notes("dark") { NotesShots.Home(empty = true) } }
}

class NotesLargeFontShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = NotesShots.phone.copy(fontScale = 2f), theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun homeGrid() = paparazzi.snapshot("home_grid_font200") { Notes("light") { NotesShots.Home() } }
    @Test fun editor() = paparazzi.snapshot("editor_font200") { Notes("light") { NotesShots.Editor() } }
}

class NotesArabicShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = NotesShots.phone.copy(locale = "ar", layoutDirection = LayoutDirection.RTL), theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun homeGrid() = paparazzi.snapshot("home_grid_arabic_rtl") { Rtl { Notes("light") { NotesShots.Home(list = NotesShots.arabicNotes, arabic = true) } } }
    @Test fun editor() = paparazzi.snapshot("editor_arabic_rtl") {
        Rtl {
            Notes("light") {
                NotesShots.Editor(
                    listOf(NotesBlock.heading("وصفة التارت"), NotesBlock.paragraph("سخّن الفرن إلى ١٨٠ درجة مئوية."), NotesBlock.check("ليمون", true), NotesBlock.check("زبدة"), NotesBlock("bullet", indent = 0, runs = listOf(app.ownwing.notes.NotesRun("الوصفة من الكتاب")))),
                    focus = 4, peers = false,
                )
            }
        }
    }
}

class NotesWideShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = NotesShots.wide, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun listDetail() = paparazzi.snapshot("list_detail_wide") { Notes("light") { NotesShots.Wide() } }
    @Test fun versions() = paparazzi.snapshot("versions_wide") { Notes("light") { NotesShots.Versions() } }
}
