package app.ownwing.photos.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.ui.draw.clip
import app.ownwing.photos.MemoryCover
import app.ownwing.ui.IconTile
import app.ownwing.ui.LoadingState
import app.ownwing.ui.SectionHeader
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.core.t
import app.ownwing.photos.Album
import app.ownwing.photos.LibrarySpace
import app.ownwing.photos.isFamilyId
import app.ownwing.ui.symbols.Sym

/**
 * What a selection can do, in a floating toolbar over the grid: Share, Add to album, Favourite, Delete and a More menu
 * (the family library, Remove from album, dates, place … ; Restore in the trash). The count and Select all are the
 * screen's [SelectionTopBar].
 */
@Composable
fun BoxScope.SelectionToolbar(model: PhotosModel, selection: Selection, inTrash: Boolean = false, removeFromAlbum: Long? = null) {
    if (!selection.active) return
    var picking by remember { mutableStateOf(false) }
    var more by remember { mutableStateOf(false) }
    val sheets = remember { PhotoSheets() }
    val ids = selection.ids.toList()
    PhotosToolbar {
        if (inTrash) {
            IconButton(onClick = { model.act { val r = model.api.restore(ids); selection.clear(); model.bump(); model.say(t("android.photos.restored", "Restored"), r.batch) } }) { Icon(Sym.SettingsBackupRestore, t("android.photos.restore", "Restore")) }
        } else {
            IconButton(onClick = { sheets.open(PhotoSheet.Share(ids)) { selection.clear() } }) { Icon(Sym.Share, t("android.photos.share_link", "Share link")) }
            IconButton(onClick = { picking = true }) { Icon(Sym.PhotoAlbum, t("android.photos.add_to_album", "Add to album")) }
            IconButton(onClick = { model.act { model.api.setFavorite(ids, true); selection.clear(); model.bump(); model.say(t("android.photos.favorited", "Added to Favorites")) } }) { Icon(Sym.Favorite, t("android.photos.favorite", "Favorite")) }
            IconButton(onClick = { model.act { val r = model.api.trash(ids); selection.clear(); model.bump(); model.say(t("android.photos.trashed", "{n, plural, one {# moved to Trash} other {# moved to Trash}}", mapOf("n" to ids.size)), r.batch) } }) { Icon(Sym.Delete, t("android.photos.trash", "Move to Trash")) }
            Box {
                IconButton(onClick = { more = true }) { Icon(Sym.MoreVert, t("android.photos.more", "More")) }
                PhotoMoreMenu(model, selection.picked, sheets, more, { more = false }, removeFromAlbum = removeFromAlbum, done = { selection.clear() }, extra = {
                    if (model.inFamily) {
                        val toFamily = ids.none { isFamilyId(it) }
                        SheetRow(Sym.Group, t("android.photos.family_move", "Move to the family library")) {
                            more = false
                            model.act {
                                model.api.moveFamily(ids, if (toFamily) LibrarySpace.FAMILY else LibrarySpace.PERSONAL)
                                selection.clear(); model.bump()
                                model.say(if (toFamily) t("android.photos.moved_family", "Moved to the family library") else t("android.photos.moved_personal", "Moved to your library"))
                            }
                        }
                    }
                })
            }
        }
    }
    PhotoSheetHost(model, sheets)
    if (picking) AlbumPicker(model, onDismiss = { picking = false }) { choice -> picking = false; model.addTo(choice, ids); selection.clear() }
}

/** Where picked photos go: a new album, one of yours, or a shared one you may add to. */
sealed interface AlbumChoice {
    data object New : AlbumChoice
    data class Mine(val album: Album) : AlbumChoice
    data class Shared(val album: app.ownwing.photos.SharedAlbum) : AlbumChoice
}

fun PhotosModel.addTo(choice: AlbumChoice, ids: List<Long>) = act {
    val n = when (choice) {
        AlbumChoice.New -> { api.createAlbum(t("android.photos.new_album_name", "New album"), ids); ids.size }
        is AlbumChoice.Mine -> api.addToAlbum(choice.album.id, ids)
        is AlbumChoice.Shared -> api.addToShared(choice.album.id, ids)
    }
    bump()
    say(t("android.photos.added_to_album", "{n, plural, one {# added to the album} other {# added to the album}}", mapOf("n" to n)))
}

/** Picks one of the person's albums, a shared one they may add to, or a new one: a bottom sheet with a drag handle. */
@Composable
fun AlbumPicker(model: PhotosModel, onDismiss: () -> Unit, picked: (AlbumChoice) -> Unit) {
    var albums by remember { mutableStateOf<List<Album>?>(null) }
    var shared by remember { mutableStateOf<List<app.ownwing.photos.SharedAlbum>>(emptyList()) }
    LaunchedEffect(Unit) {
        albums = runCatching { model.api.albums() }.getOrDefault(emptyList())
        if (model.session?.sharing == true) shared = runCatching { model.api.sharedAlbums() }.getOrDefault(emptyList()).filter { it.role != "viewer" }
    }
    AlbumPickerSheet(model, albums, shared, onDismiss, picked)
}

@Composable
fun AlbumPickerSheet(model: PhotosModel, albums: List<Album>?, shared: List<app.ownwing.photos.SharedAlbum>, onDismiss: () -> Unit, picked: (AlbumChoice) -> Unit) {
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(Modifier.padding(horizontal = 16.dp).padding(bottom = 16.dp)) {
            Text(t("android.photos.add_to_album", "Add to album"), style = MaterialTheme.typography.titleLarge, modifier = Modifier.padding(horizontal = 4.dp, vertical = 8.dp))
            LazyColumn {
                item { PickerRow(model, null, t("android.photos.new_album", "New album…"), tonal = true) { picked(AlbumChoice.New) } }
                if (albums == null) item { LoadingState() }
                items(albums.orEmpty(), key = { "a" + it.id }) { a -> PickerRow(model, a.cover?.let { MemoryCover(it, a.color) }, a.name) { picked(AlbumChoice.Mine(a)) } }
                if (shared.isNotEmpty()) item { SectionHeader(t("android.photos.shared_albums", "Shared albums")) }
                items(shared, key = { "s" + it.id }) { a -> PickerRow(model, a.cover?.let { MemoryCover(it, a.color) }, a.name) { picked(AlbumChoice.Shared(a)) } }
            }
        }
    }
}

@Composable
private fun PickerRow(model: PhotosModel, cover: MemoryCover?, title: String, tonal: Boolean = false, onClick: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Row(Modifier.fillMaxWidth().clip(MaterialTheme.shapes.large).clickable(onClick = onClick).padding(horizontal = 4.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        if (tonal) IconTile(Sym.Add, 56.dp, c.primaryContainer, c.onPrimaryContainer)
        else Box(Modifier.size(56.dp).clip(MaterialTheme.shapes.medium)) {
            if (cover != null && cover.key.isNotEmpty()) RemoteImage(model.client, model.api.thumbPath(cover.key, app.ownwing.photos.PhotosAPI.Size.SMALL), Modifier.fillMaxSize(), placeholder = colorOf(cover.color))
            else Box(Modifier.fillMaxSize().background(c.surfaceContainerHigh))
        }
        Text(title, style = MaterialTheme.typography.bodyLarge, color = if (tonal) c.primary else c.onSurface, maxLines = 1)
    }
}

/** A name typed in a dialog (a new album, a rename). */
@Composable
fun NameDialog(title: String, initial: String = "", confirm: String = t("android.photos.save", "Save"), onDismiss: () -> Unit, onDone: (String) -> Unit) {
    var text by remember { mutableStateOf(initial) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = { OutlinedTextField(text, { text = it }, singleLine = true) },
        confirmButton = { TextButton(onClick = { if (text.isNotBlank() || initial.isNotBlank()) onDone(text.trim()) }) { Text(confirm) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text(t("android.photos.cancel", "Cancel")) } },
    )
}
