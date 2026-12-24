package app.ownwing.calendar.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.app.AppModel
import app.ownwing.app.Nav
import app.ownwing.app.NotificationsBell
import app.ownwing.app.Screen
import app.ownwing.app.sentence
import app.ownwing.calendar.CalCalendar
import app.ownwing.calendar.CalDrag
import app.ownwing.calendar.CalEvent
import app.ownwing.calendar.CalEventDraft
import app.ownwing.calendar.CalLayout
import app.ownwing.calendar.CalMode
import app.ownwing.calendar.CalYear
import app.ownwing.calendar.CalendarModel
import app.ownwing.core.FoundTarget
import app.ownwing.core.HomeReturn
import app.ownwing.core.ModuleID
import app.ownwing.core.isUnauthorized
import app.ownwing.core.t
import app.ownwing.reminders.SmartList
import app.ownwing.ui.AccountItem
import app.ownwing.ui.AssistChip
import app.ownwing.ui.Bird
import app.ownwing.ui.DropdownMenu
import app.ownwing.ui.EmptyState
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.FabAction
import app.ownwing.ui.ModuleAccountMenu
import app.ownwing.ui.ModuleGate
import app.ownwing.ui.OwnWingFab
import app.ownwing.ui.OwnWingFabMenu
import app.ownwing.ui.OwnWingNavigationRail
import app.ownwing.ui.OwnWingRailItem
import app.ownwing.ui.OwnWingRefresh
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingSegmented
import app.ownwing.ui.PimPage
import app.ownwing.ui.RoomScaffold
import app.ownwing.ui.RootTopBar
import app.ownwing.ui.Space
import app.ownwing.ui.parseHex
import app.ownwing.ui.rememberFabExpanded
import app.ownwing.ui.rememberRootScrollBehavior
import app.ownwing.ui.room
import app.ownwing.ui.symbols.Sym
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import kotlinx.coroutines.launch

/** Where Calendar is: the views, or one of the screens on top of them. */
internal sealed interface CalPlace {
    data object Main : CalPlace
    data class Detail(val event: CalEvent) : CalPlace
    data class Editor(val draft: CalEventDraft, val original: CalEvent?) : CalPlace
    data object Calendars : CalPlace
    data class CalendarEdit(val calendar: CalCalendar?) : CalPlace
    data class Share(val calendar: CalCalendar) : CalPlace
    data object Invitations : CalPlace
    data object Search : CalPlace
    data object Settings : CalPlace
}

private val HOUR_HEIGHT = 56.dp
private val GUTTER = 62.dp

/** An event's small bar in the month and among the all-day ones. */
private val EventShape = RoundedCornerShape(6.dp)

/** The clock the views read (today's circle, the current-time line); the screenshot tests set it. */
internal var CalNow: () -> LocalDateTime = { LocalDateTime.now() }
internal fun calToday(): LocalDate = CalNow().toLocalDate()

/** An event's tonal bar: its calendar's colour, faint over the surface. */
internal fun tonal(c: Color, alpha: Float = 0.26f): Color = c.copy(alpha = alpha)

/**
 * Calendar on Android, the iPhone's CalendarFeature: day, week, month and list views, event cards
 * and the editor with repeats and alerts, calendars with colours and sharing, invitations. The
 * same endpoints the web and the iPhone use (packages/contracts/calendar/README.md).
 */
@Composable
fun CalendarApp(app: AppModel, nav: Nav) {
    val p = MaterialTheme.colorScheme
    ModuleGate(app, ModuleID.CALENDAR, nav) {
        val model = app.calendarModel
        val stack = remember { mutableStateListOf<CalPlace>(CalPlace.Main) }
        // an event Home opened: going back from it goes back to Home (the iPhone's `CalendarModel.homeReturn`)
        val homeReturn = remember { HomeReturn() }
        LaunchedEffect(stack.size) { if (homeReturn.moved(stack.size - 1)) nav.pop() }
        /** One screen back; from what Home opened, Home. */
        fun back() { if (stack.size > 1) { if (homeReturn.moved(stack.size - 2)) nav.pop() else stack.removeAt(stack.lastIndex) } }
        BackHandler { if (stack.size > 1) back() else nav.pop() }
        LaunchedEffect(app.connected[ModuleID.CALENDAR]) {
            try { model.loadAll() } catch (e: Exception) { if (e.isUnauthorized) app.handleUnauthorized(ModuleID.CALENDAR) }
        }
        LaunchedEffect(model.mode, model.anchor) {
            if (model.loaded) try { model.loadRange() } catch (e: Exception) { model.error = e.sentence; if (e.isUnauthorized) app.handleUnauthorized(ModuleID.CALENDAR) }
        }
        val go = CalGo(
            push = { stack.add(it) }, pop = ::back,
            home = { while (stack.size > 1) stack.removeAt(stack.lastIndex) }, exit = nav.pop,
        )
        // a Home hit or Today line: the event's day, with the event open (the iPhone's `CalendarModel.open(event:)`, the web's `/event/<id>`)
        LaunchedEffect(app.pendingFound) {
            val to = app.pendingFound as? FoundTarget.Event ?: return@LaunchedEffect
            app.pendingFound = null
            homeReturn.open(1)
            try {
                val e = model.api.event(to.id)
                model.anchor = e.startAt(model.zone).atZone(model.zone).toLocalDate()
                model.mode = CalMode.DAY
                go.home(); go.push(CalPlace.Detail(e))
            } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { homeReturn.clear(); model.error = e.sentence; if (e.isUnauthorized) app.handleUnauthorized(ModuleID.CALENDAR) }
        }
        val me = app.person?.sub
        Box(Modifier.fillMaxSize().background(p.surface)) {
            val place = stack.last()
            if (place == CalPlace.Main) CalendarMain(model, go, { app.handleUnauthorized(ModuleID.CALENDAR) }, onNewReminder = if (app.connected[ModuleID.REMINDERS] == true) ({ app.pendingNewReminder = true; nav.push(Screen.Module(ModuleID.REMINDERS)) }) else null) { TodayReminders(app, model) }
            else PimPage {
                when (place) {
                    CalPlace.Main -> {}
                    is CalPlace.Detail -> EventDetail(me, model, place.event, go)
                    is CalPlace.Editor -> EventEditor(me, model, place.draft, place.original, go)
                    CalPlace.Calendars -> CalendarsScreen(app, model, go)
                    is CalPlace.CalendarEdit -> CalendarEditScreen(model, place.calendar, go)
                    is CalPlace.Share -> ShareScreen(app, model, place.calendar, go)
                    CalPlace.Invitations -> InvitationsScreen(model, go)
                    CalPlace.Search -> CalendarSearchScreen(app, model, go)
                    CalPlace.Settings -> CalendarSettingsScreen(model, go)
                }
            }
        }
    }
}

internal class CalGo(val push: (CalPlace) -> Unit, val pop: () -> Unit, val home: () -> Unit, val exit: () -> Unit)

private fun modeIcon(m: CalMode) = when (m) {
    CalMode.DAY -> Sym.ViewDay
    CalMode.WEEK -> Sym.ViewWeek
    CalMode.MONTH -> Sym.CalendarViewMonth
    CalMode.YEAR -> Sym.CalendarMonth
    CalMode.LIST -> Sym.ViewAgenda
}

@Composable
private fun modeLabels(): List<Pair<CalMode, String>> = listOf(
    CalMode.DAY to t("android.calendar.day", "Day"), CalMode.WEEK to t("android.calendar.week", "Week"), CalMode.MONTH to t("android.calendar.month", "Month"),
    CalMode.YEAR to t("android.calendar.year", "Year"), CalMode.LIST to t("android.calendar.list", "List"),
)

/** The title of the bar: what the view shows (the month, the week, the day). */
internal fun calTitle(model: CalendarModel): String = when (model.mode) {
    CalMode.DAY -> CalFormat.dayLong(model.anchor)
    CalMode.WEEK -> CalLayout.week(model.anchor, model.firstDay).let { CalFormat.range(it.first(), it.last()) }
    CalMode.MONTH -> CalFormat.monthYear(model.anchor)
    CalMode.YEAR -> model.anchor.year.toString()
    CalMode.LIST -> CalFormat.dayYear(model.anchor)
}

/**
 * Calendar's home: the month (or week, day, year, list) under a large top bar that folds away, the views as a
 * connected button group (a rail from 600 dp, with the month and the agenda side by side), and the New event button.
 */
@Composable
internal fun CalendarMain(model: CalendarModel, go: CalGo, onUnauthorized: () -> Unit = {}, onNewReminder: (() -> Unit)? = null, initialMenuOpen: Boolean = false, dayHeader: @Composable () -> Unit = {}) {
    val zone = model.zone
    val wide = LocalConfiguration.current.screenWidthDp >= 600
    val scroll = rememberRootScrollBehavior()
    val listState = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val modes = modeLabels()
    var refreshing by remember { mutableStateOf(false) }
    // a calendar's grid is the page: the big title folds away at once where the hours or the months need the height
    LaunchedEffect(model.mode, wide, scroll.state.heightOffsetLimit) { scroll.state.heightOffset = if (model.mode == CalMode.LIST || model.mode == CalMode.MONTH && !wide) 0f else scroll.state.heightOffsetLimit }
    fun failed(ex: Exception) { model.error = ex.sentence; if (ex.isUnauthorized) onUnauthorized() }
    fun newEventAt(start: LocalDateTime, end: LocalDateTime) {
        val target = model.writableTarget() ?: return
        go.push(CalPlace.Editor(CalEventDraft.new(target.id, start, false, zone).copy(end = end), null))
    }
    fun newEvent(at: LocalDateTime? = null, allDay: Boolean = false) {
        val target = model.writableTarget() ?: return
        val start = at ?: LocalDateTime.of(model.anchor, LocalTime.now(zone).plusHours(1).withMinute(0).withSecond(0).withNano(0).let { if (model.anchor == calToday()) it else LocalTime.of(9, 0) })
        go.push(CalPlace.Editor(CalEventDraft.new(target.id, start, allDay, zone), null))
    }
    val actions = TimelineActions(
        open = { e -> go.push(CalPlace.Detail(e)) },
        create = { s, e -> newEventAt(s, e) },
        reschedule = { e, s, en -> scope.launch { try { model.reschedule(e, s, en) } catch (ex: Exception) { failed(ex) } } },
        tap = { at -> newEvent(at) },
    )
    var menuOpen by remember { mutableStateOf(initialMenuOpen) }
    val eventLabel = t("android.calendar.event", "Event")
    val reminderLabel = t("android.calendar.reminder", "Reminder")
    /** The create button: a lone "New event" FAB, or from Reminders being connected, a FAB menu (Event, Reminder). */
    val fab: @Composable () -> Unit = {
        if (model.writableTarget() != null) {
            if (onNewReminder == null) OwnWingFab(
                t("android.calendar.new_event", "New event"), Sym.Add, { newEvent() },
                expanded = !wide && (model.mode != CalMode.LIST || rememberFabExpanded(listState)), modifier = Modifier.testTag("calendar.new"),
            ) else if (wide) Box {
                OwnWingFab(t("android.calendar.new_event", "New event"), Sym.Add, { menuOpen = true }, expanded = false, modifier = Modifier.testTag("calendar.new"))
                DropdownMenu(menuOpen, { menuOpen = false }) {
                    DropdownMenuItem({ Text(eventLabel) }, { menuOpen = false; newEvent() }, leadingIcon = { Icon(Sym.Event, null) })
                    DropdownMenuItem({ Text(reminderLabel) }, { menuOpen = false; onNewReminder() }, leadingIcon = { Icon(Sym.TaskAlt, null) })
                }
            } else OwnWingFabMenu(
                menuOpen, { menuOpen = it },
                listOf(FabAction(reminderLabel, Sym.TaskAlt) { onNewReminder() }, FabAction(eventLabel, Sym.Event) { newEvent() }),
                Sym.Add, modifier = Modifier.testTag("calendar.new"),
            )
        }
    }
    RoomScaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        rail = if (!wide) null else ({
            OwnWingNavigationRail(header = { fab() }) {
                modes.forEach { (m, label) -> OwnWingRailItem(model.mode == m, { model.mode = m }, { Icon(modeIcon(m), null) }, label = { Text(label) }, modifier = Modifier.testTag("calendar.mode.${m.name.lowercase()}")) }
            }
        }),
        topBar = {
            RootTopBar(calTitle(model), scrollBehavior = scroll, actions = {
                IconButton({ model.anchor = calToday() }, Modifier.testTag("calendar.today")) { Icon(Sym.Today, t("android.calendar.today", "Today")) }
                IconButton({ go.push(CalPlace.Search) }, Modifier.testTag("calendar.search")) { Icon(Sym.Search, t("android.calendar.search", "Search")) }
                if (model.invitations.isNotEmpty()) IconButton({ go.push(CalPlace.Invitations) }) {
                    BadgedBox({ Badge { Text(model.invitations.size.toString()) } }) { Icon(Sym.Mail, t("android.calendar.invitations", "Invitations")) }
                }
                NotificationsBell(ModuleID.CALENDAR.id)
                ModuleAccountMenu(
                    settings = { go.push(CalPlace.Settings) },
                    extra = listOf(
                        AccountItem(t("android.calendar.calendars", "Calendars"), Sym.CalendarMonth) { go.push(CalPlace.Calendars) },
                        AccountItem(t("android.calendar.invitations", "Invitations"), Sym.Mail) { go.push(CalPlace.Invitations) },
                    ),
                )
            })
        },
        floatingActionButton = { if (!wide) fab() },
    ) { padding ->
      Box(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxSize().padding(padding)) {
            Column(Modifier.weight(1f).fillMaxHeight()) {
                if (!wide) ModeBar(model, modes)
                else PeriodBar(model)
                model.error?.let { ErrorBanner(it, Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) }
                val open = { e: CalEvent -> go.push(CalPlace.Detail(e)) }
                Box(Modifier.weight(1f).fillMaxWidth()) {
                    when (model.mode) {
                        CalMode.MONTH ->
                            if (wide) Row(Modifier.fillMaxSize()) {
                                MonthView(model, model.anchor, open, Modifier.weight(1.4f)) { day -> model.anchor = day }
                                AgendaPane(model, open, Modifier.weight(1f))
                            } else MonthView(model, null, open) { day -> model.anchor = day; model.mode = CalMode.DAY }
                        CalMode.YEAR -> OwnWingRefresh(refreshing, { scope.launch { refreshing = true; try { model.reload() } catch (ex: Exception) { failed(ex) }; refreshing = false } }) { YearView(model) { day -> model.anchor = day; model.mode = CalMode.DAY } }
                        CalMode.WEEK -> TimelineView(model, CalLayout.week(model.anchor, model.firstDay), actions)
                        CalMode.DAY -> TimelineView(model, listOf(model.anchor), actions, dayHeader)
                        CalMode.LIST -> OwnWingRefresh(refreshing, { scope.launch { refreshing = true; try { model.reload() } catch (ex: Exception) { failed(ex) }; refreshing = false } }) { ListView(model, open, listState) }
                    }
                }
            }
        }
        if (menuOpen && !wide) Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.scrim.copy(alpha = 0.32f)).clickable(interactionSource = remember { androidx.compose.foundation.interaction.MutableInteractionSource() }, indication = null) { menuOpen = false })
      }
    }
}

/** The view switch on a phone: Day/Week/Month/Year/List as a connected button group, the arrows at its ends (a menu when the font is large). */
@Composable
private fun ModeBar(model: CalendarModel, modes: List<Pair<CalMode, String>>) {
    val large = LocalDensity.current.fontScale > 1.15f
    Row(Modifier.fillMaxWidth().padding(start = 8.dp, end = 8.dp, top = 12.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        IconButton({ model.step(-1) }) { Icon(Sym.KeyboardArrowLeft, t("android.calendar.previous", "Previous")) }
        if (large) {
            var open by remember { mutableStateOf(false) }
            Box(Modifier.weight(1f), contentAlignment = Alignment.Center) {
                AssistChip({ open = true }, { Text(modes.first { it.first == model.mode }.second) }, trailingIcon = { Icon(Sym.ArrowDropDown, null) })
                DropdownMenu(open, { open = false }) {
                    modes.forEach { (m, label) -> DropdownMenuItem({ Text(label) }, { model.mode = m; open = false }) }
                }
            }
        } else OwnWingSegmented(
            modes, { model.mode == it }, { model.mode = it }, Modifier.weight(1f),
            // four choices between the arrows: the narrow padding, the smaller label
            padding = Space.xs, style = MaterialTheme.typography.labelLarge.copy(fontSize = 13.sp), tag = { "calendar.mode.${it.name.lowercase()}" },
        )
        IconButton({ model.step(1) }) { Icon(Sym.KeyboardArrowRight, t("android.calendar.next", "Next")) }
    }
}

/** With a rail the views are the rail's: the arrows alone, at the start of the page. */
@Composable
private fun PeriodBar(model: CalendarModel) {
    Row(Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        IconButton({ model.step(-1) }) { Icon(Sym.KeyboardArrowLeft, t("android.calendar.previous", "Previous")) }
        IconButton({ model.step(1) }) { Icon(Sym.KeyboardArrowRight, t("android.calendar.next", "Next")) }
    }
}

// --- month ---

/** The month: today in a circle of the paint, other months' days in `outline`, events as tonal bars in their calendar's colour. */
@Composable
internal fun MonthView(model: CalendarModel, selected: LocalDate?, open: (CalEvent) -> Unit, modifier: Modifier = Modifier, pickDay: (LocalDate) -> Unit) {
    val p = MaterialTheme.colorScheme
    val zone = model.zone
    val weeks = remember(model.anchor, model.firstDay) { CalLayout.month(model.anchor, model.firstDay) }
    val today = calToday()
    Column(modifier.fillMaxSize().padding(horizontal = 8.dp)) {
        Row(Modifier.fillMaxWidth()) {
            weeks.first().forEach { d -> Text(CalFormat.weekday(d), Modifier.weight(1f).padding(vertical = 6.dp), color = p.onSurfaceVariant, style = MaterialTheme.typography.labelMedium, textAlign = TextAlign.Center, maxLines = 1) }
        }
        weeks.forEach { week ->
            BoxWithConstraints(Modifier.fillMaxWidth().weight(1f)) {
                val room = ((maxHeight - 32.dp) / 17.dp).toInt().coerceIn(0, 4)
                Row(Modifier.fillMaxSize()) {
                    week.forEach { day ->
                        val inMonth = day.month == model.anchor.month
                        val list = CalLayout.eventsOn(day, model.shown, zone)
                        val shownCount = if (list.size > room && room > 0) room - 1 else minOf(list.size, room)
                        Column(
                            Modifier.weight(1f).fillMaxHeight().background(if (day == selected) p.primaryContainer else Color.Transparent)
                                .clickable { pickDay(day) }.padding(horizontal = 1.dp, vertical = 3.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            DayCircle(CalFormat.dayNumber(day), day == today, if (inMonth) p.onSurface else p.outline, 28.dp, MaterialTheme.typography.labelLarge)
                            list.take(shownCount).forEach { e ->
                                Text(
                                    e.title, Modifier.fillMaxWidth().padding(top = 2.dp).clip(EventShape).background(tonal(CalFormat.color(e, model.calendars), if (inMonth) 0.3f else 0.14f))
                                        .clickable { open(e) }.padding(horizontal = 3.dp),
                                    style = MaterialTheme.typography.labelSmall, maxLines = 1, overflow = TextOverflow.Ellipsis, color = if (inMonth) p.onSurface else p.outline,
                                )
                            }
                            if (list.size > shownCount) Text("+${list.size - shownCount}", style = MaterialTheme.typography.labelSmall, color = p.onSurfaceVariant)
                        }
                    }
                }
                HorizontalDivider(color = p.outlineVariant.copy(alpha = 0.6f))
            }
        }
    }
}

/**
 * A day's number: in a `primary` circle for today. The circle is a fixed size, so the digits ignore the font scale
 * (as [app.ownwing.ui.Avatar]'s letters do) and stay inside it.
 */
@Composable
internal fun DayCircle(text: String, today: Boolean, color: Color, size: Dp, style: androidx.compose.ui.text.TextStyle) {
    val p = MaterialTheme.room
    val fixed = with(LocalDensity.current) { style.fontSize.value.dp.toSp() }
    Box(Modifier.size(size).clip(CircleShape).background(if (today) p.paint else Color.Transparent), contentAlignment = Alignment.Center) {
        Text(text, style = style, fontSize = fixed, color = if (today) p.onPaint else color, fontWeight = if (today) FontWeight.Bold else null, maxLines = 1, softWrap = false)
    }
}

/** From 600 dp: the day picked in the month, listed beside it. */
@Composable
private fun AgendaPane(model: CalendarModel, open: (CalEvent) -> Unit, modifier: Modifier) {
    val p = MaterialTheme.colorScheme
    val day = model.anchor
    val list = remember(model.events, model.hiddenIds, day) { CalLayout.eventsOn(day, model.shown, model.zone) }
    Column(modifier.fillMaxHeight().padding(start = 8.dp, end = 16.dp)) {
        Text(CalFormat.dayLong(day), style = MaterialTheme.typography.titleMedium, color = if (day == calToday()) p.primary else p.onSurface, modifier = Modifier.padding(vertical = 8.dp))
        if (list.isEmpty()) Text(t("android.calendar.nothing", "Nothing planned."), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
        else LazyColumn(Modifier.clip(MaterialTheme.shapes.largeIncreased), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            items(list.size, key = { list[it].key }) { EventRow(model, list[it], open) }
        }
    }
}

// --- year ---

@Composable
private fun YearView(model: CalendarModel, pickDay: (LocalDate) -> Unit) {
    val p = MaterialTheme.colorScheme
    val year = model.anchor.year
    val busy = remember(model.events, year) { CalYear.busyDays(model.shown, year, model.zone) }
    val today = calToday()
    LazyVerticalGrid(GridCells.Adaptive(260.dp), Modifier.fillMaxSize().padding(horizontal = 12.dp), verticalArrangement = Arrangement.spacedBy(14.dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        items(CalYear.months(year), key = { it.toString() }) { first ->
            val weeks = remember(first, model.firstDay) { CalLayout.month(first, model.firstDay) }
            val thisMonth = first.month == today.month && first.year == today.year
            Column(Modifier.fillMaxWidth()) {
                Text(CalFormat.monthName(first), color = if (thisMonth) p.primary else p.onSurface, style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(start = 4.dp, bottom = 4.dp))
                weeks.forEach { week ->
                    Row(Modifier.fillMaxWidth()) {
                        week.forEach { day ->
                            val inMonth = day.month == first.month
                            Box(Modifier.weight(1f).height(32.dp).clickable(enabled = inMonth) { pickDay(day) }, contentAlignment = Alignment.Center) {
                                if (inMonth) {
                                    DayCircle(CalFormat.dayNumber(day), day == today, p.onSurface, 28.dp, MaterialTheme.typography.labelMedium)
                                    if (day in busy) Box(Modifier.align(Alignment.BottomCenter).size(4.dp).clip(CircleShape).background(if (day == today) MaterialTheme.room.onPaint else p.primary))
                                }
                            }
                        }
                    }
                }
            }
        }
        item(span = { androidx.compose.foundation.lazy.grid.GridItemSpan(maxLineSpan) }) { Box(Modifier.height(88.dp)) }
    }
}

/** Open reminders due today or before, over the day view's timeline (Reminders' own server; nothing when it isn't connected). */
@Composable
private fun TodayReminders(app: AppModel, model: CalendarModel) {
    val connected = app.connected[ModuleID.REMINDERS] == true
    LaunchedEffect(connected, model.anchor, app.remindersModel.version) {
        model.todayReminders = if (connected && model.anchor == calToday()) runCatching { app.reminders.reminders(SmartList.TODAY, app.remindersModel.zone) }.getOrDefault(emptyList()) else emptyList()
    }
    val scope = rememberCoroutineScope()
    DayReminders(model.todayReminders.takeIf { model.anchor == calToday() } ?: emptyList()) { r -> scope.launch { runCatching { app.remindersModel.complete(r, true) } } }
}

@Composable
internal fun DayReminders(list: List<app.ownwing.reminders.Reminder>, complete: (app.ownwing.reminders.Reminder) -> Unit) {
    val p = MaterialTheme.colorScheme
    if (list.isEmpty()) return
    Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp).clip(MaterialTheme.shapes.large).background(p.primaryContainer).padding(horizontal = 14.dp, vertical = 8.dp)) {
        Text(t("android.calendar.reminders_today", "Reminders"), color = p.onPrimaryContainer, style = MaterialTheme.typography.labelLarge)
        list.take(4).forEach { r ->
            Row(Modifier.fillMaxWidth().clickable { complete(r) }.padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Box(Modifier.size(18.dp).clip(CircleShape).background(Color.Transparent).border(2.dp, p.onPrimaryContainer, CircleShape))
                Text(r.title, color = p.onPrimaryContainer, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            }
        }
        if (list.size > 4) Text("+${list.size - 4}", color = p.onPrimaryContainer, style = MaterialTheme.typography.labelMedium)
    }
}

// --- day and week ---

@Composable
private fun TimelineView(model: CalendarModel, days: List<LocalDate>, act: TimelineActions, header: @Composable () -> Unit = {}) {
    val open = act.open
    val p = MaterialTheme.colorScheme
    val zone = model.zone
    val scroll = rememberScrollState(with(LocalDensity.current) { (HOUR_HEIGHT * 7).roundToPx() })
    val today = calToday()
    val perDay = days.map { CalLayout.eventsOn(it, model.shown, zone) }
    Column(Modifier.fillMaxSize()) {
        // day headers, then the all-day events
        Row(Modifier.fillMaxWidth().padding(top = 4.dp)) {
            Box(Modifier.width(GUTTER))
            days.forEach { d ->
                Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(CalFormat.weekday(d), color = if (d == today) p.primary else p.onSurfaceVariant, style = MaterialTheme.typography.labelMedium)
                    DayCircle(CalFormat.dayNumber(d), d == today, p.onSurface, 36.dp, MaterialTheme.typography.titleMedium)
                }
            }
        }
        if (perDay.any { l -> l.any { it.isAllDay } }) Row(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
            Box(Modifier.width(GUTTER))
            perDay.forEach { list ->
                Column(Modifier.weight(1f).padding(horizontal = 1.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    list.filter { it.isAllDay }.take(3).forEach { e ->
                        val c = CalFormat.color(e, model.calendars)
                        Text(e.title, Modifier.fillMaxWidth().clip(EventShape).background(tonal(c, 0.4f)).clickable { open(e) }.padding(horizontal = 4.dp), style = MaterialTheme.typography.labelMedium, color = p.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
        }
        header()
        HorizontalDivider(color = p.outlineVariant)
        Row(Modifier.fillMaxWidth().weight(1f).verticalScroll(scroll)) {
            Column(Modifier.width(GUTTER)) {
                for (h in 0 until 24) Box(Modifier.height(HOUR_HEIGHT), contentAlignment = Alignment.TopCenter) { Text(if (h == 0) "" else CalFormat.hour(h), style = MaterialTheme.typography.labelSmall, color = p.onSurfaceVariant, maxLines = 1) }
            }
            days.forEachIndexed { i, day ->
                DayColumn(model, day, i, days.size, perDay[i], Modifier.weight(1f), act)
            }
        }
    }
}

/** The current time: a `primary` line with a dot at its start, across today's column. */
@Composable
private fun NowLine(hour: Dp) {
    val c = MaterialTheme.colorScheme.primary
    val now = CalNow()
    val y = hour * ((now.hour * 60 + now.minute) / 60f)
    Box(Modifier.offset(y = y).fillMaxWidth().height(2.dp).background(c))
    Box(Modifier.offset(x = (-5).dp, y = y - 4.dp).size(10.dp).clip(CircleShape).background(c))
}

/** What the timeline lets a finger do: tap to add, hold and drag an empty stretch to create, hold an event to move it, drag its foot to resize. */
internal class TimelineActions(
    val open: (CalEvent) -> Unit,
    val create: (LocalDateTime, LocalDateTime) -> Unit,
    val reschedule: (CalEvent, LocalDateTime, LocalDateTime) -> Unit,
    val tap: (LocalDateTime) -> Unit,
)

@Composable
private fun DayColumn(model: CalendarModel, day: LocalDate, dayIndex: Int, dayCount: Int, events: List<CalEvent>, modifier: Modifier, act: TimelineActions) {
    val p = MaterialTheme.colorScheme
    val zone = model.zone
    val density = LocalDensity.current
    val hourPx = with(density) { HOUR_HEIGHT.toPx() }
    val placed = remember(events, zone) { CalLayout.lanes(events, zone) }
    // an event being moved (dx, dy in pixels) or resized (dh), and the stretch being drawn for a new one
    var movingKey by remember { mutableStateOf<String?>(null) }
    var dx by remember { mutableStateOf(0f) }
    var dy by remember { mutableStateOf(0f) }
    var dh by remember { mutableStateOf(0f) }
    var drawFrom by remember { mutableStateOf<Int?>(null) }
    var drawTo by remember { mutableStateOf(0) }
    var colPx by remember { mutableStateOf(1f) }
    BoxWithConstraints(
        modifier.height(HOUR_HEIGHT * 24).background(if (day == calToday()) p.primary.copy(alpha = 0.07f) else Color.Transparent)
            .pointerInput(day) {
                detectTapGestures { off -> act.tap(LocalDateTime.of(day, LocalTime.of((CalDrag.minuteAt(off.y, hourPx) / 60).coerceIn(0, 23), CalDrag.minuteAt(off.y, hourPx) % 60 / 30 * 30))) }
            }
            .pointerInput(day) {
                if (model.writableTarget() == null) return@pointerInput
                var y = 0f
                detectDragGesturesAfterLongPress(
                    onDragStart = { off -> y = off.y; drawFrom = CalDrag.minuteAt(y, hourPx); drawTo = drawFrom!! + CalDrag.MIN_LENGTH },
                    onDrag = { change, amount -> change.consume(); y += amount.y; drawTo = CalDrag.minuteAt(y, hourPx) },
                    onDragEnd = { drawFrom?.let { f -> val (s, e) = CalDrag.created(day, f, drawTo); act.create(s, e) }; drawFrom = null },
                    onDragCancel = { drawFrom = null },
                )
            },
    ) {
        for (h in 0 until 24) Box(Modifier.offset(y = HOUR_HEIGHT * h).fillMaxWidth().height(0.5.dp).background(p.outlineVariant))
        Box(Modifier.fillMaxHeight().width(0.5.dp).background(p.outlineVariant))
        val w = maxWidth
        if (day == calToday()) NowLine(HOUR_HEIGHT)
        colPx = with(density) { w.toPx() }
        drawFrom?.let { f ->
            val (s, e) = CalDrag.created(day, f, drawTo)
            val sm = (s.hour * 60 + s.minute).toDouble()
            val em = if (e.toLocalDate() == day) (e.hour * 60 + e.minute).toDouble() else 24 * 60.0
            Box(Modifier.offset(y = HOUR_HEIGHT * (sm / 60.0).toFloat()).fillMaxWidth().height(HOUR_HEIGHT * ((em - sm) / 60.0).toFloat()).padding(1.dp).clip(RoundedCornerShape(5.dp)).background(p.primary.copy(alpha = 0.3f)))
        }
        placed.forEach { pl ->
            val ev = pl.event
            val (s, e) = CalLayout.minutes(ev, day, zone)
            val laneW: Dp = w / pl.lanes
            val c = CalFormat.color(ev, model.calendars)
            val editable = !ev.readonly && (model.calendar(ev.calendarId)?.writable ?: true)
            val live = movingKey == ev.key
            val ddx = if (live) dx else 0f
            val ddy = if (live) dy else 0f
            val ddh = if (live) dh else 0f
            Box(
                Modifier.offset { androidx.compose.ui.unit.IntOffset((with(density) { (laneW * pl.lane).toPx() } + ddx).toInt(), (with(density) { (HOUR_HEIGHT * (s / 60.0).toFloat()).toPx() } + ddy).toInt()) }
                    .width(laneW - 1.dp).height(HOUR_HEIGHT * ((e - s) / 60.0).toFloat() - 1.dp + with(density) { ddh.toDp() })
                    .clip(MaterialTheme.shapes.small).background(tonal(c, if (live) 0.55f else 0.3f)).clickable { act.open(ev) }
                    .pointerInput(ev.key, editable) {
                        if (!editable) return@pointerInput
                        detectDragGesturesAfterLongPress(
                            onDragStart = { movingKey = ev.key; dx = 0f; dy = 0f; dh = 0f },
                            onDrag = { change, amount -> change.consume(); dx += amount.x; dy += amount.y },
                            onDragEnd = {
                                val startL = java.time.LocalDateTime.ofInstant(ev.startAt(zone), zone)
                                val endL = java.time.LocalDateTime.ofInstant(ev.endAt(zone), zone)
                                val (ns, ne) = CalDrag.moved(startL, endL, CalDrag.snap(dy / hourPx * 60.0), CalDrag.daysFor(dx, colPx).coerceIn(-dayIndex, dayCount - 1 - dayIndex))
                                movingKey = null
                                if (ns != startL) act.reschedule(ev, ns, ne)
                            },
                            onDragCancel = { movingKey = null },
                        )
                    },
            ) {
                Box(Modifier.fillMaxHeight().width(4.dp).background(c))
                Column(Modifier.padding(start = 8.dp, end = 3.dp, top = 2.dp)) {
                    Text(ev.title, style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.SemiBold, color = p.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    if (e - s >= 40 && laneW > 80.dp) Text(CalFormat.time(ev.startAt(zone), zone), style = MaterialTheme.typography.labelSmall, color = p.onSurfaceVariant, maxLines = 1)
                }
                if (editable) Box(
                    Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(14.dp).pointerInput(ev.key) {
                        detectVerticalDragGestures(
                            onDragStart = { movingKey = ev.key; dx = 0f; dy = 0f; dh = 0f },
                            onVerticalDrag = { change, amount -> change.consume(); dh += amount },
                            onDragEnd = {
                                val startL = java.time.LocalDateTime.ofInstant(ev.startAt(zone), zone)
                                val endL = java.time.LocalDateTime.ofInstant(ev.endAt(zone), zone)
                                val ne = CalDrag.resized(startL, endL, CalDrag.snap(dh / hourPx * 60.0))
                                movingKey = null
                                if (ne != endL) act.reschedule(ev, startL, ne)
                            },
                            onDragCancel = { movingKey = null },
                        )
                    },
                    contentAlignment = Alignment.BottomCenter,
                ) { Box(Modifier.padding(bottom = 2.dp).width(18.dp).height(3.dp).clip(RoundedCornerShape(2.dp)).background(c)) }
            }
        }
    }
}

// --- list ---

/** The agenda: a date in the gutter (the weekday small, the day large, today on the paint), that day's events beside it as a segmented group. */
@Composable
internal fun ListView(model: CalendarModel, open: (CalEvent) -> Unit, state: androidx.compose.foundation.lazy.LazyListState = rememberLazyListState()) {
    val p = MaterialTheme.colorScheme
    val zone = model.zone
    val agenda = remember(model.events, model.hiddenIds, model.anchor) { CalLayout.agenda(model.shown, model.anchor, CalendarModel.LIST_DAYS, zone) }
    if (agenda.isEmpty()) {
        EmptyState(t("android.calendar.nothing", "Nothing planned."), modifier = Modifier.fillMaxSize(), bird = Bird.Cheer)
        return
    }
    val today = calToday()
    LazyColumn(Modifier.fillMaxSize(), state = state, contentPadding = PaddingValues(start = 8.dp, end = 16.dp, top = 8.dp, bottom = 96.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        agenda.forEach { (day, list) ->
            item(key = "d$day") {
                Row(Modifier.fillMaxWidth()) {
                    Column(Modifier.width(60.dp).padding(top = 8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                        Text(CalFormat.weekday(day), style = MaterialTheme.typography.labelMedium, color = if (day == today) p.primary else p.onSurfaceVariant)
                        DayCircle(CalFormat.dayNumber(day), day == today, p.onSurface, 40.dp, MaterialTheme.typography.titleLarge)
                    }
                    Column(Modifier.weight(1f).clip(MaterialTheme.shapes.largeIncreased), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        list.forEach { e -> EventRow(model, e, open) }
                    }
                }
            }
        }
    }
}

/** One event as a tile: a band in its calendar's colour, the title, its time and place. */
@Composable
internal fun EventRow(model: CalendarModel, e: CalEvent, open: (CalEvent) -> Unit) {
    OwnWingRow(
        e.title.ifEmpty { t("android.calendar.untitled", "Untitled") },
        supporting = listOf(CalFormat.whenText(e, model.zone), e.location).filter { it.isNotEmpty() }.joinToString(" · "),
        icon = { Box(Modifier.width(6.dp).height(40.dp).clip(CircleShape).background(CalFormat.color(e, model.calendars))) },
        onClick = { open(e) },
    )
}

internal fun calendarColor(c: CalCalendar?): Color = parseHex(c?.color)
