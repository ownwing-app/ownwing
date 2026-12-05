package app.ownwing.calendar

import kotlinx.serialization.Serializable
import java.net.URLEncoder
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.temporal.ChronoUnit
import java.time.format.DateTimeFormatter

/*
 * What Calendar's and Reminders' server answers (packages/contracts/calendar/README.md), the iPhone's
 * CalendarCore/Models.swift: one server on two hosts (calendar.<domain>, reminders.<domain>), the
 * same shapes on both. Decoding is lenient (OwnWingJson): a field the server leaves out takes its
 * empty value, and a word a newer server adds to role, source, kind or status is kept as it is.
 */

/** Someone in the household: an owner, an organizer, an assignee, a person to invite. */
@Serializable
data class CalPerson(val sub: String = "", val username: String = "", val name: String = "") {
    val display: String get() = name.ifEmpty { username }
}

@Serializable
data class CalGrantee(val kind: String = "person", val sub: String = "") {
    val isFamily: Boolean get() = kind == "family"
}

/** A share: a person or the whole family, as a viewer or an editor. */
@Serializable
data class CalGrant(val grantee: CalGrantee = CalGrantee(), val role: String = "viewer")

object CalKind { const val EVENTS = "events"; const val REMINDERS = "reminders" }
object CalSource { const val LOCAL = "local"; const val FAMILY = "family"; const val SUBSCRIPTION = "subscription"; const val HOLIDAYS = "holidays"; const val BIRTHDAYS = "birthdays" }
object CalRole { const val OWNER = "owner"; const val EDITOR = "editor"; const val VIEWER = "viewer" }
object CalStatus { const val NEEDS_ACTION = "needs-action"; const val ACCEPTED = "accepted"; const val DECLINED = "declined"; const val TENTATIVE = "tentative" }

/** A calendar, or a reminders list (`kind`). */
@Serializable
data class CalCalendar(
    val id: String,
    val owner: CalPerson = CalPerson(),
    val slug: String = "",
    val name: String = "",
    val color: String = "#8e8e93",
    val kind: String = CalKind.EVENTS,
    val icon: String? = null,
    val source: String = CalSource.LOCAL,
    val role: String = CalRole.VIEWER,
    val readonly: Boolean = false,
    val hidden: Boolean = false,
    val family: Boolean = false,
    val url: String? = null,
    val grants: List<CalGrant> = emptyList(),
    val ctag: String = "",
    val count: Int = 0,
) {
    /** Events (or reminders) can be added and changed in it. */
    val writable: Boolean get() = !readonly && (role == CalRole.OWNER || role == CalRole.EDITOR)
    /** Its owner can share it (local calendars and lists of yours only). */
    val shareable: Boolean get() = role == CalRole.OWNER && source == CalSource.LOCAL
    val isSubscription: Boolean get() = source == CalSource.SUBSCRIPTION
}

/** How an event or a reminder repeats, as the editors show it (`rrule` is the source of truth). */
@Serializable
data class CalRepeat(
    val freq: String = "daily",
    val interval: Int = 1,
    val byDay: List<String> = emptyList(),
    val byMonthDay: List<Int> = emptyList(),
    val byMonth: List<Int> = emptyList(),
    val count: Int? = null,
    val until: String? = null,
) {
    companion object {
        /** Reads an RRULE (`FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE;UNTIL=20270101T235959Z`) as the server's `repeat` shows it; null without a FREQ. */
        fun ofRule(rrule: String): CalRepeat? {
            val f = rrule.removePrefix("RRULE:").split(';').mapNotNull { p -> p.split('=', limit = 2).takeIf { it.size == 2 }?.let { it[0].uppercase() to it[1] } }.toMap()
            val freq = f["FREQ"] ?: return null
            fun ints(k: String) = (f[k] ?: "").split(',').mapNotNull { it.toIntOrNull() }
            val until = f["UNTIL"]?.takeIf { it.length >= 8 }?.let { "${it.substring(0, 4)}-${it.substring(4, 6)}-${it.substring(6, 8)}" }
            return CalRepeat(
                freq.lowercase(), f["INTERVAL"]?.toIntOrNull() ?: 1,
                (f["BYDAY"] ?: "").split(',').filter { it.isNotEmpty() }, ints("BYMONTHDAY"), ints("BYMONTH"),
                f["COUNT"]?.toIntOrNull(), until,
            )
        }
    }
}

/** An alert: `before` seconds before the start (0 = at the time). */
@Serializable
data class CalAlert(val before: Int = 0)

@Serializable
data class CalAttendee(val sub: String = "", val name: String = "", val status: String = CalStatus.NEEDS_ACTION)

/**
 * One occurrence of an event in the range asked (a repeating event answers one per occurrence,
 * sharing its `id`; `occurrence` tells them apart).
 */
@Serializable
data class CalEvent(
    val id: String,
    val uid: String = "",
    val calendar: String = "",
    val title: String = "",
    /** RFC 3339 UTC, or `YYYY-MM-DD` for an all-day event. */
    val start: String = "",
    /** Exclusive: an all-day event on the 4th ends on the 5th. */
    val end: String = "",
    val allDay: Boolean = false,
    val timeZone: String? = null,
    val location: String = "",
    val notes: String = "",
    val url: String = "",
    val `repeat`: CalRepeat? = null,
    val rrule: String? = null,
    /** This occurrence's original start, for a repeating event. */
    val occurrence: String? = null,
    /** On the series: the occurrences taken out of it (EXDATE), written like [occurrence]. */
    val exdates: List<String> = emptyList(),
    val alerts: List<CalAlert> = emptyList(),
    val organizer: CalPerson? = null,
    val attendees: List<CalAttendee> = emptyList(),
    val myStatus: String? = null,
    val busy: Boolean = true,
    val readonly: Boolean = false,
    val etag: String = "",
    val created: Long = 0,
    val updated: Long = 0,
) {
    val calendarId: String get() = calendar.ifEmpty { CalIDs.parent(id) }
    val isAllDay: Boolean get() = allDay || CalDates.isDay(start)
    val repeats: Boolean get() = rrule != null || `repeat` != null || occurrence != null
    /** One occurrence, across the occurrences of a series that share an id. */
    val key: String get() = "$id|${occurrence ?: ""}"

    /** When it starts and ends here: an all-day date is midnight in [zone]. */
    fun startAt(zone: ZoneId): Instant = CalDates.instant(start, zone) ?: Instant.EPOCH
    fun endAt(zone: ZoneId): Instant {
        val s = startAt(zone)
        val e = CalDates.instant(end.ifEmpty { start }, zone) ?: s
        return if (e < s) s else e
    }
}

@Serializable data class CalEvents(val from: String = "", val to: String = "", val events: List<CalEvent> = emptyList())
@Serializable data class CalCalendars(val calendars: List<CalCalendar> = emptyList())
@Serializable data class CalInvitations(val invitations: List<CalEvent> = emptyList())
@Serializable data class CalPeople(val people: List<CalPerson> = emptyList())

/** The person's settings: the holidays shown (a country code), birthdays, the week's first day (0 = Sunday … 6; null = the language's). */
@Serializable
data class CalSettings(val holidays: String? = null, val birthdays: Boolean = false, val weekStart: Int? = null)

/** `GET /api/me`. */
@Serializable
data class CalMe(
    val person: CalMePerson = CalMePerson(),
    val scopes: List<String> = emptyList(),
    /** "calendar" or "reminders": which host answered. */
    val app: String = "calendar",
    val theme: String = "system",
    val locale: String? = null,
    val dav: CalDav? = null,
    val settings: CalSettings = CalSettings(),
)

@Serializable data class CalMePerson(val sub: String = "", val username: String = "", val name: String = "", val scopes: List<String> = emptyList())
@Serializable data class CalDav(val url: String = "", val username: String = "")

@Serializable data class CalSpan(val start: String = "", val end: String = "")
@Serializable data class CalFreeBusyPerson(val sub: String = "", val name: String = "", val busy: List<CalSpan> = emptyList())
@Serializable data class CalFreeBusy(val people: List<CalFreeBusyPerson> = emptyList())

@Serializable data class CalHoliday(val date: String = "", val name: String = "")
@Serializable data class CalHolidays(val country: String = "", val year: Int = 0, val holidays: List<CalHoliday> = emptyList())
@Serializable data class CalCountry(val code: String = "", val name: String = "")
@Serializable data class CalCountries(val countries: List<CalCountry> = emptyList())

@Serializable
data class CalSearchItem(val id: String, val title: String = "", val subtitle: String = "", val kind: String = "event", val url: String = "", val date: String? = null)
@Serializable data class CalSearch(val app: String = "", val items: List<CalSearchItem> = emptyList())

/** `GET /api/reminders/counts`: each smart list's, and each list's open reminders. */
@Serializable
data class CalCounts(
    val today: Int = 0, val scheduled: Int = 0, val flagged: Int = 0, val completed: Int = 0, val all: Int = 0,
    val lists: Map<String, Int> = emptyMap(),
)

/** The phone's session: `POST /api/auth/phone` answers it. */
@Serializable data class CalSession(val token: String, val person: CalPerson? = null)
@Serializable data class CalImported(val imported: Int = 0, val skipped: Int = 0)

/** One line of `GET /api/today` (the hub's Today card): an event (`start`, `end`) or a reminder (`due`), in ms since 1970. */
@Serializable
data class TodayItem(
    val id: String,
    val title: String = "",
    val kind: String = "event",
    val url: String = "/",
    val subtitle: String? = null,
    val start: Double? = null,
    val end: Double? = null,
    val allDay: Boolean? = null,
    val due: Double? = null,
    val color: String? = null,
) {
    val isReminder: Boolean get() = kind == "reminder"
    val isAllDay: Boolean get() = allDay ?: false
    /** When it starts (an event) or is due (a reminder). */
    val time: Double? get() = if (isReminder) due else start
}

@Serializable data class TodayFeed(val app: String = "", val items: List<TodayItem> = emptyList())

/** A line of the hub's Today card, with the app it came from (a tap opens it). */
data class TodayLine(val app: String, val item: TodayItem, val overdue: Boolean) { val id: String get() = "$app/${item.id}" }

object Today {
    /** The apps whose `/api/today` the hub reads, by application id. */
    val apps = listOf("calendar", "reminders")

    /**
     * The hub's Today lines from every app's feed: events not over yet, reminders due (overdue first,
     * those with no time after the timed ones), by time, at most [limit].
     */
    fun lines(feeds: List<TodayFeed>, nowMs: Double = System.currentTimeMillis().toDouble(), limit: Int = 5): List<TodayLine> {
        val seen = HashSet<String>()
        val out = ArrayList<TodayLine>()
        for (f in feeds) for (i in f.items) {
            if (!seen.add("${f.app}/${i.id}")) continue
            if (i.isReminder) out += TodayLine(f.app, i, (i.due ?: Double.POSITIVE_INFINITY) < nowMs)
            else if ((i.end ?: i.start ?: Double.POSITIVE_INFINITY) > nowMs) out += TodayLine(f.app, i, false)
        }
        // all-day events first, then by time, untimed reminders last; ties keep the feeds' order
        return out.withIndex().sortedWith(
            compareBy<IndexedValue<TodayLine>>({ if (it.value.item.isAllDay) 0 else 1 }, { it.value.item.time ?: Double.POSITIVE_INFINITY }, { it.index }),
        ).map { it.value }.take(limit)
    }
}

/** Ids: a calendar or list is `<owner>/<slug>`, an event or reminder `<owner>/<slug>/<name>`. */
object CalIDs {
    /** Each part URL-encoded, joined by `/`: what goes after `/api/events/`. */
    fun path(id: String): String = id.split('/').joinToString("/") { URLEncoder.encode(it, "UTF-8").replace("+", "%20") }

    /** The calendar or list an event's or reminder's id is in. */
    fun parent(id: String): String {
        val parts = id.split('/')
        return if (parts.size > 2) parts.dropLast(1).joinToString("/") else parts.firstOrNull() ?: ""
    }
}

/**
 * The two ways the server writes a time: a moment, RFC 3339 in UTC (`2026-12-04T15:00:00Z`), and
 * an all-day date (`2026-12-04`), read as that day in the phone's own zone. `created`, `updated`,
 * `completedAt` are milliseconds since 1970.
 */
object CalDates {
    /** A date only (`YYYY-MM-DD`)? */
    fun isDay(s: String): Boolean = s.length == 10 && !s.contains('T')

    /** Either form: a moment as it is, a date as its midnight in [zone]. */
    fun instant(s: String, zone: ZoneId): Instant? = try {
        if (isDay(s)) LocalDate.parse(s).atStartOfDay(zone).toInstant() else OffsetDateTime.parse(s).toInstant()
    } catch (_: Exception) {
        null
    }

    /** A moment as the server takes it: UTC, whole seconds. */
    fun moment(i: Instant): String = DateTimeFormatter.ISO_INSTANT.format(i.truncatedTo(ChronoUnit.SECONDS))

    fun day(d: LocalDate): String = d.toString()

    fun day(i: Instant, zone: ZoneId): LocalDate = i.atZone(zone).toLocalDate()

    fun startOfDay(d: LocalDate, zone: ZoneId): Instant = d.atStartOfDay(zone).toInstant()
}

/**
 * Where events go on screen, the web's way (apps/calendar/web/src/calendar/events.ts), the iPhone's
 * `CalLayout`: which events touch a day, the month's weeks, a week's days, and side-by-side lanes
 * for overlapping events in a day's timeline.
 */
object CalLayout {
    /** The week's first day from the setting (0 = Sunday … 6; null = [default]). */
    fun firstDay(weekStart: Int?, default: DayOfWeek = DayOfWeek.MONDAY): DayOfWeek =
        weekStart?.takeIf { it in 0..6 }?.let { if (it == 0) DayOfWeek.SUNDAY else DayOfWeek.of(it) } ?: default

    /** Does the event touch this local day? An all-day event covers its days (`end` exclusive); a timed one any part of the day. */
    fun touches(e: CalEvent, day: LocalDate, zone: ZoneId): Boolean {
        val d0 = CalDates.startOfDay(day, zone)
        val d1 = CalDates.startOfDay(day.plusDays(1), zone)
        val s = e.startAt(zone)
        val end = e.endAt(zone)
        if (e.isAllDay) return s < d1 && maxOf(end, s.plusSeconds(1)) > d0
        return s < d1 && (end > d0 || (end == s && s >= d0))
    }

    /** The events on a day: all-day ones first, then by start, longer first on a tie. */
    fun eventsOn(day: LocalDate, all: List<CalEvent>, zone: ZoneId): List<CalEvent> = sorted(all.filter { touches(it, day, zone) }, zone)

    fun sorted(events: List<CalEvent>, zone: ZoneId): List<CalEvent> = events.sortedWith { a, b ->
        if (a.isAllDay != b.isAllDay) return@sortedWith if (a.isAllDay) -1 else 1
        val c1 = a.startAt(zone).compareTo(b.startAt(zone))
        if (c1 != 0) return@sortedWith c1
        val c2 = b.endAt(zone).compareTo(a.endAt(zone))
        if (c2 != 0) return@sortedWith c2
        a.title.compareTo(b.title, ignoreCase = true)
    }

    fun startOfWeek(d: LocalDate, first: DayOfWeek): LocalDate = d.minusDays(((d.dayOfWeek.value - first.value + 7) % 7).toLong())

    /** The seven days of the week holding [d]. */
    fun week(d: LocalDate, first: DayOfWeek): List<LocalDate> = startOfWeek(d, first).let { s -> (0L until 7L).map { s.plusDays(it) } }

    /** The month's grid: whole weeks from the week of its first day to the week of its last (4 to 6 rows). */
    fun month(d: LocalDate, first: DayOfWeek): List<List<LocalDate>> {
        val firstOfMonth = d.withDayOfMonth(1)
        val last = firstOfMonth.plusMonths(1).minusDays(1)
        val weeks = ArrayList<List<LocalDate>>()
        var cursor = startOfWeek(firstOfMonth, first)
        while (!cursor.isAfter(last)) {
            weeks += week(cursor, first)
            cursor = cursor.plusDays(7)
        }
        return weeks
    }

    /** Where a timed event sits in a day's timeline, in minutes from that day's midnight, clamped to the day; at least 15 minutes tall. */
    fun minutes(e: CalEvent, day: LocalDate, zone: ZoneId): Pair<Double, Double> {
        val d0 = CalDates.startOfDay(day, zone)
        val d1 = CalDates.startOfDay(day.plusDays(1), zone)
        val dayLength = (d1.epochSecond - d0.epochSecond) / 60.0
        val s = maxOf(0.0, (e.startAt(zone).epochSecond - d0.epochSecond) / 60.0)
        val end = minOf(dayLength, (e.endAt(zone).epochSecond - d0.epochSecond) / 60.0)
        val start = minOf(s, dayLength - 15)
        return start to maxOf(end, start + 15)
    }

    /** One event in a day's timeline: its lane and how many lanes its cluster shares. */
    data class Placed(val event: CalEvent, val lane: Int, val lanes: Int)

    /**
     * Side by side when they overlap, Apple Calendar's way: each cluster of overlapping events shares
     * the width; an event takes the first lane free at its start. (All-day events don't go in the timeline.)
     */
    fun lanes(events: List<CalEvent>, zone: ZoneId): List<Placed> {
        val sorted = events.filter { !it.isAllDay }.sortedWith { a, b ->
            val c = a.startAt(zone).compareTo(b.startAt(zone))
            if (c != 0) c else b.endAt(zone).compareTo(a.endAt(zone))
        }
        val out = ArrayList<Placed>()
        var cluster = ArrayList<Pair<CalEvent, Int>>()
        var lanesEnd = ArrayList<Instant>()
        var clusterEnd = Instant.MIN
        fun flush() {
            val n = lanesEnd.size
            cluster.forEach { out += Placed(it.first, it.second, n) }
            cluster = ArrayList()
            lanesEnd = ArrayList()
        }
        for (e in sorted) {
            val s = e.startAt(zone)
            val end = maxOf(e.endAt(zone), s.plusSeconds(15 * 60))
            if (s >= clusterEnd) {
                flush()
                clusterEnd = Instant.MIN
            }
            val free = lanesEnd.indexOfFirst { it <= s }
            val lane = if (free >= 0) { lanesEnd[free] = end; free } else { lanesEnd += end; lanesEnd.size - 1 }
            cluster += e to lane
            if (end > clusterEnd) clusterEnd = end
        }
        flush()
        return out
    }

    /** The list view's days: each day from [from] holding events, with them, in order. */
    fun agenda(events: List<CalEvent>, from: LocalDate, days: Int, zone: ZoneId): List<Pair<LocalDate, List<CalEvent>>> =
        (0 until maxOf(0, days)).mapNotNull { i ->
            val d = from.plusDays(i.toLong())
            eventsOn(d, events, zone).takeIf { it.isNotEmpty() }?.let { d to it }
        }
}

/** Calendars and lists in the sidebar's groups, the web's (Sidebar.tsx `groupsOf`). */
object CalGroups {
    enum class Group { MINE, FAMILY, SHARED, SUBSCRIPTIONS, OTHER }

    fun of(cals: List<CalCalendar>, kind: String): List<Pair<Group, List<CalCalendar>>> {
        val mine = cals.filter { it.kind == kind }
        val g = arrayListOf(
            Group.MINE to mine.filter { it.source == CalSource.LOCAL && it.role == CalRole.OWNER && !it.family },
            Group.FAMILY to mine.filter { it.family || it.source == CalSource.FAMILY },
            Group.SHARED to mine.filter { it.source == CalSource.LOCAL && it.role != CalRole.OWNER && !it.family },
        )
        if (kind == CalKind.EVENTS) {
            g += Group.SUBSCRIPTIONS to mine.filter { it.source == CalSource.SUBSCRIPTION }
            g += Group.OTHER to mine.filter { it.source == CalSource.HOLIDAYS || it.source == CalSource.BIRTHDAYS }
        }
        return g
    }

    /** Where a new event or reminder goes by default: the first one of yours that can take it. */
    fun defaultTarget(cals: List<CalCalendar>, kind: String): CalCalendar? {
        val writable = cals.filter { it.kind == kind && it.writable }
        return writable.firstOrNull { it.role == CalRole.OWNER && !it.family } ?: writable.firstOrNull()
    }
}
