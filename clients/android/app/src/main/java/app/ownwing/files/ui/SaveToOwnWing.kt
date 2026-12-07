package app.ownwing.files.ui

import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.ownwing.app.AppModel
import app.ownwing.core.ModuleID
import app.ownwing.core.t
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.PlainIcon
import app.ownwing.ui.symbols.Sym

/** "Save to OwnWing" in the share sheet: the files other apps handed over, into a folder you pick (My Drive to start), in a bottom sheet over the app. */
@Composable
fun SaveToOwnWingScreen(app: AppModel, uris: List<Uri>, done: (opened: Boolean) -> Unit) {
    val ctl = remember { FilesController.of(app) }
    var destination by remember { mutableStateOf<Pair<Int, String>>(1 to t("android.files.my_drive", "My Drive")) }
    var picking by remember { mutableStateOf(false) }
    val connected = app.connected[ModuleID.FILES] == true
    Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface))
    ModalBottomSheet(onDismissRequest = { done(false) }, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        SaveSheetContent(
            names = uris.map { ctl.displayName(it) }, destination = destination.second, connected = connected, error = app.connectErrors[ModuleID.FILES],
            onChange = { picking = true }, onSave = { ctl.uploadUris(uris, destination.first, destination.second); done(true) }, onCancel = { done(false) },
        )
    }
    if (picking) FolderPicker(ctl, t("android.files.scan.into_title", "Save in…"), t("android.files.scan.here", "Save here"), emptySet(), { picking = false }) { id, n -> destination = id to n; picking = false }
}

/** The sheet's content, from plain data (the screenshot test draws it): the files, where they go, Save and Cancel. */
@Composable
fun SaveSheetContent(names: List<String>, destination: String, connected: Boolean, error: String?, onChange: () -> Unit, onSave: () -> Unit, onCancel: () -> Unit) {
    val p = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().navigationBarsPadding().padding(horizontal = 16.dp).padding(bottom = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(Modifier.padding(horizontal = 8.dp)) {
            Text(t("android.files.share_target.title", "Save to OwnWing"), style = MaterialTheme.typography.titleLarge, color = p.onSurface)
            Text(t("android.files.share_target.count", "{count, plural, one {# file} other {# files}}", mapOf("count" to names.size)), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
        }
        LazyColumn(Modifier.heightIn(max = 240.dp)) {
            items(names) { n -> Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                PlainIcon(Sym.Description)
                Text(n, color = p.onSurface, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
            } }
        }
        OwnWingGroup {
            OwnWingRow(t("android.files.scan.into", "Into {folder}", mapOf("folder" to destination)), icon = { PlainIcon(Sym.Folder) }, trailing = {
                TextButton(onClick = onChange, enabled = connected) { Text(t("android.files.scan.change", "Change")) }
            })
        }
        if (!connected) {
            if (error != null) ErrorBanner(error) else Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { LoadingIndicator(Modifier.size(40.dp)) }
        }
        Button(onClick = onSave, enabled = connected && names.isNotEmpty(), modifier = Modifier.fillMaxWidth().height(ButtonDefaults.MediumContainerHeight)) { Text(t("android.files.share_target.save", "Save")) }
        TextButton(onClick = onCancel, modifier = Modifier.fillMaxWidth()) { Text(t("android.files.cancel", "Cancel")) }
    }
}
