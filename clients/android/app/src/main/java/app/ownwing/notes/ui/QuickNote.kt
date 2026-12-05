package app.ownwing.notes.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.material3.Button
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import app.ownwing.app.AppModel
import app.ownwing.app.sentence
import app.ownwing.core.ModuleID
import app.ownwing.core.t
import app.ownwing.ui.Card
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.launch

/** The hub's quick note: a line or two of text becomes a note at the top of Notes (offline, kept and sent later). */
@Composable
fun QuickNoteCard(app: AppModel) {
    if (app.connected[ModuleID.NOTES] != true) return
    val ctl = remember { NotesController.of(app) }
    val scope = rememberCoroutineScope()
    var text by remember { mutableStateOf("") }
    var message by remember { mutableStateOf<String?>(null) }
    var open by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        FilledTonalButton({ open = !open }, Modifier.wrapContentWidth().testTag("hub.quicknote")) {
            Icon(Sym.Add, null, Modifier.size(ButtonIconSize))
            Text(" " + t("android.notes.quick.title", "Quick note"))
        }
        if (open || message != null) Card {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                OutlinedTextField(text, { text = it; message = null }, placeholder = { Text(t("android.notes.quick.placeholder", "Jot something down")) }, modifier = Modifier.fillMaxWidth(), minLines = 2, shape = MaterialTheme.shapes.large)
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Button(onClick = { scope.launch { try { if (ctl.quickNote(text)) { text = ""; open = false; message = t("android.notes.quick.saved", "Saved to Notes") } } catch (e: Exception) { message = e.sentence } } }, enabled = text.isNotBlank()) { Text(t("android.notes.quick.save", "Save")) }
                    message?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant) }
                }
            }
        }
    }
}

private val ButtonIconSize = 18.dp
