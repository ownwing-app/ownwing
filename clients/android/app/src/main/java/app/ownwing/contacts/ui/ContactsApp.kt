package app.ownwing.contacts.ui

import app.ownwing.app.NotificationsBell
import app.ownwing.ui.LoadingState
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.material3.Scaffold
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalConfiguration
import app.ownwing.core.ModuleID as ConModuleID
import app.ownwing.ui.AccountItem
import app.ownwing.ui.EmptyState
import app.ownwing.ui.FastScrollThumb
import app.ownwing.ui.OwnWingFab
import app.ownwing.ui.OwnWingRefresh
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingSearchBar
import app.ownwing.ui.PimPage
import app.ownwing.ui.RootTopBar
import app.ownwing.ui.extended
import app.ownwing.ui.rememberFabExpanded
import app.ownwing.ui.rememberRootScrollBehavior
import androidx.compose.material3.MaterialTheme
import app.ownwing.ui.ModuleAccountMenu
import android.graphics.BitmapFactory
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.app.AppModel
import app.ownwing.app.Nav
import app.ownwing.app.Screen
import app.ownwing.photos.Person as PhotosPerson
import androidx.compose.ui.input.pointer.pointerInput
import app.ownwing.app.sentence
import app.ownwing.contacts.ConBook
import app.ownwing.contacts.ConContact
import app.ownwing.contacts.ConDraft
import app.ownwing.contacts.ConFilter
import app.ownwing.contacts.ConLayout
import app.ownwing.contacts.ContactsModel
import app.ownwing.core.FoundTarget
import app.ownwing.core.HomeReturn
import app.ownwing.core.ModuleID
import app.ownwing.core.isUnauthorized
import app.ownwing.core.t
import app.ownwing.ui.Avatar
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.ModuleGate
import app.ownwing.ui.ModuleLook
import app.ownwing.ui.PimBar
import app.ownwing.ui.LoadingState
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.launch

internal sealed interface ConPlace {
    data object Main : ConPlace
    data class Detail(val contact: ConContact) : ConPlace
    data class Editor(val draft: ConDraft, val original: ConContact?) : ConPlace
    data object Groups : ConPlace
    data object Duplicates : ConPlace
    data object Books : ConPlace
    data class BookEdit(val book: ConBook?) : ConPlace
    data class Share(val book: ConBook) : ConPlace
    data object ImportExport : ConPlace
    data object Settings : ConPlace
    data class PhotosLink(val contact: ConContact) : ConPlace
}

internal class ConGo(val push: (ConPlace) -> Unit, val pop: () -> Unit, val home: () -> Unit, val exit: () -> Unit)

internal val conAccent get() = ModuleLook.of(ModuleID.CONTACTS).accent
/** the accent as text or a glyph (`AccentText`); `conAccent` is for fills */
internal val conAccentText: androidx.compose.ui.graphics.Color @androidx.compose.runtime.Composable get() = MaterialTheme.colorScheme.primary

/**
 * Contacts on Android, the iPhone's ContactsFeature: the list with search and a fast scroller,
 * cards (view and edit), groups, favourites, duplicates, books with sharing, import and export. The
 * same endpoints the web and the iPhone use (packages/contracts/contacts/README.md).
 */
@Composable
fun ContactsApp(app: AppModel, nav: Nav) {
    val p = MaterialTheme.colorScheme
    ModuleGate(app, ModuleID.CONTACTS, nav) {
        val model = app.contactsModel
        val stack = remember { mutableStateListOf<ConPlace>(ConPlace.Main) }
        // a contact Home opened: going back from their card goes back to Home (the iPhone's `ContactsModel.homeReturn`)
        val homeReturn = remember { HomeReturn() }
        LaunchedEffect(stack.size) { if (homeReturn.moved(stack.size - 1)) nav.pop() }
        /** One screen back; from what Home opened, Home. */
        fun back() { if (stack.size > 1) { if (homeReturn.moved(stack.size - 2)) nav.pop() else stack.removeAt(stack.lastIndex) } }
        BackHandler { if (stack.size > 1) back() else nav.pop() }
        var error by remember { mutableStateOf<String?>(null) }
        LaunchedEffect(app.connected[ModuleID.CONTACTS]) {
            try { model.loadAll(); error = null } catch (e: Exception) { error = e.sentence; if (e.isUnauthorized) app.handleUnauthorized(ModuleID.CONTACTS) }
        }
        LaunchedEffect(app.connected[ModuleID.CONTACTS]) { if (app.connected[ModuleID.CONTACTS] == true) model.loadPhotosAvailable() }
        val go = ConGo({ stack.add(it) }, ::back, { while (stack.size > 1) stack.removeAt(stack.lastIndex) }, nav.pop)
        // a Home hit: their card (the iPhone's `ContactsModel.open(contact:)`, the web's `/contact/<id>`)
        LaunchedEffect(app.pendingFound) {
            val to = app.pendingFound as? FoundTarget.Contact ?: return@LaunchedEffect
            app.pendingFound = null
            try {
                val c = model.api.contact(to.id)
                go.home(); go.push(ConPlace.Detail(c))
                homeReturn.open(1)
            } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { error = e.sentence; if (e.isUnauthorized) app.handleUnauthorized(ModuleID.CONTACTS) }
        }
        Box(Modifier.fillMaxSize().background(p.surface)) {
            val place = stack.last()
            if (place == ConPlace.Main) ContactsHome(model, error, app.person?.let { ConYou(it.name, it.sub) }, go) { who -> app.pendingPhotosPerson = PhotosPerson(id = who.id.toLong(), name = who.name); nav.push(Screen.Module(ModuleID.PHOTOS)) }
            else PimPage {
                when (place) {
                    ConPlace.Main -> {}
                    is ConPlace.Detail -> DetailScreen(model, place.contact.id, go) { who -> app.pendingPhotosPerson = PhotosPerson(id = who.id.toLong(), name = who.name); nav.push(Screen.Module(ModuleID.PHOTOS)) }
                    is ConPlace.PhotosLink -> PhotosLinkScreen(model, place.contact.id, go)
                    is ConPlace.Editor -> EditorScreen(model, place.draft, place.original, go)
                    ConPlace.Groups -> GroupsScreen(model, go)
                    ConPlace.Duplicates -> DuplicatesScreen(model, go)
                    ConPlace.Books -> BooksScreen(model, go)
                    is ConPlace.BookEdit -> BookEditScreen(model, place.book, go)
                    is ConPlace.Share -> ShareScreen(app, model, place.book, go)
                    ConPlace.ImportExport -> ImportExportScreen(model, go)
                    ConPlace.Settings -> ContactsSettingsScreen(model, go)
                }
            }
        }
    }
}

/** A contact's picture, or their initials on a colour. */
@Composable
internal fun ContactAvatar(model: ContactsModel, c: ConContact, size: Dp = 40.dp) {
    var bytes by remember(c.id, c.photoTag) { mutableStateOf<ByteArray?>(null) }
    LaunchedEffect(c.id, c.photoTag) { bytes = model.photo(c) }
    val bmp = remember(bytes) { bytes?.let { runCatching { BitmapFactory.decodeByteArray(it, 0, it.size) }.getOrNull() } }
    if (bmp != null) Image(bmp.asImageBitmap(), null, Modifier.size(size).clip(CircleShape), contentScale = ContentScale.Crop)
    else Avatar(c.shownName, c.id, size)
}

/** Contacts' home: the list; from 600 dp the list and the picked contact's card side by side. */
@Composable
internal fun ContactsHome(model: ContactsModel, error: String?, you: ConYou?, go: ConGo, initial: String? = null, thumbPreview: Boolean = false, openPhotos: (app.ownwing.contacts.ConPhotosPerson) -> Unit) {
    if (LocalConfiguration.current.screenWidthDp < 600) { ListScreen(model, error, you, go, thumbPreview = thumbPreview); return }
    var selected by remember { mutableStateOf(initial) }
    val paneGo = remember(go) { ConGo(go.push, { selected = null }, go.home, go.exit) }
    Row(Modifier.fillMaxSize()) {
        Box(Modifier.width(380.dp).fillMaxHeight()) { ListScreen(model, error, you, go, onOpen = { selected = it.id }) }
        Box(Modifier.weight(1f).fillMaxHeight().padding(top = 8.dp, end = 16.dp, bottom = 16.dp).clip(MaterialTheme.shapes.extraLarge).background(MaterialTheme.colorScheme.surfaceContainerLow)) {
            val id = selected
            if (id == null) EmptyState(Sym.Person, t("android.contacts.select", "Select a contact"), modifier = Modifier.fillMaxSize())
            else PimPage(Modifier.background(Color.Transparent)) { DetailScreen(model, id, paneGo, openPhotos) }
        }
    }
}

/** The signed-in person, for the "You" card at the top of the list. */
internal class ConYou(val name: String, val sub: String)

/** Contacts' home: search, a "You" card, contacts under sticky letter headers with a fast-scroll thumb (a letter bubble while dragging), a New Contact button. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun ListScreen(model: ContactsModel, error: String?, you: ConYou?, go: ConGo, onOpen: (ConContact) -> Unit = { go.push(ConPlace.Detail(it)) }, thumbPreview: Boolean = false) {
    val p = MaterialTheme.colorScheme
    val scope = rememberCoroutineScope()
    var filterMenu by remember { mutableStateOf(false) }
    var refreshing by remember { mutableStateOf(false) }
    val scroll = rememberRootScrollBehavior()
    val sections = remember(model.contacts, model.filter, model.query, model.settings) { ConLayout.sections(model.shown, model.settings.sortBy) }
    val state = rememberLazyListState()
    val title = when (val f = model.filter) {
        ConFilter.All -> t("android.module.contacts", "Contacts")
        ConFilter.Favorites -> t("android.contacts.favorites", "Favorites")
        is ConFilter.Book -> model.book(f.id)?.name ?: ""
        is ConFilter.Group -> f.name
    }
    val showYou = you != null && model.query.isEmpty() && model.filter == ConFilter.All
    val youCard = if (showYou) model.contacts.firstOrNull { it.displayName.equals(you?.name, ignoreCase = true) } else null
    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        containerColor = p.surface,
        topBar = {
            RootTopBar(title, scrollBehavior = scroll, actions = {
                Box {
                    IconButton({ filterMenu = true }) { Icon(Sym.FilterList, t("android.contacts.filter", "Filter")) }
                    DropdownMenu(filterMenu, { filterMenu = false }) {
                        DropdownMenuItem({ Text(t("android.contacts.all", "All Contacts")) }, { filterMenu = false; model.filter = ConFilter.All })
                        DropdownMenuItem({ Text(t("android.contacts.favorites", "Favorites")) }, { filterMenu = false; model.filter = ConFilter.Favorites }, leadingIcon = { Icon(Sym.Star, null) })
                        model.books.forEach { b -> DropdownMenuItem({ Text(b.name) }, { filterMenu = false; model.filter = ConFilter.Book(b.id) }) }
                        model.groups.forEach { g -> DropdownMenuItem({ Text("${g.name} (${g.count})") }, { filterMenu = false; model.filter = ConFilter.Group(g.name) }) }
                    }
                }
                NotificationsBell(ModuleID.CONTACTS.id)
                ModuleAccountMenu(
                    settings = { go.push(ConPlace.Settings) },
                    extra = listOf(
                        AccountItem(t("android.contacts.groups", "Groups"), Sym.Group) { go.push(ConPlace.Groups) },
                        AccountItem(t("android.contacts.duplicates", "Duplicates"), Sym.ContentCopy) { go.push(ConPlace.Duplicates) },
                        AccountItem(t("android.contacts.books", "Address Books"), Sym.Book) { go.push(ConPlace.Books) },
                        AccountItem(t("android.contacts.import_export", "Import & Export"), Sym.SwapVert) { go.push(ConPlace.ImportExport) },
                    ),
                )
            })
        },
        floatingActionButton = {
            model.defaultBook()?.let { book ->
                OwnWingFab(
                    t("android.contacts.new_contact", "New Contact"), Sym.PersonAdd,
                    { go.push(ConPlace.Editor(ConDraft(book = book.id, groups = (model.filter as? ConFilter.Group)?.let { listOf(it.name) } ?: emptyList(), favorite = model.filter == ConFilter.Favorites), null)) },
                    expanded = rememberFabExpanded(state), modifier = Modifier.testTag("contacts.new"),
                )
            }
        },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            OwnWingSearchBar(model.query, { model.query = it }, t("android.contacts.search", "Search"), Modifier.padding(horizontal = 16.dp, vertical = 4.dp).testTag("contacts.search"))
            error?.let { ErrorBanner(it, Modifier.padding(16.dp)) }
            if (!model.loaded && error == null) LoadingState()
            OwnWingRefresh(refreshing, { scope.launch { refreshing = true; runCatching { model.loadAll() }; refreshing = false } }, Modifier.weight(1f).fillMaxWidth()) {
                // the list's items in order: the You card, then each letter's sticky header and its contacts; the fast scroller names the letter
                val letterAt = remember(sections, showYou) {
                    val marks = ArrayList<Pair<Int, String>>()
                    var at = if (showYou && you != null) 1 else 0
                    for (sec in sections) { marks += at to sec.letter; at += 1 + sec.contacts.size }
                    marks
                }
                Box(Modifier.fillMaxSize()) {
                    LazyColumn(Modifier.fillMaxSize(), state = state, contentPadding = PaddingValues(start = 0.dp, end = 0.dp, top = 0.dp, bottom = 96.dp)) {
                        if (showYou && you != null) item(key = "you") {
                            YouCard(you, youCard?.subtitle?.ifEmpty { null }, Modifier.padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 8.dp)) { youCard?.let(onOpen) }
                        }
                        if (model.loaded && sections.isEmpty()) item {
                            EmptyState(Sym.Person, if (model.query.isEmpty()) t("android.contacts.empty", "No contacts.") else t("android.contacts.no_results", "No results."), modifier = Modifier.padding(vertical = 48.dp))
                        }
                        sections.forEach { s ->
                            stickyHeader(key = "letter-${s.letter}") {
                                Text(
                                    s.letter, color = p.primary, style = MaterialTheme.typography.titleMedium,
                                    modifier = Modifier.fillMaxWidth().background(p.surface).padding(start = 24.dp, end = 16.dp, top = 12.dp, bottom = 4.dp),
                                )
                            }
                            items(s.contacts.size, key = { s.contacts[it].id }) { i ->
                                val c = s.contacts[i]
                                Row(
                                    Modifier.fillMaxWidth().clickable { onOpen(c) }.padding(start = 16.dp, end = 32.dp, top = 8.dp, bottom = 8.dp),
                                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp),
                                ) {
                                    ContactAvatar(model, c)
                                    Column(Modifier.weight(1f)) {
                                        Text(ConLayout.displayed(c, model.settings.displayOrder), color = p.onSurface, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                        if (c.subtitle.isNotEmpty()) Text(c.subtitle, color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    }
                                    if (c.favorite) Icon(Sym.StarFill, t("android.contacts.favorite", "Favorite"), tint = MaterialTheme.extended.warning, modifier = Modifier.size(20.dp))
                                }
                            }
                        }
                    }
                    if (model.query.isEmpty() && sections.size > 1) FastScrollThumb(state, { first -> (letterAt.lastOrNull { it.first <= first } ?: letterAt.firstOrNull())?.second }, Modifier.align(Alignment.CenterEnd), previewDragging = thumbPreview)
                }
            }
        }
    }
}

/** The signed-in person: a 56 dp avatar, the name, "You", on a tonal card. */
@Composable
private fun YouCard(you: ConYou, subtitle: String?, modifier: Modifier, onClick: () -> Unit) {
    val p = MaterialTheme.colorScheme
    Row(
        modifier.fillMaxWidth().clip(MaterialTheme.shapes.extraLarge).background(p.surfaceContainerHigh).clickable(onClick = onClick).padding(16.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Avatar(you.name, you.sub, 56.dp)
        Column(Modifier.weight(1f)) {
            Text(you.name, color = p.onSurface, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(subtitle ?: t("android.contacts.you", "You"), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
        }
    }
}
