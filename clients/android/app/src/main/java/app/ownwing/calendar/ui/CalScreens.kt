package app.ownwing.calendar.ui

import app.ownwing.ui.OwnWingSwitch
import app.ownwing.ui.PlainIcon
import app.ownwing.ui.extended
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AssistChip
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.InputChip
import androidx.compose.material3.ToggleButton
import androidx.compose.foundation.layout.height
import app.ownwing.ui.Avatar
import app.ownwing.ui.IconTile
import app.ownwing.ui.OwnWingTile
import app.ownwing.ui.SaveAction
import app.ownwing.ui.SectionHeader
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.app.AppModel
import app.ownwing.app.sentence
import app.ownwing.calendar.CalAlerts
import app.ownwing.calendar.CalCalendar
import app.ownwing.calendar.CalDates
import app.ownwing.calendar.CalEvent
import app.ownwing.calendar.CalEventDraft
import app.ownwing.calendar.CalGrant
import app.ownwing.calendar.CalGrantee
import app.ownwing.calendar.CalGroups
import app.ownwing.calendar.CalKind
import app.ownwing.calendar.CalRepeatState
import app.ownwing.calendar.CalRole
import app.ownwing.calendar.CalScope
import app.ownwing.calendar.CalSource
import app.ownwing.calendar.CalStatus
import app.ownwing.calendar.CalendarModel
import app.ownwing.core.ModuleID
import app.ownwing.core.t
import app.ownwing.ui.ChooseDialog
import app.ownwing.ui.ChoiceRow
import app.ownwing.ui.ConfirmDialog
import app.ownwing.ui.Dot
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.FormColumn
import app.ownwing.ui.ModuleLook
import app.ownwing.ui.PimBar
import app.ownwing.ui.PimField
import app.ownwing.ui.SectionLabel
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.ShareEntry
import app.ownwing.ui.ShareTarget
import app.ownwing.ui.SharingEditor
import app.ownwing.ui.SwatchPicker
import app.ownwing.ui.SwitchRow
import app.ownwing.ui.parseHex
import app.ownwing.ui.rememberPickers
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.launch
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime

private val accentText: androidx.compose.ui.graphics.Color @androidx.compose.runtime.Composable get() = MaterialTheme.colorScheme.primary

/** Runs a change, shows what went wrong as a sentence. */
@Composable
internal fun rememberRunner(onError: (String?) -> Unit): (suspend () -> Unit, () -> Unit) -> Unit {
    val scope = rememberCoroutineScope()
    return { block, done ->
        scope.launch {
            try { block(); onError(null); done() } catch (e: Exception) { onError(e.sentence) }
        }
    }
}

// --- an event ---

/** An event: a band in its calendar's colour with the title and the time, then segmented groups (when, where, alerts, people, calendar). */
@Composable
internal fun EventDetail(me: String?, model: CalendarModel, event: CalEvent, go: CalGo) {
    val p = MaterialTheme.colorScheme
    val zone = model.zone
    val cal = model.calendar(event.calendarId)
    val calColor = parseHex(cal?.color)
    var error by remember { mutableStateOf<String?>(null) }
    var askDelete by remember { mutableStateOf(false) }
    var askScope by remember { mutableStateOf<String?>(null) }
    val run = rememberRunner { error = it }
    val canEdit = !event.readonly && (cal?.writable ?: true)
    val mine = event.attendees.firstOrNull { it.sub == me }
    Column(Modifier.fillMaxSize()) {
        PimBar("", go.pop) {
            if (canEdit) IconButton({ go.push(CalPlace.Editor(CalEventDraft.of(event, zone), event)) }) { Icon(Sym.Edit, t("android.calendar.edit", "Edit")) }
            if (canEdit) IconButton({ if (event.repeats) askScope = "delete" else askDelete = true }) { Icon(Sym.Delete, t("android.calendar.delete", "Delete Event"), tint = p.error) }
        }
        FormColumn {
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            Column(Modifier.fillMaxWidth().clip(MaterialTheme.shapes.extraLarge).background(tonal(calColor, 0.22f))) {
                Box(Modifier.fillMaxWidth().height(10.dp).background(calColor))
                Column(Modifier.padding(horizontal = 24.dp, vertical = 20.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(event.title.ifEmpty { t("android.calendar.untitled", "Untitled") }, color = p.onSurface, style = MaterialTheme.typography.headlineMedium)
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Dot(calColor)
                        Text(cal?.name ?: "", color = p.onSurfaceVariant, style = MaterialTheme.typography.titleMedium)
                    }
                }
            }
            Box(Modifier.height(16.dp))
            OwnWingGroup {
                OwnWingRow(CalFormat.dayLong(CalDates.day(event.startAt(zone), zone)), supporting = CalFormat.whenText(event, zone), icon = { PlainIcon(Sym.Schedule) })
                if (event.repeats) OwnWingRow(repeatSummary(event, zone), supporting = t("android.calendar.repeat", "Repeat"), icon = { PlainIcon(Sym.Repeat) })
            }
            if (event.location.isNotEmpty() || event.url.isNotEmpty()) OwnWingGroup {
                if (event.location.isNotEmpty()) OwnWingRow(event.location, supporting = t("android.calendar.location", "Location"), icon = { PlainIcon(Sym.LocationOn) })
                if (event.url.isNotEmpty()) OwnWingRow(event.url, supporting = t("android.calendar.url", "URL"), icon = { PlainIcon(Sym.Link) })
            }
            if (event.alerts.isNotEmpty()) OwnWingGroup {
                OwnWingRow(event.alerts.joinToString(", ") { CalAlerts.label(it.before) }, supporting = t("android.calendar.alert", "Alert"), icon = { PlainIcon(Sym.Notifications) })
            }
            if (event.attendees.isNotEmpty() || event.organizer != null) OwnWingGroup {
                event.organizer?.let { OwnWingRow(it.display, supporting = t("android.calendar.organizer", "Organizer"), icon = { PlainIcon(Sym.Group) }) }
                event.attendees.forEachIndexed { i, a -> OwnWingRow(a.name, supporting = statusLabel(a.status), icon = if (event.organizer == null && i == 0) ({ PlainIcon(Sym.Group) }) else ({ Avatar(a.name, a.sub, 32.dp) })) }
            }
            if (mine != null) {
                SectionHeader(t("android.calendar.your_answer", "Your answer"))
                val answers = listOf(CalStatus.ACCEPTED to t("android.calendar.accept", "Accept"), CalStatus.TENTATIVE to t("android.calendar.maybe", "Maybe"), CalStatus.DECLINED to t("android.calendar.decline", "Decline"))
                Row(Modifier.fillMaxWidth().padding(bottom = 24.dp), horizontalArrangement = Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween)) {
                    answers.forEachIndexed { i, (s, label) ->
                        ToggleButton(
                            (event.myStatus ?: mine.status) == s, { run({ model.answer(event, s) }) { go.pop() } }, Modifier.weight(1f),
                            shapes = when (i) { 0 -> ButtonGroupDefaults.connectedLeadingButtonShapes(); answers.lastIndex -> ButtonGroupDefaults.connectedTrailingButtonShapes(); else -> ButtonGroupDefaults.connectedMiddleButtonShapes() },
                        ) { Text(label, maxLines = 1) }
                    }
                }
            }
            OwnWingGroup {
                OwnWingRow(cal?.name ?: "", supporting = if (event.busy) t("android.calendar.busy_on", "Busy") else t("android.calendar.busy_off", "Free"), icon = { PlainIcon(Sym.Palette, calColor) })
            }
            if (event.notes.isNotEmpty()) OwnWingGroup { OwnWingRow(event.notes, supporting = t("android.calendar.notes", "Notes"), icon = { PlainIcon(Sym.Subject) }) }
        }
    }
    if (askDelete) ConfirmDialog(t("android.calendar.delete_title", "Delete this event?"), null, t("android.calendar.delete", "Delete Event"), true, { run({ model.delete(event, null) }) { go.pop() } }, { askDelete = false })
    if (askScope == "delete") ChooseDialog(
        t("android.calendar.delete_repeating", "This event repeats"),
        listOf(
            t("android.calendar.only_this", "Delete this event only") to { run({ model.delete(event, CalScope.THIS) }) { go.pop() } },
            t("android.calendar.all_events", "Delete all events") to { run({ model.delete(event, CalScope.ALL) }) { go.pop() } },
        ),
    ) { askScope = null }
}

private fun repeatSummary(e: CalEvent, zone: java.time.ZoneId): String {
    val s = CalRepeatState.of(e.`repeat` ?: e.rrule?.let { app.ownwing.calendar.CalRepeat.ofRule(it) }, CalDates.day(e.startAt(zone), zone))
    return s.summary
}

internal fun statusLabel(s: String): String = when (s) {
    CalStatus.ACCEPTED -> t("android.calendar.status.accepted", "Accepted")
    CalStatus.DECLINED -> t("android.calendar.status.declined", "Declined")
    CalStatus.TENTATIVE -> t("android.calendar.status.tentative", "Maybe")
    else -> t("android.calendar.status.pending", "No answer yet")
}

/** The event editor: title and place, when (M3 date and time pickers), repeat, alerts, people as chips, more. */
@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
internal fun EventEditor(me: String?, model: CalendarModel, initial: CalEventDraft, original: CalEvent?, go: CalGo) {
    val p = MaterialTheme.colorScheme
    val pickers = rememberPickers()
    var d by remember { mutableStateOf(initial) }
    var error by remember { mutableStateOf<String?>(null) }
    var askScope by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    val run = rememberRunner { error = it; busy = false }
    val cals = model.eventCalendars.filter { it.writable }
    fun save(scope: CalScope?) {
        busy = true
        run({ if (original == null) model.create(d) else model.save(original, d, scope) }) { go.home() }
    }
    Column(Modifier.fillMaxSize()) {
        PimBar(if (original == null) t("android.calendar.new_event", "New event") else t("android.calendar.edit_event", "Edit event"), go.pop) {
            SaveAction(t("android.calendar.save", "Save"), {
                if (original != null && original.repeats) askScope = true else save(if (original?.occurrence != null) CalScope.ALL else null)
            }, enabled = d.valid && !busy)
        }
        FormColumn {
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            OwnWingGroup {
                PimField(d.title, { d = d.copy(title = it) }, t("android.calendar.title", "Title"), icon = Sym.Event)
                ChoiceRow(t("android.calendar.calendar", "Calendar"), d.calendar, cals.map { it.id to it.name }, { d = d.copy(calendar = it) }, icon = { PlainIcon(Sym.Palette, parseHex(model.calendar(d.calendar)?.color)) })
            }
            OwnWingGroup {
                SwitchRow(t("android.calendar.all_day", "All day"), d.allDay, { on ->
                    d = if (on) d.copy(allDay = true, timeZone = null) else d.copy(allDay = false, timeZone = d.zone.id, start = d.start.withHour(9).withMinute(0), end = d.start.withHour(10).withMinute(0).let { if (d.end.toLocalDate() == d.start.toLocalDate()) it else d.end.withHour(10).withMinute(0) })
                }, icon = { PlainIcon(Sym.Schedule) })
                DateTimeRow(t("android.calendar.starts", "Starts"), d.start, d.allDay, pickers) { s ->
                    val len = java.time.Duration.between(d.start, d.end)
                    d = d.copy(start = s, end = s.plus(len))
                }
                DateTimeRow(t("android.calendar.ends", "Ends"), d.end, d.allDay, pickers) { e -> d = d.copy(end = e) }
            }
            OwnWingGroup {
                RepeatEditor(d.repeatState, d.start.toLocalDate(), pickers) { d = d.copy(repeatState = it) }
            }
            OwnWingGroup {
                PimField(d.location, { d = d.copy(location = it) }, t("android.calendar.location", "Location"), icon = Sym.LocationOn)
            }
            OwnWingGroup {
                d.alerts.forEach { a ->
                    OwnWingRow(CalAlerts.label(a), icon = { PlainIcon(Sym.Notifications) }, trailing = { IconButton({ d = d.copy(alerts = d.alerts - a) }) { Icon(Sym.Close, t("android.calendar.remove", "Remove"), tint = p.onSurfaceVariant) } })
                }
                val choices = (if (d.allDay) CalAlerts.allDayChoices else CalAlerts.choices).filter { it !in d.alerts }
                if (choices.isNotEmpty()) ChoiceRow(t("android.calendar.add_alert", "Add alert…"), "", choices.map { it.toString() to CalAlerts.label(it) }, { d = d.copy(alerts = (d.alerts + it.toInt()).sorted()) }, icon = { PlainIcon(Sym.Add) })
            }
            val others = model.people.filter { it.sub != me }
            if (others.isNotEmpty()) OwnWingGroup {
                OwnWingTile {
                    androidx.compose.foundation.layout.FlowRow(Modifier.padding(start = 4.dp, end = 16.dp, top = 8.dp, bottom = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp), itemVerticalAlignment = Alignment.CenterVertically) {
                        PlainIcon(Sym.Group)
                        others.forEach { who ->
                            val on = who.sub in d.attendees
                            InputChip(
                                on, { d = d.copy(attendees = if (on) d.attendees - who.sub else d.attendees + who.sub) }, { Text(who.display) },
                                avatar = { Avatar(who.display, who.sub, 24.dp) },
                                trailingIcon = if (on) ({ Icon(Sym.Close, null, Modifier.size(18.dp)) }) else null,
                            )
                        }
                    }
                }
            }
            FreeBusySection(me, model, d)
            OwnWingGroup {
                SwitchRow(t("android.calendar.busy", "Shown as") + ": " + t("android.calendar.busy_on", "Busy"), d.busy, { d = d.copy(busy = it) }, icon = { PlainIcon(Sym.EventAvailable) })
            }
            OwnWingGroup {
                PimField(d.url, { d = d.copy(url = it) }, t("android.calendar.url", "URL"), keyboard = KeyboardType.Uri, icon = Sym.Link)
                PimField(d.notes, { d = d.copy(notes = it) }, t("android.calendar.notes", "Notes"), singleLine = false, minLines = 3, icon = Sym.Subject)
            }
            Box(Modifier.padding(40.dp))
        }
    }
    if (askScope && original != null) ChooseDialog(
        t("android.calendar.save_repeating", "This event repeats"),
        listOf(
            t("android.calendar.save_this", "Save for this event only") to { save(CalScope.THIS) },
            t("android.calendar.save_all", "Save for all events") to { save(CalScope.ALL) },
        ),
    ) { askScope = false }
}

@Composable
private fun DateTimeRow(label: String, value: LocalDateTime, dateOnly: Boolean, pickers: app.ownwing.ui.Pickers, onChange: (LocalDateTime) -> Unit) {
    OwnWingRow(label, trailing = {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AssistChip({ pickers.date(value.toLocalDate()) { onChange(LocalDateTime.of(it, value.toLocalTime())) } }, { Text(CalFormat.dayShort(value.toLocalDate())) }, leadingIcon = { Icon(Sym.Today, null, Modifier.size(AssistChipDefaults.IconSize)) })
            if (!dateOnly) AssistChip({ pickers.time(value.toLocalTime()) { onChange(LocalDateTime.of(value.toLocalDate(), it)) } }, {
                Text(CalFormat.time(value.atZone(java.time.ZoneId.systemDefault()).toInstant(), java.time.ZoneId.systemDefault()))
            }, leadingIcon = { Icon(Sym.Schedule, null, Modifier.size(AssistChipDefaults.IconSize)) })
        }
    })
}

/** The repeat editor of events and reminders: never … custom, the weekdays, the end. */
@Composable
fun RepeatEditor(state: CalRepeatState, start: LocalDate, pickers: app.ownwing.ui.Pickers, onChange: (CalRepeatState) -> Unit) {
    val p = MaterialTheme.colorScheme
    val kinds = CalRepeatState.Kind.entries.map { it.name to CalRepeatState.label(it) }
    ChoiceRow(t("android.calendar.repeat", "Repeat"), state.kind.name, kinds, { k ->
        val kind = CalRepeatState.Kind.valueOf(k)
        onChange(if (kind == CalRepeatState.Kind.WEEKLY && state.byDay.isEmpty()) state.copy(kind = kind, byDay = listOf(CalRepeatState.code(start.dayOfWeek))) else state.copy(kind = kind))
    }, icon = { PlainIcon(Sym.Repeat) })
    if (state.kind == CalRepeatState.Kind.NONE) return
    if (state.kind == CalRepeatState.Kind.CUSTOM) {
        ChoiceRow(t("android.calendar.repeat.every", "Every"), state.freq, CalRepeatState.EDITABLE.map { it to CalRepeatState.unit(it, 2) }, { onChange(state.copy(freq = it)) })
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(t("android.calendar.repeat.interval", "Interval"), color = p.onSurface, fontSize = 17.sp, modifier = Modifier.weight(1f))
            TextButton({ onChange(state.copy(interval = maxOf(1, state.interval - 1))) }) { Text("−", color = accentText, fontSize = 20.sp) }
            Text(state.interval.toString(), color = p.onSurface, fontSize = 17.sp)
            TextButton({ onChange(state.copy(interval = state.interval + 1)) }) { Text("+", color = accentText, fontSize = 20.sp) }
        }
    }
    if (state.showsDays) Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        listOf("MO", "TU", "WE", "TH", "FR", "SA", "SU").forEach { day ->
            FilterChip(day in state.byDay, { onChange(state.toggled(day)) }, { Text(dayName(day), fontSize = 11.sp, maxLines = 1) }, Modifier.weight(1f))
        }
    }
    val ends = listOf(CalRepeatState.End.NEVER.name to t("android.calendar.repeat.end_never", "Never"), CalRepeatState.End.ON.name to t("android.calendar.repeat.end_on", "On a date"), CalRepeatState.End.AFTER.name to t("android.calendar.repeat.end_after", "After a number of times"))
    ChoiceRow(t("android.calendar.repeat.ends", "End repeat"), state.end.name, ends, { onChange(state.copy(end = CalRepeatState.End.valueOf(it), until = if (state.until.isEmpty()) start.plusMonths(1).toString() else state.until)) })
    if (state.end == CalRepeatState.End.ON) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(t("android.calendar.repeat.until", "Until"), color = p.onSurface, fontSize = 17.sp, modifier = Modifier.weight(1f))
            val until = runCatching { LocalDate.parse(state.until) }.getOrDefault(start)
            TextButton({ pickers.date(until) { onChange(state.copy(until = it.toString())) } }) { Text(CalFormat.dayShort(until), color = accentText) }
        }
    }
    if (state.end == CalRepeatState.End.AFTER) Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(t("android.calendar.repeat.times", "Times"), color = p.onSurface, fontSize = 17.sp, modifier = Modifier.weight(1f))
        TextButton({ onChange(state.copy(count = maxOf(1, state.count - 1))) }) { Text("−", color = accentText, fontSize = 20.sp) }
        Text(state.count.toString(), color = p.onSurface, fontSize = 17.sp)
        TextButton({ onChange(state.copy(count = state.count + 1)) }) { Text("+", color = accentText, fontSize = 20.sp) }
    }
}

private fun dayName(code: String): String {
    val d = when (code) { "MO" -> java.time.DayOfWeek.MONDAY; "TU" -> java.time.DayOfWeek.TUESDAY; "WE" -> java.time.DayOfWeek.WEDNESDAY; "TH" -> java.time.DayOfWeek.THURSDAY; "FR" -> java.time.DayOfWeek.FRIDAY; "SA" -> java.time.DayOfWeek.SATURDAY; else -> java.time.DayOfWeek.SUNDAY }
    return d.getDisplayName(java.time.format.TextStyle.NARROW, java.util.Locale.getDefault())
}

// --- calendars ---

@Composable
internal fun CalendarsScreen(app: AppModel, model: CalendarModel, go: CalGo) {
    val p = MaterialTheme.colorScheme
    var error by remember { mutableStateOf<String?>(null) }
    val run = rememberRunner { error = it }
    Column(Modifier.fillMaxSize()) {
        PimBar(t("android.calendar.calendars", "Calendars"), go.pop) {
            TextButton({ go.push(CalPlace.CalendarEdit(null)) }) { Text(t("android.calendar.new_calendar", "New"), color = accentText, fontWeight = FontWeight.SemiBold) }
        }
        FormColumn {
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            CalGroups.of(model.calendars, CalKind.EVENTS).forEach { (group, list) ->
                if (list.isEmpty()) return@forEach
                OwnWingGroup(header = groupTitle(group)) {
                    list.forEachIndexed { i, c ->
                        OwnWingRow(
                            c.name,
                            icon = { PlainIcon(Sym.CalendarMonth, parseHex(c.color)) },
                            onClick = { go.push(CalPlace.CalendarEdit(c)) },
                            trailing = { OwnWingSwitch(!c.hidden, { on -> run({ model.setHidden(c, !on) }) {} }) },
                        )
                    }
                }
            }
            OwnWingGroup(footer = t("android.calendar.subscribe_footer", "Subscribe to a calendar from the web: its address ends in .ics.")) {
                OwnWingRow(t("android.calendar.subscribe", "Subscribe to Calendar…"), onClick = { go.push(CalPlace.CalendarEdit(CALENDAR_SUBSCRIBE)) })
            }
        }
    }
}

/** The marker the edit screen reads as "a new subscription". */
internal val CALENDAR_SUBSCRIBE = CalCalendar(id = "", source = CalSource.SUBSCRIPTION)

private fun groupTitle(g: CalGroups.Group): String = when (g) {
    CalGroups.Group.MINE -> t("android.calendar.group.mine", "My calendars")
    CalGroups.Group.FAMILY -> t("android.calendar.group.family", "Family")
    CalGroups.Group.SHARED -> t("android.calendar.group.shared", "Shared with me")
    CalGroups.Group.SUBSCRIPTIONS -> t("android.calendar.group.subscriptions", "Subscriptions")
    CalGroups.Group.OTHER -> t("android.calendar.group.other", "Other")
}

@Composable
internal fun CalendarEditScreen(model: CalendarModel, calendar: CalCalendar?, go: CalGo) {
    val p = MaterialTheme.colorScheme
    val subscribing = calendar === CALENDAR_SUBSCRIBE
    val existing = calendar?.takeIf { !subscribing }
    var name by remember { mutableStateOf(existing?.name ?: "") }
    var color by remember { mutableStateOf(existing?.color ?: "#0a84ff") }
    var family by remember { mutableStateOf(false) }
    var url by remember { mutableStateOf("") }
    var error by remember { mutableStateOf<String?>(null) }
    var askDelete by remember { mutableStateOf(false) }
    val run = rememberRunner { error = it }
    val context = androidx.compose.ui.platform.LocalContext.current
    var message by remember { mutableStateOf<String?>(null) }
    val exportIcs = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.CreateDocument("text/calendar")) { uri ->
        if (uri != null && existing != null) run({
            val bytes = model.api.export(existing.id)
            context.contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
            message = t("android.calendar.exported", "Exported.")
        }) {}
    }
    val importIcs = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null && existing != null) run({
            val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: ByteArray(0)
            val r = model.importIcs(existing, bytes)
            message = t("android.calendar.imported", "{imported, plural, one {# event} other {# events}} imported, {skipped} skipped.", mapOf("imported" to r.imported, "skipped" to r.skipped))
        }) {}
    }
    val editable = existing == null || existing.role == CalRole.OWNER || existing.source == CalSource.SUBSCRIPTION
    val title = when { subscribing -> t("android.calendar.subscribe_title", "Subscribe"); existing == null -> t("android.calendar.new_calendar_title", "New Calendar"); else -> existing.name }
    Column(Modifier.fillMaxSize()) {
        PimBar(title, go.pop) {
            if (editable) SaveAction(t("android.calendar.save", "Save"), {
                run({
                    when {
                        subscribing -> model.subscribe(url.trim(), name, color)
                        existing == null -> model.createCalendar(name.trim(), color, family)
                        else -> model.updateCalendar(existing, name.trim(), color)
                    }
                }) { go.pop() }
            }, enabled = if (subscribing) url.isNotBlank() else name.isNotBlank())
        }
        FormColumn {
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            OwnWingGroup {
                if (subscribing) PimField(url, { url = it }, t("android.calendar.subscribe_url", "Address (.ics or webcal://)"), keyboard = KeyboardType.Uri)
                PimField(name, { name = it }, t("android.calendar.name", "Name"))
            }
            if (editable) OwnWingGroup(header = t("android.calendar.color", "Colour")) { SwatchPicker(color) { color = it } }
            if (existing == null && !subscribing) OwnWingGroup(footer = t("android.calendar.family_footer", "A family calendar is seen by everyone in the household.")) {
                SwitchRow(t("android.calendar.family", "Family calendar"), family, { family = it }, icon = { PlainIcon(Sym.Groups) })
            }
            if (existing != null) {
                OwnWingGroup {
                    if (existing.shareable) OwnWingRow(t("android.calendar.sharing", "Sharing"), icon = { PlainIcon(Sym.Group) }, value = sharedWith(existing), onClick = { go.push(CalPlace.Share(existing)) })
                    if (existing.isSubscription) OwnWingRow(t("android.calendar.refresh", "Refresh now"), onClick = { run({ model.api.refresh(existing.id); model.reload() }) {} })
                    else OwnWingRow(t("android.calendar.events_count", "{n, plural, one {# event} other {# events}}", mapOf("n" to existing.count)))
                }
                message?.let { Text(it, color = MaterialTheme.extended.success, modifier = Modifier.padding(bottom = 12.dp)) }
                OwnWingGroup(header = t("android.calendar.ics", "Calendar file (.ics)")) {
                    OwnWingRow(t("android.calendar.export_ics", "Export…"), onClick = { exportIcs.launch(existing.name.ifBlank { "calendar" } + ".ics") })
                    if (existing.writable && existing.source == CalSource.LOCAL) OwnWingRow(t("android.calendar.import_ics", "Import from File…"), onClick = { importIcs.launch(arrayOf("text/calendar", "application/octet-stream", "*/*")) })
                }
                if (existing.source == CalSource.LOCAL) androidx.compose.material3.TextButton({ askDelete = true }, Modifier.fillMaxWidth()) {
                    Text(if (existing.role == CalRole.OWNER) t("android.calendar.delete_calendar", "Delete Calendar") else t("android.calendar.leave_calendar", "Stop Sharing With Me"), color = p.error)
                } else if (existing.isSubscription) androidx.compose.material3.TextButton({ askDelete = true }, Modifier.fillMaxWidth()) { Text(t("android.calendar.unsubscribe", "Unsubscribe"), color = p.error) }
            }
        }
    }
    if (askDelete && existing != null) ConfirmDialog(
        t("android.calendar.delete_calendar_title", "Delete \"{name}\"?", mapOf("name" to existing.name)),
        if (existing.role == CalRole.OWNER) t("android.calendar.delete_calendar_message", "Its events are deleted too.") else null,
        t("android.calendar.delete_confirm", "Delete"), true, { run({ model.deleteCalendar(existing) }) { go.pop() } }, { askDelete = false },
    )
}

private fun sharedWith(c: CalCalendar): String =
    if (c.grants.isEmpty()) t("android.calendar.not_shared", "Not shared") else t("android.calendar.shared_with_n", "{n, plural, one {# share} other {# shares}}", mapOf("n" to c.grants.size))

@Composable
internal fun ShareScreen(app: AppModel, model: CalendarModel, calendar: CalCalendar, go: CalGo) {
    var error by remember { mutableStateOf<String?>(null) }
    val run = rememberRunner { error = it }
    val me = app.person?.sub
    Box(Modifier.fillMaxSize()) {
        SharingEditor(
            calendar.name, model.people.filter { it.sub != me }.map { ShareTarget(it.sub, it.display) },
            calendar.grants.map { ShareEntry(it.grantee.kind, it.grantee.sub, it.role) }, allowFamily = true,
            onSave = { list -> run({ model.share(calendar, list.map { CalGrant(CalGrantee(it.kind, it.sub), it.role) }) }) { go.pop(); go.pop() } },
            onBack = go.pop,
        )
        error?.let { ErrorBanner(it, Modifier.padding(16.dp).align(Alignment.BottomCenter)) }
    }
}

// --- invitations ---

@Composable
internal fun InvitationsScreen(model: CalendarModel, go: CalGo) {
    val p = MaterialTheme.colorScheme
    var error by remember { mutableStateOf<String?>(null) }
    val run = rememberRunner { error = it }
    Column(Modifier.fillMaxSize()) {
        PimBar(t("android.calendar.invitations", "Invitations"), go.pop)
        FormColumn {
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            if (model.invitations.isEmpty()) Text(t("android.calendar.no_invitations", "No invitations waiting."), color = p.onSurfaceVariant, modifier = Modifier.padding(16.dp))
            model.invitations.forEach { e ->
                Column(Modifier.fillMaxWidth().padding(bottom = 12.dp).clip(MaterialTheme.shapes.large).background(p.surfaceContainer).padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(e.title, color = p.onSurface, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
                    Text(CalFormat.dayLong(CalDates.day(e.startAt(model.zone), model.zone)) + " · " + CalFormat.whenText(e, model.zone), color = p.onSurfaceVariant, fontSize = 14.sp)
                    e.organizer?.let { Text(t("android.calendar.invited_by", "From {name}", mapOf("name" to it.display)), color = p.onSurfaceVariant, fontSize = 14.sp) }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(top = 6.dp)) {
                        listOf(CalStatus.ACCEPTED to t("android.calendar.accept", "Accept"), CalStatus.TENTATIVE to t("android.calendar.maybe", "Maybe"), CalStatus.DECLINED to t("android.calendar.decline", "Decline")).forEach { (s, label) ->
                            FilterChip(false, { run({ model.answer(e, s) }) {} }, { Text(label) })
                        }
                    }
                }
            }
        }
    }
}

// --- settings ---

@Composable
internal fun CalendarSettingsScreen(model: CalendarModel, go: CalGo) {
    var countries by remember { mutableStateOf<List<app.ownwing.calendar.CalCountry>>(emptyList()) }
    var error by remember { mutableStateOf<String?>(null) }
    val run = rememberRunner { error = it }
    LaunchedEffect(Unit) { countries = runCatching { model.api.countries() }.getOrDefault(emptyList()) }
    val s = model.settings
    val days = listOf("" to t("android.calendar.week_start.language", "Language default"), "0" to dayLong(java.time.DayOfWeek.SUNDAY), "1" to dayLong(java.time.DayOfWeek.MONDAY), "2" to dayLong(java.time.DayOfWeek.TUESDAY), "3" to dayLong(java.time.DayOfWeek.WEDNESDAY), "4" to dayLong(java.time.DayOfWeek.THURSDAY), "5" to dayLong(java.time.DayOfWeek.FRIDAY), "6" to dayLong(java.time.DayOfWeek.SATURDAY))
    Column(Modifier.fillMaxSize()) {
        PimBar(t("android.calendar.settings", "Settings"), go.pop)
        FormColumn {
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            OwnWingGroup {
                ChoiceRow(t("android.calendar.week_start", "Week starts on"), s.weekStart?.toString() ?: "", days, { v -> run({ model.saveSettings(v.toIntOrNull(), s.holidays, s.birthdays) }) {} }, icon = { PlainIcon(Sym.CalendarToday) })
                ChoiceRow(t("android.calendar.holidays", "Holidays"), s.holidays ?: "", listOf("" to t("android.calendar.holidays.none", "None")) + countries.map { it.code to it.name }, { v -> run({ model.saveSettings(s.weekStart, v.ifEmpty { null }, s.birthdays) }) {} }, icon = { PlainIcon(Sym.Public) })
                SwitchRow(t("android.calendar.birthdays", "Birthdays from Contacts"), s.birthdays, { on -> run({ model.saveSettings(s.weekStart, s.holidays, on) }) {} }, icon = { PlainIcon(Sym.Cake) })
            }
        }
    }
}

private fun dayLong(d: java.time.DayOfWeek) = d.getDisplayName(java.time.format.TextStyle.FULL, java.util.Locale.getDefault())

