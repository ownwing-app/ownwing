package app.ownwing.app

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.material3.ButtonDefaults
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.material3.Button
import androidx.compose.material3.carousel.CarouselDefaults
import androidx.compose.material3.carousel.CarouselState
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.carousel.HorizontalUncontainedCarousel
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.carousel.rememberCarouselState
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.ownwing.calendar.TodayLine
import app.ownwing.core.AppEntry
import app.ownwing.core.ModuleID
import app.ownwing.files.FilesKind
import app.ownwing.files.ui.icon
import app.ownwing.files.ui.typeTone
import app.ownwing.core.WorkspaceSearch
import app.ownwing.core.t
import app.ownwing.notes.ui.NotesController
import app.ownwing.ui.AppMark
import app.ownwing.ui.AppTile
import app.ownwing.ui.Metrics
import app.ownwing.ui.ModuleAccountMenu
import app.ownwing.ui.ModuleLook
import app.ownwing.ui.ModuleMark
import app.ownwing.ui.OwnWingRefresh
import app.ownwing.ui.OwnWingSearchBar
import app.ownwing.ui.EmphasizedRootTopBar
import app.ownwing.ui.SectionHeader
import app.ownwing.ui.rememberRootScrollBehavior
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter

/** An app on the hub's grid. */
class HubTile(val key: String, val name: String, val status: String?, val open: () -> Unit, val mark: @Composable () -> Unit)

/** A quick action under the search bar. */
class HubAction(val label: String, val icon: ImageVector, val onClick: () -> Unit, val tag: String)

/** A file of the Recent files carousel: its name and, when it has one, a thumbnail ([load] runs off the main thread). */
class HubRecent(val key: String, val name: String, val kind: FilesKind, val load: suspend () -> ImageBitmap?)

/**
 * Home: where every app starts. A greeting in a large flexible bar with the avatar (the account sheet), the
 * search bar, quick actions, Today, Recent files, whatever cards a module adds (the Photos memory), then the
 * apps this person has as a grid of tiles (a native module opens here; a web app opens in the browser).
 */
@Composable
fun HubScreen(app: AppModel, nav: Nav) {
    val scope = rememberCoroutineScope()
    var refreshing by remember { mutableStateOf(false) }
    var today by remember { mutableStateOf<List<TodayLine>>(emptyList()) }
    var recent by remember { mutableStateOf<List<HubRecent>>(emptyList()) }
    var text by remember { mutableStateOf("") }
    var quickNote by remember { mutableStateOf(false) }
    val filesUp = app.connected[ModuleID.FILES] == true
    LaunchedEffect(app.connected[ModuleID.CALENDAR], app.connected[ModuleID.REMINDERS]) { today = app.loadToday() }
    LaunchedEffect(filesUp) {
        recent = if (!filesUp) emptyList() else try {
            app.files.recent().take(10).map { n ->
                HubRecent("${n.id}:${n.ver}", n.name, n.kind) {
                    if (!n.thumb || n.kind == FilesKind.FOLDER) null
                    else withContext(Dispatchers.Default) { app.files.thumb(n, "m").let { BitmapFactory.decodeByteArray(it, 0, it.size)?.asImageBitmap() } }
                }
            }
        } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (_: Exception) { emptyList() }
    }
    val query = WorkspaceSearch.query(text)
    val result = rememberHubSearch(app, query)
    val open = { m: ModuleID -> nav.push(Screen.Module(m)) }
    val actions = buildList {
        if (app.connected[ModuleID.NOTES] == true) add(HubAction(t("android.notes.quick.title", "Quick note"), Sym.EditNote, { quickNote = true }, "hub.quicknote"))
        if (app.connected[ModuleID.FILES] == true) add(HubAction(t("android.hub.upload", "Upload"), Sym.CloudUpload, { open(ModuleID.FILES) }, "hub.upload"))
        if (app.connected[ModuleID.CALENDAR] == true) add(HubAction(t("android.hub.new_event", "New event"), Sym.Event, { open(ModuleID.CALENDAR) }, "hub.newevent"))
    }
    fun tile(m: ModuleID) = HubTile("module-${m.id}", m.title, moduleStatus(app, m), { open(m) }, { ModuleMark(m, 64.dp) })
    HubLayout(
        greeting = hello(), subtitle = subtitle(app),
        avatar = { ModuleAccountMenu(settings = { nav.push(Screen.Settings()) }, showAllApps = false) },
        query = text, onQuery = { text = it },
        actions = actions, today = today, openModule = open, recent = recent,
        searching = query != null,
        results = { HubSearchResults(query ?: "", result, open) },
        extra = { HubHooks.extraCards.forEach { card -> card(app, nav) } },
        core = app.modules.filter { app.isCore(it) }.map(::tile),
        more = app.modules.filter { !app.isCore(it) }.map(::tile) +
            app.adaptiveApps.map { e -> HubTile("adaptive-${e.id}", e.name, null, { nav.push(Screen.Adaptive(e.id)) }, { AppMark(ModuleLook.of(e.color), null, e.name, 64.dp) }) } +
            app.webApps.map { e -> HubTile("web-${e.id}", e.name, null, { nav.openUrl(e.url) }, { WebMark(e) }) },
        tagline = t("android.hub.tagline", "Your agentic private cloud."),
        refreshing = refreshing,
        onRefresh = { refreshing = true; scope.launch { app.refreshAccount(); app.connectAll(); today = app.loadToday(); refreshing = false } },
    )
    if (quickNote) QuickNoteSheet(app) { quickNote = false }
}

@Composable
private fun WebMark(e: AppEntry) {
    val c = MaterialTheme.colorScheme
    Box {
        AppMark(ModuleLook.of(e.color), null, e.name, 64.dp)
        Box(Modifier.align(Alignment.BottomEnd).size(20.dp).clip(CircleShape).background(c.surfaceContainerHigh), contentAlignment = Alignment.Center) {
            Icon(Sym.OpenInNew, t("android.hub.opens_in_browser", "Opens in your browser"), tint = c.onSurface, modifier = Modifier.size(14.dp))
        }
    }
}

/** What a tile says under the name: nothing while the app is up. */
private fun moduleStatus(app: AppModel, m: ModuleID): String? = when {
    app.connected[m] == true -> null
    !app.isSetUp(m) -> t("android.hub.tile.not_set_up", "Not set up")
    app.connectErrors[m] != null -> t("android.hub.tile.offline", "Can't connect")
    else -> t("android.hub.tile.connecting", "Connecting…")
}

/** The hub's quick note: a line or two of text becomes a note at the top of Notes (offline, kept and sent later). */
@Composable
private fun QuickNoteSheet(app: AppModel, close: () -> Unit) {
    val ctl = remember { NotesController.of(app) }
    val scope = rememberCoroutineScope()
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var text by remember { mutableStateOf("") }
    var error by remember { mutableStateOf<String?>(null) }
    ModalBottomSheet(onDismissRequest = close, sheetState = sheet) {
        Column(Modifier.fillMaxWidth().padding(start = 24.dp, end = 24.dp, bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Text(t("android.notes.quick.title", "Quick note"), style = MaterialTheme.typography.headlineSmallEmphasized)
            OutlinedTextField(
                text, { text = it; error = null }, Modifier.fillMaxWidth().testTag("hub.quicknote.field"), minLines = 3,
                placeholder = { Text(t("android.notes.quick.placeholder", "Jot something down")) },
                isError = error != null, supportingText = error?.let { e -> { Text(e) } },
                shape = MaterialTheme.shapes.large,
            )
            Button(
                onClick = {
                    scope.launch {
                        try { if (ctl.quickNote(text)) sheet.hide().also { close() } } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { error = e.sentence }
                    }
                },
                enabled = text.isNotBlank(), modifier = Modifier.fillMaxWidth().heightIn(min = ButtonDefaults.MediumContainerHeight), shapes = ButtonDefaults.shapes(),
                contentPadding = ButtonDefaults.contentPaddingFor(ButtonDefaults.MediumContainerHeight),
            ) { Text(t("android.notes.quick.save", "Save")) }
        }
    }
}

/**
 * The hub's layout, apart from the model (the screenshots draw it from plain data). Compact widths are a
 * six-column grid (full-width items, tiles three to a row); from 600 dp it has twelve columns: Today and
 * Recent files side by side, tiles six to a row.
 */
@Composable
fun HubLayout(
    greeting: String, subtitle: String, avatar: @Composable () -> Unit,
    query: String, onQuery: (String) -> Unit,
    actions: List<HubAction>, today: List<TodayLine>, openModule: (ModuleID) -> Unit, recent: List<HubRecent>,
    searching: Boolean, results: @Composable () -> Unit, extra: @Composable () -> Unit,
    core: List<HubTile>, more: List<HubTile>, tagline: String,
    refreshing: Boolean, onRefresh: () -> Unit,
) {
    val c = MaterialTheme.colorScheme
    val scroll = rememberRootScrollBehavior()
    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection).testTag("hub"),
        containerColor = c.surface,
        topBar = { EmphasizedRootTopBar(greeting, subtitle, scroll, actions = { avatar() }) },
    ) { pad ->
        BoxWithConstraints(Modifier.fillMaxSize()) {
            val wide = maxWidth >= 600.dp
            val cols = if (wide) 12 else 6
            val full = GridItemSpan(cols)
            val half = GridItemSpan(if (wide) cols / 2 else cols)
            val tileSpan = GridItemSpan(2)
            val margin = if (wide) 24.dp else Metrics.pageMargin
            val dir = LocalLayoutDirection.current
            OwnWingRefresh(refreshing, onRefresh, Modifier.fillMaxSize()) {
                LazyVerticalGrid(
                    GridCells.Fixed(cols), Modifier.fillMaxSize().testTag("hub.grid"),
                    contentPadding = PaddingValues(
                        start = margin + pad.calculateStartPadding(dir), end = margin + pad.calculateEndPadding(dir),
                        top = pad.calculateTopPadding() + 8.dp, bottom = pad.calculateBottomPadding() + 24.dp,
                    ),
                    horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    item(key = "search", span = { full }) { OwnWingSearchBar(query, onQuery, t("android.hub.search", "Search your apps"), Modifier.animateItem().testTag("hub.search")) }
                    if (searching) {
                        item(key = "results", span = { full }) { results() }
                    } else {
                        if (actions.isNotEmpty()) item(key = "actions", span = { full }) { QuickActions(actions, Modifier.animateItem()) }
                        if (today.isNotEmpty()) item(key = "today", span = { half }) { TodayGroup(today, openModule, Modifier.animateItem()) }
                        if (recent.isNotEmpty()) item(key = "recent", span = { half }) { RecentFiles(recent, Modifier.animateItem()) { openModule(ModuleID.FILES) } }
                        item(key = "extra", span = { full }) { Column(verticalArrangement = Arrangement.spacedBy(8.dp)) { extra() } }
                        tiles(t("android.hub.ownwing_apps", "OwnWing apps"), core, full, tileSpan)
                        tiles(t("android.hub.more_apps", "More apps"), more, full, tileSpan)
                        item(key = "tagline", span = { full }) {
                            Text(
                                tagline, style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant, textAlign = TextAlign.Center,
                                modifier = Modifier.fillMaxWidth().padding(top = 16.dp),
                            )
                        }
                    }
                }
            }
        }
    }
}

private fun LazyGridScope.tiles(header: String, list: List<HubTile>, full: GridItemSpan, span: GridItemSpan) {
    if (list.isEmpty()) return
    item(key = "head-$header", span = { full }) { SectionHeader(header, Modifier.padding(top = 8.dp)) }
    items(list, key = { it.key }, span = { span }) { t ->
        AppTile(t.name, t.status, t.open, Modifier.animateItem().testTag("hub.tile.${t.key}"), t.mark)
    }
}

/**
 * Quick note, Upload, New event: tonal buttons whose corners morph as they are pressed, wrapping onto a second
 * line at a large font. (M3's `ButtonGroup` moved the last button into its overflow menu with room to spare, so
 * this is a plain `FlowRow` with the group's spacing.)
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun QuickActions(actions: List<HubAction>, modifier: Modifier = Modifier) {
    FlowRow(modifier.fillMaxWidth().padding(vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        actions.forEach { a ->
            FilledTonalButton(
                onClick = a.onClick, shapes = ButtonDefaults.shapes(), modifier = Modifier.testTag(a.tag),
                contentPadding = PaddingValues(horizontal = 12.dp),
            ) {
                Icon(a.icon, null, Modifier.size(ButtonDefaults.IconSize))
                Text(a.label, Modifier.padding(start = 4.dp), maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

/** Recent files: a carousel of thumbnails, each with its name. */
@Composable
private fun RecentFiles(files: List<HubRecent>, modifier: Modifier = Modifier, open: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Column(modifier.fillMaxWidth().testTag("hub.recent")) {
        SectionHeader(t("android.hub.recent_files", "Recent files"))
        val state = rememberCarouselState { files.size }
        HorizontalUncontainedCarousel(state, itemWidth = 132.dp, itemSpacing = 8.dp) { i ->
            val f = files[i]
            Column(Modifier.clickable(onClick = open)) {
                val bitmap by produceState<ImageBitmap?>(null, f.key) { value = runCatching { f.load() }.getOrNull() }
                val tone = typeTone(f.kind)
                Box(
                    Modifier.fillMaxWidth().aspectRatio(1f).maskClip(MaterialTheme.shapes.largeIncreased).background(tone.container),
                    contentAlignment = Alignment.Center,
                ) {
                    val shown = bitmap
                    if (shown != null) Image(shown, null, contentScale = ContentScale.Crop, modifier = Modifier.fillMaxSize())
                    else Icon(f.kind.icon(), null, tint = tone.content, modifier = Modifier.size(40.dp))
                }
                Text(f.name, style = MaterialTheme.typography.labelLarge, color = c.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 6.dp, start = 4.dp, end = 4.dp))
            }
        }
    }
}

private fun hello(): String {
    val h = LocalDateTime.now().hour
    return when {
        h < 5 -> t("android.hub.good_night", "Good night")
        h < 12 -> t("android.hub.good_morning", "Good morning")
        h < 18 -> t("android.hub.good_afternoon", "Good afternoon")
        else -> t("android.hub.good_evening", "Good evening")
    }
}

private fun subtitle(app: AppModel): String {
    val locale = java.util.Locale.getDefault()
    val date = LocalDateTime.now().format(DateTimeFormatter.ofPattern(android.text.format.DateFormat.getBestDateTimePattern(locale, "EEEEMMMMd"), locale))
    val total = app.modules.size
    val n = app.modules.count { app.connected[it] == true }
    return when {
        n != total -> t("android.hub.some_connected", "{date} · {n} of {total, plural, one {# app} other {# apps}} connected", mapOf("date" to date, "n" to n, "total" to total))
        total == 1 -> t("android.hub.one_connected", "{date} · your app is connected", mapOf("date" to date))
        else -> t("android.hub.all_connected", "{date} · all {total} apps connected", mapOf("date" to date, "total" to total))
    }
}
