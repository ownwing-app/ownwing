package app.ownwing.photos.ui

import android.Manifest
import android.os.Build
import android.provider.MediaStore
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.ownwing.app.AppModel
import app.ownwing.core.appLocale
import app.ownwing.core.t
import app.ownwing.photos.BackupAlert
import app.ownwing.photos.BackupDevice
import app.ownwing.photos.BackupFix
import app.ownwing.photos.BackupGate
import app.ownwing.photos.BackupItemState
import app.ownwing.photos.BackupSettings
import app.ownwing.photos.BackupText
import app.ownwing.photos.FamilyRules
import app.ownwing.photos.FileHash
import app.ownwing.photos.FreeUpCandidate
import app.ownwing.photos.FreeUpOptions
import app.ownwing.photos.FreeUpPlan
import app.ownwing.photos.FreeUpRules
import app.ownwing.photos.LocalAsset
import app.ownwing.photos.Person
import app.ownwing.photos.backup.BackupItem
import app.ownwing.photos.backup.BackupScheduler
import app.ownwing.photos.backup.BackupStatus
import app.ownwing.photos.backup.PhotosBackend
import app.ownwing.photos.backup.backupConditions
import app.ownwing.photos.backup.hasMediaAccess
import app.ownwing.ui.AlertDialog
import app.ownwing.ui.Bird
import app.ownwing.ui.Button
import app.ownwing.ui.FilterChip
import app.ownwing.ui.FloorScene
import app.ownwing.ui.InkButton
import app.ownwing.ui.LoadingState
import app.ownwing.ui.MaxSteps
import app.ownwing.ui.Steps
import app.ownwing.ui.Meter
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingSwitch
import app.ownwing.ui.OwnWingTile
import app.ownwing.ui.PlainIcon
import app.ownwing.ui.room
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

internal fun mediaPermissions(): Array<String> =
    if (Build.VERSION.SDK_INT >= 33) arrayOf(Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VIDEO, Manifest.permission.ACCESS_MEDIA_LOCATION)
    else if (Build.VERSION.SDK_INT >= 29) arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE, Manifest.permission.ACCESS_MEDIA_LOCATION)
    else arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE, Manifest.permission.WRITE_EXTERNAL_STORAGE)

@Composable
private fun Toggle(title: String, checked: Boolean, last: Boolean = false, icon: ImageVector? = null, onChange: (Boolean) -> Unit) {
    OwnWingRow(title, icon = icon?.let { i -> { PlainIcon(i) } }, onClick = { onChange(!checked) }, trailing = { OwnWingSwitch(checked, onChange) })
}

/**
 * Where backup stands, under the top bar: a soft card with the state, a meter while it runs, and its actions.
 * With an [alert] (backup off or failing) it turns red (the theme's error container) and says the alert's words.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun BackupStatusPill(
    title: String, detail: String, progress: Float?, current: String?, warning: String?,
    modifier: Modifier = Modifier, running: Boolean = false, alert: BackupAlert? = null, onClick: (() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit = {},
) {
    val c = MaterialTheme.colorScheme
    val container = if (alert != null) c.errorContainer else c.primaryContainer
    val ink = if (alert != null) c.onErrorContainer else c.onPrimaryContainer
    Column(
        modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp).clip(MaterialTheme.shapes.extraLarge).background(container)
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier).padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Icon(if (alert != null) Sym.Warning else if (running) Sym.CloudSync else Sym.CloudDone, null, tint = ink)
            Text(alert?.title ?: title, color = ink, style = MaterialTheme.typography.titleMedium, modifier = Modifier.weight(1f))
        }
        if (progress != null) Meter(progress, Modifier.fillMaxWidth(), track = c.surface)
        if (current != null) Text(current, color = ink, style = MaterialTheme.typography.bodySmall, maxLines = 1)
        Text(alert?.detail ?: detail, color = ink, style = MaterialTheme.typography.bodyMedium)
        if (warning != null) Text(warning, color = ink, style = MaterialTheme.typography.labelLarge)
        content()
    }
}

/** The button of an alert's fix (none for OPEN: the card itself opens the Backup page). */
@Composable
fun BackupFixButton(alert: BackupAlert, onFix: (BackupFix) -> Unit) {
    val label = when (alert.fix) {
        BackupFix.TURN_ON -> t("android.photos.alert.fix_turn_on", "Turn on")
        BackupFix.SIGN_IN -> t("android.photos.alert.fix_sign_in", "Sign in again")
        BackupFix.ALLOW_ACCESS -> t("android.photos.alert.fix_allow", "Allow access")
        BackupFix.RETRY -> t("android.photos.alert.fix_retry", "Try again")
        BackupFix.OPEN -> return
    }
    val c = MaterialTheme.colorScheme
    Button(onClick = { onFix(alert.fix) }, colors = ButtonDefaults.buttonColors(containerColor = c.error, contentColor = c.onError)) { Text(label) }
}

/** What Photos' screens know about backup's health: the alert (null when fine) and what its fix does. */
class BackupAlertState(val alert: BackupAlert?, val fix: (BackupFix) -> Unit)

/** Backup's alert for the card on Home and the Backup page, and the fix's steps (the permission first, then the settings). */
@Composable
fun rememberBackupAlert(model: PhotosModel, push: Push): BackupAlertState {
    val ctx = LocalContext.current
    val b = remember { PhotosBackend.get(ctx) }
    val health by BackupStatus.health.collectAsState()
    var access by remember { mutableStateOf(hasMediaAccess(ctx)) }
    var revision by remember { mutableStateOf(0) }
    var enableAfter by remember { mutableStateOf(false) }
    fun enable() {
        val s = b.backupPrefs.settings.copy(enabled = true, onboarded = true, pausedUntil = null)
        b.backupPrefs.settings = s
        BackupScheduler.apply(ctx, s)
        BackupScheduler.runNow(ctx, s)
        revision++
    }
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) {
        access = hasMediaAccess(ctx)
        if (enableAfter) { enableAfter = false; enable() }
    }
    val settings = remember(health, revision, access) { b.backupPrefs.settings }
    val gate = BackupGate.of(settings, backupConditions(ctx, b).copy(access = access))
    val alert = BackupAlert.of(settings, gate, health.lastError, b.backupPrefs.lastBackup)
    return BackupAlertState(alert) { fix ->
        when (fix) {
            BackupFix.TURN_ON -> if (access) enable() else { enableAfter = true; permission.launch(mediaPermissions()) }
            BackupFix.SIGN_IN -> model.fail(app.ownwing.core.ApiError.Unauthorized("session ended"))
            BackupFix.ALLOW_ACCESS -> permission.launch(mediaPermissions())
            BackupFix.OPEN -> push(PhotosPlace.Backup)
            BackupFix.RETRY -> {
                b.backupPrefs.lastError = null
                BackupStatus.health.value = BackupStatus.health.value.copy(lastError = null)
                BackupScheduler.runNow(ctx, settings)
            }
        }
    }
}

/** The red card at the top of Photos' Home: only when backup is off or failing. */
@Composable
fun BackupAlertCard(state: BackupAlertState, push: Push) {
    val alert = state.alert ?: return
    BackupStatusPill("", "", null, null, null, alert = alert, onClick = if (alert.fix == BackupFix.OPEN) ({ push(PhotosPlace.Backup) }) else null) {
        BackupFixButton(alert, state.fix)
    }
}

/** After sign-in, when backup is off: asks once, and "Turn on" runs the Backup screen's permission flow. */
@Composable
fun BackupPromptDialog(app: AppModel) {
    val ctx = LocalContext.current
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { app.enableBackup() }
    if (!app.askBackup) return
    AlertDialog(
        onDismissRequest = { app.askBackup = false },
        icon = { Icon(Sym.Backup, null) },
        title = { Text(t("android.photos.prompt.title", "Back up this phone's photos?")) },
        text = { Text(t("android.photos.prompt.text", "Your photos and videos go to your own server, even when OwnWing is closed. Deleting a photo here never deletes it there.")) },
        confirmButton = { TextButton(onClick = { if (hasMediaAccess(ctx)) app.enableBackup() else permission.launch(mediaPermissions()) }) { Text(t("android.photos.prompt.turn_on", "Turn on")) } },
        dismissButton = { TextButton(onClick = { app.askBackup = false }) { Text(t("android.photos.prompt.not_now", "Not now")) } },
    )
}

/** Photos › Backup: this phone's camera roll to your server, by itself (the iPhone's `BackupScreens`). */
@Composable
fun BackupScreen(model: PhotosModel, push: Push, back: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val ctx = LocalContext.current
    val b = remember { PhotosBackend.get(ctx) }
    val scope = rememberCoroutineScope()
    var settings by remember { mutableStateOf(b.backupPrefs.settings) }
    var counts by remember { mutableStateOf(b.store.counts()) }
    var devices by remember { mutableStateOf<List<BackupDevice>>(emptyList()) }
    var folders by remember { mutableStateOf<List<Pair<String, Int>>?>(null) }
    var pickFolders by remember { mutableStateOf(false) }
    var renaming by remember { mutableStateOf<BackupDevice?>(null) }
    var access by remember { mutableStateOf(hasMediaAccess(ctx)) }
    val progress by BackupStatus.progress.collectAsState()
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { access = hasMediaAccess(ctx) }
    var goneCount by remember { mutableStateOf(0) }
    LaunchedEffect(model.version) { goneCount = b.backupPrefs.deviceId?.let { d -> runCatching { b.session { b.api.backupGone(d) }.map { it.key }.distinct().size }.getOrNull() } ?: 0 }

    fun change(s: BackupSettings) { settings = s; b.backupPrefs.settings = s; BackupScheduler.apply(ctx, s) }
    LaunchedEffect(progress.running, model.version) {
        counts = b.store.counts()
        runCatching { devices = model.api.backupOverview().devices }.onFailure { model.fail(it) }
    }

    val gate = BackupGate.of(settings, backupConditions(ctx, b).copy(access = access))
    val done = counts[BackupItemState.DONE] ?: 0
    val waiting = (counts[BackupItemState.QUEUED] ?: 0) + (counts[BackupItemState.UPLOADING] ?: 0) + (counts[BackupItemState.VERIFYING] ?: 0)
    val failed = counts[BackupItemState.FAILED] ?: 0

    val statusTitle = when {
        progress.running -> t("android.photos.backup.running", "Backing up…")
        !gate.canRun -> gate.reason()
        waiting > 0 -> t("android.photos.backup.waiting", "{n, plural, one {# photo waiting} other {# photos waiting}}", mapOf("n" to waiting))
        else -> t("android.photos.backup.safe", "Everything is on your server")
    }
    val alertState = rememberBackupAlert(model, push)
    val health by BackupStatus.health.collectAsState()
    val statusDetail = t("android.photos.backup.counts", "{done} backed up", mapOf("done" to done)) + (b.backupPrefs.lastBackup?.let { " · " + java.text.DateFormat.getDateTimeInstance(java.text.DateFormat.SHORT, java.text.DateFormat.SHORT).format(java.util.Date(it)) } ?: "")
    PhotosScreen(t("android.photos.backup", "Backup"), back) {
        BackupPage(
            model, settings, statusTitle, statusDetail, progress.running, if (progress.running && progress.total > 0) progress.done.toFloat() / progress.total else null, progress.current,
            listOfNotNull(
                if (failed > 0) t("android.photos.backup.failed", "{n, plural, one {# photo will be tried again} other {# photos will be tried again}}", mapOf("n" to failed)) else null,
                health.lastError?.takeIf { it != alertState.alert?.detail },
            ).joinToString("\n").ifEmpty { null },
            access, goneCount, devices, push,
            onChange = ::change,
            onEnable = { on ->
                if (on && !access) permission.launch(mediaPermissions())
                change(settings.copy(enabled = on, onboarded = true, pausedUntil = null))
                if (on) BackupScheduler.runNow(ctx, settings.copy(enabled = true))
            },
            onAllow = { permission.launch(mediaPermissions()) },
            onNow = { BackupScheduler.runNow(ctx, settings) },
            onFolders = { pickFolders = true; scope.launch { folders = withContext(Dispatchers.IO) { b.media.folders() } } },
            onDevice = { renaming = it },
            alert = alertState.alert, home = if (progress.running && progress.total > 0) progress.done to progress.total else null,
            onFix = { fix -> alertState.fix(fix); settings = b.backupPrefs.settings },
        )
    }
    if (pickFolders) FolderPicker(folders, settings.folders, { pickFolders = false }) { change(settings.copy(folders = it)); pickFolders = false }
    renaming?.let { d ->
        var name by remember(d.id) { mutableStateOf(d.name) }
        AlertDialog(
            onDismissRequest = { renaming = null },
            title = { Text(d.folder) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    androidx.compose.material3.OutlinedTextField(name, { name = it }, singleLine = true, label = { Text(t("android.photos.backup.device_name", "Name")) })
                    TextButton(onClick = { renaming = null; model.act { model.api.updateBackupDevice(d.id, paused = !d.paused); model.bump() } }) { Text(if (d.paused) t("android.photos.backup.resume", "Resume") else t("android.photos.backup.pause", "Pause")) }
                    TextButton(onClick = { renaming = null; model.act { model.api.forgetBackupDevice(d.id); if (d.id == b.backupPrefs.deviceId) b.backupPrefs.deviceId = null; model.bump() } }) { Text(t("android.photos.backup.forget", "Forget"), color = p.error) }
                }
            },
            confirmButton = { TextButton(onClick = { renaming = null; if (name.isNotBlank() && name != d.name) model.act { model.api.updateBackupDevice(d.id, name = name.trim()); model.bump() } }) { Text(t("android.photos.save", "Save")) } },
            dismissButton = { TextButton(onClick = { renaming = null }) { Text(t("android.photos.cancel", "Cancel")) } },
        )
    }
}

/** The backup page: Bill with how many photos are [home] of how many while it runs, else the status card; then the settings as segmented groups. State comes in, changes go out. */
@Composable
fun BackupPage(
    model: PhotosModel, settings: BackupSettings, statusTitle: String, statusDetail: String, running: Boolean, progress: Float?, current: String?, warning: String?,
    access: Boolean, goneCount: Int, devices: List<BackupDevice>, push: Push,
    onChange: (BackupSettings) -> Unit, onEnable: (Boolean) -> Unit, onAllow: () -> Unit, onNow: () -> Unit, onFolders: () -> Unit, onDevice: (BackupDevice) -> Unit,
    alert: BackupAlert? = null, onFix: (BackupFix) -> Unit = {}, home: Pair<Int, Int>? = null,
) {
    val now = System.currentTimeMillis()
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = 24.dp)) {
        if (alert != null) BackupStatusPill(statusTitle, statusDetail, progress, current, warning, running = running, alert = alert) {
            BackupFixButton(alert, onFix)
        }
        else if (settings.enabled && home != null) FloorScene(Bird.Bill, Modifier.padding(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 8.dp)) {
            val (done, total) = home
            val on = LocalContentColor.current
            Text(java.text.NumberFormat.getIntegerInstance(appLocale).format(done), style = MaterialTheme.typography.displayLarge, color = on)
            Text(t("android.photos.backup.home", "of {total, plural, one {# photo is home} other {# photos are home}}", mapOf("total" to total)), style = MaterialTheme.typography.titleLarge, color = on, textAlign = TextAlign.Center)
            if (total <= MaxSteps) Steps(done, total, Modifier.padding(vertical = 12.dp), color = MaterialTheme.room.ink)
            else Meter(done.toFloat() / total, Modifier.padding(vertical = 12.dp).fillMaxWidth(), track = MaterialTheme.colorScheme.surface, color = MaterialTheme.room.ink)
            if (current != null) Text(current, color = on, style = MaterialTheme.typography.bodySmall, maxLines = 1)
            if (warning != null) Text(warning, color = on, style = MaterialTheme.typography.labelLarge, textAlign = TextAlign.Center)
            InkButton(t("android.photos.backup.pause_hour", "Pause for an hour"), { onChange(settings.copy(pausedUntil = now + 3600_000)) }, icon = Sym.Pause)
        }
        else if (settings.enabled) BackupStatusPill(statusTitle, statusDetail, progress, current, warning, running = running) {
            if (!access) FilledTonalButton(onClick = onAllow) { Text(t("android.photos.backup.allow", "Allow access to photos")) }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = onNow, enabled = !running) { Text(t("android.photos.backup.now", "Back up now")) }
                if (settings.isPaused(now)) FilledTonalButton(onClick = { onChange(settings.copy(pausedUntil = null)) }) { Text(t("android.photos.backup.resume", "Resume")) }
                else FilledTonalButton(onClick = { onChange(settings.copy(pausedUntil = now + 3600_000)) }) { Text(t("android.photos.backup.pause_hour", "Pause for an hour")) }
            }
        }
        Column(Modifier.padding(horizontal = 16.dp)) {
            OwnWingGroup(footer = t("android.photos.backup.footer", "New photos and videos go to your server by themselves, on Wi-Fi unless you say otherwise. Nothing is deleted from this phone.")) {
                Toggle(t("android.photos.backup.on", "Back up this phone"), settings.enabled, icon = Sym.Backup, onChange = onEnable)
            }
            if (goneCount > 0) OwnWingGroup(t("android.photos.activity", "Activity")) {
                OwnWingRow(t("android.photos.deleted_in_photos", "Deleted in OwnWing Photos"), value = "$goneCount", icon = { PlainIcon(Sym.DeleteSweep) }, onClick = { push(PhotosPlace.DeletedInPhotos) })
            }
            OwnWingGroup(t("android.photos.backup.what", "What to back up")) {
                Toggle(t("android.photos.backup.photos", "Photos"), settings.photos, icon = Sym.Image) { onChange(settings.copy(photos = it)) }
                Toggle(t("android.photos.backup.videos", "Videos"), settings.videos, icon = Sym.Videocam) { onChange(settings.copy(videos = it)) }
                OwnWingRow(
                    t("android.photos.backup.folders", "Folders"), icon = { PlainIcon(Sym.Folder) },
                    value = if (settings.folders.isEmpty()) t("android.photos.backup.all_folders", "All") else "${settings.folders.size}", onClick = onFolders,
                )
            }
            OwnWingGroup(t("android.photos.backup.when", "When")) {
                Toggle(t("android.photos.backup.cellular", "Use mobile data"), settings.cellular, icon = Sym.SignalCellularAlt) { onChange(settings.copy(cellular = it)) }
                if (settings.cellular) Toggle(t("android.photos.backup.cellular_videos", "Videos on mobile data"), settings.cellularVideos, icon = Sym.Videocam) { onChange(settings.copy(cellularVideos = it)) }
                Toggle(t("android.photos.backup.charging", "Only while charging"), settings.chargingOnly, icon = Sym.BatteryChargingFull) { onChange(settings.copy(chargingOnly = it)) }
                Toggle(t("android.photos.backup.battery_saver", "Also in Battery Saver"), settings.lowPower, icon = Sym.BatterySaver) { onChange(settings.copy(lowPower = it)) }
            }
            OwnWingGroup {
                if (model.inFamily) OwnWingRow(t("android.photos.family_auto", "Added to the family library by itself"), icon = { PlainIcon(Sym.Group) }, onClick = { push(PhotosPlace.Family) })
                OwnWingRow(t("android.photos.freeup", "Free up space"), icon = { PlainIcon(Sym.CleaningServices) }, onClick = { push(PhotosPlace.FreeUp) })
            }
            if (devices.isNotEmpty()) OwnWingGroup(t("android.photos.backup.devices", "Backed-up devices")) {
                devices.forEach { d ->
                    OwnWingRow(
                        d.name, icon = { PlainIcon(Sym.PhoneAndroid) },
                        value = if (d.paused) t("android.photos.backup.paused", "Paused") else t("android.photos.backup.device_count", "{n} backed up", mapOf("n" to d.backed_up)), onClick = { onDevice(d) },
                    )
                }
            }
        }
    }
}

@Composable
private fun FolderPicker(folders: List<Pair<String, Int>>?, chosen: List<String>, dismiss: () -> Unit, done: (List<String>) -> Unit) {
    var picked by remember { mutableStateOf(chosen.toSet()) }
    AlertDialog(
        onDismissRequest = dismiss,
        title = { Text(t("android.photos.backup.folders", "Folders")) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                Text(t("android.photos.backup.folders_note", "Pick none to back up everything."), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
                if (folders == null) LoadingState()
                folders?.forEach { (name, n) ->
                    Row(Modifier.fillMaxWidth().clickable { picked = if (name in picked) picked - name else picked + name }, verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                        Checkbox(name in picked, { picked = if (it) picked + name else picked - name })
                        Text("$name ($n)", color = MaterialTheme.colorScheme.onSurface)
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = { done(picked.toList()) }) { Text(t("android.photos.save", "Save")) } },
        dismissButton = { TextButton(onClick = dismiss) { Text(t("android.photos.cancel", "Cancel")) } },
    )
}

/**
 * Free up space: delete from this phone what the server already holds. A photo goes only when this
 * phone's record says it is backed up, you didn't ask to keep it, its file was hashed as it is now,
 * and the server confirms right now that its library holds that file (`POST /api/backup/verify`).
 */
@Composable
fun FreeUpScreen(model: PhotosModel, back: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val ctx = LocalContext.current
    val b = remember { PhotosBackend.get(ctx) }
    val scope = rememberCoroutineScope()
    var options by remember { mutableStateOf(b.backupPrefs.freeUp) }
    var checking by remember { mutableStateOf(false) }
    var plan by remember { mutableStateOf<FreeUpPlan?>(null) }
    var assets by remember { mutableStateOf<Map<String, LocalAsset>>(emptyMap()) }
    var note by remember { mutableStateOf<String?>(null) }
    var deleting by remember { mutableStateOf(false) }

    fun finish(deleted: List<String>) {
        deleted.forEach { b.store.remove(it) }
        plan = null; deleting = false
        model.say(t("android.photos.freeup.done", "{n, plural, one {# item deleted from this phone} other {# items deleted from this phone}}", mapOf("n" to deleted.size)))
    }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.StartIntentSenderForResult()) { r ->
        if (r.resultCode == android.app.Activity.RESULT_OK) finish(plan?.keys.orEmpty()) else deleting = false
    }

    fun check() {
        checking = true; note = null; plan = null
        scope.launch {
            try {
                val result = withContext(Dispatchers.IO) { analyse(b, options) }
                plan = result.first; assets = result.second
                if (result.first.isEmpty) note = t("android.photos.freeup.nothing_to_free", "Nothing can be freed up right now.")
            } catch (e: kotlinx.coroutines.CancellationException) { throw e }
            catch (e: Exception) { model.fail(e) }
            checking = false
        }
    }

    fun delete(pl: FreeUpPlan) {
        deleting = true
        val uris = pl.keys.mapNotNull { assets[it]?.let { a -> b.media.uri(a) } }
        if (Build.VERSION.SDK_INT >= 30) {
            val pi = MediaStore.createDeleteRequest(ctx.contentResolver, uris)
            launcher.launch(IntentSenderRequest.Builder(pi.intentSender).build())
        } else {
            val removed = pl.keys.filter { k -> assets[k]?.let { a -> runCatching { ctx.contentResolver.delete(b.media.uri(a), null, null) > 0 }.getOrDefault(false) } == true }
            finish(removed)
        }
    }

    PhotosScreen(t("android.photos.freeup", "Free up space"), back) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 24.dp)) {
            Text(t("android.photos.freeup.intro", "Deletes from this phone only what your server confirms it holds, right now. Everything else stays."), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(horizontal = 4.dp).padding(bottom = 16.dp))
            OwnWingGroup(t("android.photos.freeup.keep", "Keep on this phone")) {
                OwnWingTile {
                    Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        FreeUpOptions.dayChoices.forEach { d ->
                            val on = options.keepDays == d
                            FilterChip(on, { options = options.copy(keepDays = d); b.backupPrefs.freeUp = options; plan = null }, label = { Text(if (d == 0) t("android.photos.freeup.nothing_recent", "None") else t("android.photos.freeup.days", "{n} days", mapOf("n" to d))) })
                        }
                    }
                }
                Toggle(t("android.photos.freeup.favorites", "Favorites"), options.keepFavorites, last = true) { options = options.copy(keepFavorites = it); b.backupPrefs.freeUp = options; plan = null }
            }
            Button(onClick = { check() }, enabled = !checking && !deleting, modifier = Modifier.fillMaxWidth().padding(top = 8.dp)) { Text(if (checking) t("android.photos.freeup.checking", "Asking your server…") else t("android.photos.freeup.check", "Check what can go")) }
            if (checking) Meter(null, Modifier.fillMaxWidth().padding(top = 16.dp))
            note?.let { Text(it, color = p.onSurfaceVariant, modifier = Modifier.padding(top = 12.dp)) }
            plan?.let { pl ->
                if (!pl.isEmpty) {
                    Text(t("android.photos.freeup.summary", "{n, plural, one {# item} other {# items}}, {size}", mapOf("n" to pl.count, "size" to BackupText.bytes(pl.bytes))), color = p.onSurface, style = MaterialTheme.typography.titleLarge, modifier = Modifier.padding(top = 20.dp, start = 4.dp))
                    Button(onClick = { delete(pl) }, enabled = !deleting, modifier = Modifier.fillMaxWidth().padding(top = 8.dp), colors = androidx.compose.material3.ButtonDefaults.buttonColors(containerColor = p.error)) {
                        Text(t("android.photos.freeup.button", "Free up {size}", mapOf("size" to BackupText.bytes(pl.bytes))))
                    }
                }
                pl.kept.forEach { (reason, n) -> Text(FreeUpRules.reasonText(reason, n), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(top = 4.dp, start = 4.dp)) }
            }
        }
    }
}

/** What may leave the phone: this phone's record, the person's choices, the file's hash as it is now, then the server's say. */
private suspend fun analyse(b: PhotosBackend, o: FreeUpOptions): Pair<FreeUpPlan, Map<String, LocalAsset>> {
    val settings = b.backupPrefs.settings
    val states = b.store.all()
    val device = b.backupPrefs.deviceId ?: return FreeUpPlan() to emptyMap()
    val gone = runCatching { b.session { b.api.backupGone(device) } }.getOrDefault(emptyList()).map { it.key }.toSet()
    val all = b.media.scan()
    val candidates = mutableListOf<FreeUpCandidate>()
    for (a in all) {
        val s: BackupItem? = states[a.key]
        var c = FreeUpCandidate(a, s?.state, null, a.key in gone)
        if (FreeUpRules.prefilter(c, settings, o) != null) { candidates += c; continue }
        // read the file's hash again unless the one on record is of this very file
        val hash = if (s?.sha256 != null && s.size == a.size && s.modified == a.modified) FileHash(s.size, s.sha256, s.modified)
        else runCatching { FileHash(a.size, app.ownwing.photos.BackupDigest.hex(b.media.sha256(a)), a.modified) }.getOrNull()
        c = c.copy(hash = hash)
        candidates += c
    }
    val questions = candidates.mapNotNull { c -> if (FreeUpRules.prefilter(c, settings, o) == null) FreeUpRules.question(c) else null }
    val held = mutableMapOf<String, List<Boolean>>()
    for (batch in questions.chunked(500)) held += b.session { b.api.verifyBackup(device, batch) }
    return FreeUpRules.plan(candidates, held, settings, o) to all.associateBy { it.key }
}

/** The family library's auto-add rules: photos the phone's backup sends there by itself. */
@android.annotation.SuppressLint("MissingPermission")
@Composable
fun FamilyRulesScreen(model: PhotosModel, back: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val ctx = LocalContext.current
    var rules by remember { mutableStateOf<FamilyRules?>(null) }
    var people by remember { mutableStateOf<List<Person>>(emptyList()) }
    LaunchedEffect(Unit) {
        runCatching { rules = model.api.familyRules(); people = model.api.people().filter { !it.name.isNullOrEmpty() } }.onFailure { model.fail(it) }
    }
    val locate = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        if (ok) {
            val lm = ctx.getSystemService(android.location.LocationManager::class.java)
            val loc = runCatching { lm.getProviders(true).mapNotNull { lm.getLastKnownLocation(it) }.maxByOrNull { it.time } }.getOrNull()
            if (loc != null) rules = rules?.copy(home = FamilyRules.Home(loc.latitude, loc.longitude, rules?.home?.radius_m ?: 200.0))
            else model.say(t("android.photos.family.no_location", "This phone has no location yet. Try again outside."))
        }
    }
    fun save(r: FamilyRules) { rules = r; model.act { rules = model.api.setFamilyRules(r) } }
    PhotosScreen(t("android.photos.family_auto", "Added to the family library by itself"), back) {
        val r = rules
        if (r == null) { LoadingState(Modifier.fillMaxSize()); return@PhotosScreen }
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
            OwnWingGroup(footer = t("android.photos.family.footer", "Photos your phone's backup sends go to the family library when they were taken at home, or show one of the people you choose.")) {
                Toggle(t("android.photos.family.on", "Add to the family library"), r.on, last = true) { save(r.copy(on = it)) }
            }
            if (r.on) {
                OwnWingGroup(t("android.photos.family.home", "Home")) {
                    OwnWingRow(
                        if (r.home == null) t("android.photos.family.set_home", "Use this phone's location as home") else String.format("%.4f, %.4f", r.home.lat, r.home.lon), onClick = { locate.launch(Manifest.permission.ACCESS_COARSE_LOCATION) },
                    )
                    r.home?.let { h ->
                        Column(Modifier.padding(16.dp)) {
                            Text(t("android.photos.family.radius", "Within {m} m", mapOf("m" to h.radius_m.toInt())), color = p.onSurface, style = MaterialTheme.typography.bodyLarge)
                            Slider(h.radius_m.toFloat(), { save(r.copy(home = h.copy(radius_m = it.toDouble()))) }, valueRange = 50f..2000f)
                            TextButton(onClick = { save(r.copy(home = null)) }) { Text(t("android.photos.family.clear_home", "Remove home"), color = p.error) }
                        }
                    }
                }
                OwnWingGroup(t("android.photos.family.people", "People")) {
                    people.forEachIndexed { i, person ->
                        val on = person.id in r.people
                        OwnWingRow(person.name ?: "", onClick = { save(r.copy(people = if (on) r.people - person.id else r.people + person.id)) }, trailing = { Checkbox(on, { save(r.copy(people = if (on) r.people - person.id else r.people + person.id)) }) })
                    }
                }
            }
        }
    }
}
