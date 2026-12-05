package app.ownwing.files.ui

import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.core.t
import app.ownwing.files.FilesFormat
import app.ownwing.files.FilesRules
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingSwitch
import app.ownwing.ui.PlainIcon
import app.ownwing.ui.symbols.Sym

/** Files' Settings, the iPhone's pages in Android's idiom (plain glyphs, no icon containers): Storage, Trash, Browsing, Vault and links, About. */
@Composable
fun FilesSettingsScreen(ctl: FilesController, nav: FilesNav) {
    val p = MaterialTheme.colorScheme
    val me = rememberLoad(ctl, "me") { ctl.api.me() }
    Column(Modifier.fillMaxSize()) {
        TopBar(t("android.files.settings", "Files Settings"), nav.pop)
        Column(Modifier.verticalScroll(rememberScrollState()).padding(start = 16.dp, end = 16.dp, bottom = 24.dp)) {
            me.error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            me.value?.storage?.let { s ->
                val (used, of) = FilesRules.storageLine(s)
                OwnWingGroup(t("android.files.settings.storage", "Storage"), t("android.files.settings.free", "{free} free on the server", mapOf("free" to FilesFormat.size(s.diskFree)))) {
                    OwnWingRow(t("android.files.settings.files", "Files"), FilesFormat.size(s.used), icon = { PlainIcon(Sym.Storage) })
                    OwnWingRow(t("android.files.tab.trash", "Trash"), FilesFormat.size(s.trash), icon = { PlainIcon(Sym.Delete) })
                    androidx.compose.material3.LinearWavyProgressIndicator(progress = { if (of > 0) (used.toFloat() / of).coerceIn(0f, 1f) else 0f }, modifier = Modifier.fillMaxWidth().padding(16.dp))
                }
            }
            OwnWingGroup(t("android.files.settings.places", "Places")) {
                OwnWingRow(t("android.files.tab.trash", "Trash"), icon = { PlainIcon(Sym.Delete) }, onClick = { nav.push(FilesRoute.Trash) })
                OwnWingRow(t("android.files.vault", "Vault"), icon = { PlainIcon(Sym.Lock) }, onClick = { nav.push(FilesRoute.Vault) })
                OwnWingRow(t("android.files.links", "Links"), icon = { PlainIcon(Sym.Link) }, onClick = { nav.push(FilesRoute.Links) })
            }
            OwnWingGroup(footer = t("android.files.settings.ai_note", "Search by meaning, text in scans, types, duplicates and tips, on your server.")) {
                OwnWingRow(t("android.files.ai.title", "Search & AI"), icon = { PlainIcon(Sym.AutoAwesome) }, onClick = { nav.push(FilesRoute.AISettings) })
            }
            OwnWingGroup(t("android.files.settings.browsing", "Browsing")) {
                OwnWingRow(t("android.files.settings.folders_first", "Folders show first"), icon = { PlainIcon(Sym.Folder) }, trailing = { OwnWingSwitch(ctl.foldersFirst, { ctl.chooseFoldersFirst(it) }) })
                OwnWingRow(t("android.files.settings.sort_by", "Sort by"), sortName(ctl.sortKey), icon = { PlainIcon(Sym.Sort) }, onClick = { ctl.sortBy(next(ctl.sortKey)) })
                OwnWingRow(t("android.files.settings.order", "Order"), if (ctl.sortReversed) t("android.files.settings.reversed", "Reversed") else t("android.files.settings.normal", "Normal"), icon = { PlainIcon(Sym.SwapVert) }, onClick = { ctl.sortBy(ctl.sortKey) })
                OwnWingRow(t("android.files.settings.view", "View"), if (ctl.viewGrid) t("android.files.view.grid", "Grid") else t("android.files.view.list", "List"), icon = { PlainIcon(Sym.ViewList) }, onClick = { ctl.chooseView(!ctl.viewGrid) })
            }
            OwnWingGroup(t("android.files.settings.about", "About"), t("android.files.settings.about_note", "OwnWing also appears in other apps' file pickers, and “Save to OwnWing” is in the share sheet.")) {
                OwnWingRow(t("android.files.settings.about_files", "Your files on your own server"))
                OwnWingRow(t("android.files.settings.server", "Server"), ctl.app.host(app.ownwing.core.ModuleID.FILES))
            }
        }
    }
}

internal fun sortName(k: FilesRules.SortKey) = when (k) {
    FilesRules.SortKey.NAME -> t("android.files.sort.name", "Name")
    FilesRules.SortKey.MODIFIED -> t("android.files.sort.modified", "Modified")
    FilesRules.SortKey.SIZE -> t("android.files.sort.size", "Size")
    FilesRules.SortKey.KIND -> t("android.files.sort.kind", "Kind")
    FilesRules.SortKey.STARRED -> t("android.files.sort.starred", "Starred")
}

private fun next(k: FilesRules.SortKey) = FilesRules.SortKey.entries[(k.ordinal + 1) % FilesRules.SortKey.entries.size]
