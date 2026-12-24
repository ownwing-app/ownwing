package app.ownwing.photos.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.ownwing.core.t
import app.ownwing.photos.HomeFeed
import app.ownwing.photos.LibrarySpace
import app.ownwing.photos.Memory
import app.ownwing.photos.MemoryFeed
import app.ownwing.photos.Person
import app.ownwing.photos.PhotosAPI
import app.ownwing.photos.SearchInfo
import app.ownwing.photos.TimelineItem
import app.ownwing.photos.TimelineQuery
import app.ownwing.ui.Bird
import app.ownwing.ui.Button
import app.ownwing.ui.EmptyState
import app.ownwing.ui.FilterChip
import app.ownwing.ui.LoadingState
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingSearchBar
import app.ownwing.ui.OwnWingSegmented
import app.ownwing.ui.PlainIcon
import app.ownwing.ui.SectionHeader
import app.ownwing.ui.Space
import app.ownwing.ui.symbols.Sym

typealias OpenViewer = (List<TimelineItem>, Int, Long?) -> Unit
typealias Push = (PhotosPlace) -> Unit

// --- Home ---

@Composable
fun HomeScreen(model: PhotosModel, open: OpenViewer, push: Push) {
    PhotosRootScreen(t("android.photos.title", "Photos"), actions = {
        IconButton(onClick = { push(PhotosPlace.SearchPage()) }) { Icon(Sym.Search, t("android.photos.search", "Search")) }
    }) {
        val backup = rememberBackupAlert(model, push)
        Column(Modifier.fillMaxSize()) {
            BackupAlertCard(backup, push)
            Box(Modifier.weight(1f)) { Loaded(model, "home", { model.api.home() }) { feed -> HomeContent(model, feed, push) } }
        }
    }
}

@Composable
fun HomeContent(model: PhotosModel, feed: HomeFeed, push: Push) {
    val p = MaterialTheme.colorScheme
    val favorites = t("android.photos.favorites", "Favorites")
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = 16.dp, bottom = 24.dp)) {
        item { PhotosSearchField({ push(PhotosPlace.SearchPage()) }) }
        val hero = feed.marquee.firstOrNull()
        if (hero != null) item {
            Box(Modifier.padding(horizontal = 16.dp, vertical = 12.dp).fillMaxWidth().height(200.dp).clip(MaterialTheme.shapes.extraLarge)) {
                RemoteImage(model.client, model.api.thumbPath(hero.key, PhotosAPI.Size.LARGE), Modifier.fillMaxSize(), colorOf(hero.color))
            }
        }
        if (feed.recent_days.isNotEmpty()) {
            item { ShelfTitle(t("android.photos.recently", "Recently")) }
            item {
                MemoryCarousel(model, feed.recent_days.map { d ->
                    val title = d.place ?: dayTitle(Math.floorDiv(d.from, 86400L))
                    CarouselCardData(d.covers.firstOrNull(), title, countText(d.count)) { push(PhotosPlace.Collection(title, TimelineQuery.Range(d.from, d.to))) }
                })
            }
        }
        item { ShelfTitle(t("android.photos.browse", "Browse")) }
        item {
            val c = feed.categories
            LazyRow(contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                c.favorites?.let { cat -> item { CoverTile(model, cat.covers.firstOrNull(), favorites, countText(cat.count), Modifier.width(150.dp)) { push(PhotosPlace.Collection(favorites, TimelineQuery.Favorites)) } } }
                c.videos?.let { cat -> item { CoverTile(model, cat.covers.firstOrNull(), t("android.photos.videos", "Videos"), "${cat.count}", Modifier.width(150.dp)) { push(PhotosPlace.Collection(t("android.photos.videos", "Videos"), TimelineQuery.Videos)) } } }
                c.live?.let { cat -> item { CoverTile(model, cat.covers.firstOrNull(), t("android.photos.live", "Live Photos"), "${cat.count}", Modifier.width(150.dp)) { push(PhotosPlace.Collection(t("android.photos.live", "Live Photos"), TimelineQuery.Live)) } } }
            }
        }
        if (feed.people.isNotEmpty()) {
            item { ShelfTitle(t("android.photos.tab.people", "People")) }
            item {
                LazyRow(contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    items(feed.people) { m ->
                        Column(Modifier.width(88.dp).clip(MaterialTheme.shapes.large).clickable { m.timeline?.let { push(PhotosPlace.Collection(m.title, it)) } }.padding(4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                            FaceImage(model, m.face, 80)
                            Text(m.title, color = p.onSurface, style = MaterialTheme.typography.labelLarge, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 6.dp))
                        }
                    }
                }
            }
        }
        if (feed.places.isNotEmpty()) {
            item { ShelfTitle(t("android.photos.places", "Places")) }
            item {
                LazyRow(contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    items(feed.places) { pl ->
                        CoverTile(model, pl.covers.firstOrNull(), pl.name, countText(pl.count), Modifier.width(150.dp)) { push(PhotosPlace.Collection(pl.name, TimelineQuery.Bbox(pl.s, pl.n, pl.w, pl.e))) }
                    }
                }
            }
        }
    }
}

@Composable
fun FaceImage(model: PhotosModel, face: Long?, size: Int) {
    val p = MaterialTheme.colorScheme
    if (face != null) RemoteImage(model.client, model.api.facePath(face), Modifier.size(size.dp).clip(CircleShape), placeholder = p.surfaceContainerHigh)
    else Box(Modifier.size(size.dp).clip(CircleShape).background(p.surfaceContainerHigh))
}

// --- Library ---

@Composable
fun LibraryScreen(model: PhotosModel, open: OpenViewer, push: Push) {
    val query = libraryQuery(model)
    val items = rememberTimeline(model, query)
    val selection = remember { Selection() }
    val labels = remember { mutableStateOf<Map<Long, String>>(emptyMap()) }
    var memories by remember { mutableStateOf<MemoryFeed?>(null) }
    LaunchedEffect(model.version) {
        runCatching { labels.value = model.api.dayLabels() }
        runCatching { memories = model.api.memories() }
    }
    PhotosRootScreen(
        t("android.photos.tab.library", "Library"), subtitle = items?.takeIf { it.isNotEmpty() }?.let { countText(it.size) },
        actions = { IconButton(onClick = { push(PhotosPlace.SearchPage()) }) { Icon(Sym.Search, t("android.photos.search", "Search")) } },
        selection = selection, toolbar = { SelectionToolbar(model, selection) },
    ) {
        LibraryContent(model, items, selection, labels.value, memories, model.space, model.inFamily, { model.space = it }, open, push)
    }
}

/** The Library tab's body: the space switch (a family), then the grid under the search field and the memories carousel. */
@Composable
fun LibraryContent(
    model: PhotosModel, items: List<TimelineItem>?, selection: Selection, dayLabels: Map<Long, String>, memories: MemoryFeed?,
    space: LibrarySpace, inFamily: Boolean, setSpace: (LibrarySpace) -> Unit, open: OpenViewer, push: Push,
) {
    Column(Modifier.fillMaxSize()) {
        if (inFamily) SpaceSwitch(space, setSpace)
        Box(Modifier.weight(1f)) {
            when {
                items == null -> LoadingState(Modifier.fillMaxSize())
                items.isEmpty() -> Column(Modifier.fillMaxSize()) {
                    PhotosSearchField({ push(PhotosPlace.SearchPage()) }, Modifier.padding(top = 16.dp))
                    EmptyState(
                        Bird.NoPhotos, t("android.photos.empty_library", "No photos yet"),
                        if (space == LibrarySpace.FAMILY) t("android.photos.empty.family_text", "The family library is empty. Select photos in your library and choose Move to the family library, or let your phone's backup add them (Settings › Family library).")
                        else t("android.photos.empty.library_text", "Turn on Backup on your phone, or add some to your library folder, and they appear here."),
                        Modifier.weight(1f),
                        action = t("android.photos.backup", "Backup") to { push(PhotosPlace.Backup) },
                    )
                }
                else -> LibraryGrid(model, items, selection, dayLabels, onOpen = { open(items, it, null) }, header = {
                    Column {
                        PhotosSearchField({ push(PhotosPlace.SearchPage()) })
                        val cards = memoryCards(memories, push)
                        if (cards.isNotEmpty()) MemoryCarousel(model, cards)
                    }
                })
            }
        }
    }
}

/** The memories of the feed as carousel cards: the featured ones first, then each shelf's. */
fun memoryCards(feed: MemoryFeed?, push: Push, limit: Int = 12): List<CarouselCardData> {
    if (feed == null) return emptyList()
    val all = feed.featured + feed.shelves.flatMap { it.memories }
    return all.distinctBy { it.id }.take(limit).map { m ->
        CarouselCardData(m.covers.firstOrNull(), m.title, m.count?.let { countText(it) }) { openMemory(m, push) }
    }
}

fun openMemory(m: Memory, push: Push) {
    val q = m.timeline
    if (q != null) push(PhotosPlace.Collection(m.title, q)) else if (!m.query.isNullOrBlank()) push(PhotosPlace.SearchPage(m.query))
}

/** Personal, Family or Both: a connected button group. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun SpaceSwitch(space: LibrarySpace, set: (LibrarySpace) -> Unit) {
    val spaces = listOf(LibrarySpace.PERSONAL to t("android.photos.space.personal", "Personal"), LibrarySpace.FAMILY to t("android.photos.space.family", "Family"), LibrarySpace.BOTH to t("android.photos.space.both", "Both"))
    OwnWingSegmented(spaces, { space == it }, set, Modifier.fillMaxWidth().padding(horizontal = Space.lg, vertical = Space.xs))
}

// --- Collections (Favorites, Videos, Trash, a range, an area…) ---

/** What the page says when it has no photos. */
private val TimelineQuery.emptyBird: Bird get() = when (this) {
    TimelineQuery.Favorites -> Bird.NoHeart
    TimelineQuery.Videos, TimelineQuery.Live -> Bird.NoVideos
    TimelineQuery.Trash -> Bird.TrashEmpty
    TimelineQuery.Private -> Bird.Locked
    TimelineQuery.Archive, is TimelineQuery.Folder -> Bird.FolderEmpty
    is TimelineQuery.Person -> Bird.NoFaces
    is TimelineQuery.Album, is TimelineQuery.SharedAlbum -> Bird.NoAlbums
    is TimelineQuery.Similar -> Bird.NothingFound
    is TimelineQuery.Range -> Bird.NoMemories
    TimelineQuery.Library, is TimelineQuery.Space, is TimelineQuery.Bbox -> Bird.NoPhotos
}

@Composable
fun CollectionScreen(model: PhotosModel, title: String, query: TimelineQuery, note: String?, open: OpenViewer, back: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val items = rememberTimeline(model, query)
    val selection = remember { Selection() }
    val inTrash = query == TimelineQuery.Trash
    PhotosScreen(
        title, back,
        actions = {
            if (inTrash && !items.isNullOrEmpty()) TextButton(onClick = { model.act { model.api.emptyTrash(); model.bump(); model.say(t("android.photos.trash_emptied", "Trash emptied")) } }) { Text(t("android.photos.empty_trash", "Empty"), color = p.error) }
        },
        selection = selection, toolbar = { SelectionToolbar(model, selection, inTrash = inTrash) },
    ) {
        Column(Modifier.fillMaxSize()) {
            if (inTrash) PhotosNote(t("android.photos.trash_note_days", "{n, plural, one {Files here are deleted for good after # day. Restore puts them back in their folder.} other {Files here are deleted for good after # days. Restore puts them back in their folder.}}", mapOf("n" to model.trashDays)))
            else if (note != null) PhotosNote(note)
            Box(Modifier.weight(1f)) {
                when {
                    items == null -> LoadingState(Modifier.fillMaxSize())
                    items.isEmpty() -> if (inTrash) EmptyState(Bird.TrashEmpty, t("android.photos.empty_trash_title", "The trash is empty"), t("android.photos.empty.trash", "The trash is empty."), Modifier.fillMaxSize())
                        else EmptyState(query.emptyBird, t("android.photos.empty", "Nothing here"), t("android.photos.empty.default", "Nothing here yet."), Modifier.fillMaxSize())
                    else -> PhotoGrid(model, items, selection, byDay = query !is TimelineQuery.Range, onOpen = { open(items, it, null) })
                }
            }
        }
    }
}

@Composable
fun PhotosNote(text: String) {
    Text(text, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp))
}

// --- Memories ---

@Composable
fun MemoriesScreen(model: PhotosModel, open: OpenViewer, push: Push) {
    PhotosRootScreen(t("android.photos.tab.memories", "Memories")) {
        Loaded(model, "memories", { model.api.memories() }) { feed -> MemoriesContent(model, feed, push) }
    }
}

@Composable
fun MemoriesContent(model: PhotosModel, feed: MemoryFeed, push: Push) {
    if (feed.featured.isEmpty() && feed.shelves.isEmpty()) {
        EmptyState(Bird.NoMemories, t("android.photos.tab.memories", "Memories"), t("android.photos.no_memories", "Memories appear as your library grows"), Modifier.fillMaxSize())
        return
    }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = 16.dp, bottom = 24.dp)) {
        if (feed.featured.isNotEmpty()) item(key = "featured") {
            MemoryCarousel(model, feed.featured.map { m -> CarouselCardData(m.covers.firstOrNull(), m.title, m.count?.let { countText(it) }) { openMemory(m, push) } }, height = 280.dp)
        }
        feed.shelves.forEach { shelf ->
            item(key = "s-" + shelf.id) { ShelfTitle(shelf.title) }
            item(key = "r-" + shelf.id) {
                LazyRow(contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    items(shelf.memories, key = { it.id }) { m -> CoverTile(model, m.covers.firstOrNull(), m.title, m.count?.let { countText(it) }, Modifier.width(160.dp)) { openMemory(m, push) } }
                }
            }
        }
    }
}

// --- People ---

@Composable
fun PeopleScreen(model: PhotosModel, push: Push) {
    var showHidden by remember { mutableStateOf(false) }
    PhotosRootScreen(t("android.photos.tab.people", "People"), actions = {
        IconButton(onClick = { showHidden = !showHidden }) { Icon(if (showHidden) Sym.Visibility else Sym.VisibilityOff, t("android.photos.hidden", "Hidden")) }
    }) {
        Loaded(model, "people", { model.api.people() to runCatching { model.api.peopleSuggestions().pairs }.getOrDefault(emptyList()) }) { (people, pairs) ->
            PeopleContent(model, people, pairs, showHidden, push)
        }
    }
}

@Composable
fun PeopleContent(model: PhotosModel, people: List<Person>, pairs: List<app.ownwing.photos.PeopleSuggestions.Pair>, showHidden: Boolean, push: Push) {
    val p = MaterialTheme.colorScheme
    val shown = people.filter { it.hidden == showHidden && (showHidden || (it.count ?: 0) > 0) }
    if (shown.isEmpty() && pairs.isEmpty()) {
        EmptyState(Bird.NoFaces, t("android.photos.tab.people", "People"), t("android.photos.empty.people", "People appear here once Photos has found faces in your library."), Modifier.fillMaxSize())
        return
    }
    LazyVerticalGrid(GridCells.Adaptive(104.dp), Modifier.fillMaxSize(), contentPadding = PaddingValues(16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (!showHidden && pairs.isNotEmpty()) item(span = { GridItemSpan(maxLineSpan) }) {
            val pair = pairs.first()
            Column(Modifier.fillMaxWidth().clip(MaterialTheme.shapes.extraLarge).background(p.primaryContainer).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(t("android.photos.same_person", "Same person?"), color = p.onPrimaryContainer, style = MaterialTheme.typography.titleMedium)
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    FaceImage(model, pair.a.face, 56); FaceImage(model, pair.b.face, 56)
                    Column(Modifier.weight(1f)) {
                        Text(pair.a.name ?: t("android.photos.unnamed", "Unnamed"), color = p.onPrimaryContainer, style = MaterialTheme.typography.bodyLarge, maxLines = 1)
                        Text(pair.b.name ?: t("android.photos.unnamed", "Unnamed"), color = p.onPrimaryContainer.copy(alpha = 0.8f), style = MaterialTheme.typography.bodyMedium, maxLines = 1)
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(onClick = { model.act { model.api.mergePeople(listOf(pair.b.id), pair.a.id); model.bump() } }) { Text(t("android.photos.merge", "Merge")) }
                    FilledTonalButton(onClick = { model.act { model.api.notSamePerson(pair.a.id, pair.b.id); model.bump() } }) { Text(t("android.photos.not_same", "Not the same")) }
                }
            }
        }
        items(shown, key = { it.id }) { person ->
            Column(Modifier.clip(MaterialTheme.shapes.large).clickable { push(PhotosPlace.PersonPage(person)) }.padding(vertical = 4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                FaceImage(model, person.face, 96)
                Text(person.name?.takeIf { it.isNotEmpty() } ?: t("android.photos.unnamed", "Unnamed"), color = p.onSurface, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 6.dp))
                person.count?.let { Text("$it", color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall) }
            }
        }
    }
}

@Composable
fun PersonScreen(model: PhotosModel, person: Person, open: OpenViewer, back: () -> Unit) {
    var name by remember { mutableStateOf(person.name ?: "") }
    var renaming by remember { mutableStateOf(false) }
    var hidden by remember { mutableStateOf(person.hidden) }
    val items = rememberTimeline(model, TimelineQuery.Person(person.id))
    val selection = remember { Selection() }
    PhotosScreen(
        name.ifEmpty { t("android.photos.unnamed", "Unnamed") }, back,
        actions = {
            TextButton(onClick = { renaming = true }) { Text(t("android.photos.rename", "Rename")) }
            TextButton(onClick = { hidden = !hidden; model.act { model.api.setPersonHidden(person.id, hidden); model.bump(); model.say(if (hidden) t("android.photos.person_hidden", "Hidden from People") else t("android.photos.person_shown", "Shown in People")) } }) {
                Text(if (hidden) t("android.photos.unhide", "Show") else t("android.photos.hide", "Hide"))
            }
        },
        selection = selection, toolbar = { SelectionToolbar(model, selection) },
    ) {
        Column(Modifier.fillMaxSize()) {
            MaybeRow(model, person, name.ifEmpty { t("android.photos.unnamed", "Unnamed") })
            Box(Modifier.weight(1f)) {
                if (items == null) LoadingState(Modifier.fillMaxSize())
                else PhotoGrid(model, items, selection, byDay = true, onOpen = { open(items, it, null) })
            }
        }
    }
    if (renaming) NameDialog(t("android.photos.name_person", "Name"), name, onDismiss = { renaming = false }) { n -> renaming = false; name = n; model.act { model.api.renamePerson(person.id, n); model.bump() } }
}

// --- More ---

@Composable
fun MoreScreen(model: PhotosModel, push: Push) {
    PhotosRootScreen(t("android.photos.tab.more", "More")) { MoreContent(push) }
}

@Composable
fun MoreContent(push: Push) {
    val c = MaterialTheme.colorScheme
    @Composable fun row(title: String, icon: androidx.compose.ui.graphics.vector.ImageVector, go: () -> Unit) =
        OwnWingRow(title, icon = { PlainIcon(icon) }, onClick = go)
    val library = listOf(
        Triple(t("android.photos.favorites", "Favorites"), Sym.Favorite) { push(PhotosPlace.Collection(t("android.photos.favorites", "Favorites"), TimelineQuery.Favorites)) },
        Triple(t("android.photos.albums", "Albums"), Sym.PhotoAlbum) { push(PhotosPlace.Albums) },
        Triple(t("android.photos.folders", "Folders"), Sym.Folder) { push(PhotosPlace.FolderPage("")) },
        Triple(t("android.photos.videos", "Videos"), Sym.Movie) { push(PhotosPlace.Collection(t("android.photos.videos", "Videos"), TimelineQuery.Videos)) },
        Triple(t("android.photos.live", "Live Photos"), Sym.MotionPhotosOn) { push(PhotosPlace.Collection(t("android.photos.live", "Live Photos"), TimelineQuery.Live)) },
        Triple(t("android.photos.archive", "Archive"), Sym.Archive) { push(PhotosPlace.Collection(t("android.photos.archive", "Archive"), TimelineQuery.Archive)) },
        Triple(t("android.photos.private", "Private"), Sym.Lock) { push(PhotosPlace.Collection(t("android.photos.private", "Private"), TimelineQuery.Private)) },
        Triple(t("android.photos.trash_title", "Trash"), Sym.Delete) { push(PhotosPlace.Collection(t("android.photos.trash_title", "Trash"), TimelineQuery.Trash)) },
    )
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 24.dp)) {
        SectionHeader(t("android.photos.group.library", "Library"))
        Column(Modifier.padding(bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            library.chunked(2).forEach { pair ->
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    pair.forEach { (title, icon, go) -> LibraryCard(title, icon, Modifier.weight(1f), go) }
                    if (pair.size == 1) Spacer(Modifier.weight(1f))
                }
            }
        }
        OwnWingGroup(t("android.photos.group.discover", "Discover")) {
            row(t("android.photos.places", "Places"), Sym.LocationOn) { push(PhotosPlace.Places) }
        }
        OwnWingGroup(t("android.photos.group.tidy", "Tidy up")) {
            row(t("android.photos.desk", "Desk"), Sym.MoveToInbox) { push(PhotosPlace.Desk) }
            row(t("android.photos.similar", "Similar"), Sym.ContentCopy) { push(PhotosPlace.Similar) }
        }
        OwnWingGroup(t("android.photos.group.phone", "This phone")) {
            row(t("android.photos.backup", "Backup"), Sym.Backup) { push(PhotosPlace.Backup) }
            row(t("android.photos.settings", "Settings"), Sym.Settings) { push(PhotosPlace.Settings) }
        }
    }
}

/** A library shortcut: a soft card, the glyph over its name (Trash in the error tones). */
@Composable
private fun LibraryCard(title: String, icon: androidx.compose.ui.graphics.vector.ImageVector, modifier: Modifier, onClick: () -> Unit) {
    val c = MaterialTheme.colorScheme
    val trash = icon == Sym.Delete
    Column(
        modifier.clip(MaterialTheme.shapes.largeIncreased).background(if (trash) c.errorContainer else c.primaryContainer).clickable(onClick = onClick).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        Icon(icon, null, tint = if (trash) c.onErrorContainer else c.onPrimaryContainer, modifier = Modifier.size(24.dp))
        Text(title, style = MaterialTheme.typography.titleMedium, color = if (trash) c.onErrorContainer else c.onPrimaryContainer, maxLines = 1)
    }
}

// --- Folders ---

@Composable
fun FolderScreen(model: PhotosModel, path: String, open: OpenViewer, push: Push, back: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val items = rememberTimeline(model, TimelineQuery.Folder(path))
    val selection = remember { Selection() }
    PhotosScreen(path.substringAfterLast('/').ifEmpty { t("android.photos.folders", "Folders") }, back, selection = selection, toolbar = { SelectionToolbar(model, selection) }) {
        Column(Modifier.fillMaxSize()) {
            FolderCrumbs(path, push)
            Loaded(model, path, { model.api.folders(path) }) { list ->
                Column(Modifier.fillMaxSize()) {
                    if (list.folders.isNotEmpty()) LazyRow(contentPadding = PaddingValues(16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        items(list.folders, key = { it.path }) { f ->
                            CoverTile(model, f.cover?.let { app.ownwing.photos.MemoryCover(it) }, f.name, f.count?.let { "$it" }, Modifier.width(112.dp)) { push(PhotosPlace.FolderPage(f.path)) }
                        }
                    }
                    if (items != null && items.isNotEmpty()) PhotoGrid(model, items, selection, byDay = false, onOpen = { open(items, it, null) })
                    else if (items != null && list.folders.isEmpty()) EmptyState(Bird.FolderEmpty, t("android.photos.empty_folder", "Empty folder"), modifier = Modifier.fillMaxSize())
                }
            }
        }
    }
}

// --- Search ---

@Composable
fun SearchScreen(model: PhotosModel, initial: String, open: OpenViewer, back: () -> Unit) {
    val p = MaterialTheme.colorScheme
    var text by remember { mutableStateOf(initial) }
    var byDate by remember { mutableStateOf(false) }
    var result by remember { mutableStateOf<Pair<List<TimelineItem>, SearchInfo>?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    val selection = remember { Selection() }
    LaunchedEffect(text, byDate) {
        if (text.trim().length < 2) { result = null; return@LaunchedEffect }
        kotlinx.coroutines.delay(300)
        try { result = model.api.search(text.trim(), byDate); error = null }
        catch (e: kotlinx.coroutines.CancellationException) { throw e }
        catch (e: Exception) { error = e.message; model.fail(e) }
    }
    PhotosScreen(t("android.photos.search", "Search"), back, selection = selection, toolbar = { SelectionToolbar(model, selection) }) {
        Column(Modifier.fillMaxSize()) {
            OwnWingSearchBar(text, { text = it }, t("android.photos.search_hint", "Search photos, people, places"), Modifier.padding(start = 16.dp, end = 16.dp, top = 16.dp))
            val r = result
            if (r != null) {
                LazyRow(contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    items(r.second.chips) { chip -> FilterChip(selected = true, onClick = {}, label = { Text(chip.label) }) }
                    item { FilterChip(selected = !byDate, onClick = { byDate = false }, label = { Text(t("android.photos.best_matches", "Best matches")) }) }
                    item { FilterChip(selected = byDate, onClick = { byDate = true }, label = { Text(t("android.photos.by_date", "By date")) }) }
                }
                Box(Modifier.weight(1f)) {
                    if (r.first.isEmpty()) EmptyState(Bird.NothingFound, t("android.photos.no_results", "No photos found"), t("android.photos.nothing_matches_yet", "Nothing matches yet. Try other words, or another language."), Modifier.fillMaxSize())
                    else PhotoGrid(model, r.first, selection, byDay = false, onOpen = { open(r.first, it, null) })
                }
            } else if (error != null) Text(error!!, color = p.error, modifier = Modifier.padding(16.dp))
        }
    }
}
