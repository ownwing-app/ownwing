package app.ownwing.photos.ui

import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Icon
import app.ownwing.ui.LocalAccountHost
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.lazy.items
import app.ownwing.ui.PlainIcon
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.launch
import app.ownwing.photos.*
import androidx.compose.material3.FilterChip
import androidx.compose.material3.TextButton
import app.ownwing.app.sentence
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.app.AppModel
import app.ownwing.app.HubHooks
import app.ownwing.app.Nav
import app.ownwing.app.Screen
import app.ownwing.core.ModuleID
import app.ownwing.core.t
import app.ownwing.photos.Memory
import app.ownwing.photos.PhotosAPI
import app.ownwing.ui.Card
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup

/**
 * Photos' own Settings (the iPhone's `SettingsScreen`, the web's Settings page), in the web's order
 * and with its titles: you, Browsing, Library, Phone backup, Sorter, Trash and upkeep, Sharing,
 * Appearance, About, Sign out. Every group stays when the server doesn't answer ("…" where its
 * numbers go). Account matters (passcode, devices, language, light or dark) are in Your OwnWing account.
 */
@Composable
fun PhotosSettingsScreen(model: PhotosModel, push: Push, back: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val ctx = androidx.compose.ui.platform.LocalContext.current
    val host = LocalAccountHost.current
    var info by remember { mutableStateOf<SettingsInfo?>(null) }
    var extra by remember { mutableStateOf<SettingsExtra?>(null) }
    var sorter by remember { mutableStateOf<SorterStatus?>(null) }
    var shares by remember { mutableStateOf<List<Share>?>(null) }
    var failed by remember { mutableStateOf<String?>(null) }
    var days by remember { mutableStateOf(30) }
    var hour by remember { mutableStateOf(1) }
    var revoking by remember { mutableStateOf<Share?>(null) }
    var start by remember { mutableStateOf(PhotosPrefs.start(ctx)) }
    var view by remember { mutableStateOf(LibraryView.load(ctx)) }
    var confirmOut by remember { mutableStateOf(false) }
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    val pending = "…"

    suspend fun load() {
        try {
            info = model.api.settings(); extra = model.api.settingsExtra(); failed = null
            days = info!!.trash_days; hour = info!!.nightly_hour; model.trashDays = days
        } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { failed = e.sentence }
        sorter = runCatching { model.api.sorter() }.getOrNull()
        shares = runCatching { model.api.shares() }.getOrNull() ?: shares
    }
    LaunchedEffect(model.version) { load() }

    val s = info
    val lib = s?.library
    fun count(n: Int?) = if (s == null) pending else (n ?: 0).toString()
    fun date(at: Long) = java.time.format.DateTimeFormatter.ofLocalizedDate(java.time.format.FormatStyle.MEDIUM).format(java.time.LocalDateTime.ofEpochSecond(at, 0, java.time.ZoneOffset.UTC))

    PhotosScreen(t("android.photos.settings", "Settings"), back) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 24.dp)) {
            host?.app?.let { am ->
                val person = am.account?.user ?: am.person
                if (person != null) OwnWingGroup {
                    OwnWingRow(person.name, value = "@" + person.username, icon = { app.ownwing.ui.Avatar(person.name, person.sub, 40.dp) }, onClick = { host.nav.push(app.ownwing.app.Screen.Settings(app.ownwing.app.SettingsPage.Profile)) })
                }
            }
            OwnWingGroup(t("android.photos.browsing", "Browsing"), footer = t("android.photos.browsing_note", "On this phone. Photo lists is how the library, folders and albums show their photos at first; each list can still switch.")) {
                Row(Modifier.padding(horizontal = 16.dp, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                    Text(t("android.photos.open_on", "Open on"), color = p.onSurface, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
                    CheckChip(start == "home", { start = "home"; PhotosPrefs.setStart(ctx, "home") }, label = { Text(t("android.photos.tab.home", "Home")) })
                    CheckChip(start == "library", { start = "library"; PhotosPrefs.setStart(ctx, "library") }, label = { Text(t("android.photos.tab.library", "Library")) })
                }
                Row(Modifier.padding(horizontal = 16.dp, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                    Text(t("android.photos.photo_lists", "Photo lists"), color = p.onSurface, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
                    listOf(GridView.Family.STORIES to t("android.photos.view.stories", "Stories"), GridView.Family.GRID to t("android.photos.view.grid", "Grid"), GridView.Family.SQUARES to t("android.photos.view.squares", "Squares"), GridView.Family.LIST to t("android.photos.view.list", "List")).forEach { (f, label) ->
                        CheckChip(view.family == f, { if (view.family != f) { view = GridView.defaultOf(f); LibraryView.save(ctx, view) } }, label = { Text(label) })
                    }
                }
            }
            OwnWingGroup(t("android.photos.settings.library", "Library"), footer = t("android.photos.library_footer", "The real files on your server. Changes made here, in Files, over a network share or in the terminal all land in the same files. New and changed files are picked up by themselves; a full scan double-checks everything. Thumbnails and video copies can be rebuilt; the catalogue holds favourites, albums, people and the history.")) {
                failed?.let { if (s == null) Text(it, color = p.error, modifier = Modifier.padding(16.dp)) }
                OwnWingRow(t("android.photos.count.photos_title", "Photos"), value = count(lib?.photos))
                OwnWingRow(t("android.photos.videos", "Videos"), value = count(lib?.videos))
                OwnWingRow(t("android.photos.tab.people", "People"), value = count(lib?.people))
                OwnWingRow(t("android.photos.albums", "Albums"), value = count(lib?.albums))
                OwnWingRow(t("android.photos.in_the_trash", "In the trash"), value = count(lib?.trashed))
                if ((lib?.missing ?: 0) > 0) OwnWingRow(t("android.photos.missing", "Missing"), value = "${lib?.missing}")
                OwnWingRow(t("android.photos.folder", "Folder"), value = if (s == null) pending else extra?.library?.path ?: t("android.photos.library_folder", "Your library folder"))
                OwnWingRow(t("android.photos.last_full_scan", "Last full scan"), value = if (s == null) pending else lib?.last_scan?.let { Sorting.ago(it) } ?: t("android.photos.never_cap", "Never"))
                val st = extra?.storage
                OwnWingRow(
                    t("android.photos.space_used", "Space used by Photos"),
                    value = if (st == null) pending else BackupText.bytes(st.total),
                )
                if (st != null) Text(t("android.photos.space_breakdown", "{thumbnails} thumbnails · {videos} videos · {catalog} catalogue", mapOf("thumbnails" to BackupText.bytes(st.thumbnails ?: 0), "videos" to BackupText.bytes(st.videos ?: 0), "catalog" to BackupText.bytes(st.catalog ?: 0))), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(start = 16.dp, bottom = 8.dp))
                OwnWingRow(t("android.photos.rescan_now", "Rescan now"), onClick = { model.act { model.api.rescan(); model.say(t("android.photos.rescanning", "Rescanning your library. Changes show up as they are found.")) } })
            }
            if (model.inFamily) OwnWingGroup {
                OwnWingRow(t("android.photos.family_auto", "Added to the family library by itself"), icon = { PlainIcon(Sym.Group) }, onClick = { push(PhotosPlace.Family) })
            }
            OwnWingGroup(t("android.photos.phone_backup", "Phone backup"), footer = t("android.photos.phone_backup_note", "This phone's photos and videos, kept on your server by themselves.")) {
                OwnWingRow(t("android.photos.backup", "Backup"), icon = { PlainIcon(Sym.Backup) }, onClick = { push(PhotosPlace.Backup) })
            }
            sorter?.let { st ->
                OwnWingGroup(t("android.photos.sorter", "Sorter"), footer = t("android.photos.sorter_footer", "Phone backups and other uploads arrive in Camera Uploads; the sorter files them.") + " " + sorterNote(st.mode, desk = false)) {
                    Row(Modifier.padding(horizontal = 16.dp, vertical = 10.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf("active" to t("android.photos.files_uploads", "Files uploads"), "shadow" to t("android.photos.shadow", "Shadow"), "off" to t("android.photos.gate.paused", "Paused")).forEach { (m, label) ->
                            CheckChip(st.mode == m, { model.act { model.api.setSorterMode(m); sorter = model.api.sorter() } }, label = { Text(label) })
                        }
                    }
                }
            }
            OwnWingGroup(t("android.photos.trash_and_upkeep", "Trash and upkeep"), footer = t("android.photos.upkeep_footer", "Kept on the server for everyone using this library. Files in the trash are deleted for good after this long; the trash itself is emptied on its page. Nightly upkeep backs up the catalogue, rescans, empties old trash and prunes backups once a day.")) {
                if (s == null) {
                    OwnWingRow(t("android.photos.keep_deleted", "Keep deleted photos"), value = pending)
                    OwnWingRow(t("android.photos.nightly_upkeep", "Nightly upkeep"), value = pending)
                } else {
                    Text(t("android.photos.keep_deleted", "Keep deleted photos"), color = p.onSurface, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.padding(start = 16.dp, top = 10.dp))
                    androidx.compose.foundation.lazy.LazyRow(contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 16.dp, vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(SettingsText.trashChoices(days)) { d ->
                            CheckChip(days == d, {
                                if (d != days) { days = d; model.trashDays = d; model.act { model.api.setTrashDays(d); model.say(t("android.photos.deleted_kept_days", "{n, plural, one {Deleted photos are kept # day} other {Deleted photos are kept # days}}", mapOf("n" to d))) } }
                            }, label = { Text(t("android.photos.freeup.days", "{n} days", mapOf("n" to d))) })
                        }
                    }
                    var hourMenu by remember { mutableStateOf(false) }
                    Box {
                        OwnWingRow(t("android.photos.nightly_upkeep", "Nightly upkeep"), value = SettingsText.hour(hour), onClick = { hourMenu = true })
                        androidx.compose.material3.DropdownMenu(hourMenu, { hourMenu = false }) {
                            (0..23).forEach { h -> androidx.compose.material3.DropdownMenuItem(text = { Text(SettingsText.hour(h)) }, onClick = {
                                hourMenu = false
                                if (h != hour) { hour = h; model.act { model.api.setNightlyHour(h); model.say(t("android.photos.nightly_upkeep_at", "Nightly upkeep at {time}", mapOf("time" to SettingsText.hour(h)))) } }
                            }) }
                        }
                    }
                }
            }
            OwnWingGroup(t("android.photos.sharing", "Sharing"), footer = t("android.photos.sharing_footer", "Links work for anyone who can reach your server.")) {
                val list = shares
                if (list == null) OwnWingRow(pending)
                else if (list.isEmpty()) Text(t("android.photos.no_links", "No links shared. Select photos or open an album and choose Share."), color = p.onSurfaceVariant, modifier = Modifier.padding(16.dp))
                else list.forEachIndexed { i, sh ->
                    OwnWingRow(sh.title, value = null, onClick = { revoking = sh })
                    Text(SettingsText.shareNote(sh, ::date), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(start = 16.dp, bottom = 8.dp))
                }
            }
            OwnWingGroup(t("android.photos.appearance", "Appearance"), footer = t("android.photos.appearance_footer", "Light or dark and your language are set for every app in your OwnWing account.")) {
                OwnWingRow(t("android.photos.light_or_dark", "Light or dark"), onClick = { host?.nav?.push(app.ownwing.app.Screen.Settings(app.ownwing.app.SettingsPage.Appearance)) })
            }
            OwnWingGroup(t("android.photos.about", "About"), footer = t("android.photos.about_footer", "Your photo library on your own server, working on the plain files. SigLIP2 and InsightFace run on your server; nothing leaves it.")) {
                OwnWingRow(t("android.photos.title", "Photos"), value = t("android.photos.version_n", "Version {n}", mapOf("n" to (extra?.version ?: pending))))
                OwnWingRow(t("android.photos.search_and_faces", "Search and faces"), value = if (extra == null) pending else if (extra?.ml == true) t("android.photos.running", "Running") else t("android.photos.not_reachable", "Not reachable"))
                OwnWingRow(t("android.photos.running_since", "Running since"), value = extra?.started?.let { Sorting.ago(it) } ?: pending)
                OwnWingRow(t("android.photos.server", "Server"), value = model.client.baseUrl?.host ?: "")
            }
            if (host != null) OwnWingGroup {
                OwnWingRow(t("android.photos.sign_out_ownwing", "Sign out of OwnWing"), onClick = { confirmOut = true })
            }
        }
    }
    revoking?.let { sh ->
        androidx.compose.material3.AlertDialog(
            onDismissRequest = { revoking = null },
            icon = { Icon(Sym.LinkOff, null) },
            title = { Text(sh.title) },
            text = { Text(t("android.photos.link_stops", "The link stops working at once for everyone who has it. The photos themselves are not touched.")) },
            confirmButton = { TextButton(onClick = { revoking = null; model.act { model.api.deleteShare(sh.id); model.say(t("android.photos.link_turned_off", "Link turned off")); load() } }) { Text(t("android.photos.stop_sharing", "Stop sharing"), color = p.error) } },
            dismissButton = {
                Row {
                    TextButton(onClick = {
                        val cm = ctx.getSystemService(android.content.ClipboardManager::class.java)
                        cm?.setPrimaryClip(android.content.ClipData.newPlainText("link", model.api.shareUrl(sh))); revoking = null
                        model.say(t("android.photos.link_copied", "Link copied"))
                    }) { Text(t("android.photos.copy_link_short", "Copy link")) }
                    TextButton(onClick = { revoking = null }) { Text(t("android.photos.cancel", "Cancel")) }
                }
            },
        )
    }
    if (confirmOut && host != null) androidx.compose.material3.AlertDialog(
        onDismissRequest = { confirmOut = false },
        icon = { Icon(Sym.Logout, null) },
        title = { Text(t("android.photos.sign_out_title", "Sign out of OwnWing?")) },
        text = { Text(t("android.photos.sign_out_note", "This signs you out of every OwnWing app on this phone and clears what Photos saved here. Your photos stay on your server.")) },
        confirmButton = { TextButton(onClick = { confirmOut = false; scope.launch { host.app.signOut(); host.nav.home() } }) { Text(t("android.photos.sign_out", "Sign out"), color = p.error) } },
        dismissButton = { TextButton(onClick = { confirmOut = false }) { Text(t("android.photos.cancel", "Cancel")) } },
    )
}

/** Hub card: a Photos memory with its cover; a tap opens Photos (the iPhone's "a Photos memory"). */
object PhotosHub {
    fun register() {
        if (HubHooks.extraCards.isEmpty()) HubHooks.extraCards.add { app, nav -> MemoryCard(app, nav) }
    }

    @Composable
    private fun MemoryCard(app: AppModel, nav: Nav) {
        if (app.connected[ModuleID.PHOTOS] != true) return
        var memory by remember { mutableStateOf<Memory?>(null) }
        LaunchedEffect(app.connected[ModuleID.PHOTOS]) {
            memory = runCatching {
                val feed = app.photos.memories()
                (feed.featured + feed.shelves.flatMap { it.memories }).firstOrNull { it.covers.isNotEmpty() }
            }.getOrNull()
        }
        val m = memory ?: return
        val cover = m.covers.first()
        val p = MaterialTheme.colorScheme
        Card(Modifier.testTagCompat("hub.memory"), onClick = { nav.push(Screen.Module(ModuleID.PHOTOS)) }) {
            Box(Modifier.fillMaxWidth().height(170.dp).clip(MaterialTheme.shapes.extraLarge)) {
                RemoteImage(app.client(ModuleID.PHOTOS), app.photos.thumbPath(cover.key, PhotosAPI.Size.LARGE), Modifier.fillMaxSize(), colorOf(cover.color))
            }
            Text(m.title, color = p.onSurface, style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(top = 10.dp))
            m.count?.let { Text(t("android.photos.count.photos", "{n, plural, one {# photo} other {# photos}}", mapOf("n" to it)), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium) }
        }
    }

    private fun Modifier.testTagCompat(tag: String) = this.then(Modifier.testTag(tag))
}
