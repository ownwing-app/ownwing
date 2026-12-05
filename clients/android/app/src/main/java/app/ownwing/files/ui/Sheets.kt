package app.ownwing.files.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import app.ownwing.core.ModuleID
import app.ownwing.core.t
import app.ownwing.files.FilesNode
import app.ownwing.files.FilesRules
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.IconTile
import app.ownwing.ui.LoadingState
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.symbols.Sym

/** Presents whatever sheet or dialog [FilesController.sheet] holds: the same host for every screen. */
@Composable
fun FilesSheetHost(ctl: FilesController, nav: FilesNav) {
    val close = { ctl.sheet = null }
    when (val s = ctl.sheet) {
        null -> {}
        is FilesSheet.Details -> DetailsSheet(ctl, s.node, s.space, nav, close)
        is FilesSheet.Actions -> ActionsSheet(ctl, s, close)
        is FilesSheet.Share -> ShareSheet(ctl, s.node, close)
        is FilesSheet.Rename -> NameDialog(t("android.files.sheet.rename", "Rename"), s.node.name, t("android.files.sheet.save", "Save"), selectStem = true, folder = s.node.folder, onDismiss = close) { ctl.rename(s.node, it, s.space); close() }
        is FilesSheet.NewFolder -> NameDialog(t("android.files.sheet.new_folder", "New folder"), t("android.files.sheet.untitled_folder", "Untitled folder"), t("android.files.sheet.create", "Create"), selectStem = true, onDismiss = close) { ctl.newFolder(s.parent, it, s.space); close() }
        is FilesSheet.Move -> FolderPicker(ctl, if (s.copy) t("android.files.sheet.copy_to", "Make a copy in…") else t("android.files.sheet.move_to", "Move to…"),
            if (s.copy) t("android.files.sheet.copy_here", "Copy here") else t("android.files.sheet.move_here", "Move here"), s.nodes.filter { it.folder }.map { it.id }.toSet(), close) { id, name ->
            if (s.copy) ctl.copy(s.nodes, id, name) else ctl.move(s.nodes, id, name)
            close()
        }
        is FilesSheet.Colour -> ColourDialog(ctl, s.node, close)
        is FilesSheet.ConfirmPurge -> ConfirmDialog(t("android.files.purge.title", "Delete for good?"), t("android.files.purge.message", "{count, plural, one {This item} other {These # items}} can't be brought back.", mapOf("count" to s.nodes.size)), t("android.files.swipe.delete", "Delete for good"), true, close) { ctl.purge(s.nodes) }
        FilesSheet.ConfirmEmptyTrash -> ConfirmDialog(t("android.files.empty.title", "Empty the trash?"), t("android.files.empty.message", "Everything in the trash is deleted for good."), t("android.files.empty_action", "Empty"), true, close) { ctl.emptyTrash() }
        is FilesSheet.Scan -> ScanScreen(ctl, s.parent, s.parentName, close)
        is FilesSheet.Pick -> {}
    }
}

/** Pick one of your folders (My Drive first), with a New folder button: Move to…, Make a copy in…, scans, shared files. */
@Composable
fun FolderPicker(ctl: FilesController, title: String, confirm: String, excluded: Set<Int>, onDismiss: () -> Unit, onPick: (id: Int, name: String) -> Unit) {
    val p = MaterialTheme.colorScheme
    var stack by remember { mutableStateOf(listOf(1 to t("android.files.my_drive", "My Drive"))) }
    var reload by remember { mutableIntStateOf(0) }
    var creating by remember { mutableStateOf(false) }
    val here = stack.last()
    val state = rememberLoad(ctl, "picker:${here.first}:$reload") { ctl.api.children(here.first) }
    Dialog(onDismissRequest = onDismiss, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Column(Modifier.fillMaxSize().background(p.surface).safeDrawingPadding()) {
            TopBar(title, onDismiss)
            Text(stack.joinToString(" › ") { it.second }, color = p.onSurfaceVariant, style = MaterialTheme.typography.labelLarge, modifier = Modifier.padding(start = 16.dp, end = 16.dp, bottom = 8.dp))
            Box(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 16.dp)) {
                val folders = state.value?.items?.filter { it.folder && it.id !in excluded }?.let { FilesRules.sorted(it, FilesRules.SortKey.NAME, false) }
                when {
                    state.error != null && folders == null -> ErrorBanner(state.error)
                    folders == null -> LoadingState(Modifier.align(Alignment.Center))
                    folders.isEmpty() && stack.size == 1 -> Text(t("android.files.picker.no_folders", "No folders here."), color = p.onSurfaceVariant, modifier = Modifier.align(Alignment.Center))
                    else -> LazyColumn(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        if (stack.size > 1) item { OwnWingRow(stack[stack.size - 2].second, icon = { IconTile(Sym.KeyboardArrowLeft) }, onClick = { stack = stack.dropLast(1) }) }
                        items(folders, key = { it.id }) { f ->
                            val tone = folderColor(f.color)?.let { folderTone(it) } ?: typeTone(app.ownwing.files.FilesKind.FOLDER)
                            OwnWingRow(f.name, icon = { IconTile(Sym.Folder, container = tone.container, content = tone.content) }, onClick = { stack = stack + (f.id to f.name) })
                        }
                        if (folders.isEmpty()) item { Text(t("android.files.picker.no_folders", "No folders here."), color = p.onSurfaceVariant, modifier = Modifier.padding(16.dp)) }
                    }
                }
            }
            Row(Modifier.fillMaxWidth().padding(16.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                TextButton(onClick = { creating = true }) { ButtonGlyph(Sym.CreateNewFolder); Text(t("android.files.sheet.new_folder", "New folder")) }
                Box(Modifier.weight(1f))
                Button(onClick = { onPick(here.first, here.second) }) { Text(confirm) }
            }
        }
    }
    if (creating) NameDialog(t("android.files.sheet.new_folder", "New folder"), t("android.files.sheet.untitled_folder", "Untitled folder"), t("android.files.sheet.create", "Create"), selectStem = true, onDismiss = { creating = false }) { name ->
        creating = false
        ctl.launch { val made = ctl.api.mkdir(here.first, name, keep = true); stack = stack + (made.id to made.name); reload++ }
    }
}

@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
private fun ColourDialog(ctl: FilesController, n: FilesNode, close: () -> Unit) {
    val p = MaterialTheme.colorScheme
    var emoji by remember { mutableStateOf(n.emoji ?: "") }
    androidx.compose.material3.AlertDialog(
        onDismissRequest = close,
        title = { Text(t("android.files.menu.colour", "Colour and emoji")) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    for ((name, c) in FOLDER_COLOURS) Box(Modifier.size(40.dp).clip(CircleShape).background(c).clickable { ctl.colour(n, name); close() }, contentAlignment = Alignment.Center) { if (n.color == name) Icon(Sym.Check, null, tint = Color.White) }
                    TextButton(onClick = { ctl.colour(n, null); close() }) { Text(t("android.files.colour.none", "No colour")) }
                }
                androidx.compose.material3.OutlinedTextField(emoji, { emoji = it.take(4) }, singleLine = true, label = { Text(t("android.files.emoji", "Emoji")) })
            }
        },
        confirmButton = { TextButton(onClick = { ctl.emoji(n, emoji.trim().ifEmpty { null }); close() }) { Text(t("android.files.sheet.save", "Save")) } },
        dismissButton = { TextButton(onClick = close) { Text(t("android.files.cancel", "Cancel")) } },
    )
}


/** A row's `⋮`: the node's name and what it is, then its actions as list items (the destructive one in `error`). */
@Composable
private fun ActionsSheet(ctl: FilesController, s: FilesSheet.Actions, close: () -> Unit) {
    val p = MaterialTheme.colorScheme
    ModalBottomSheet(onDismissRequest = close, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = false)) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).navigationBarsPadding().padding(bottom = 8.dp)) {
            ListItem(
                leadingContent = { NodeGlyph(ctl, s.node, s.space, 48.dp) },
                headlineContent = { Text(s.node.name, style = MaterialTheme.typography.titleMedium, maxLines = 2, overflow = TextOverflow.Ellipsis) },
                supportingContent = { Text(s.node.subtitle()) },
                colors = ListItemDefaults.colors(containerColor = Color.Transparent),
            )
            for (a in actionsFor(ctl, s.node, s.space, s.canEdit, s.trash)) {
                ListItem(
                    modifier = Modifier.clickable { close(); a.run() },
                    leadingContent = { Icon(a.icon, null, tint = if (a.danger) p.error else p.onSurfaceVariant) },
                    headlineContent = { Text(a.label, color = if (a.danger) p.error else p.onSurface) },
                    colors = ListItemDefaults.colors(containerColor = Color.Transparent),
                )
            }
        }
    }
}
