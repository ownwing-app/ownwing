package app.ownwing.notes.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.ownwing.core.ModuleID
import app.ownwing.core.t
import app.ownwing.files.FilesFormat
import app.ownwing.ui.IconTile
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingSwitch
import app.ownwing.ui.PlainIcon
import app.ownwing.ui.PushedTopBar
import app.ownwing.ui.symbols.Sym

/** Notes' Settings in Android 16's structure: segmented groups for storage, browsing, sync and about. */
@Composable
fun NotesSettingsScreen(ctl: NotesController, nav: NotesNav) {
    val me = ctl.me
    Column(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface)) {
        PushedTopBar(t("android.notes.settings", "Notes Settings"), nav.pop)
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 24.dp)) {
            me?.storage?.let { s ->
                OwnWingGroup(t("android.notes.settings.storage", "Storage")) {
                    OwnWingRow(t("android.notes.settings.used", "Used"), FilesFormat.size(s.used), icon = { PlainIcon(Sym.Storage) })
                    OwnWingRow(t("android.notes.settings.notes", "Notes"), FilesFormat.size(s.notes), icon = { PlainIcon(Sym.StickyNote2) })
                    OwnWingRow(t("android.notes.settings.attachments", "Pictures and files"), FilesFormat.size(s.attachments), icon = { PlainIcon(Sym.AttachFile) })
                    OwnWingRow(t("android.notes.settings.versions", "Versions"), FilesFormat.size(s.versions), icon = { PlainIcon(Sym.History) })
                }
            }
            OwnWingGroup(t("android.notes.settings.browsing", "Browsing")) {
                OwnWingRow(t("android.notes.settings.gallery", "Gallery view"), icon = { PlainIcon(Sym.GridView) }, onClick = { ctl.chooseGallery(!ctl.gallery) }, trailing = { OwnWingSwitch(ctl.gallery, { ctl.chooseGallery(it) }) })
            }
            OwnWingGroup(t("android.notes.settings.sync", "Sync"), t("android.notes.settings.sync_note", "Edits made without a connection are kept on this phone and sent when your server answers.")) {
                OwnWingRow(t("android.notes.settings.waiting", "Waiting for your server"), if (ctl.pendingCount == 0) t("android.notes.settings.nothing", "Nothing") else ctl.pendingCount.toString(), icon = { PlainIcon(Sym.CloudSync) })
            }
            OwnWingGroup(t("android.notes.settings.about", "About"), t("android.notes.settings.lock_note", "Locked notes ask for your fingerprint or face unlock. It is a lock, not encryption: the server can read your notes.")) {
                OwnWingRow(t("android.notes.settings.server", "Server"), ctl.app.host(ModuleID.NOTES), icon = { PlainIcon(Sym.Dns) })
            }
        }
    }
}
