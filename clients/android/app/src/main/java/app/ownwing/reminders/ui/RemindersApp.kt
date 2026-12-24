package app.ownwing.reminders.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MaterialTheme.motionScheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import app.ownwing.app.AppModel
import app.ownwing.app.Nav
import app.ownwing.app.NotificationsBell
import app.ownwing.app.sentence
import app.ownwing.calendar.CalCalendar
import app.ownwing.calendar.CalDates
import app.ownwing.calendar.CalGrant
import app.ownwing.calendar.CalGrantee
import app.ownwing.calendar.CalGroups
import app.ownwing.calendar.CalIDs
import app.ownwing.calendar.CalKind
import app.ownwing.calendar.CalRepeat
import app.ownwing.calendar.CalRepeatState
import app.ownwing.calendar.CalRole
import app.ownwing.calendar.CalSource
import app.ownwing.calendar.ui.CalFormat
import app.ownwing.calendar.ui.RepeatEditor
import app.ownwing.core.FoundTarget
import app.ownwing.core.HomeReturn
import app.ownwing.core.ModuleID
import app.ownwing.core.isUnauthorized
import app.ownwing.core.t
import app.ownwing.reminders.Reminder
import app.ownwing.reminders.ReminderPatch
import app.ownwing.reminders.ReminderRules
import app.ownwing.reminders.RemindersModel
import app.ownwing.reminders.SmartList
import app.ownwing.ui.AssistChip
import app.ownwing.ui.BarButton
import app.ownwing.ui.Bird
import app.ownwing.ui.Brand
import app.ownwing.ui.Button
import app.ownwing.ui.ConfirmDialog
import app.ownwing.ui.Dot
import app.ownwing.ui.DropdownMenu
import app.ownwing.ui.EmptyState
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.FilterChip
import app.ownwing.ui.FlatField
import app.ownwing.ui.FloorScene
import app.ownwing.ui.FormColumn
import app.ownwing.ui.FormSection
import app.ownwing.ui.IconTile
import app.ownwing.ui.InkButton
import app.ownwing.ui.InputChip
import app.ownwing.ui.LoadingState
import app.ownwing.ui.MaxSteps
import app.ownwing.ui.Meter
import app.ownwing.ui.ModuleAccountMenu
import app.ownwing.ui.ModuleGate
import app.ownwing.ui.MomentText
import app.ownwing.ui.OwnWingFab
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingRefresh
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingSnackbar
import app.ownwing.ui.OwnWingSnackbarHost
import app.ownwing.ui.PimBar
import app.ownwing.ui.PimField
import app.ownwing.ui.PimPage
import app.ownwing.ui.PlainIcon
import app.ownwing.ui.PuzzleSteps
import app.ownwing.ui.RoomPage
import app.ownwing.ui.RoomScaffold
import app.ownwing.ui.RootTopBar
import app.ownwing.ui.ShareEntry
import app.ownwing.ui.ShareTarget
import app.ownwing.ui.SharingEditor
import app.ownwing.ui.SwatchPicker
import app.ownwing.ui.SwitchRow
import app.ownwing.ui.isDark
import app.ownwing.ui.parseHex
import app.ownwing.ui.rememberFabExpanded
import app.ownwing.ui.rememberOwnWingSnackbar
import app.ownwing.ui.rememberPickers
import app.ownwing.ui.rememberRootScrollBehavior
import app.ownwing.ui.room
import app.ownwing.ui.softChipColors
import app.ownwing.ui.symbols.Sym
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import kotlinx.coroutines.launch

internal sealed interface RemPlace {
    data object Home : RemPlace
    data class Smart(val smart: SmartList) : RemPlace
    data class Lst(val list: CalCalendar) : RemPlace
    data class Editor(val reminder: Reminder?, val list: String, val parent: Reminder?, val smart: SmartList?) : RemPlace
    data class ListEdit(val list: CalCalendar?) : RemPlace
    data class Share(val list: CalCalendar) : RemPlace
    data object Settings : RemPlace
}

internal class RemGo(val push: (RemPlace) -> Unit, val pop: () -> Unit, val exit: () -> Unit, val snack: OwnWingSnackbar)

/**
 * Reminders on Android, the iPhone's RemindersFeature: the smart lists with counts, your lists with
 * colours and sharing, reminders with subtasks, flags, due dates, repeats and assignees. The same
 * endpoints the web and the iPhone use (packages/contracts/calendar/README.md, host `reminders.<domain>`).
 */
@Composable
fun RemindersApp(app: AppModel, nav: Nav) {
    val p = MaterialTheme.colorScheme
    ModuleGate(app, ModuleID.REMINDERS, nav) {
        val model = app.remindersModel
        val stack = remember { mutableStateListOf<RemPlace>(RemPlace.Home) }
        // a reminder Home opened: going back from its details goes back to Home (the iPhone's `RemindersModel.homeReturn`)
        val homeReturn = remember { HomeReturn() }
        LaunchedEffect(stack.size) { if (homeReturn.moved(stack.size - 1)) nav.pop() }
        /** One screen back; from what Home opened, Home. */
        fun back() { if (stack.size > 1) { if (homeReturn.moved(stack.size - 2)) nav.pop() else stack.removeAt(stack.lastIndex) } }
        BackHandler { if (stack.size > 1) back() else nav.pop() }
        var error by remember { mutableStateOf<String?>(null) }
        LaunchedEffect(app.connected[ModuleID.REMINDERS]) {
            try { model.loadAll(); error = null } catch (e: Exception) { error = e.sentence; if (e.isUnauthorized) app.handleUnauthorized(ModuleID.REMINDERS) }
        }
        val snack = rememberOwnWingSnackbar()
        val go = RemGo({ stack.add(it) }, ::back, nav.pop, snack)
        val unauthorized = { app.handleUnauthorized(ModuleID.REMINDERS) }
        // "Reminder" in Calendar's FAB menu: the same new-reminder editor the Reminders FAB opens
        LaunchedEffect(app.pendingNewReminder, model.loaded) {
            val target = model.defaultList()
            if (app.pendingNewReminder && model.loaded) {
                app.pendingNewReminder = false
                if (target != null) { stack.clear(); stack.add(RemPlace.Home); stack.add(RemPlace.Editor(null, target.id, null, null)) }
            }
        }
        // a Home hit or Today line: its list, with its details open (the iPhone's `RemindersModel.open(reminder:)`, the web's `/reminder/<id>`)
        LaunchedEffect(app.pendingFound, model.loaded) {
            val to = app.pendingFound as? FoundTarget.Reminder ?: return@LaunchedEffect
            if (!model.loaded) return@LaunchedEffect
            app.pendingFound = null
            val list = model.list(CalIDs.parent(to.id)) ?: return@LaunchedEffect
            stack.clear(); stack.add(RemPlace.Home); stack.add(RemPlace.Lst(list))
            homeReturn.open(2)
            try {
                val r = model.api.reminders(list.id).firstOrNull { it.id == to.id }
                if (r != null) stack.add(RemPlace.Editor(r, r.listId, null, null))
                // not there any more: its list is what Home opened
                else { homeReturn.open(1); homeReturn.moved(1) }
            } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { error = e.sentence; if (e.isUnauthorized) app.handleUnauthorized(ModuleID.REMINDERS) }
        }
        Box(Modifier.fillMaxSize().background(p.surface)) {
            when (val place = stack.last()) {
                RemPlace.Home -> HomeScreen(model, error, go)
                is RemPlace.Smart -> ListScreen(model, place.smart.title, null, place.smart, null, go, unauthorized)
                is RemPlace.Lst -> ListScreen(model, place.list.name, parseHex(place.list.color), null, model.list(place.list.id) ?: place.list, go, unauthorized)
                else -> PimPage {
                    when (place) {
                        is RemPlace.Editor -> ReminderEditor(model, place, go)
                        is RemPlace.ListEdit -> ListEditScreen(model, place.list, go)
                        is RemPlace.Share -> ShareScreen(app, model, place.list, go)
                        RemPlace.Settings -> RemindersSettingsScreen(model, go)
                        else -> {}
                    }
                }
            }
        }
    }
}

/** The iPhone's `RemindersSettingsScreen`: what other reminders apps need to connect (CalDAV). */
@Composable
private fun RemindersSettingsScreen(model: RemindersModel, go: RemGo) {
    var dav by remember { mutableStateOf<app.ownwing.calendar.CalDav?>(null) }
    LaunchedEffect(Unit) { dav = runCatching { model.cal.me().dav }.getOrNull() }
    RoomPage({ PimBar(t("android.reminders.settings", "Settings"), go.pop) }) {
        FormColumn {
            dav?.let { d ->
                OwnWingGroup(
                    header = t("android.reminders.settings.dav", "Other reminders apps"),
                    footer = t("android.reminders.settings.dav_note", "Add a CalDAV account with these and an app password from OwnWing."),
                ) {
                    OwnWingRow(t("android.reminders.settings.dav_url", "Server"), icon = { PlainIcon(Sym.Language) }, value = d.url)
                    OwnWingRow(t("android.reminders.settings.dav_user", "User name"), icon = { PlainIcon(Sym.Person) }, value = d.username)
                }
            }
        }
    }
}

private val SmartList.icon: ImageVector
    get() = when (this) {
        SmartList.TODAY -> Sym.Sunny
        SmartList.SCHEDULED -> Sym.CalendarMonth
        SmartList.FLAGGED -> Sym.Flag
        SmartList.ALL -> Sym.Inbox
        SmartList.COMPLETED -> Sym.CheckCircleFill
    }

private val SMART_ORDER = listOf(SmartList.TODAY, SmartList.SCHEDULED, SmartList.FLAGGED, SmartList.ALL, SmartList.COMPLETED)

/** Reminders' home: the smart lists as a grid of cards, then your lists and the shared ones as segmented groups. */
@Composable
internal fun HomeScreen(model: RemindersModel, error: String?, go: RemGo) {
    val p = MaterialTheme.colorScheme
    val scroll = rememberRootScrollBehavior()
    val scope = rememberCoroutineScope()
    var refreshing by remember { mutableStateOf(false) }
    val columns = if (LocalConfiguration.current.screenWidthDp >= 600) 3 else 2
    RoomScaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = {
            RootTopBar(t("android.module.reminders", "Reminders"), scrollBehavior = scroll, actions = {
                NotificationsBell(ModuleID.REMINDERS.id)
                ModuleAccountMenu(settings = { go.push(RemPlace.Settings) })
            })
        },
        floatingActionButton = {
            model.defaultList()?.let { target ->
                OwnWingFab(t("android.reminders.new_reminder", "New Reminder"), Sym.Add, { go.push(RemPlace.Editor(null, target.id, null, null)) }, modifier = Modifier.testTag("reminders.new"))
            }
        },
        snackbarHost = { OwnWingSnackbarHost(go.snack) },
    ) { padding ->
        OwnWingRefresh(refreshing, { scope.launch { refreshing = true; runCatching { model.reload() }; refreshing = false } }, Modifier.padding(padding)) {
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(start = 16.dp, end = 16.dp, top = 16.dp)) {
                error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
                if (!model.loaded && error == null) LoadingState()
                if (model.loaded && model.lists.isEmpty()) EmptyState(t("android.reminders.no_lists", "Add a list to start."), action = t("android.reminders.new_list", "Add List") to { go.push(RemPlace.ListEdit(null)) })
                Column(verticalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.padding(bottom = 24.dp)) {
                    SMART_ORDER.chunked(columns).forEach { row ->
                        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            row.forEach { s -> SmartTile(s, s.count(model.counts), Modifier.weight(1f)) { go.push(RemPlace.Smart(s)) } }
                            repeat(columns - row.size) { Box(Modifier.weight(1f)) }
                        }
                    }
                }
                CalGroups.of(model.lists, CalKind.REMINDERS).forEach { (group, lists) ->
                    if (lists.isEmpty()) return@forEach
                    OwnWingGroup(header = when (group) {
                        CalGroups.Group.MINE -> t("android.reminders.my_lists", "My Lists")
                        CalGroups.Group.FAMILY -> t("android.reminders.family", "Family")
                        else -> t("android.reminders.shared", "Shared with me")
                    }) {
                        lists.forEach { l ->
                            OwnWingRow(
                                l.name, value = model.counts.lists[l.id]?.takeIf { it > 0 }?.toString(),
                                icon = { Box(Modifier.size(40.dp), contentAlignment = Alignment.Center) { Dot(parseHex(l.color), 24.dp) } }, onClick = { go.push(RemPlace.Lst(l)) },
                            )
                        }
                        if (group == CalGroups.Group.MINE) OwnWingRow(
                            t("android.reminders.new_list", "Add List"), icon = { PlainIcon(Sym.Add) },
                            onClick = { go.push(RemPlace.ListEdit(null)) }, modifier = Modifier.testTag("reminders.newlist"),
                        )
                    }
                }
                Box(Modifier.height(96.dp))
            }
        }
    }
}

@Composable
private fun SmartTile(s: SmartList, count: Int, modifier: Modifier, open: () -> Unit) {
    val p = MaterialTheme.colorScheme
    Column(
        modifier.clip(MaterialTheme.shapes.largeIncreased).background(p.surfaceContainer).clickable(onClick = open).padding(16.dp).testTag("reminders.smart.${s.id}"),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconTile(s.icon)
            Box(Modifier.weight(1f))
            Text(count.toString(), color = p.onSurface, style = MaterialTheme.typography.headlineMediumEmphasized.copy(fontFeatureSettings = "tnum"))
        }
        Text(s.title, color = p.onSurfaceVariant, style = MaterialTheme.typography.titleMedium)
    }
}

// --- a list ---

/** The outer corners of a segmented list's first and last tile are 20 dp, the inner ones 4. */
private fun tileShape(i: Int, n: Int): Shape {
    val outer = 20.dp
    val inner = 4.dp
    return RoundedCornerShape(topStart = if (i == 0) outer else inner, topEnd = if (i == 0) outer else inner, bottomStart = if (i == n - 1) outer else inner, bottomEnd = if (i == n - 1) outer else inner)
}

/** A list's reminders (or a smart list's): round checkboxes in the list's colour, due dates as chips, a quick-add sheet, Undo after completing. */
@Composable
internal fun ListScreen(
    model: RemindersModel, title: String, listColor: Color?, smart: SmartList?, list: CalCalendar?, go: RemGo, onUnauthorized: () -> Unit,
    initial: List<Reminder>? = null, load: suspend () -> List<Reminder> = { model.items(smart, list) },
) {
    val p = MaterialTheme.colorScheme
    val zone = model.zone
    val color = listColor ?: MaterialTheme.room.paint
    val scope = rememberCoroutineScope()
    var items by remember { mutableStateOf(initial) }
    var error by remember { mutableStateOf<String?>(null) }
    var menu by remember { mutableStateOf(false) }
    var quickOpen by remember { mutableStateOf(false) }
    var quick by remember { mutableStateOf("") }
    LaunchedEffect(smart, list?.id, model.version) {
        try { items = load(); error = null } catch (e: Exception) { error = e.sentence; if (e.isUnauthorized) onUnauthorized() }
    }
    val target: CalCalendar? = list ?: model.defaultList()
    val canAdd = target != null && target.writable && smart != SmartList.COMPLETED
    fun run(block: suspend () -> Unit) { scope.launch { try { block(); error = null } catch (e: Exception) { error = e.sentence } } }
    val loaded = items != null
    val all = items ?: emptyList()
    val shown = if (smart == SmartList.COMPLETED) all else ReminderRules.visible(all, model.showCompleted || smart == SmartList.TODAY)
    // only Today counts what is done
    val progress = smart == SmartList.TODAY && all.isNotEmpty()
    val doneCount = all.count { it.completed }
    // the order while a row is dragged; the server's answer takes over when the list is read again
    var localOrder by remember(list?.id, model.version) { mutableStateOf<List<String>>(emptyList()) }
    val rows = ReminderRules.ordered(if (list != null) ReminderRules.withOrder(shown, localOrder) else shown)
    val listState = rememberLazyListState()
    var dragging by remember { mutableStateOf<String?>(null) }
    var dragY by remember { mutableStateOf(0f) }
    fun dragBy(dy: Float) {
        val id = dragging ?: return
        dragY += dy
        val info = listState.layoutInfo.visibleItemsInfo
        val cur = info.firstOrNull { it.key == id } ?: return
        val center = cur.offset + cur.size / 2 + dragY
        val top = rows.filter { it.second == 0 }
        val over = info.firstOrNull { it.key != id && center >= it.offset && center < it.offset + it.size && top.any { r -> r.first.id == it.key } } ?: return
        val uids = top.map { it.first.uid }
        val next = ReminderRules.moved(uids, top.first { it.first.id == id }.first.uid, top.first { it.first.id == over.key }.first.uid)
        if (next != uids) { localOrder = next; dragY += cur.offset - over.offset }
    }
    fun addQuick() {
        val title2 = quick.trim()
        if (title2.isNotEmpty() && target != null) {
            quick = ""; quickOpen = false
            run { model.add(target.id, title2, if (smart == SmartList.TODAY) ReminderPatch().due(LocalDate.now().toString()).allDay(true) else ReminderPatch().also { if (smart == SmartList.FLAGGED) it.flagged(true) }) }
        }
    }
    val completedText = t("android.reminders.completed", "Completed")
    val row: @Composable (Int, Reminder, Int) -> Unit = { i, r, depth ->
        ReminderRow(r, depth, color, zone, model.list(r.listId)?.takeIf { smart != null }?.name, tileShape(i, rows.size),
            dragHandle = if (list != null && depth == 0 && rows.count { it.second == 0 } > 1) DragHandle(
                active = dragging == r.id, offset = if (dragging == r.id) dragY else 0f,
                start = { dragging = r.id; dragY = 0f }, by = ::dragBy,
                end = { dragging = null; dragY = 0f; run { model.reorder(rows) } },
            ) else null,
            onToggle = {
                val done = !r.completed
                run { model.complete(r, done) }
                if (done) go.snack.show(completedText, onUndo = { run { model.complete(r, false) } })
            },
            onFlag = { run { model.flag(r, !r.flagged) } },
            open = { go.push(RemPlace.Editor(r, r.listId, null, smart)) })
    }
    val scroll = rememberRootScrollBehavior()
    RoomScaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = {
            RootTopBar(
                title, subtitle = if (!loaded || progress || smart == SmartList.COMPLETED) null else t(
                    "android.reminders.open_count", "{n, plural, =0 {Nothing to do} one {# reminder} other {# reminders}}", mapOf("n" to all.count { !it.completed }),
                ), scrollBehavior = scroll, navigationIcon = { IconButton(go.pop) { Icon(Sym.ArrowBack, t("android.bars.back", "Back")) } },
                below = if (progress) ({ DoneSteps(doneCount, all.size) }) else null,
            ) {
                if (list != null) Box {
                    IconButton({ menu = true }) { Icon(Sym.MoreVert, t("android.reminders.more", "More")) }
                    DropdownMenu(menu, { menu = false }) {
                        DropdownMenuItem({ Text(if (model.showCompleted) t("android.reminders.hide_completed", "Hide Completed") else t("android.reminders.show_completed", "Show Completed")) }, { menu = false; model.showCompleted = !model.showCompleted })
                        DropdownMenuItem({ Text(t("android.reminders.list_info", "List Info")) }, { menu = false; go.push(RemPlace.ListEdit(list)) })
                    }
                }
            }
        },
        floatingActionButton = {
            if (canAdd) OwnWingFab(t("android.reminders.quick_add", "New reminder"), Sym.Add, { quickOpen = true }, expanded = rememberFabExpanded(listState), modifier = Modifier.testTag("reminders.new"))
        },
        snackbarHost = { OwnWingSnackbarHost(go.snack) },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            error?.let { ErrorBanner(it, Modifier.padding(horizontal = 16.dp, vertical = 6.dp)) }
            if (progress && doneCount == all.size) FloorScene(Bird.Cheer, Modifier.weight(1f).fillMaxWidth()) {
                MomentText(
                    t("android.reminders.today_done", "That's today done"),
                    t("android.reminders.today_done_text", "{done} of {total}. Nothing left until tomorrow.", mapOf("done" to doneCount, "total" to all.size)),
                )
                InkButton(t("android.reminders.see_tomorrow", "See tomorrow"), { go.push(RemPlace.Smart(SmartList.SCHEDULED)) }, Modifier.padding(top = 12.dp))
                // what was done stays within reach, to look back or to untick
                Column(Modifier.fillMaxWidth().padding(top = 32.dp, bottom = 72.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    rows.forEachIndexed { i, (r, depth) -> row(i, r, depth) }
                }
            }
            else if (loaded && rows.isEmpty()) EmptyState(t("android.reminders.empty", "No reminders."), modifier = Modifier.weight(1f), bird = if (smart != SmartList.COMPLETED && all.isNotEmpty() || smart == SmartList.TODAY) Bird.Cheer else Bird.Owen)
            else LazyColumn(Modifier.weight(1f).fillMaxWidth(), state = listState, contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 96.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                if (!loaded && error == null) item { LoadingState() }
                itemsIndexed(rows, key = { _, row -> row.first.id }) { i, (r, depth) ->
                    row(i, r, depth)
                }
            }
        }
    }
    if (quickOpen) {
        val focus = remember { FocusRequester() }
        LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
        ModalBottomSheet({ quickOpen = false }) {
            Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp).padding(bottom = 24.dp).navigationBarsPadding(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                OutlinedTextField(
                    quick, { quick = it }, Modifier.fillMaxWidth().focusRequester(focus).testTag("reminders.quick"), singleLine = true,
                    placeholder = { Text(t("android.reminders.quick_add", "New reminder")) },
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { addQuick() }),
                )
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                    if (target != null) TextButton({
                        val seed = quick.trim()
                        quickOpen = false
                        go.push(RemPlace.Editor(null, target.id, null, smart))
                        @Suppress("UNUSED_VARIABLE") val unused = seed
                    }) { Text(t("android.reminders.details", "Details")) }
                    Button({ addQuick() }, enabled = quick.isNotBlank()) { Text(t("android.reminders.add", "Add")) }
                }
            }
        }
    }
}

/** A row's grip for dragging it to another place in its list. */
private class DragHandle(val active: Boolean, val offset: Float, val start: () -> Unit, val by: (Float) -> Unit, val end: () -> Unit)

/** A round checkbox: a ring in the list's colour that fills with a spring, and a check. 48 dp to touch, 26 dp to see. */
@Composable
internal fun RoundCheck(checked: Boolean, color: Color, onToggle: () -> Unit, label: String) {
    val fill by animateFloatAsState(if (checked) 1f else 0f, motionScheme.fastSpatialSpec(), label = "check")
    val ink = if (color.luminance() > 0.179f) Brand.ink.day else Color.White
    Box(Modifier.size(48.dp).clip(CircleShape).clickable(role = Role.Checkbox, onClick = onToggle), contentAlignment = Alignment.Center) {
        Box(Modifier.size(26.dp).border(2.dp, if (checked) color else MaterialTheme.colorScheme.outline, CircleShape))
        Box(Modifier.size(26.dp * fill.coerceAtLeast(0f)).clip(CircleShape).background(color))
        if (fill > 0.3f) Icon(Sym.Check, label, tint = ink, modifier = Modifier.size(18.dp).graphicsLayer { scaleX = fill; scaleY = fill })
    }
}

/** How far a list is, on the paint under its title: "3 of 7 done" and its pieces, a meter past twelve. */
@Composable
private fun DoneSteps(done: Int, total: Int) {
    val room = MaterialTheme.room
    Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, bottom = 14.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        Text(t("android.reminders.done_of", "{done} of {total} done", mapOf("done" to done, "total" to total)), style = MaterialTheme.typography.titleMedium, color = room.onPaint)
        if (total <= MaxSteps) PuzzleSteps(done, total, Modifier.weight(1f))
        else Meter(done.toFloat() / total, Modifier.weight(1f), track = if (MaterialTheme.colorScheme.isDark) room.ground else room.onInk, color = room.ink)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ReminderRow(r: Reminder, depth: Int, color: Color, zone: java.time.ZoneId, listName: String?, shape: Shape, dragHandle: DragHandle?, onToggle: () -> Unit, onFlag: () -> Unit, open: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val overdue = ReminderRules.overdue(r, zone)
    val handle by androidx.compose.runtime.rememberUpdatedState(dragHandle)
    Row(
        Modifier.fillMaxWidth().padding(start = (depth * 28).dp).let { m -> if (dragHandle != null) m.zIndex(if (dragHandle.active) 1f else 0f).graphicsLayer { translationY = dragHandle.offset } else m }
            .clip(shape).background(p.surfaceContainer).clickable(onClick = open).padding(start = 4.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
        verticalAlignment = Alignment.Top, horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        RoundCheck(r.completed, color, onToggle, t("android.reminders.completed", "Completed"))
        Column(Modifier.weight(1f).padding(top = 12.dp, bottom = 8.dp)) {
            Text(
                (ReminderRules.priorityMarks(r.priority).let { if (it.isEmpty()) "" else "$it " }) + r.title,
                color = if (r.completed) p.onSurfaceVariant else p.onSurface, style = MaterialTheme.typography.bodyLargeEmphasized,
                textDecoration = if (r.completed) TextDecoration.LineThrough else null,
            )
            r.notes.lineSequence().firstOrNull()?.takeIf { it.isNotBlank() }?.let { Text(it, color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, maxLines = 1) }
            val due = dueText(r, zone)
            if (due != null || listName != null || r.assignee != null) FlowRow(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (due != null) AssistChip(
                    open, { Text(due, style = MaterialTheme.typography.labelMedium) },
                    leadingIcon = { Icon(Sym.Schedule, null, Modifier.size(AssistChipDefaults.IconSize)) },
                    colors = if (overdue && !r.completed) AssistChipDefaults.assistChipColors(containerColor = p.errorContainer, labelColor = p.onErrorContainer, leadingIconContentColor = p.onErrorContainer) else softChipColors(),
                )
                if (listName != null) AssistChip(open, { Text(listName, style = MaterialTheme.typography.labelMedium) })
                r.assignee?.let { AssistChip(open, { Text(it.display, style = MaterialTheme.typography.labelMedium) }) }
            }
        }
        if (dragHandle != null) Icon(
            Sym.DragHandle, t("android.reminders.reorder", "Reorder"), tint = p.outline,
            modifier = Modifier.padding(top = 12.dp).size(28.dp).pointerInput(Unit) {
                detectDragGestures(onDragStart = { handle?.start?.invoke() }, onDrag = { c, a -> c.consume(); handle?.by?.invoke(a.y) }, onDragEnd = { handle?.end?.invoke() }, onDragCancel = { handle?.end?.invoke() })
            },
        )
        IconButton(onFlag) { Icon(if (r.flagged) Sym.FlagFill else Sym.Flag, t("android.reminders.flag", "Flag"), tint = if (r.flagged) p.onSurface else p.outline) }
    }
}


internal fun dueText(r: Reminder, zone: java.time.ZoneId): String? {
    val d = r.dueAt(zone) ?: return null
    val day = CalDates.day(d, zone)
    val today = LocalDate.now()
    val dayText = when (day) {
        today -> t("android.reminders.today", "Today")
        today.plusDays(1) -> t("android.reminders.tomorrow", "Tomorrow")
        today.minusDays(1) -> t("android.reminders.yesterday", "Yesterday")
        else -> CalFormat.dayShort(day)
    }
    return if (r.dueIsDay) dayText else "$dayText, ${CalFormat.time(d, zone)}"
}

// --- a reminder ---

@Composable
internal fun ReminderEditor(model: RemindersModel, place: RemPlace.Editor, go: RemGo) {
    val p = MaterialTheme.colorScheme
    val zone = model.zone
    val pickers = rememberPickers()
    val scope = rememberCoroutineScope()
    val r = place.reminder
    var title by remember { mutableStateOf(r?.title ?: "") }
    var notes by remember { mutableStateOf(r?.notes ?: "") }
    var url by remember { mutableStateOf(r?.url ?: "") }
    var listId by remember { mutableStateOf(place.list) }
    val dueInit = r?.dueAt(zone)
    var hasDue by remember { mutableStateOf(dueInit != null || place.smart == SmartList.TODAY) }
    var hasTime by remember { mutableStateOf(r != null && r.due != null && !r.dueIsDay) }
    var due by remember { mutableStateOf(dueInit?.let { LocalDateTime.ofInstant(it, zone) } ?: LocalDateTime.of(LocalDate.now(), LocalTime.of(9, 0))) }
    var repeat by remember { mutableStateOf(CalRepeatState.of(r?.`repeat` ?: r?.rrule?.let { CalRepeat.ofRule(it) }, due.toLocalDate())) }
    var priority by remember { mutableStateOf(r?.priority ?: 0) }
    var flagged by remember { mutableStateOf(r?.flagged ?: (place.smart == SmartList.FLAGGED)) }
    var assignee by remember { mutableStateOf(r?.assignee?.sub ?: "") }
    var error by remember { mutableStateOf<String?>(null) }
    var askDelete by remember { mutableStateOf(false) }
    var newSub by remember { mutableStateOf("") }
    var showRepeat by remember { mutableStateOf(false) }
    var subs by remember { mutableStateOf<List<Reminder>>(emptyList()) }
    LaunchedEffect(r?.id, model.version) { if (r != null) subs = runCatching { model.api.reminders(r.listId) }.getOrDefault(emptyList()).let { ReminderRules.subtasks(r, it) } }
    fun run(block: suspend () -> Unit, done: () -> Unit = {}) { scope.launch { try { block(); error = null; done() } catch (e: Exception) { error = e.sentence } } }
    fun patch(): ReminderPatch {
        val b = ReminderPatch().title(title.trim()).notes(notes).url(url).priority(priority).flagged(flagged).assignee(assignee.ifEmpty { null })
        if (hasDue) {
            b.due(ReminderRules.dueValue(due.atZone(zone).toInstant(), hasTime, zone)).allDay(!hasTime)
            b.rrule(repeat.rrule)
        } else b.due(null).rrule(null)
        if (r == null || r.listId != listId) b.list(listId)
        place.parent?.let { b.parent(it.uid) }
        return b
    }
    RoomPage({ PimBar(if (r == null) t("android.reminders.new_reminder", "New Reminder") else t("android.reminders.details", "Details"), go.pop) {
            BarButton(t("android.reminders.save", "Save"), {
                run({ if (r == null) model.api.create(listId, title.trim(), patch()).also { model.reload() } else model.save(r, patch()) }) { go.pop() }
            }, enabled = title.isNotBlank(), strong = true)
        } }) {
        FormColumn {
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            FormSection(Sym.TaskAlt) { FlatField(title, { title = it }, t("android.reminders.title", "Title")) }
            FormSection(Sym.Subject) { FlatField(notes, { notes = it }, t("android.reminders.notes", "Notes"), singleLine = false, minLines = 2) }
            FormSection(Sym.Link) { FlatField(url, { url = it }, t("android.reminders.url", "URL"), keyboard = androidx.compose.ui.text.input.KeyboardType.Uri) }
            FormSection(Sym.Schedule) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    val chipIcon = FilterChipDefaults.IconSize
                    InputChip(
                        hasDue, { pickers.date(due.toLocalDate()) { due = LocalDateTime.of(it, due.toLocalTime()); hasDue = true } },
                        { Text(if (hasDue) CalFormat.dayShort(due.toLocalDate()) else t("android.reminders.add_date", "Add date")) },
                        leadingIcon = { Icon(Sym.Today, null, Modifier.size(chipIcon)) },
                        trailingIcon = if (hasDue) ({ Icon(Sym.Close, t("android.reminders.remove_date", "Remove date"), Modifier.size(chipIcon).clip(CircleShape).clickable { hasDue = false; hasTime = false }) }) else null,
                    )
                    if (hasDue) InputChip(
                        hasTime, { pickers.time(due.toLocalTime()) { due = LocalDateTime.of(due.toLocalDate(), it); hasTime = true } },
                        { Text(if (hasTime) CalFormat.time(due.atZone(zone).toInstant(), zone) else t("android.reminders.add_time", "Add time")) },
                        leadingIcon = { Icon(Sym.Schedule, null, Modifier.size(chipIcon)) },
                        trailingIcon = if (hasTime) ({ Icon(Sym.Close, t("android.reminders.remove_time", "Remove time"), Modifier.size(chipIcon).clip(CircleShape).clickable { hasTime = false }) }) else null,
                    )
                    if (hasDue) FilterChip(
                        showRepeat || repeat.kind != CalRepeatState.Kind.NONE, { showRepeat = !showRepeat },
                        { Text(if (repeat.kind == CalRepeatState.Kind.NONE) t("android.reminders.repeat", "Repeat") else CalRepeatState.label(repeat.kind)) },
                        leadingIcon = { Icon(Sym.EventRepeat, null, Modifier.size(chipIcon)) },
                    )
                    var listMenu by remember { mutableStateOf(false) }
                    Box {
                        AssistChip({ listMenu = true }, { Text(model.list(listId)?.name ?: t("android.reminders.list", "List")) }, leadingIcon = { Icon(Sym.List, null, Modifier.size(chipIcon)) }, trailingIcon = { Icon(Sym.ArrowDropDown, null, Modifier.size(chipIcon)) })
                        DropdownMenu(listMenu, { listMenu = false }) {
                            model.lists.filter { it.writable || it.id == listId }.forEach { l -> DropdownMenuItem({ Text(l.name) }, { listId = l.id; listMenu = false }, leadingIcon = { Dot(parseHex(l.color), 12.dp) }) }
                        }
                    }
                    FilterChip(
                        flagged, { flagged = !flagged }, { Text(t("android.reminders.flagged", "Flagged")) },
                        leadingIcon = { Icon(if (flagged) Sym.FlagFill else Sym.Flag, null, Modifier.size(chipIcon)) },
                    )
                    var prioMenu by remember { mutableStateOf(false) }
                    Box {
                        FilterChip(priority != 0, { prioMenu = true }, { Text(if (priority == 0) t("android.reminders.priority", "Priority") else ReminderRules.priorityLabel(priority)) }, leadingIcon = { Icon(Sym.PriorityHigh, null, Modifier.size(chipIcon)) })
                        DropdownMenu(prioMenu, { prioMenu = false }) {
                            ReminderRules.priorities.forEach { pr -> DropdownMenuItem({ Text(ReminderRules.priorityLabel(pr)) }, { priority = pr; prioMenu = false }, trailingIcon = { if (pr == priority) Icon(Sym.Check, null) }) }
                        }
                    }
                    if (model.people.size > 1) {
                        var whoMenu by remember { mutableStateOf(false) }
                        Box {
                            FilterChip(assignee.isNotEmpty(), { whoMenu = true }, { Text(model.people.firstOrNull { it.sub == assignee }?.display ?: t("android.reminders.assign", "Assigned to")) }, leadingIcon = { Icon(Sym.Person, null, Modifier.size(chipIcon)) })
                            DropdownMenu(whoMenu, { whoMenu = false }) {
                                (listOf("" to t("android.reminders.nobody", "No one")) + model.people.map { it.sub to it.display }).forEach { (sub, name) -> DropdownMenuItem({ Text(name) }, { assignee = sub; whoMenu = false }, trailingIcon = { if (sub == assignee) Icon(Sym.Check, null) }) }
                            }
                        }
                    }
                }
            }
            if (hasDue && (showRepeat || repeat.kind != CalRepeatState.Kind.NONE)) OwnWingGroup { RepeatEditor(repeat, due.toLocalDate(), pickers) { repeat = it } }
            if (r != null && place.parent == null && r.parent == null) OwnWingGroup(header = t("android.reminders.subtasks", "Subtasks")) {
                subs.forEach { s ->
                    OwnWingRow(s.title, onClick = { go.push(RemPlace.Editor(s, s.listId, null, place.smart)) }, trailing = {
                        androidx.compose.material3.Checkbox(s.completed, { run({ model.complete(s, it) }) })
                    })
                }
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    PimField(newSub, { newSub = it }, t("android.reminders.add_subtask", "Add subtask"), Modifier.weight(1f), icon = Sym.Add)
                    TextButton({ val s = newSub.trim(); newSub = ""; run({ model.add(r.listId, s, ReminderPatch().parent(r.uid)) }) }, enabled = newSub.isNotBlank()) { Text(t("android.reminders.add", "Add")) }
                }
            }
            if (r != null) TextButton({ askDelete = true }, Modifier.fillMaxWidth()) { Text(t("android.reminders.delete", "Delete Reminder"), color = p.error) }
            Box(Modifier.height(40.dp))
        }
    }
    if (askDelete && r != null) ConfirmDialog(t("android.reminders.delete_title", "Delete this reminder?"), if (subs.isNotEmpty()) t("android.reminders.delete_message", "Its subtasks are deleted too.") else null, t("android.reminders.delete", "Delete Reminder"), true, {
        run({ model.delete(r) }) {
            go.pop()
            // a reminder with subtasks took them with it: no Undo for that one
            go.snack.show(t("android.reminders.deleted", "Reminder deleted"), onUndo = if (subs.isEmpty()) ({
                scope.launch {
                    runCatching {
                        val b = ReminderPatch().notes(r.notes).url(r.url).priority(r.priority).flagged(r.flagged)
                        r.due?.let { b.due(it).allDay(r.allDay) }
                        r.rrule?.let { b.rrule(it) }
                        model.add(r.listId, r.title, b)
                    }
                }
            }) else null)
        }
    }, { askDelete = false })
}

// --- lists ---

@Composable
private fun ListEditScreen(model: RemindersModel, list: CalCalendar?, go: RemGo) {
    val p = MaterialTheme.colorScheme
    val scope = rememberCoroutineScope()
    var name by remember { mutableStateOf(list?.name ?: "") }
    var color by remember { mutableStateOf(list?.color ?: "#2dbe8d") }
    var family by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var askDelete by remember { mutableStateOf(false) }
    fun run(block: suspend () -> Unit, done: () -> Unit) { scope.launch { try { block(); done() } catch (e: Exception) { error = e.sentence } } }
    val editable = list == null || list.role == CalRole.OWNER
    RoomPage({ PimBar(if (list == null) t("android.reminders.new_list_title", "New List") else t("android.reminders.list_info", "List Info"), go.pop) {
            if (editable) BarButton(t("android.reminders.save", "Save"), { run({ if (list == null) model.createList(name.trim(), color, family) else model.updateList(list, name.trim(), color) }) { go.pop() } }, enabled = name.isNotBlank(), strong = true)
        } }) {
        FormColumn {
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            OwnWingGroup { PimField(name, { name = it }, t("android.reminders.list_name", "List name"), icon = Sym.List) }
            if (editable) OwnWingGroup(header = t("android.reminders.color", "Colour")) { SwatchPicker(color) { color = it } }
            if (list == null) OwnWingGroup(footer = t("android.reminders.family_footer", "A family list is seen by everyone in the household.")) { SwitchRow(t("android.reminders.family_list", "Family list"), family, { family = it }, icon = { PlainIcon(Sym.Groups) }) }
            if (list != null) {
                if (list.shareable) OwnWingGroup { OwnWingRow(t("android.reminders.sharing", "Sharing"), icon = { PlainIcon(Sym.Group) }, value = if (list.grants.isEmpty()) t("android.reminders.not_shared", "Not shared") else list.grants.size.toString(), onClick = { go.push(RemPlace.Share(list)) }) }
                if (list.source == CalSource.LOCAL) TextButton({ askDelete = true }, Modifier.fillMaxWidth()) {
                    Text(if (list.role == CalRole.OWNER) t("android.reminders.delete_list", "Delete List") else t("android.reminders.leave_list", "Stop Sharing With Me"), color = p.error)
                }
            }
        }
    }
    if (askDelete && list != null) ConfirmDialog(t("android.reminders.delete_list_title", "Delete \"{name}\"?", mapOf("name" to list.name)), t("android.reminders.delete_list_message", "Its reminders are deleted too."), t("android.reminders.delete_confirm", "Delete"), true, { run({ model.deleteList(list) }) { go.pop(); go.pop() } }, { askDelete = false })
}

@Composable
private fun ShareScreen(app: AppModel, model: RemindersModel, list: CalCalendar, go: RemGo) {
    val scope = rememberCoroutineScope()
    var error by remember { mutableStateOf<String?>(null) }
    val me = app.person?.sub
    Box(Modifier.fillMaxSize()) {
        SharingEditor(
            list.name, model.people.filter { it.sub != me }.map { ShareTarget(it.sub, it.display) },
            list.grants.map { ShareEntry(it.grantee.kind, it.grantee.sub, it.role) }, allowFamily = true,
            onSave = { entries -> scope.launch { try { model.share(list, entries.map { CalGrant(CalGrantee(it.kind, it.sub), it.role) }); go.pop(); go.pop() } catch (e: Exception) { error = e.sentence } } },
            onBack = go.pop,
        )
        error?.let { ErrorBanner(it, Modifier.padding(16.dp).align(Alignment.BottomCenter)) }
    }
}

