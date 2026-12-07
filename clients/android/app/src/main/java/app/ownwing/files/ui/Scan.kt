package app.ownwing.files.ui

import androidx.compose.material3.MaterialTheme
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.Paint
import android.graphics.pdf.PdfDocument
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import app.ownwing.core.t
import app.ownwing.files.Quad
import app.ownwing.files.ScanEdges
import app.ownwing.scan.ScanCrop
import app.ownwing.scan.ScanPdf
import app.ownwing.scan.decode
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Scan documents to PDF, on the phone and without Google's scanner (which needs Play services): the
 * phone's own camera takes each page (or pages come from the gallery), the pages are put in order,
 * tidied (colour, or black and white) and written to one PDF with the framework's `PdfDocument`,
 * then sent into a folder like any upload. Each page is cropped to the paper it finds (`ScanEdges`,
 * pure Kotlin, tested on the JVM) and straightened with a perspective transform; "Crop" turns it off.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun ScanScreen(ctl: FilesController, parent: Int?, parentName: String, close: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val context = LocalContext.current
    val dir = remember { File(context.cacheDir, "scan").also { it.mkdirs() } }
    val pages = remember { mutableStateListOf<ScanPage>() }
    val scope = rememberCoroutineScope()
    fun add(f: File) { val page = ScanPage(f); pages.add(page); scope.launch { page.quad = withContext(Dispatchers.Default) { ScanCrop.detect(f) } } }
    var shot by remember { mutableStateOf<File?>(null) }
    var bw by remember { mutableStateOf(false) }
    var name by remember { mutableStateOf("Scan " + SimpleDateFormat("yyyy-MM-dd HH.mm", Locale.US).format(Date())) }
    var destination by remember { mutableStateOf(parent to parentName) }
    var picking by remember { mutableStateOf(false) }
    var saving by remember { mutableStateOf(false) }

    val camera = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { ok -> shot?.let { if (ok && it.length() > 0) add(it) else it.delete() }; shot = null }
    val gallery = rememberLauncherForActivityResult(ActivityResultContracts.GetMultipleContents()) { uris ->
        for (u in uris) runCatching {
            val f = File(dir, "page-${System.nanoTime()}.jpg")
            context.contentResolver.openInputStream(u)?.use { i -> f.outputStream().use { o -> i.copyTo(o) } }
            add(f)
        }
    }
    fun take() { val f = File(dir, "page-${System.nanoTime()}.jpg"); shot = f; camera.launch(ctl.uriFor(f)) }

    ModalBottomSheet(
        onDismissRequest = { if (!saving) { pages.forEach { it.file.delete() }; close() } },
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        sheetGesturesEnabled = !saving,
    ) {
        Column(Modifier.fillMaxWidth().fillMaxHeight(0.92f).navigationBarsPadding().padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(t("android.files.scan.title", "Scan documents"), style = MaterialTheme.typography.titleLarge, color = p.onSurface, modifier = Modifier.padding(horizontal = 8.dp))
            Text(t("android.files.scan.note", "Take a photo of each page, in order. They're put together in one PDF."), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(horizontal = 8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = ::take, enabled = !saving) { ButtonGlyph(Sym.PhotoCamera); Text(t("android.files.scan.take", "Take a photo")) }
                FilledTonalButton(onClick = { gallery.launch("image/*") }, enabled = !saving) { ButtonGlyph(Sym.PhotoLibrary); Text(t("android.files.scan.gallery", "From photos")) }
            }
            LazyRow(Modifier.fillMaxWidth().weight(1f), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                itemsIndexed(pages.toList(), key = { _, pg -> pg.file.path }) { i, pg ->
                    val bmp = remember(pg.file, pg.active) { decode(pg.file, 600)?.let { b -> pg.active?.let { ScanCrop.crop(b, it) } ?: b }?.asImageBitmap() }
                    Column(Modifier.size(width = 180.dp, height = 300.dp).clip(MaterialTheme.shapes.medium).background(p.surfaceContainer), horizontalAlignment = Alignment.CenterHorizontally) {
                        Box(Modifier.weight(1f).fillMaxWidth()) { if (bmp != null) Image(bmp, null, contentScale = ContentScale.Fit, modifier = Modifier.fillMaxSize()) }
                        if (pg.quad != null) FilterChip(pg.crop, { pg.crop = !pg.crop }, { Text(t("android.files.scan.crop", "Crop")) }, leadingIcon = { Icon(Sym.Crop, null, Modifier.size(FilterChipDefaults.IconSize)) })
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            IconButton(onClick = { if (i > 0) { val x = pages.removeAt(i); pages.add(i - 1, x) } }) { Icon(Sym.ArrowBack, t("android.files.scan.earlier", "Earlier"), tint = p.primary) }
                            Text("${i + 1}", color = p.onSurface, style = MaterialTheme.typography.labelLarge)
                            IconButton(onClick = { if (i < pages.lastIndex) { val x = pages.removeAt(i); pages.add(i + 1, x) } }) { Icon(Sym.ArrowForward, t("android.files.scan.later", "Later"), tint = p.primary) }
                            IconButton(onClick = { pages.removeAt(i).file.delete() }) { Icon(Sym.Close, t("android.files.scan.remove", "Remove page"), tint = p.error) }
                        }
                    }
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(horizontal = 8.dp)) {
                FilterChip(!bw, { bw = false }, { Text(t("android.files.scan.colour", "Colour")) }, leadingIcon = if (!bw) ({ Icon(Sym.Check, null, Modifier.size(FilterChipDefaults.IconSize)) }) else null)
                FilterChip(bw, { bw = true }, { Text(t("android.files.scan.bw", "Black and white")) }, leadingIcon = if (bw) ({ Icon(Sym.Check, null, Modifier.size(FilterChipDefaults.IconSize)) }) else null)
            }
            OutlinedTextField(name, { name = it }, singleLine = true, label = { Text(t("android.files.scan.name", "Name")) }, modifier = Modifier.fillMaxWidth(), supportingText = { Text(".pdf") })
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(start = 8.dp)) {
                Text(t("android.files.scan.into", "Into {folder}", mapOf("folder" to destination.second)), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
                TextButton(onClick = { picking = true }) { Text(t("android.files.scan.change", "Change")) }
            }
            Button(
                onClick = {
                    saving = true
                    val list = pages.toList()
                    val files = list.map { it.file }
                    val quads = list.map { it.active }
                    ctl.launch {
                        try {
                            val pdf = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) { ScanPdf.write(files, File(dir, "scan-${System.nanoTime()}.pdf"), bw, quads) }
                            ctl.upload(FilesController.FileSource(pdf), app.ownwing.files.FilesRules.clean(name).removeSuffix(".pdf") + ".pdf", destination.first, destination.second) { pdf.delete(); files.forEach { it.delete() } }
                            close()
                        } finally { saving = false }
                    }
                },
                enabled = pages.isNotEmpty() && !saving && app.ownwing.files.FilesRules.problem(name) == null, modifier = Modifier.fillMaxWidth().height(ButtonDefaults.MediumContainerHeight),
            ) {
                if (saving) { LoadingIndicator(Modifier.size(24.dp), color = p.onPrimary); Spacer(Modifier.width(8.dp)) }
                Text(t("android.files.scan.save", "Save as PDF"))
            }
        }
    }
    if (picking) FolderPicker(ctl, t("android.files.scan.into_title", "Save in…"), t("android.files.scan.here", "Save here"), emptySet(), { picking = false }) { id, n -> destination = id to n; picking = false }
}

/** One page of the scan: its photo, the paper found in it, and whether to crop to it. */
class ScanPage(val file: File) {
    var quad by mutableStateOf<Quad?>(null)
    var crop by mutableStateOf(true)
    val active: Quad? get() = if (crop) quad else null
}
