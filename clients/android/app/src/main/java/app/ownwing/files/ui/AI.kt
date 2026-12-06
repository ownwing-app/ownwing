package app.ownwing.files.ui

import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.app.sentence
import app.ownwing.core.t
import app.ownwing.files.FilesAIRules
import app.ownwing.files.FilesAIStatus
import app.ownwing.files.FilesAskAnswer
import app.ownwing.files.FilesDocType
import app.ownwing.files.FilesDuplicates
import app.ownwing.files.FilesFormat
import app.ownwing.files.FilesNode
import app.ownwing.files.FilesNodeAI
import app.ownwing.files.FilesSensitive
import app.ownwing.files.FilesSpace
import app.ownwing.files.FilesSuggestion
import app.ownwing.files.FilesSummaryAnswer
import app.ownwing.files.FilesTips
import app.ownwing.files.accept
import app.ownwing.files.ask
import app.ownwing.files.aiStatus
import app.ownwing.files.dismiss
import app.ownwing.files.duplicates
import app.ownwing.files.nodeAI
import app.ownwing.files.rebuildAI
import app.ownwing.files.setAI
import app.ownwing.files.similar
import app.ownwing.files.suggestions
import app.ownwing.files.summary
import app.ownwing.files.tips
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.PlainIcon
import app.ownwing.ui.ModuleLook
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingSwitch
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay

// Files phase 4 on Android (the iPhone's Screens/AI.swift, the web's pages/AI.tsx): Ask your files,
// Tidy up (suggestions, storage tips, duplicates), Settings › Search & AI, the marks on a row and the
// Details section. Everything runs on the server; ask and summaries only when it has a GPU.

private fun files(n: Int) = t("android.files.ai.files_count", "{count, plural, one {# file} other {# files}}", mapOf("count" to n))

/** The "By meaning" mark on a search hit found by its meaning alone. */
@Composable
fun MeaningMark() {
    val p = MaterialTheme.colorScheme
    Row(Modifier.clip(RoundedCornerShape(6.dp)).background(p.primaryContainer).padding(horizontal = 6.dp, vertical = 1.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(3.dp)) {
        Icon(Sym.AutoAwesome, null, tint = p.primary, modifier = Modifier.size(11.dp))
        Text(t("android.files.search.by_meaning", "By meaning"), color = p.primary, fontSize = 11.sp, maxLines = 1)
    }
}

/** The sensitive-file guard's mark on a row (its reasons are the description). */
@Composable
fun SensitiveMark(codes: List<String>, modifier: Modifier = Modifier) {
    val p = MaterialTheme.colorScheme
    Icon(Sym.Shield, codes.joinToString(", ") { FilesSensitive.label(it) }, tint = p.error, modifier = modifier.size(15.dp))
}

/** "Needs a GPU": ask and summaries are off on a server without one. */
@Composable
fun NeedsGpuNote(message: String? = null) {
    val p = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().padding(vertical = 24.dp, horizontal = 16.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Icon(Sym.Memory, null, tint = p.outline, modifier = Modifier.size(36.dp))
        Text(t("android.files.ai.needs_gpu_title", "Needs a GPU"), color = p.onSurface, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
        Text(
            message?.takeIf { it.isNotEmpty() } ?: t("android.files.ai.needs_gpu", "Ask and summaries run on a local language model, which needs a GPU on your server. Search by meaning, text in scans, types, duplicates and tips work without one."),
            color = p.onSurfaceVariant, fontSize = 14.sp, textAlign = TextAlign.Center,
        )
    }
}

/** A compact row for a node on the AI pages: glyph, name, where and how big; a tap opens it. */
@Composable
private fun AINodeRow(ctl: FilesController, n: FilesNode, trailing: String? = null, onClick: () -> Unit) {
    val p = MaterialTheme.colorScheme
    Row(Modifier.fillMaxWidth().clickable(onClick = onClick).padding(horizontal = 14.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
        NodeGlyph(ctl, n)
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(n.name, color = p.onSurface, fontSize = 16.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                if (n.sensitive.isNotEmpty()) SensitiveMark(n.sensitive)
            }
            Text(listOfNotNull(n.folderName, if (n.folder) null else FilesFormat.size(n.size)).joinToString(" · "), color = p.onSurfaceVariant, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        if (trailing != null) Text(trailing, color = p.onSurfaceVariant, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
    }
}

private fun open(nav: FilesNav, n: FilesNode, list: List<FilesNode>) {
    if (n.folder) nav.push(FilesRoute.Folder(n.id, n.name))
    else nav.view(list.filter { !it.folder }, list.filter { !it.folder }.indexOfFirst { it.id == n.id }.coerceAtLeast(0), FilesSpace.Own, "owner")
}

// --- Ask your files ---

@Composable
fun AskScreen(ctl: FilesController, nav: FilesNav) {
    val p = MaterialTheme.colorScheme
    val look = ModuleLook.of(app.ownwing.core.ModuleID.FILES)
    var question by remember { mutableStateOf("") }
    var asked by remember { mutableStateOf("") }
    var answer by remember { mutableStateOf<FilesAskAnswer?>(null) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var status by remember { mutableStateOf<FilesAIStatus?>(null) }
    LaunchedEffect(Unit) { status = runCatching { ctl.api.aiStatus() }.getOrNull() }
    fun ask() {
        val q = question.trim()
        if (q.isEmpty() || busy) return
        asked = q; busy = true; error = null; answer = null
        ctl.launch {
            try { answer = ctl.api.ask(q) } catch (e: CancellationException) { throw e } catch (e: Exception) { error = e.sentence; if (e.isUnauthorizedError()) ctl.fail(e) } finally { busy = false }
        }
    }
    Column(Modifier.fillMaxSize()) {
        TopBar(t("android.files.ask.title", "Ask your files"), nav.pop)
        Column(Modifier.verticalScroll(rememberScrollState()).padding(start = 16.dp, end = 16.dp, bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            if (status?.gpu == false) NeedsGpuNote() else {
                Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(p.surfaceContainer).padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(question, { question = it }, placeholder = { Text(t("android.files.ask.prompt", "When does my lease end?")) }, maxLines = 4, modifier = Modifier.fillMaxWidth())
                    Button(onClick = ::ask, enabled = question.isNotBlank() && !busy, modifier = Modifier.fillMaxWidth()) {
                        ButtonGlyph(Sym.Send); Text(t("android.files.ask.ask", "Ask"))
                    }
                }
                Text(t("android.files.ask.note", "Answered from your own files by a model on your server. Nothing leaves it; the Vault and sensitive files are never read."), color = p.onSurfaceVariant, fontSize = 13.sp, modifier = Modifier.padding(horizontal = 4.dp))
                if (busy) Row(Modifier.padding(8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    LoadingIndicator(Modifier.size(20.dp), color = look.accent)
                    Text(t("android.files.ask.thinking", "Reading your files…"), color = p.onSurfaceVariant)
                }
                error?.let { ErrorBanner(it) }
                when (val a = answer) {
                    is FilesAskAnswer.Answer -> {
                        Text(asked, color = p.onSurfaceVariant, fontSize = 13.sp, modifier = Modifier.padding(horizontal = 4.dp))
                        Text(a.text, color = p.onSurface, fontSize = 16.sp, modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(p.surfaceContainer).padding(14.dp))
                        if (a.sources.isNotEmpty()) {
                            Text(t("android.files.ask.sources", "From these files").uppercase(), color = p.onSurfaceVariant, fontSize = 13.sp, modifier = Modifier.padding(start = 4.dp))
                            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(p.surfaceContainer)) {
                                for (s in FilesAIRules.ordered(a.sources, a.text)) {
                                    Row(Modifier.fillMaxWidth().clickable {
                                        ctl.launch { val d = ctl.api.details(s.id); nav.view(listOf(d.node), 0, FilesSpace.Own, "owner") }
                                    }.padding(14.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                        Box(Modifier.size(24.dp).clip(CircleShape).background(p.primaryContainer), contentAlignment = Alignment.Center) { Text("${s.n}", color = p.primary, fontSize = 12.sp, fontWeight = FontWeight.Bold) }
                                        Column(Modifier.weight(1f)) {
                                            Text(s.name, color = p.onSurface, fontSize = 16.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                            s.folderName?.let { Text(it, color = p.onSurfaceVariant, fontSize = 13.sp, maxLines = 1) }
                                            s.passage?.let { Text(it, color = p.onSurfaceVariant, fontSize = 13.sp, maxLines = 3, overflow = TextOverflow.Ellipsis) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    is FilesAskAnswer.NeedsGpu -> NeedsGpuNote(a.message)
                    null -> {}
                }
            }
        }
    }
}

private fun Throwable.isUnauthorizedError() = this is app.ownwing.core.ApiError.Unauthorized

// --- Tidy up ---

@Composable
fun TidyScreen(ctl: FilesController, nav: FilesNav) {
    val p = MaterialTheme.colorScheme
    val look = ModuleLook.of(app.ownwing.core.ModuleID.FILES)
    val tipsState = rememberLoad(ctl, "tidy:tips") { ctl.api.tips() }
    val dupsState = rememberLoad(ctl, "tidy:dups") { ctl.api.duplicates() }
    val sugState = rememberLoad(ctl, "tidy:suggestions") { ctl.api.suggestions() }
    var gone by remember { mutableStateOf(setOf<Int>()) }
    var busy by remember { mutableStateOf(setOf<Int>()) }
    fun act(s: FilesSuggestion, op: suspend () -> Unit) {
        busy = busy + s.id
        ctl.launch {
            try { op(); gone = gone + s.id; ctl.changed++ } finally { busy = busy - s.id }
        }
    }
    fun bunch(b: FilesTips.Bunch) = if (b.items.isEmpty()) t("android.files.tidy.none", "None") else t("android.files.tidy.bunch", "{files} · {size}", mapOf("files" to files(b.items.size), "size" to FilesFormat.size(b.bytes)))
    @Composable fun nodes(title: String, list: List<FilesNode>) {
        OwnWingGroup(title) { list.forEachIndexed { i, n -> AINodeRow(ctl, n) { open(nav, n, list) }; if (i < list.lastIndex) androidx.compose.material3.HorizontalDivider(Modifier.padding(start = 64.dp), thickness = 0.5.dp, color = p.outlineVariant) } }
    }
    Column(Modifier.fillMaxSize()) {
        TopBar(t("android.files.tidy.title", "Tidy up"), nav.pop)
        Column(Modifier.verticalScroll(rememberScrollState()).padding(start = 16.dp, end = 16.dp, bottom = 24.dp)) {
            OwnWingGroup(t("android.files.tidy.suggestions", "Suggestions"), t("android.files.tidy.suggestions_note", "Files left at the top of My Drive or in Downloads, and where they seem to belong. Nothing moves until you accept.")) {
                val list = sugState.value?.filter { it.id !in gone }
                when {
                    list == null && sugState.error != null -> ErrorBanner(sugState.error, Modifier.padding(12.dp))
                    list == null -> Box(Modifier.fillMaxWidth().padding(16.dp), contentAlignment = Alignment.Center) { LoadingIndicator(color = look.accent) }
                    list.isEmpty() -> Text(t("android.files.tidy.no_suggestions", "Nothing to file away: the top of My Drive and Downloads are tidy."), color = p.onSurfaceVariant, modifier = Modifier.padding(16.dp))
                    else -> list.forEach { s ->
                        Column(Modifier.padding(vertical = 6.dp)) {
                            AINodeRow(ctl, s.item) { open(nav, s.item, listOf(s.item)) }
                            Row(Modifier.padding(horizontal = 14.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                Icon(if (s.folder.isNew) Sym.CreateNewFolder else Sym.Folder, null, tint = p.primary, modifier = Modifier.size(18.dp))
                                Text(s.folder.path, color = p.onSurface, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                                Text("· " + s.reason, color = p.onSurfaceVariant, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            }
                            Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                Button({ act(s) { ctl.api.accept(s) } }, enabled = s.id !in busy, modifier = Modifier.weight(1f)) { Text(if (s.folder.isNew) t("android.files.tidy.accept_new", "Move to a new folder") else t("android.files.tidy.accept", "Move"), maxLines = 1) }
                                OutlinedButton({ act(s) { ctl.api.dismiss(s) } }, enabled = s.id !in busy, modifier = Modifier.weight(1f)) { Text(t("android.files.tidy.dismiss", "Not now")) }
                            }
                        }
                    }
                }
            }
            tipsState.value?.let { tp ->
                OwnWingGroup(t("android.files.tidy.space", "Space")) {
                    OwnWingRow(t("android.files.tidy.duplicates", "Duplicates"), if (tp.duplicates.groups == 0) t("android.files.tidy.none", "None") else t("android.files.tidy.dup_value", "{n, plural, one {# group} other {# groups}} · {size}", mapOf("n" to tp.duplicates.groups, "size" to FilesFormat.size(tp.duplicates.wasted))), icon = { PlainIcon(Sym.ContentCopy) })
                    OwnWingRow(t("android.files.tidy.old_downloads", "Old downloads"), bunch(tp.oldDownloads), icon = { PlainIcon(Sym.Download) })
                    OwnWingRow(t("android.files.tidy.installers", "Old installers"), bunch(tp.installers), icon = { PlainIcon(Sym.Inventory2) })
                    OwnWingRow(t("android.files.tab.trash", "Trash"), if (tp.trash.items == 0) t("android.files.tidy.none", "None") else t("android.files.tidy.trash_value", "{items} · {size}", mapOf("items" to t("android.files.tidy.items_count", "{count, plural, one {# item} other {# items}}", mapOf("count" to tp.trash.items)), "size" to FilesFormat.size(tp.trash.bytes))), icon = { PlainIcon(Sym.Delete) }, onClick = { nav.push(FilesRoute.Trash) })
                }
                if (tp.largest.isNotEmpty()) nodes(t("android.files.tidy.largest", "Largest files"), tp.largest)
                if (tp.oldDownloads.items.isNotEmpty()) nodes(t("android.files.tidy.old_downloads", "Old downloads"), tp.oldDownloads.items)
                if (tp.installers.items.isNotEmpty()) nodes(t("android.files.tidy.installers", "Old installers"), tp.installers.items)
            } ?: tipsState.error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            dupsState.value?.groups?.forEach { g ->
                nodes(if (g.copies) t("android.files.tidy.copies", "Exact copies · {size} extra", mapOf("size" to FilesFormat.size(g.wasted))) else t("android.files.tidy.similar", "Nearly the same"), g.items)
            }
        }
    }
}

// --- Settings › Search & AI ---

@Composable
fun AISettingsScreen(ctl: FilesController, nav: FilesNav) {
    val p = MaterialTheme.colorScheme
    val look = ModuleLook.of(app.ownwing.core.ModuleID.FILES)
    var status by remember { mutableStateOf<FilesAIStatus?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var confirm by remember { mutableStateOf(false) }
    // while it reads, the status follows every few seconds
    LaunchedEffect(Unit) {
        while (true) {
            try { status = ctl.api.aiStatus(); error = null } catch (e: CancellationException) { throw e } catch (e: Exception) { error = e.sentence; if (e.isUnauthorizedError()) ctl.fail(e) }
            val busy = status?.let { it.on && !it.done } ?: false
            delay(if (busy) 3_000 else 30_000)
        }
    }
    Column(Modifier.fillMaxSize()) {
        TopBar(t("android.files.ai.title", "Search & AI"), nav.pop)
        Column(Modifier.verticalScroll(rememberScrollState()).padding(start = 16.dp, end = 16.dp, bottom = 24.dp)) {
            val s = status
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            if (s == null) { if (error == null) Box(Modifier.fillMaxWidth().padding(24.dp), contentAlignment = Alignment.Center) { LoadingIndicator(color = look.accent) } }
            else {
                OwnWingGroup(footer = t("android.files.ai.on_note", "Search by meaning, text in scans, document types, duplicates, tips and suggestions, for your own files. It all runs on your server; the Vault is never read.")) {
                    OwnWingRow(t("android.files.ai.on", "Search & AI"), icon = { PlainIcon(Sym.AutoAwesome) }, trailing = {
                        OwnWingSwitch(s.on, { on -> ctl.launch { status = ctl.api.setAI(on) } })
                    })
                }
                if (s.on) {
                    OwnWingGroup(t("android.files.ai.status", "Status")) {
                        Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            Row {
                                Text(if (s.done) t("android.files.ai.indexed_all", "All files read") else t("android.files.ai.indexing", "Reading your files…"), color = p.onSurface, fontSize = 17.sp, modifier = Modifier.weight(1f))
                                Text(t("android.files.ai.progress", "{done} of {total}", mapOf("done" to s.indexed, "total" to s.total)), color = p.onSurfaceVariant, fontSize = 15.sp)
                            }
                            LinearWavyProgressIndicator(progress = { s.progress }, modifier = Modifier.fillMaxWidth())
                        }
                        OwnWingRow(t("android.files.ai.models", "Models"), if (s.ml) t("android.files.ai.models_on", "On the server") else t("android.files.ai.models_off", "Not reachable"), icon = { PlainIcon(Sym.Memory) })
                        OwnWingRow(t("android.files.ai.ask", "Ask and summaries"), if (s.gpu) t("android.files.ai.gpu_on", "On (GPU)") else t("android.files.ai.gpu_off", "Needs a GPU"), icon = { PlainIcon(Sym.ChatBubble) })
                        if (s.sensitive > 0) OwnWingRow(t("android.files.ai.sensitive", "Sensitive files"), files(s.sensitive), icon = { PlainIcon(Sym.Shield) })
                    }
                    if (s.types.isNotEmpty()) OwnWingGroup(t("android.files.ai.types", "Document types")) {
                        s.types.forEachIndexed { i, x -> OwnWingRow(x.docType.label, files(x.count), icon = { PlainIcon(Sym.Description) }) }
                    }
                    OwnWingGroup(footer = t("android.files.ai.rebuild_note", "Forgets what was learnt about your files and reads them all again, in the background.")) {
                        OwnWingRow(t("android.files.ai.rebuild", "Rebuild the index"), titleColor = p.primary, onClick = { confirm = true })
                    }
                }
            }
        }
    }
    if (confirm) ConfirmDialog(t("android.files.ai.rebuild_q", "Rebuild the index?"), t("android.files.ai.rebuild_note", "Forgets what was learnt about your files and reads them all again, in the background."), t("android.files.ai.rebuild", "Rebuild the index"), onDismiss = { confirm = false }) {
        ctl.launch { status = ctl.api.rebuildAI() }
    }
}

// --- the Details sheet's section ---

/** What the server's AI knows of a file: its type, the guard's flags, OCR, a summary (GPU) and similar files. */
@Composable
fun NodeAISection(ctl: FilesController, node: FilesNode) {
    if (node.folder || node.vault || node.trashedAt != null) return
    val p = MaterialTheme.colorScheme
    var info by remember(node.id) { mutableStateOf<FilesNodeAI?>(null) }
    var gpu by remember(node.id) { mutableStateOf(false) }
    var summary by remember(node.id) { mutableStateOf<String?>(null) }
    var summarising by remember(node.id) { mutableStateOf(false) }
    var similar by remember(node.id) { mutableStateOf(listOf<FilesNode>()) }
    var failed by remember(node.id) { mutableStateOf(false) }
    LaunchedEffect(node.id) {
        try {
            info = ctl.api.nodeAI(node.id)
            gpu = runCatching { ctl.api.aiStatus().gpu }.getOrDefault(false)
            similar = runCatching { ctl.api.similar(node.id) }.getOrDefault(emptyList())
        } catch (e: CancellationException) { throw e } catch (_: Exception) { failed = true }
    }
    if (failed) return
    Section(t("android.files.ai.section", "Search & AI")) {
        val i = info
        if (i == null) { Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { LoadingIndicator(Modifier.size(22.dp)) }; return@Section }
        i.doctype?.let { Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) { Text(t("android.files.ai.type", "Type"), color = p.onSurfaceVariant, fontSize = 15.sp); Text(FilesDocType.of(it).single, color = p.onSurface, fontSize = 15.sp) } }
        if (i.sensitive.isNotEmpty()) Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            SensitiveMark(i.sensitive, Modifier.padding(top = 2.dp))
            Column {
                Text(t("android.files.ai.looks_sensitive", "Looks sensitive"), color = p.onSurface, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                Text(i.sensitive.joinToString(", ") { FilesSensitive.label(it) }, color = p.onSurfaceVariant, fontSize = 13.sp)
            }
        }
        // text in scans: pictures and PDFs without words are read by OCR into the words index
        if (i.ocr) Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) { Text(t("android.files.ai.words", "Words"), color = p.onSurfaceVariant, fontSize = 15.sp); Text(t("android.files.ai.ocr", "Read from the picture"), color = p.onSurface, fontSize = 15.sp) }
        if (!i.indexed) Text(t("android.files.ai.not_yet", "Not read yet."), color = p.onSurfaceVariant, fontSize = 13.sp)
        val text = summary ?: i.summary
        if (text != null) Text(text, color = p.onSurface, fontSize = 15.sp)
        else if (gpu && i.sensitive.isEmpty()) TextButton(onClick = {
            summarising = true
            ctl.launch {
                try { when (val a = ctl.api.summary(node.id)) { is FilesSummaryAnswer.Summary -> summary = a.text; is FilesSummaryAnswer.NeedsGpu -> gpu = false } } finally { summarising = false }
            }
        }, enabled = !summarising) {
            ButtonGlyph(Sym.AutoAwesome); Text(t("android.files.ai.summarise", "Summarise"))
            if (summarising) LoadingIndicator(Modifier.padding(start = 10.dp).size(16.dp))
        }
    }
    if (similar.isNotEmpty()) Section(t("android.files.ai.similar", "Similar files")) {
        similar.forEach { n -> AINodeRow(ctl, n, if (n.copy) t("android.files.ai.copy", "Copy") else null) { ctl.sheet = FilesSheet.Details(n) } }
    }
}
