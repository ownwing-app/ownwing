package app.ownwing.calendar

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import app.ownwing.core.appLocale

enum class CalMode { DAY, WEEK, MONTH, YEAR, LIST }

/**
 * What Calendar's screens hold (the iPhone's `CalendarModel`): the calendars, the events of the
 * range on screen, the invitations and the person's settings. Kept in `AppModel`, so a turn of the
 * phone doesn't reload it. Every change goes to the server, then the range is read again.
 */
class CalendarModel(val api: CalendarAPI) {
    var mode by mutableStateOf(CalMode.MONTH)
    var anchor by mutableStateOf(LocalDate.now())
    var calendars by mutableStateOf<List<CalCalendar>>(emptyList())
    var events by mutableStateOf<List<CalEvent>>(emptyList())
    var invitations by mutableStateOf<List<CalEvent>>(emptyList())
    var people by mutableStateOf<List<CalPerson>>(emptyList())
    var settings by mutableStateOf(CalSettings())
    var me by mutableStateOf<CalMe?>(null)
    var loaded by mutableStateOf(false)
    var error by mutableStateOf<String?>(null)
    /** Open reminders due today or before: the day view's strip (empty when Reminders isn't connected). */
    var todayReminders by mutableStateOf<List<app.ownwing.reminders.Reminder>>(emptyList())

    val zone: ZoneId get() = ZoneId.systemDefault()
    val eventCalendars: List<CalCalendar> get() = calendars.filter { it.kind == CalKind.EVENTS }
    val firstDay: DayOfWeek get() = CalLayout.firstDay(settings.weekStart, java.time.temporal.WeekFields.of(appLocale).firstDayOfWeek)
    val hiddenIds: Set<String> get() = calendars.filter { it.hidden }.map { it.id }.toSet()
    val shown: List<CalEvent> get() = events.filter { it.calendarId !in hiddenIds }
    fun calendar(id: String): CalCalendar? = calendars.firstOrNull { it.id == id }
    fun writableTarget(): CalCalendar? = CalGroups.defaultTarget(calendars, CalKind.EVENTS)

    /** The days the screen shows, to ask the server for: `from` inclusive, `to` exclusive. */
    fun range(): Pair<Instant, Instant> {
        val (a, b) = when (mode) {
            CalMode.DAY -> anchor to anchor.plusDays(1)
            CalMode.WEEK -> CalLayout.startOfWeek(anchor, firstDay).let { it to it.plusDays(7) }
            CalMode.MONTH -> CalLayout.month(anchor, firstDay).let { it.first().first() to it.last().last().plusDays(1) }
            CalMode.YEAR -> LocalDate.of(anchor.year, 1, 1).let { it to it.plusYears(1) }
            CalMode.LIST -> anchor to anchor.plusDays(LIST_DAYS.toLong())
        }
        return CalDates.startOfDay(a, zone) to CalDates.startOfDay(b, zone)
    }

    /** Moves the screen by one page (a day, a week, a month, a list's span). */
    fun step(by: Int) {
        anchor = when (mode) {
            CalMode.DAY -> anchor.plusDays(by.toLong())
            CalMode.WEEK -> anchor.plusWeeks(by.toLong())
            CalMode.MONTH -> anchor.plusMonths(by.toLong())
            CalMode.YEAR -> anchor.plusYears(by.toLong())
            CalMode.LIST -> anchor.plusDays(by.toLong() * LIST_DAYS)
        }
    }

    suspend fun loadAll() {
        try {
            coroutineScope {
                val c = async { api.calendars() }
                val s = async { runCatching { api.settings() }.getOrNull() }
                val p = async { runCatching { api.people() }.getOrDefault(emptyList()) }
                calendars = c.await()
                s.await()?.let { settings = it }
                people = p.await()
            }
            loaded = true
            error = null
            loadRange()
            invitations = runCatching { api.invitations() }.getOrDefault(invitations)
        } catch (e: Exception) {
            error = e.message
            throw e
        }
    }

    suspend fun loadRange() {
        val (from, to) = range()
        events = api.events(from, to)
        error = null
    }

    suspend fun reload() {
        calendars = api.calendars()
        loadRange()
        invitations = runCatching { api.invitations() }.getOrDefault(invitations)
    }

    // --- events ---

    suspend fun create(d: CalEventDraft) { api.createEvent(d); reload() }
    suspend fun save(e: CalEvent, d: CalEventDraft, scope: CalScope?) { api.updateEvent(e, d, scope); reload() }
    suspend fun delete(e: CalEvent, scope: CalScope?) { api.deleteEvent(e, scope); reload() }
    suspend fun answer(e: CalEvent, status: String) { api.answer(e, status); reload() }

    /** Moves or resizes an event from the timeline: only that occurrence of a repeating one. */
    suspend fun reschedule(e: CalEvent, start: java.time.LocalDateTime, end: java.time.LocalDateTime) {
        val d = CalEventDraft.of(e, zone).copy(start = start, end = end)
        api.updateEvent(e, d, if (e.repeats) CalScope.THIS else null)
        reload()
    }

    // --- search inside Calendar ---

    suspend fun search(q: String): List<CalSearchItem> = if (q.isBlank()) emptyList() else api.search(q.trim()).items

    // --- .ics ---

    /** Reads a `.ics` into [calendar] (`{imported, skipped}`), then the range again. */
    suspend fun importIcs(calendar: CalCalendar, bytes: ByteArray): CalImported { val r = api.importIcs(calendar.id, bytes); reload(); return r }

    // --- calendars ---

    suspend fun setHidden(c: CalCalendar, hidden: Boolean) {
        calendars = calendars.map { if (it.id == c.id) it.copy(hidden = hidden) else it }
        try { api.updateCalendar(c.id, hidden = hidden) } finally { reload() }
    }

    suspend fun createCalendar(name: String, color: String, family: Boolean) { api.createCalendar(name, color, CalKind.EVENTS, family = family); reload() }
    suspend fun updateCalendar(c: CalCalendar, name: String, color: String) { api.updateCalendar(c.id, name = name, color = color); reload() }
    suspend fun deleteCalendar(c: CalCalendar) { api.deleteCalendar(c.id); reload() }
    suspend fun share(c: CalCalendar, grants: List<CalGrant>) { api.setGrants(c.id, grants); reload() }
    suspend fun subscribe(url: String, name: String, color: String) { api.subscribe(url, name.ifBlank { null }, color); reload() }

    suspend fun saveSettings(weekStart: Int?, holidays: String?, birthdays: Boolean) {
        settings = api.saveSettings(mapOf(
            "weekStart" to (weekStart?.let { JsonPrimitive(it) } ?: JsonNull),
            "holidays" to (holidays?.let { JsonPrimitive(it) } ?: JsonNull),
            "birthdays" to JsonPrimitive(birthdays),
        ))
        reload()
    }

    /** Signed out: nothing of this person stays. */
    fun reset() {
        calendars = emptyList(); events = emptyList(); invitations = emptyList(); people = emptyList(); todayReminders = emptyList()
        settings = CalSettings(); me = null; loaded = false; error = null
        mode = CalMode.MONTH; anchor = LocalDate.now()
    }

    companion object { const val LIST_DAYS = 30 }
}
