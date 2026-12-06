package app.ownwing.photos.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.background
import androidx.compose.material3.Icon
import androidx.compose.ui.Alignment
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.material3.FilledTonalButton
import app.ownwing.ui.EmptyState
import app.ownwing.ui.LoadingState
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingRow
import android.os.Build
import android.provider.MediaStore
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.core.t
import app.ownwing.photos.BackupGone
import app.ownwing.photos.BackupItemState
import app.ownwing.photos.GoneRules
import app.ownwing.photos.backup.BackupScheduler
import app.ownwing.photos.backup.PhotosBackend
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Deleted in Photos (the iPhone's `DeletedInPhotosSheet`): photos this phone backed up, then
 * deleted in Photos (its trash, emptied, or missing). Back up again restores what is in Photos'
 * trash and sends the rest once more; Delete from this phone too asks Android to confirm.
 * Free up space never counts or deletes them.
 */
@Composable
fun DeletedInPhotosScreen(model: PhotosModel, back: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val ctx = LocalContext.current
    val b = remember { PhotosBackend.get(ctx) }
    var list by remember { mutableStateOf<List<GoneRules.Photo>?>(null) }
    var uris by remember { mutableStateOf<Map<String, android.net.Uri>>(emptyMap()) }
    var busy by remember { mutableStateOf(false) }

    suspend fun load() {
        val device = b.backupPrefs.deviceId
        val gone: List<BackupGone.Item> = if (device == null) emptyList() else b.session { b.api.backupGone(device) }
        val states = b.store.all()
        list = GoneRules.photos(gone, states.mapValues { it.value.name })
        uris = withContext(Dispatchers.IO) { b.media.scan().filter { a -> gone.any { it.key == a.key } }.associate { it.key to b.media.uri(it) } }
    }
    LaunchedEffect(model.version) { try { load() } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { model.fail(e); list = emptyList() } }

    fun finishDelete(keys: List<String>) {
        keys.forEach { b.store.remove(it) }
        busy = false
        model.say(t("android.photos.freeup.done", "{n, plural, one {# item deleted from this phone} other {# items deleted from this phone}}", mapOf("n" to keys.size)))
        model.bump()
    }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.StartIntentSenderForResult()) { r ->
        if (r.resultCode == android.app.Activity.RESULT_OK) finishDelete(list.orEmpty().map { it.key }) else busy = false
    }

    val items = list
    PhotosScreen(t("android.photos.deleted_in_photos", "Deleted in OwnWing Photos"), back) {
        if (items == null) { LoadingState(Modifier.fillMaxSize()); return@PhotosScreen }
        if (items.isEmpty()) { EmptyState(Sym.DeleteSweep, t("android.photos.deleted_in_photos", "Deleted in OwnWing Photos"), t("android.photos.deleted_note", "These are on your phone but no longer in OwnWing Photos: in the OwnWing Photos trash, or deleted. Free up space leaves them alone."), Modifier.fillMaxSize()); return@PhotosScreen }
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(t("android.photos.deleted_note", "These are on your phone but no longer in OwnWing Photos: in the OwnWing Photos trash, or deleted. Free up space leaves them alone."), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(horizontal = 4.dp))
            run {
                val trash = items.count { it.inTrash }
                Text(GoneRules.summary(items.size, trash), color = p.onSurfaceVariant, style = MaterialTheme.typography.titleSmall, modifier = Modifier.padding(horizontal = 4.dp))
                OwnWingGroup {
                    items.take(60).forEach { g ->
                        OwnWingRow(
                            g.name, value = if (g.inTrash) t("android.photos.in_trash", "In trash") else t("android.photos.deleted", "Deleted"),
                            icon = { Box(Modifier.size(48.dp).clip(MaterialTheme.shapes.medium).background(p.surfaceContainerHigh), contentAlignment = Alignment.Center) { Icon(if (g.inTrash) Sym.Delete else Sym.DeleteSweep, null, tint = p.onSurfaceVariant) } },
                        )
                    }
                }
                if (items.size > 60) Text(t("android.photos.and_n_more", "and {n} more", mapOf("n" to items.size - 60)), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(horizontal = 4.dp))
                Text(
                    if (trash > 0) t("android.photos.backup_again_trash", "Back up again puts what is in the OwnWing Photos trash back in its folder and sends the others to your server once more.")
                    else t("android.photos.backup_again", "Back up again sends them to your server once more."),
                    color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(horizontal = 4.dp),
                )
                Text(t("android.photos.delete_from_phone_too_note", "Delete from this phone too: Android asks you to confirm."), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(horizontal = 4.dp))
                if (items.isNotEmpty()) {
                    Button(onClick = {
                        busy = true
                        model.act {
                            try {
                                val trashed = items.mapNotNull { it.asset }
                                if (trashed.isNotEmpty()) b.session { b.api.restore(trashed) }
                                for (g in items.filter { it.asset == null }) b.store.update(g.key) { it.copy(state = BackupItemState.QUEUED, gone = GoneRules.AGAIN, attempts = 0, nextTry = 0, error = null, serverAsset = null) }
                                BackupScheduler.runNow(ctx, b.backupPrefs.settings.copy(enabled = true))
                                model.bump(); model.say(t("android.photos.backing_up_again", "Backing them up again")); back()
                            } finally { busy = false }
                        }
                    }, enabled = !busy, modifier = Modifier.fillMaxWidth()) { Text(t("android.photos.back_up_again", "Back up again")) }
                    FilledTonalButton(onClick = {
                        val found = items.mapNotNull { uris[it.key] }
                        if (found.isEmpty()) { finishDelete(items.map { it.key }); return@FilledTonalButton }
                        busy = true
                        if (Build.VERSION.SDK_INT >= 30) launcher.launch(IntentSenderRequest.Builder(MediaStore.createDeleteRequest(ctx.contentResolver, found).intentSender).build())
                        else finishDelete(items.filter { g -> uris[g.key]?.let { runCatching { ctx.contentResolver.delete(it, null, null) > 0 }.getOrDefault(false) } == true }.map { it.key })
                    }, enabled = !busy, modifier = Modifier.fillMaxWidth()) { Text(t("android.photos.delete_from_phone_too", "Delete from this phone too"), color = p.error) }
                }
            }
        }
    }
}
