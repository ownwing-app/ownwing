package app.ownwing.files.ui

import androidx.compose.material3.InputChip
import androidx.compose.material3.InputChipDefaults
import androidx.compose.material3.AssistChip
import androidx.compose.material3.FilledTonalButton
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.SectionHeader
import app.ownwing.ui.LoadingState

import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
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
import app.ownwing.files.FilesFormat
import app.ownwing.files.FilesNode
import app.ownwing.files.FilesRules
import app.ownwing.files.FilesSpace
import app.ownwing.files.FilesVersion
import app.ownwing.ui.Avatar
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.symbols.Sym

/** Details: what it is, where, its tags, comments, versions, activity, sharing and earlier days (the iPhone's Details sheet). */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun DetailsSheet(ctl: FilesController, node0: FilesNode, space: FilesSpace, nav: FilesNav, close: () -> Unit) {
    val p = MaterialTheme.colorScheme
    var node by remember(node0.id) { mutableStateOf(node0) }
    val key = "details:${space.key}:${node0.id}"
    val details = rememberLoad(ctl, key) { if (space.own) ctl.api.details(node0.id) else null }
    ModalBottomSheet(onDismissRequest = close, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true), containerColor = MaterialTheme.colorScheme.surfaceContainerLow) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).navigationBarsPadding()) {
            DetailsHeader(ctl, node, space, details.value?.where, details.value?.contents)
            if (space.own && !node.vault) {
                NodeAISection(ctl, node)
                TagsSection(ctl, node) { node = it }
                Section(t("android.files.details.sharing", "Sharing")) {
                    FilledTonalButton(onClick = { ctl.sheet = FilesSheet.Share(node) }, modifier = Modifier.fillMaxWidth()) { ButtonGlyph(Sym.PersonAdd); Text(t("android.files.menu.share", "Share with people…")) }
                }
                CommentsSection(ctl, node)
                if (!node.folder) VersionsSection(ctl, node)
                if (node.folder) EarlierDaysSection(ctl, node)
            }
            ActivitySection(ctl, node, space)
            Text("", Modifier.size(24.dp))
        }
    }
}

/** What a file is: its tile, name and size, then Information (modified, added, where, contents) as a segmented group. */
@Composable
fun DetailsHeader(host: FilesHost, node: FilesNode, space: FilesSpace, where: String?, contents: app.ownwing.files.FilesDetails.Contents?) {
    val p = MaterialTheme.colorScheme
    Column {
        Row(Modifier.padding(bottom = 16.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            NodeGlyph(host, node, space, 64.dp, large = true, iconSize = 36.dp)
            Column(Modifier.weight(1f)) {
                Text(node.name, color = p.onSurface, style = MaterialTheme.typography.headlineSmall)
                Text(if (node.folder) t("android.files.kind.folder", "Folder") else "${FilesFormat.size(node.size)} · ${node.mime.ifEmpty { node.kind.name.lowercase() }}", color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
            }
        }
        OwnWingGroup(t("android.files.details.info", "Information")) {
            OwnWingRow(t("android.files.details.modified", "Modified"), value = dateTimeOf(node.mtime))
            OwnWingRow(t("android.files.details.added", "Added"), value = dateTimeOf(node.added))
            where?.takeIf { it.isNotEmpty() }?.let { OwnWingRow(t("android.files.details.where", "Where"), value = it) }
            contents?.let { c -> OwnWingRow(t("android.files.details.contents", "Contents"), supporting = t("android.files.details.contents_value", "{files, plural, one {# file} other {# files}}, {folders, plural, one {# folder} other {# folders}} · {size}", mapOf("files" to c.files, "folders" to c.folders, "size" to FilesFormat.size(c.bytes)))) }
        }
    }
}

/** The Tags group: each tag an input chip that removes itself, and a field to add one. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun TagsGroup(tags: List<String>, text: String, onText: (String) -> Unit, onRemove: (String) -> Unit, onAdd: () -> Unit) {
    Section(t("android.files.tags", "Tags")) {
        if (tags.isNotEmpty()) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            for (tag in tags) InputChip(
                selected = false, onClick = { onRemove(tag) }, label = { Text(tag) },
                trailingIcon = { Icon(Sym.Close, t("android.files.tags.remove", "Remove {tag}", mapOf("tag" to tag)), modifier = Modifier.size(InputChipDefaults.IconSize)) },
            )
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            OutlinedTextField(text, onText, singleLine = true, placeholder = { Text(t("android.files.tags.add", "Add a tag")) }, modifier = Modifier.weight(1f))
            TextButton(onClick = onAdd, enabled = FilesRules.cleanTag(text) != null && tags.size < 20) { Text(t("android.files.tags.add_button", "Add")) }
        }
    }
}

/** A group of Details: its header in `primary` and one tonal tile (a segmented group's shape) around [content]. */
@Composable
fun Section(title: String, content: @Composable () -> Unit) {
    val p = MaterialTheme.colorScheme
    Column(Modifier.padding(bottom = 24.dp)) {
        SectionHeader(title)
        Column(Modifier.fillMaxWidth().clip(MaterialTheme.shapes.largeIncreased).background(p.surfaceContainer).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) { content() }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TagsSection(ctl: FilesController, node: FilesNode, changed: (FilesNode) -> Unit) {
    val p = MaterialTheme.colorScheme
    var tags by remember(node.id) { mutableStateOf(node.tags) }
    var text by remember { mutableStateOf("") }
    fun save(next: List<String>) { val before = tags; tags = next; ctl.launch { try { changed(ctl.api.setTags(node.id, next)); ctl.changed++ } catch (e: Exception) { tags = before; throw e } } }
    TagsGroup(tags, text, { text = it }, { save(tags - it) }) { val next = FilesRules.adding(text, tags); if (next != tags) save(next); text = "" }
}

@Composable
private fun CommentsSection(ctl: FilesController, node: FilesNode) {
    val p = MaterialTheme.colorScheme
    var again by remember { mutableIntStateOf(0) }
    val state = rememberLoad(ctl, "comments:${node.id}:$again") { ctl.api.comments(node.id) }
    var text by remember { mutableStateOf("") }
    Section(t("android.files.comments", "Comments")) {
        state.value?.forEach { c ->
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Avatar(c.author.name, c.author.sub, 30.dp)
                Column(Modifier.weight(1f)) {
                    Text("${c.author.name} · ${dateTimeOf(c.created)}", color = p.onSurfaceVariant, fontSize = 12.sp)
                    Text(c.body, color = p.onSurface, fontSize = 15.sp)
                }
                if (c.mine) IconButton(onClick = { ctl.launch { ctl.api.deleteComment(node.id, c.id); again++ } }, modifier = Modifier.size(32.dp)) { Icon(Sym.Delete, t("android.files.comments.delete", "Delete comment"), tint = p.outline) }
            }
        }
        state.error?.let { ErrorBanner(it) }
        Row(verticalAlignment = Alignment.CenterVertically) {
            OutlinedTextField(text, { text = it.take(4000) }, placeholder = { Text(t("android.files.comments.add", "Add a comment")) }, modifier = Modifier.weight(1f))
            IconButton(onClick = { val b = text.trim(); text = ""; ctl.launch { ctl.api.addComment(node.id, b); again++ } }, enabled = text.isNotBlank()) { Icon(Sym.Send, t("android.files.comments.send", "Send"), tint = p.primary) }
        }
    }
}

@Composable
private fun VersionsSection(ctl: FilesController, node: FilesNode) {
    val p = MaterialTheme.colorScheme
    var again by remember { mutableIntStateOf(0) }
    val state = rememberLoad(ctl, "versions:${node.id}:$again") { ctl.api.versions(node.id) }
    val versions = state.value
    var confirm by remember { mutableStateOf<FilesVersion?>(null) }
    Section(t("android.files.versions", "Versions")) {
        if (versions == null) Text(state.error ?: "…", color = p.onSurfaceVariant)
        else if (versions.items.isEmpty()) Text(t("android.files.versions.none", "No earlier versions."), color = p.onSurfaceVariant, fontSize = 14.sp)
        else {
            Text(t("android.files.versions.note", "Kept {days, plural, one {# day} other {# days}}, {max} at most, unless you keep one forever.", mapOf("days" to versions.keepDays, "max" to versions.max)), color = p.onSurfaceVariant, fontSize = 12.sp)
            for (v in versions.items) {
                var menu by remember(v.id) { mutableStateOf(false) }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(dateTimeOf(v.created), color = p.onSurface, fontSize = 15.sp)
                        val by = listOfNotNull(v.by, v.via?.let { t("android.files.versions.through", "through {tool}", mapOf("tool" to it)) }).joinToString(" ")
                        Text(listOf(FilesFormat.size(v.size), by).filter { it.isNotEmpty() }.joinToString(" · ") + if (v.keep) " · " + t("android.files.versions.kept", "Kept forever") else "", color = p.onSurfaceVariant, fontSize = 13.sp)
                    }
                    Row {
                        if (v.keep) Icon(Sym.PushPinFill, null, tint = p.primary, modifier = Modifier.size(18.dp))
                        IconButton(onClick = { menu = true }) { Icon(Sym.MoreVert, t("android.files.more", "More"), tint = p.onSurfaceVariant) }
                        DropdownMenu(menu, { menu = false }) {
                            MenuItem(t("android.files.versions.restore", "Restore this version"), Sym.SettingsBackupRestore) { menu = false; confirm = v }
                            MenuItem(if (v.keep) t("android.files.versions.unkeep", "Don't keep forever") else t("android.files.versions.keep", "Keep forever"), Sym.PushPin) { menu = false; ctl.launch { ctl.api.keepVersion(node.id, v.id, !v.keep); again++ } }
                            MenuItem(t("android.files.versions.delete", "Delete this version"), Sym.Delete, true) { menu = false; ctl.launch { ctl.api.deleteVersion(node.id, v.id); again++ } }
                        }
                    }
                }
            }
        }
    }
    confirm?.let { v ->
        ConfirmDialog(t("android.files.versions.restore_title", "Restore this version?"), t("android.files.versions.restore_message", "The current content is kept as a version first."), t("android.files.versions.restore", "Restore this version"), false, { confirm = null }) {
            ctl.launch { ctl.api.restoreVersion(node.id, v.id); ctl.changed++; again++; ctl.say(t("android.files.toast.version_restored", "Brought back the version from {date}", mapOf("date" to dateTimeOf(v.created)))) }
        }
    }
}

@Composable
private fun ActivitySection(ctl: FilesController, node: FilesNode, space: FilesSpace) {
    val p = MaterialTheme.colorScheme
    val state = rememberLoad(ctl, "activity:${space.key}:${node.id}") { ctl.api.activity(node.id, space.key) }
    Section(t("android.files.activity", "Activity")) {
        val items = state.value
        if (items == null) Text(state.error ?: "…", color = p.onSurfaceVariant)
        else if (items.isEmpty()) Text(t("android.files.activity.none", "Nothing yet."), color = p.onSurfaceVariant, fontSize = 14.sp)
        else for (a in items.take(30)) Column {
            Text(a.sentence, color = p.onSurface, fontSize = 14.sp)
            Text(dateTimeOf(a.at), color = p.onSurfaceVariant, fontSize = 12.sp)
        }
    }
}

@Composable
private fun EarlierDaysSection(ctl: FilesController, node: FilesNode) {
    val p = MaterialTheme.colorScheme
    val state = rememberLoad(ctl, "snapshots:${node.id}") { ctl.api.snapshots(node.id) }
    val days = state.value?.takeIf { it.enabled && it.days.isNotEmpty() } ?: return
    var open by remember { mutableStateOf<app.ownwing.files.FilesSnapshotDayInfo?>(null) }
    Section(t("android.files.earlier", "Earlier days")) {
        for (d in days.days) Row(Modifier.fillMaxWidth().clickable { open = d }, horizontalArrangement = Arrangement.SpaceBetween) {
            Text(d.day, color = p.onSurface, fontSize = 15.sp)
            Text(t("android.files.earlier.items", "{count, plural, one {# item} other {# items}}", mapOf("count" to d.items)), color = p.onSurfaceVariant, fontSize = 14.sp)
        }
    }
    open?.let { d -> SnapshotDialog(ctl, node, d) { open = null } }
}

@Composable
private fun SnapshotDialog(ctl: FilesController, node: FilesNode, day: app.ownwing.files.FilesSnapshotDayInfo, close: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val state = rememberLoad(ctl, "snapshot:${node.id}:${day.snapshot}") { ctl.api.snapshotDay(node.id, day.snapshot) }
    androidx.compose.material3.AlertDialog(
        onDismissRequest = close,
        title = { Text(day.day) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                val items = state.value?.items
                if (items == null) Text(state.error ?: "…", color = p.onSurfaceVariant)
                else for (i in items) Row(horizontalArrangement = Arrangement.SpaceBetween, modifier = Modifier.fillMaxWidth()) {
                    Text(i.name, color = p.onSurface, fontSize = 14.sp, modifier = Modifier.weight(1f), maxLines = 1)
                    Text(when (i.state) { "missing" -> t("android.files.earlier.missing", "Missing now"); "changed" -> t("android.files.earlier.changed", "Changed"); else -> t("android.files.earlier.same", "Same") }, color = if (i.state == "same") p.onSurfaceVariant else p.primary, fontSize = 13.sp)
                }
                Text(t("android.files.earlier.note", "Bringing a day back never deletes: what's missing is copied back, and a changed file keeps its current content as a version."), color = p.onSurfaceVariant, fontSize = 12.sp)
            }
        },
        confirmButton = { TextButton(onClick = { ctl.launch { val r = ctl.api.restoreSnapshot(node.id, day.snapshot); ctl.changed++; ctl.say(t("android.files.toast.snapshot", "Brought back {restored, plural, one {# item} other {# items}}", mapOf("restored" to r.restored + r.replaced))) }; close() }) { Text(t("android.files.earlier.restore", "Bring back all")) } },
        dismissButton = { TextButton(onClick = close) { Text(t("android.files.cancel", "Cancel")) } },
    )
}
