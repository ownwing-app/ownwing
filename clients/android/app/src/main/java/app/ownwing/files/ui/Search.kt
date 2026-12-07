package app.ownwing.files.ui

import app.ownwing.ui.OwnWingSearchBar

import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.layout.size
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.app.sentence
import app.ownwing.core.t
import app.ownwing.files.FilesDocType
import app.ownwing.files.FilesKind
import app.ownwing.files.search
import app.ownwing.files.FilesNode
import app.ownwing.files.FilesSpace
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.delay

private fun kindLabel(k: FilesKind) = when (k) {
    FilesKind.FOLDER -> t("android.files.kind.folders", "Folders")
    FilesKind.DOC -> t("android.files.kind.documents", "Documents")
    FilesKind.SHEET -> t("android.files.kind.spreadsheets", "Spreadsheets")
    FilesKind.SLIDES -> t("android.files.kind.presentations", "Presentations")
    FilesKind.PDF -> t("android.files.kind.pdfs", "PDFs")
    FilesKind.IMAGE -> t("android.files.kind.images", "Images")
    FilesKind.VIDEO -> t("android.files.kind.videos", "Videos")
    FilesKind.AUDIO -> t("android.files.kind.audio", "Audio")
    FilesKind.ARCHIVE -> t("android.files.kind.archives", "Archives")
    FilesKind.CODE -> t("android.files.kind.code", "Code")
    FilesKind.TEXT -> t("android.files.kind.text", "Text")
    FilesKind.OTHER -> t("android.files.kind.other", "Other")
}

/** Search names and the words inside documents, with the web's filters: type, when it changed, starred, tag. */
@Composable
fun SearchScreen(ctl: FilesController, nav: FilesNav) {
    val p = MaterialTheme.colorScheme
    var query by remember { mutableStateOf("") }
    var kind by remember { mutableStateOf<FilesKind?>(null) }
    var whenDays by remember { mutableStateOf<Int?>(null) }
    var starred by remember { mutableStateOf(false) }
    var tag by remember { mutableStateOf<String?>(null) }
    var tags by remember { mutableStateOf(listOf<String>()) }
    var doctype by remember { mutableStateOf<FilesDocType?>(null) }
    var sensitive by remember { mutableStateOf(false) }
    var results by remember { mutableStateOf<List<FilesNode>?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var selecting by remember { mutableStateOf(false) }
    var selected by remember { mutableStateOf(setOf<Int>()) }
    LaunchedEffect(Unit) { tags = runCatching { ctl.api.tags().map { it.tag } }.getOrDefault(emptyList()) }
    LaunchedEffect(query, kind, whenDays, starred, tag, doctype, sensitive, ctl.changed) {
        val q = query.trim()
        if (q.isEmpty() && kind == null && whenDays == null && !starred && tag == null && doctype == null && !sensitive) { results = null; return@LaunchedEffect }
        delay(250)
        try {
            results = ctl.api.search(q, type = kind?.name?.lowercase(), after = whenDays?.let { System.currentTimeMillis() - it * 86_400_000L }, starred = starred, tag = tag, doctype = doctype, sensitive = sensitive)
            error = null
        } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { error = e.sentence }
    }
    Column(Modifier.fillMaxSize()) {
        TopBar(t("android.files.search.title", "Search"), nav.pop)
        OwnWingSearchBar(query, { query = it }, t("android.files.search.prompt_words", "Names and words in your drive"), Modifier.padding(horizontal = 16.dp))
        LazyRow(Modifier.padding(vertical = 4.dp), contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            items(listOf(FilesKind.FOLDER, FilesKind.DOC, FilesKind.SHEET, FilesKind.SLIDES, FilesKind.PDF, FilesKind.IMAGE, FilesKind.VIDEO, FilesKind.AUDIO, FilesKind.ARCHIVE, FilesKind.CODE, FilesKind.TEXT)) { k ->
                FilterChip(kind == k, { kind = if (kind == k) null else k }, { Text(kindLabel(k), fontSize = 13.sp) })
            }
        }
        LazyRow(Modifier.padding(bottom = 4.dp), contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            items(listOf(1 to t("android.files.when.today", "Today"), 7 to t("android.files.when.week", "Last 7 days"), 30 to t("android.files.when.month", "Last 30 days"), 365 to t("android.files.when.year", "Last 12 months"))) { (d, label) ->
                FilterChip(whenDays == d, { whenDays = if (whenDays == d) null else d }, { Text(label, fontSize = 13.sp) })
            }
            item { FilterChip(starred, { starred = !starred }, { Text(t("android.files.tab.starred", "Starred"), fontSize = 13.sp) }) }
        }
        LazyRow(Modifier.padding(bottom = 4.dp), contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            items(FilesDocType.chips) { d -> FilterChip(doctype == d, { doctype = if (doctype == d) null else d }, { Text(d.label, fontSize = 13.sp) }) }
            item { FilterChip(sensitive, { sensitive = !sensitive }, { Text(t("android.files.search.sensitive", "Sensitive"), fontSize = 13.sp) }, leadingIcon = { Icon(Sym.Shield, null, Modifier.size(FilterChipDefaults.IconSize)) }) }
        }
        if (tags.isNotEmpty()) LazyRow(Modifier.padding(bottom = 4.dp), contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            items(tags) { x -> FilterChip(tag.equals(x, true), { tag = if (tag.equals(x, true)) null else x }, { Text("# $x", fontSize = 13.sp) }) }
        }
        error?.let { ErrorBanner(it) }
        val found = results
        if (found == null) Text(t("android.files.search.hint_words", "Search every name in your drive, and the words inside your documents."), color = p.onSurfaceVariant, fontSize = 14.sp, modifier = Modifier.padding(24.dp))
        else {
            Text(if (found.isEmpty()) t("android.files.search.none", "No matches") else t("android.files.search.count", "{count, plural, one {# result} other {# results}}", mapOf("count" to found.size)), color = p.onSurfaceVariant, fontSize = 13.sp, modifier = Modifier.padding(start = 20.dp, bottom = 4.dp))
            NodeCollection(
                ctl, found, FilesSpace.Own, true, null, false, "", selecting, selected, { selected = it; selecting = it.isNotEmpty() },
                open = { n, list -> if (n.folder) nav.push(FilesRoute.Folder(n.id, n.name)) else nav.view(list.filter { !it.folder }, list.filter { !it.folder }.indexOfFirst { it.id == n.id }.coerceAtLeast(0), FilesSpace.Own, "owner") },
                modifier = Modifier.weight(1f), showWhere = true, grid = false,
            )
            if (selecting && selected.isNotEmpty()) SelectionBar(ctl, found.filter { it.id in selected }, FilesSpace.Own, true, false) { selecting = false; selected = emptySet() }
        }
    }
}
