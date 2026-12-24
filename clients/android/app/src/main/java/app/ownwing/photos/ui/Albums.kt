package app.ownwing.photos.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SmallFloatingActionButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import app.ownwing.core.t
import app.ownwing.photos.Album
import app.ownwing.photos.Grant
import app.ownwing.photos.Grantee
import app.ownwing.photos.MapCluster
import app.ownwing.photos.MapPoint
import app.ownwing.photos.MemoryCover
import app.ownwing.photos.SharedAlbum
import app.ownwing.photos.SharedAlbumDetail
import app.ownwing.photos.SharingPeople
import app.ownwing.photos.TimelineQuery
import app.ownwing.ui.AlertDialog
import app.ownwing.ui.Avatar
import app.ownwing.ui.Bird
import app.ownwing.ui.DropdownMenu
import app.ownwing.ui.EmptyState
import app.ownwing.ui.FabAction
import app.ownwing.ui.LoadingState
import app.ownwing.ui.OwnWingFab
import app.ownwing.ui.OwnWingFabMenu
import app.ownwing.ui.room
import app.ownwing.ui.symbols.Sym

// --- Albums, mine and shared ---

@Composable
fun AlbumsScreen(model: PhotosModel, push: Push, back: () -> Unit) {
    var newAlbum by remember { mutableStateOf(false) }
    var newShared by remember { mutableStateOf(false) }
    var menu by remember { mutableStateOf(false) }
    val sharing = model.session?.sharing == true
    PhotosScreen(
        t("android.photos.albums", "Albums"), back,
        floatingActionButton = {
            if (sharing) OwnWingFabMenu(
                menu, { menu = it },
                listOf(FabAction(t("android.photos.new_album", "New album…"), Sym.PhotoAlbum) { newAlbum = true }, FabAction(t("android.photos.new_shared_album", "New shared album…"), Sym.Group) { newShared = true }),
                Sym.Add, modifier = Modifier.align(androidx.compose.ui.Alignment.BottomEnd).padding(16.dp),
            ) else OwnWingFab(t("android.photos.new_album", "New album…"), Sym.Add, { newAlbum = true }, modifier = Modifier.align(androidx.compose.ui.Alignment.BottomEnd).padding(16.dp))
        },
    ) {
        Loaded(model, "albums", { model.api.albums() to (if (sharing) runCatching { model.api.sharedAlbums() }.getOrDefault(emptyList()) else emptyList()) }) { (albums, shared) ->
            AlbumsContent(model, albums, shared, push)
        }
    }
    if (newAlbum) NameDialog(t("android.photos.new_album", "New album…"), confirm = t("android.photos.create", "Create"), onDismiss = { newAlbum = false }) { n -> newAlbum = false; model.act { model.api.createAlbum(n); model.bump() } }
    if (newShared) NameDialog(t("android.photos.new_shared_album", "New shared album…"), confirm = t("android.photos.create", "Create"), onDismiss = { newShared = false }) { n -> newShared = false; model.act { model.api.createSharedAlbum(n); model.bump() } }
}

/** Albums as a grid of rounded covers with their names; the shared ones under their own header. */
@Composable
fun AlbumsContent(model: PhotosModel, albums: List<Album>, shared: List<SharedAlbum>, push: Push) {
    if (albums.isEmpty() && shared.isEmpty()) {
        EmptyState(t("android.photos.no_albums", "No albums yet"), t("android.photos.empty.albums_text", "Select photos in your library and choose Add to an album."), Modifier.fillMaxSize())
        return
    }
    LazyVerticalGrid(
        GridCells.Adaptive(156.dp), Modifier.fillMaxSize(), contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 96.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        items(albums, key = { "a" + it.id }) { a ->
            CoverTile(model, a.cover?.let { MemoryCover(it, a.color) }, a.name, a.count?.let { countText(it) }, shape = MaterialTheme.shapes.extraLarge) { push(PhotosPlace.AlbumPage(a)) }
        }
        if (shared.isNotEmpty()) item(span = { GridItemSpan(maxLineSpan) }) { Text(t("android.photos.shared_albums", "Shared albums"), color = MaterialTheme.colorScheme.onSurface, style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(top = 8.dp)) }
        items(shared, key = { "s" + it.id }) { a ->
            CoverTile(model, a.cover?.let { MemoryCover(it, a.color) }, a.name, a.owner.name ?: a.role, shape = MaterialTheme.shapes.extraLarge) { push(PhotosPlace.SharedPage(a.id, a.name)) }
        }
    }
}

@Composable
fun AlbumScreen(model: PhotosModel, album: Album, open: OpenViewer, back: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val items = rememberTimeline(model, TimelineQuery.Album(album.id))
    val selection = remember { Selection() }
    var name by remember { mutableStateOf(album.name) }
    var menu by remember { mutableStateOf(false) }
    var renaming by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf(false) }
    PhotosScreen(
        name, back,
        actions = {
            Box {
                IconButton(onClick = { menu = true }) { Icon(Sym.MoreVert, t("android.photos.more", "More")) }
                DropdownMenu(menu, { menu = false }) {
                    DropdownMenuItem(text = { Text(t("android.photos.rename", "Rename")) }, onClick = { menu = false; renaming = true })
                    DropdownMenuItem(text = { Text(t("android.photos.delete_album", "Delete album"), color = p.error) }, onClick = { menu = false; deleting = true })
                }
            }
        },
        selection = selection, toolbar = { SelectionToolbar(model, selection, removeFromAlbum = album.id) },
    ) {
        AlbumBody(model, items, selection, open)
    }
    if (renaming) NameDialog(t("android.photos.rename", "Rename"), name, onDismiss = { renaming = false }) { n -> renaming = false; name = n; model.act { model.api.renameAlbum(album.id, n); model.bump() } }
    if (deleting) AlertDialog(
        onDismissRequest = { deleting = false },
        icon = { Icon(Sym.Delete, null) },
        title = { Text(t("android.photos.delete_album_q", "Delete this album?")) },
        text = { Text(t("android.photos.delete_album_note", "The photos stay in your library.")) },
        confirmButton = { TextButton(onClick = { deleting = false; model.act { model.api.deleteAlbum(album.id); model.bump(); back() } }) { Text(t("android.photos.delete", "Delete"), color = p.error) } },
        dismissButton = { TextButton(onClick = { deleting = false }) { Text(t("android.photos.cancel", "Cancel")) } },
    )
}

/** An album's photos, or what to do while it is empty. */
@Composable
fun AlbumBody(model: PhotosModel, items: List<app.ownwing.photos.TimelineItem>?, selection: Selection, open: OpenViewer, sharedAlbum: Long? = null) {
    when {
        items == null -> LoadingState(Modifier.fillMaxSize())
        items.isEmpty() -> EmptyState(t("android.photos.empty_album", "This album is empty"), t("android.photos.empty.album_text", "Select photos in the library and choose Add to an album."), Modifier.fillMaxSize(), if (sharedAlbum != null) Bird.Nest else Bird.Owen)
        else -> PhotoGrid(model, items, selection, byDay = false, onOpen = { open(items, it, sharedAlbum) }, sharedAlbum = sharedAlbum)
    }
}

/** A shared album: its photos, who has it and who added what; the owner invites people and the family, anyone may leave. */
@Composable
fun SharedAlbumScreen(model: PhotosModel, id: Long, name: String, open: OpenViewer, back: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val items = rememberTimeline(model, TimelineQuery.SharedAlbum(id))
    var detail by remember { mutableStateOf<SharedAlbumDetail?>(null) }
    var people by remember { mutableStateOf<List<SharingPeople.Person>>(emptyList()) }
    var menu by remember { mutableStateOf(false) }
    var invite by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf(false) }
    val selection = remember { Selection() }
    LaunchedEffect(id, model.version) { runCatching { detail = model.api.sharedAlbum(id) }.onFailure { model.fail(it) } }
    val d = detail
    val owner = d?.role == "owner"
    PhotosScreen(
        name, back,
        actions = {
            Box {
                IconButton(onClick = { menu = true }) { Icon(Sym.MoreVert, t("android.photos.more", "More")) }
                DropdownMenu(menu, { menu = false }) {
                    if (owner) {
                        DropdownMenuItem(text = { Text(t("android.photos.invite", "Invite")) }, onClick = { menu = false; invite = true; model.act { people = model.api.sharingPeople() } })
                        DropdownMenuItem(text = { Text(t("android.photos.share_family", "Share with the family")) }, onClick = { menu = false; model.act { model.api.grant(id, Grant(Grantee("family", "_family"), "editor")); model.bump() } })
                        DropdownMenuItem(text = { Text(t("android.photos.delete_album", "Delete album"), color = p.error) }, onClick = { menu = false; deleting = true })
                    } else DropdownMenuItem(text = { Text(t("android.photos.leave_album", "Leave album")) }, onClick = { menu = false; model.act { model.api.leaveSharedAlbum(id); model.bump(); back() } })
                }
            }
        },
        selection = selection, toolbar = { SharedSelectionToolbar(model, selection, id, d, owner) },
    ) {
        Column(Modifier.fillMaxSize()) {
            if (d != null) SharedMembers(model, id, d, owner)
            Box(Modifier.weight(1f)) { AlbumBody(model, items, selection, open, sharedAlbum = id) }
        }
    }
    if (deleting) AlertDialog(
        onDismissRequest = { deleting = false },
        icon = { Icon(Sym.Delete, null) },
        title = { Text(t("android.photos.delete_album_q", "Delete this album?")) },
        text = { Text(t("android.photos.delete_album_note", "The photos stay in your library.")) },
        confirmButton = { TextButton(onClick = { deleting = false; model.act { model.api.deleteSharedAlbum(id); model.bump(); back() } }) { Text(t("android.photos.delete", "Delete"), color = p.error) } },
        dismissButton = { TextButton(onClick = { deleting = false }) { Text(t("android.photos.cancel", "Cancel")) } },
    )
    if (invite) ModalBottomSheet(onDismissRequest = { invite = false }) {
        Column(Modifier.padding(horizontal = 16.dp).padding(bottom = 24.dp)) {
            Text(t("android.photos.invite", "Invite"), style = MaterialTheme.typography.titleLarge, modifier = Modifier.padding(horizontal = 4.dp, vertical = 8.dp))
            people.forEach { person ->
                val who = person.name ?: person.username
                androidx.compose.foundation.layout.Row(
                    Modifier.fillMaxWidth().clip(MaterialTheme.shapes.large).clickable { invite = false; model.act { model.api.grant(id, Grant(Grantee("person", person.sub), "editor")); model.bump() } }.padding(12.dp),
                    verticalAlignment = androidx.compose.ui.Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp),
                ) {
                    Avatar(who)
                    Text(who, style = MaterialTheme.typography.bodyLarge, color = p.onSurface)
                }
            }
            if (people.isEmpty()) Text(t("android.photos.nobody", "No one to invite"), color = p.onSurfaceVariant, modifier = Modifier.padding(12.dp))
        }
    }
}

// --- Places: every located photo on a map ---

@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
fun PlacesScreen(model: PhotosModel, open: OpenViewer, push: Push, back: () -> Unit) {
    var points by remember { mutableStateOf<List<MapPoint>?>(null) }
    var pin by remember { mutableStateOf<MapCluster?>(null) }
    val controller = remember { MapController() }
    LaunchedEffect(model.version) { runCatching { points = model.api.mapPoints() }.onFailure { model.fail(it) } }
    PhotosScreen(t("android.photos.places", "Places"), back) {
        val pts = points
        when {
            pts == null -> LoadingState(Modifier.fillMaxSize())
            pts.isEmpty() -> EmptyState(t("android.photos.no_photos_with_place", "No photos with a place yet"), modifier = Modifier.fillMaxSize())
            else -> Box(Modifier.fillMaxSize()) {
                PlacesMap(model, pts, controller) { pin = it }
                PlacesOverlay(pts.size, controller)
            }
        }
    }
    pin?.let { cluster -> PlaceSheet(model, cluster, open, push) { pin = null } }
}

/** The map's floating controls: how many photos have a place, a locate-style button that frames them all, zoom. */
@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
fun BoxScope.PlacesOverlay(count: Int, controller: MapController) {
    Text(
        t("android.photos.photos_with_place", "{photos} with a place", mapOf("photos" to countText(count))),
        style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onPrimaryContainer,
        modifier = Modifier.align(androidx.compose.ui.Alignment.TopStart).padding(12.dp).clip(androidx.compose.foundation.shape.CircleShape).background(MaterialTheme.colorScheme.primaryContainer).padding(horizontal = 14.dp, vertical = 8.dp),
    )
    Column(Modifier.align(androidx.compose.ui.Alignment.BottomEnd).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp), horizontalAlignment = androidx.compose.ui.Alignment.End) {
        SmallFloatingActionButton(onClick = controller::showAll, containerColor = MaterialTheme.room.piece, contentColor = MaterialTheme.room.onPiece) { Icon(Sym.MyLocation, t("android.photos.show_all_places", "Show all places")) }
        FilledTonalIconButton(onClick = controller::zoomIn) { Icon(Sym.Add, t("android.photos.zoom_in", "Zoom in")) }
        FilledTonalIconButton(onClick = controller::zoomOut) { Icon(Sym.Remove, t("android.photos.zoom_out", "Zoom out")) }
    }
}

/** The photos at one pin, in a bottom sheet over the map: a drag handle, how many, the grid; "Open" shows them as a page. */
@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
fun PlaceSheet(model: PhotosModel, cluster: MapCluster, open: OpenViewer, push: Push, onDismiss: () -> Unit) {
    val query = TimelineQuery.Bbox(cluster.s, cluster.n, cluster.w, cluster.e)
    val items = rememberTimeline(model, query)
    ModalBottomSheet(onDismissRequest = onDismiss) { PlaceSheetContent(model, items, cluster.count, onOpen = { onDismiss(); push(PhotosPlace.Collection(t("android.photos.this_area", "This area"), query)) }, onPhoto = { list, i -> onDismiss(); open(list, i, null) }) }
}

@Composable
fun PlaceSheetContent(model: PhotosModel, items: List<app.ownwing.photos.TimelineItem>?, count: Int, onOpen: () -> Unit, onPhoto: (List<app.ownwing.photos.TimelineItem>, Int) -> Unit) {
    Column(Modifier.fillMaxWidth().padding(bottom = 16.dp)) {
        androidx.compose.foundation.layout.Row(Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 4.dp), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
            Text(countText(count), style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
            androidx.compose.material3.FilledTonalButton(onClick = onOpen) { Icon(Sym.PhotoLibrary, null, Modifier.size(20.dp)); androidx.compose.foundation.layout.Spacer(Modifier.width(8.dp)); Text(t("android.photos.open_area", "Open")) }
        }
        if (items == null) LoadingState(Modifier.fillMaxWidth().height(160.dp))
        else LazyVerticalGrid(GridCells.Adaptive(96.dp), Modifier.heightIn(max = 420.dp), contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            itemsIndexed(items.take(120)) { i, item -> PhotoCell(model, item, app.ownwing.photos.PhotosAPI.Size.SMALL, null, Modifier.aspectRatio(1f), corner = 12.dp) { onPhoto(items, i) } }
        }
    }
}
