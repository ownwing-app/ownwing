package app.ownwing.notes.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import app.ownwing.app.AppModel
import app.ownwing.app.sentence
import app.ownwing.core.ModuleID
import app.ownwing.core.t
import app.ownwing.notes.NotesRules
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.LoadingState
import kotlinx.coroutines.launch

/** "Add to Notes" in the share sheet: the words another app shared become a new note at the top of Notes (kept and sent later when the server is out of reach). */
@Composable
fun AddToNotesScreen(app: AppModel, subject: String, words: String, done: (opened: Boolean) -> Unit) {
    val scope = rememberCoroutineScope()
    val connected = app.connected[ModuleID.NOTES] == true
    var failure by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    AddToNotesContent(subject, words, connected, app.connectErrors[ModuleID.NOTES], failure, busy, { done(false) }) {
        busy = true
        scope.launch { try { NotesController.of(app).newNote(null, NotesRules.sharedText(subject, words)); done(true) } catch (e: Exception) { failure = e.sentence; busy = false } }
    }
}

/** The share target's picture: what was shared on a tonal card, Add to Notes, Cancel. */
@Composable
fun AddToNotesContent(subject: String, words: String, connected: Boolean, connectError: String?, failure: String?, busy: Boolean, cancel: () -> Unit, save: () -> Unit) {
    val p = MaterialTheme.colorScheme
    Column(Modifier.fillMaxSize().background(p.surface).safeDrawingPadding().padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Text(t("android.notes.share_target.title", "Add to Notes"), style = MaterialTheme.typography.headlineMedium, color = p.onSurface)
        Column(Modifier.weight(1f).fillMaxWidth().clip(MaterialTheme.shapes.extraLarge).background(p.surfaceContainerLow).verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (subject.isNotBlank()) Text(subject, style = MaterialTheme.typography.titleMedium, color = p.onSurface)
            Text(words, style = MaterialTheme.typography.bodyLarge, color = p.onSurface)
        }
        if (!connected) { if (connectError != null) ErrorBanner(connectError) else LoadingState() }
        failure?.let { ErrorBanner(it) }
        Button(save, Modifier.fillMaxWidth(), enabled = connected && !busy) { Text(t("android.notes.share_target.save", "Add to Notes")) }
        OutlinedButton(cancel, Modifier.fillMaxWidth()) { Text(t("android.notes.cancel", "Cancel")) }
    }
}
