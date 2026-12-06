package app.ownwing.photos.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.core.t
import app.ownwing.photos.MaybeFace
import app.ownwing.photos.Person
import app.ownwing.photos.assignFace
import app.ownwing.photos.faceIsNot
import app.ownwing.photos.maybeFaces
import app.ownwing.ui.symbols.Sym

/** "Maybe <name> too": unassigned faces that look like this person, to confirm or reject one by one (the iPhone's `maybeRow`). */
@Composable
fun MaybeRow(model: PhotosModel, person: Person, displayName: String) {
    val p = MaterialTheme.colorScheme
    var maybe by remember(person.id) { mutableStateOf<List<MaybeFace>>(emptyList()) }
    LaunchedEffect(person.id, model.version) { maybe = runCatching { model.api.maybeFaces(person.id) }.getOrDefault(emptyList()) }
    if (maybe.isEmpty()) return
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(t("android.photos.maybe_too", "Maybe {name} too", mapOf("name" to displayName)), color = p.onSurface, style = MaterialTheme.typography.titleMedium, modifier = Modifier.weight(1f))
            TextButton(onClick = {
                val all = maybe
                model.act { all.forEach { model.api.assignFace(it.face, person.id) }; maybe = emptyList(); model.bump() }
            }) { Text(t("android.photos.all_n_are", "All {n} are", mapOf("n" to maybe.size))) }
        }
        LazyRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            items(maybe, key = { it.face }) { c ->
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    RemoteImage(model.client, model.api.facePath(c.face), Modifier.size(72.dp).clip(CircleShape))
                    Row {
                        IconButton(onClick = { model.act { model.api.faceIsNot(c.face, person.id); maybe = maybe.filter { it.face != c.face } } }) { Icon(Sym.Close, t("android.photos.maybe_no", "Not this person"), tint = p.error) }
                        IconButton(onClick = { model.act { model.api.assignFace(c.face, person.id); maybe = maybe.filter { it.face != c.face }; model.bump() } }) { Icon(Sym.Check, t("android.photos.maybe_yes", "This is them"), tint = p.primary) }
                    }
                }
            }
        }
    }
}

/** Who is in a shared album and what each added; the owner removes a person (the iPhone's members list). */
@Composable
fun SharedMembers(model: PhotosModel, albumId: Long, d: app.ownwing.photos.SharedAlbumDetail, owner: Boolean) {
    val p = MaterialTheme.colorScheme
    fun role(r: String) = when (r) { "owner" -> t("android.photos.role.owner", "Owner"); "editor" -> t("android.photos.role.editor", "Contributor"); else -> t("android.photos.role.viewer", "Viewer") }
    @Composable fun row(who: String, seed: String, r: String, added: Int, remove: (() -> Unit)?) = app.ownwing.ui.OwnWingRow(
        who, supporting = if (added > 0) role(r) + " · " + t("android.photos.shared_added", "added {count}", mapOf("count" to added)) else role(r),
        icon = { app.ownwing.ui.Avatar(who, seed) },
        trailing = if (remove != null) ({ IconButton(onClick = remove) { Icon(Sym.Close, t("android.photos.remove_person", "Remove {name}", mapOf("name" to who)), tint = p.error) } }) else null,
    )
    Column(Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
        app.ownwing.ui.OwnWingGroup {
            row(d.name(d.owner) ?: d.owner, d.owner, "owner", d.added[d.owner] ?: 0, null)
            d.grants.forEach { g ->
                val who = if (g.grantee.kind == "family") t("android.photos.family", "Family") else d.name(g.grantee.sub) ?: g.grantee.sub
                row(who, g.grantee.sub, g.role, d.added[g.grantee.sub] ?: 0, if (owner) ({ model.act { model.api.revoke(albumId, g.grantee); model.bump() } }) else null)
            }
        }
    }
}

/** Over a selection in a shared album: remove what you added (the owner removes anyone's). */
@Composable
fun BoxScope.SharedSelectionToolbar(model: PhotosModel, selection: Selection, albumId: Long, d: app.ownwing.photos.SharedAlbumDetail?, owner: Boolean) {
    if (!selection.active || d == null) return
    val me = model.session?.user?.sub
    val mine = selection.ids.filter { id -> owner || d.items.any { it.id == id && it.added_by == me } }
    PhotosToolbar {
        IconButton(enabled = mine.isNotEmpty(), onClick = { model.act { model.api.removeFromShared(albumId, mine); selection.clear(); model.bump() } }) {
            Icon(Sym.Delete, t("android.photos.shared_remove", "Remove from the album"))
        }
    }
}
