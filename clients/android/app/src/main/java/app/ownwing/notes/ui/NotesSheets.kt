package app.ownwing.notes.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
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
import androidx.compose.ui.unit.dp
import app.ownwing.core.t
import app.ownwing.notes.NotesAPI
import app.ownwing.notes.NotesGrant
import app.ownwing.notes.NotesGrantee
import app.ownwing.notes.NotesRules
import app.ownwing.notes.NotesSummary
import app.ownwing.notes.NotesVersion
import app.ownwing.ui.Avatar
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.IconTile
import app.ownwing.ui.LoadingState
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.SectionHeader
import app.ownwing.ui.symbols.Sym

@Composable
fun NotesSheetHost(ctl: NotesController, nav: NotesNav) {
    val close = { ctl.sheet = null }
    val p = MaterialTheme.colorScheme
    when (val s = ctl.sheet) {
        null -> {}
        is NotesSheet.NewFolder -> FolderNameDialog(t("android.notes.new_folder", "New folder"), "", Sym.CreateNewFolder, close) { ctl.createFolder(it, s.parent); close() }
        is NotesSheet.RenameFolder -> FolderNameDialog(t("android.notes.folder.rename", "Rename"), s.folder.name, Sym.DriveFileRenameOutline, close) { ctl.renameFolder(s.folder, it); close() }
        is NotesSheet.Move -> MoveSheet(ctl, s.note, close)
        is NotesSheet.Share -> NotesShareSheet(ctl, s, close)
        is NotesSheet.Versions -> VersionsSheet(ctl, s.noteID, close)
        is NotesSheet.ConfirmDeleteFolder -> AlertDialog(onDismissRequest = close, icon = { Icon(Sym.Delete, null) }, title = { Text(t("android.notes.folder.delete_title", "Delete “{name}”?", mapOf("name" to s.folder.name))) },
            text = { Text(t("android.notes.folder.delete_message", "Its notes and folders go to the trash.")) },
            confirmButton = { TextButton(onClick = { ctl.deleteFolder(s.folder); close() }) { Text(t("android.notes.folder.delete", "Delete folder"), color = p.error) } },
            dismissButton = { TextButton(onClick = close) { Text(t("android.notes.cancel", "Cancel")) } })
        NotesSheet.ConfirmEmptyTrash -> AlertDialog(onDismissRequest = close, icon = { Icon(Sym.Delete, null) }, title = { Text(t("android.notes.empty_title", "Empty the trash?")) }, text = { Text(t("android.notes.empty_message", "Every note in the trash is deleted for good.")) },
            confirmButton = { TextButton(onClick = { ctl.emptyTrash(); close() }) { Text(t("android.notes.empty_action", "Empty"), color = p.error) } },
            dismissButton = { TextButton(onClick = close) { Text(t("android.notes.cancel", "Cancel")) } })
    }
}

@Composable
private fun FolderNameDialog(title: String, initial: String, icon: androidx.compose.ui.graphics.vector.ImageVector, close: () -> Unit, done: (String) -> Unit) {
    var name by remember { mutableStateOf(initial) }
    AlertDialog(onDismissRequest = close, icon = { Icon(icon, null) }, title = { Text(title) },
        text = { OutlinedTextField(name, { name = it }, singleLine = true, label = { Text(t("android.notes.folder.name", "Name")) }, modifier = Modifier.fillMaxWidth()) },
        confirmButton = { TextButton(onClick = { done(name.trim()) }, enabled = name.isNotBlank()) { Text(t("android.notes.save", "Save")) } },
        dismissButton = { TextButton(onClick = close) { Text(t("android.notes.cancel", "Cancel")) } })
}

/** A sheet's title, `titleLarge`, over its content. */
@Composable
private fun SheetTitle(text: String, modifier: Modifier = Modifier, trailing: @Composable () -> Unit = {}) {
    Row(modifier.fillMaxWidth().padding(start = 16.dp, end = 0.dp, bottom = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(text, style = MaterialTheme.typography.titleLarge, color = MaterialTheme.colorScheme.onSurface, modifier = Modifier.weight(1f))
        trailing()
    }
}

/** Move a note to a folder (or to the top): the folders as a segmented list, the current one ticked. */
@Composable
private fun MoveSheet(ctl: NotesController, n: NotesSummary, close: () -> Unit) {
    val p = MaterialTheme.colorScheme
    ModalBottomSheet(onDismissRequest = close, containerColor = p.surfaceContainerLow) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).navigationBarsPadding().padding(bottom = 16.dp)) {
            SheetTitle(t("android.notes.move_to", "Move to…"))
            OwnWingGroup {
                @Composable fun row(label: String, depth: Int, id: String?) = OwnWingRow(
                    label, icon = { IconTile(if (id == null) Sym.Notes else Sym.Folder) }, titleColor = if (n.folder == id) p.primary else null,
                    trailing = { if (n.folder == id) Icon(Sym.Check, null, tint = p.primary) }, modifier = Modifier.padding(start = (depth * 16).dp),
                    onClick = { ctl.move(n, id); close() },
                )
                row(t("android.notes.top_level", "Notes (no folder)"), 0, null)
                fun walk(parent: String?, depth: Int): List<@Composable () -> Unit> = ctl.subfolders(parent).filter { it.roleKind.canEdit }.flatMap { f -> listOf<@Composable () -> Unit>({ row(f.name, depth, f.id) }) + walk(f.id, depth + 1) }
                walk(null, 0).forEach { it() }
            }
        }
    }
}

/** Share a note or a folder with a person or the family, viewer or editor; the owner only. */
@Composable
private fun NotesShareSheet(ctl: NotesController, s: NotesSheet.Share, close: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val kind = if (s.folder) NotesAPI.ShareKind.FOLDER else NotesAPI.ShareKind.NOTE
    var again by remember { mutableIntStateOf(0) }
    val state = rememberNotesLoad(ctl, "shares:${s.id}:$again") { ctl.api.shares(kind, s.id) }
    val shares = state.value
    var grants by remember(shares) { mutableStateOf(shares?.grants ?: emptyList()) }
    fun save(next: List<NotesGrant>) { grants = next; ctl.launch { grants = ctl.api.setShares(kind, s.id, next); ctl.refresh() } }
    ModalBottomSheet(onDismissRequest = close, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true), containerColor = p.surfaceContainerLow) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).navigationBarsPadding().padding(bottom = 16.dp)) {
            SheetTitle(t("android.notes.share_title", "Share “{name}”", mapOf("name" to s.title.ifEmpty { t("android.notes.untitled", "New note") })))
            state.error?.let { ErrorBanner(it) }
            if (shares == null) { if (state.error == null) LoadingState(); return@Column }
            if (!s.folder) Text(t("android.notes.share_note_folder", "A folder's sharing reaches every note inside it."), style = MaterialTheme.typography.bodySmall, color = p.onSurfaceVariant, modifier = Modifier.padding(start = 16.dp, bottom = 12.dp))
            OwnWingGroup(footer = if (grants.isEmpty()) t("android.notes.share_nobody", "Not shared with anyone.") else null) {
                for (g in grants) {
                    var menu by remember { mutableStateOf(false) }
                    val person = shares.people.firstOrNull { it.sub == g.grantee.sub }
                    val name = if (g.grantee.kind == "family") t("android.notes.family", "Family") else person?.name ?: g.grantee.sub
                    OwnWingRow(
                        name, icon = { if (g.grantee.kind == "family") IconTile(Sym.Groups) else Avatar(person?.name ?: "?", g.grantee.sub, 40.dp) },
                        trailing = {
                            Box {
                                TextButton(onClick = { menu = true }) { Text(if (g.role == "editor") t("android.notes.role.editor", "Can edit") else t("android.notes.role.viewer", "Can view")) }
                                DropdownMenu(menu, { menu = false }) {
                                    NoteMenuItem(t("android.notes.role.viewer", "Can view"), Sym.Groups) { menu = false; save(grants.map { if (it == g) it.copy(role = "viewer") else it }) }
                                    NoteMenuItem(t("android.notes.role.editor", "Can edit"), Sym.Groups) { menu = false; save(grants.map { if (it == g) it.copy(role = "editor") else it }) }
                                    NoteMenuItem(t("android.notes.share_stop", "Stop sharing"), Sym.Delete, true) { menu = false; save(grants - g) }
                                }
                            }
                        },
                    )
                }
            }
            val taken = grants.map { "${it.grantee.kind}:${it.grantee.sub}" }.toSet()
            val choices = buildList {
                if ("family:family" !in taken) add(NotesGrantee.family to t("android.notes.family", "Family"))
                for (pp in shares.people) if ("person:${pp.sub}" !in taken) add(NotesGrantee("person", pp.sub) to pp.name)
            }
            if (choices.isNotEmpty()) {
                var role by remember { mutableStateOf("viewer") }
                SectionHeader(t("android.notes.share_add", "Add people"))
                Row(Modifier.padding(start = 16.dp, bottom = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterChip(role == "viewer", { role = "viewer" }, { Text(t("android.notes.role.viewer", "Can view")) }, leadingIcon = if (role == "viewer") ({ Icon(Sym.Check, null, Modifier.size(18.dp)) }) else null)
                    FilterChip(role == "editor", { role = "editor" }, { Text(t("android.notes.role.editor", "Can edit")) }, leadingIcon = if (role == "editor") ({ Icon(Sym.Check, null, Modifier.size(18.dp)) }) else null)
                }
                OwnWingGroup {
                    for ((who, name) in choices) OwnWingRow(name, icon = { if (who.kind == "family") IconTile(Sym.Groups) else Avatar(name, who.sub, 40.dp) }, onClick = { save(grants + NotesGrant(who, role)) })
                }
            }
        }
    }
}

/** A note's history: a version every 10 minutes of editing and before each restore; keep this moment, restore one. */
@Composable
private fun VersionsSheet(ctl: NotesController, noteID: String, close: () -> Unit) {
    val p = MaterialTheme.colorScheme
    var again by remember { mutableIntStateOf(0) }
    val state = rememberNotesLoad(ctl, "versions:$noteID:$again") { ctl.api.versions(noteID) }
    var confirm by remember { mutableStateOf<NotesVersion?>(null) }
    var selected by remember { mutableStateOf<String?>(null) }
    val list = state.value
    val current = list?.firstOrNull { it.id == selected } ?: list?.firstOrNull()
    val preview = current?.let { v -> rememberNotesLoad(ctl, "version:$noteID:${v.id}") { ctl.api.version(noteID, v.id) } }
    ModalBottomSheet(onDismissRequest = close, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true), containerColor = p.surfaceContainerLow) {
        VersionsContent(
            list, state.error, current?.id, preview?.value?.let { NotesRules.plainText(it.blocks) } ?: preview?.error, { selected = it.id }, { confirm = it },
            { ctl.launch { ctl.api.saveVersion(noteID); again++; ctl.say(t("android.notes.versions.kept", "Kept this moment")) } },
            Modifier.navigationBarsPadding(),
        )
    }
    confirm?.let { v ->
        AlertDialog(onDismissRequest = { confirm = null }, icon = { Icon(Sym.SettingsBackupRestore, null) }, title = { Text(t("android.notes.versions.restore_title", "Restore this version?")) }, text = { Text(t("android.notes.versions.restore_message", "The current text is kept as a version first.")) },
            confirmButton = { TextButton(onClick = { confirm = null; ctl.launch { ctl.api.restoreVersion(noteID, v.id); ctl.refresh(); ctl.say(t("android.notes.versions.restored", "Restored")); close() } }) { Text(t("android.notes.versions.restore", "Restore")) } },
            dismissButton = { TextButton(onClick = { confirm = null }) { Text(t("android.notes.cancel", "Cancel")) } })
    }
}

/**
 * Version history as a picture: the versions as a segmented list (the chosen one marked), its text as a preview
 * with Restore. Under 560 dp wide the preview sits below the list, beside it otherwise. Stateless.
 */
@Composable
fun VersionsContent(
    versions: List<NotesVersion>?, error: String?, selected: String?, preview: String?,
    onSelect: (NotesVersion) -> Unit, onRestore: (NotesVersion) -> Unit, onKeep: () -> Unit, modifier: Modifier = Modifier,
) {
    val p = MaterialTheme.colorScheme
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val sideBySide = maxWidth >= 560.dp
        val list: @Composable () -> Unit = {
            OwnWingGroup {
                versions?.forEach { v ->
                    val on = v.id == selected
                    OwnWingRow(
                        longWhen(v.createdAt), supporting = listOfNotNull(v.by?.name?.takeIf { it.isNotEmpty() }, t("android.notes.words", "{count, plural, one {# word} other {# words}}", mapOf("count" to v.words))).joinToString(" · "),
                        icon = { IconTile(Sym.History, container = if (on) p.primary else p.primaryContainer, content = if (on) p.onPrimary else p.onPrimaryContainer) },
                        titleColor = if (on) p.primary else null, onClick = { onSelect(v) },
                    )
                }
            }
        }
        val previewPane: @Composable () -> Unit = {
            val v = versions?.firstOrNull { it.id == selected }
            if (v != null) Column(Modifier.fillMaxWidth().clip(MaterialTheme.shapes.extraLarge).background(p.surface).padding(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(v.title.ifEmpty { t("android.notes.untitled", "New note") }, style = MaterialTheme.typography.titleMedium, color = p.onSurface)
                Text(preview ?: "…", style = MaterialTheme.typography.bodyMedium, color = p.onSurfaceVariant, modifier = Modifier.heightIn(max = 280.dp).verticalScroll(rememberScrollState()))
                Button({ onRestore(v) }, Modifier.fillMaxWidth()) { Icon(Sym.SettingsBackupRestore, null, Modifier.size(18.dp)); Box(Modifier.width(8.dp)); Text(t("android.notes.versions.restore", "Restore")) }
            }
        }
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 16.dp)) {
            SheetTitle(t("android.notes.versions", "Version history")) { FilledTonalButton(onKeep) { Text(t("android.notes.versions.keep", "Keep this moment")) } }
            error?.let { ErrorBanner(it) }
            if (versions == null) { if (error == null) LoadingState() }
            else if (versions.isEmpty()) Text(t("android.notes.versions.none", "No earlier versions yet."), style = MaterialTheme.typography.bodyMedium, color = p.onSurfaceVariant, modifier = Modifier.padding(16.dp))
            else if (sideBySide) Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Box(Modifier.weight(1f)) { list() }
                Box(Modifier.weight(1f)) { previewPane() }
            } else Column(verticalArrangement = Arrangement.spacedBy(4.dp)) { previewPane(); Box(Modifier.size(12.dp)); list() }
        }
    }
}
