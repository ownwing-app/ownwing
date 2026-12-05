package app.ownwing.calendar

import app.ownwing.core.t
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId

/**
 * The repeat editor shared by events and reminders, the web's (apps/calendar/web/src/repeat.tsx),
 * the iPhone's `CalRepeatState`: never, every day, every weekday, every week (on chosen days), every
 * month, every year, or a custom interval; ending never, on a date or after a number of times. It
 * reads the server's `repeat` and writes an RRULE; a rule it can't show is kept unless it's changed.
 */
data class CalRepeatState(
    val kind: Kind = Kind.NONE,
    val freq: String = "weekly",
    val interval: Int = 1,
    val byDay: List<String> = emptyList(),
    val end: End = End.NEVER,
    /** `YYYY-MM-DD` */
    val until: String = "",
    val count: Int = 10,
) {
    enum class Kind { NONE, DAILY, WEEKDAYS, WEEKLY, MONTHLY, YEARLY, CUSTOM }
    enum class End { NEVER, ON, AFTER }

    /** The rule to send (null: it doesn't repeat). */
    val rrule: String?
        get() {
            val parts = ArrayList<String>()
            when (kind) {
                Kind.NONE -> return null
                Kind.DAILY -> parts += "FREQ=DAILY"
                Kind.WEEKDAYS -> { parts += "FREQ=WEEKLY"; parts += "BYDAY=${WEEKDAY_CODES.joinToString(",")}" }
                Kind.WEEKLY -> { parts += "FREQ=WEEKLY"; if (byDay.isNotEmpty()) parts += "BYDAY=${sortedDays.joinToString(",")}" }
                Kind.MONTHLY -> parts += "FREQ=MONTHLY"
                Kind.YEARLY -> parts += "FREQ=YEARLY"
                Kind.CUSTOM -> {
                    val f = if (freq in EDITABLE) freq else "daily"
                    parts += "FREQ=${f.uppercase()}"
                    if (interval > 1) parts += "INTERVAL=$interval"
                    if (f == "weekly" && byDay.isNotEmpty()) parts += "BYDAY=${sortedDays.joinToString(",")}"
                }
            }
            if (end == End.ON && until.isNotEmpty()) parts += "UNTIL=${until.replace("-", "")}T235959Z"
            if (end == End.AFTER && count > 0) parts += "COUNT=$count"
            return parts.joinToString(";")
        }

    /** The chosen days in the week's order (Monday first, as the web writes them). */
    private val sortedDays: List<String> get() = byDay.sortedBy { ORDER.indexOf(it).let { i -> if (i < 0) 9 else i } }

    /** Shows the day chips (a weekly rule). */
    val showsDays: Boolean get() = kind == Kind.WEEKLY || (kind == Kind.CUSTOM && freq == "weekly")

    fun toggled(day: String): CalRepeatState =
        if (day in byDay) (if (byDay.size > 1) copy(byDay = byDay - day) else this) else copy(byDay = byDay + day)

    /** One line for a row: "Every week", "Every 2 weeks". */
    val summary: String
        get() = if (kind == Kind.CUSTOM) {
            if (interval > 1) t("android.calendar.repeat.every_n", "Every {n} {unit}", mapOf("n" to interval, "unit" to unit(freq, interval)))
            else t("android.calendar.repeat.every_unit", "Every {unit}", mapOf("unit" to unit(freq, 1)))
        } else label(kind)

    companion object {
        val EDITABLE = listOf("daily", "weekly", "monthly", "yearly")
        /** The days of the week, as RRULE writes them, from Sunday. */
        val DAY_CODES = listOf("SU", "MO", "TU", "WE", "TH", "FR", "SA")
        val WEEKDAY_CODES = listOf("MO", "TU", "WE", "TH", "FR")
        private val ORDER = listOf("MO", "TU", "WE", "TH", "FR", "SA", "SU")

        fun code(d: DayOfWeek): String = ORDER[d.value - 1]

        /** The editor's state for a `repeat` (null: never), its days defaulting to [start]'s weekday. */
        fun of(r: CalRepeat?, start: LocalDate): CalRepeatState {
            val weekday = code(start.dayOfWeek)
            val base = CalRepeatState(byDay = listOf(weekday))
            if (r == null) return base
            val freq = if (r.freq in EDITABLE) r.freq else "daily"
            val st = base.copy(
                freq = freq, interval = maxOf(1, r.interval), byDay = r.byDay.ifEmpty { listOf(weekday) },
                end = if (r.until != null) End.ON else if ((r.count ?: 0) > 0) End.AFTER else End.NEVER,
                until = r.until?.take(10) ?: "", count = r.count ?: 10,
            )
            val plainDays = r.byDay.all { it in DAY_CODES }
            val custom = r.freq !in EDITABLE || r.interval > 1 || !plainDays || (r.freq != "weekly" && r.byDay.isNotEmpty()) || r.byMonthDay.isNotEmpty() || r.byMonth.isNotEmpty()
            val kind = when {
                custom -> Kind.CUSTOM
                r.freq == "weekly" && r.byDay.size == 5 && WEEKDAY_CODES.all { it in r.byDay } -> Kind.WEEKDAYS
                r.freq == "weekly" -> Kind.WEEKLY
                r.freq == "monthly" -> Kind.MONTHLY
                r.freq == "yearly" -> Kind.YEARLY
                else -> Kind.DAILY
            }
            return st.copy(kind = kind)
        }

        fun label(k: Kind): String = when (k) {
            Kind.NONE -> t("android.calendar.repeat.none", "Never")
            Kind.DAILY -> t("android.calendar.repeat.daily", "Every day")
            Kind.WEEKDAYS -> t("android.calendar.repeat.weekdays", "Every weekday")
            Kind.WEEKLY -> t("android.calendar.repeat.weekly", "Every week")
            Kind.MONTHLY -> t("android.calendar.repeat.monthly", "Every month")
            Kind.YEARLY -> t("android.calendar.repeat.yearly", "Every year")
            Kind.CUSTOM -> t("android.calendar.repeat.custom", "Custom")
        }

        fun unit(f: String, n: Int): String = when (f) {
            "weekly" -> t("android.calendar.repeat.unit_weeks", "{n, plural, one {week} other {weeks}}", mapOf("n" to n))
            "monthly" -> t("android.calendar.repeat.unit_months", "{n, plural, one {month} other {months}}", mapOf("n" to n))
            "yearly" -> t("android.calendar.repeat.unit_years", "{n, plural, one {year} other {years}}", mapOf("n" to n))
            else -> t("android.calendar.repeat.unit_days", "{n, plural, one {day} other {days}}", mapOf("n" to n))
        }
    }
}

/** The alert choices (seconds before; 0 = at the time), the web's list. */
object CalAlerts {
    val choices = listOf(0, 300, 600, 900, 1800, 3600, 7200, 86400, 172800, 604800)
    /** For an all-day event: at the time, the day before, two days, a week. */
    val allDayChoices = listOf(0, 86400, 172800, 604800)

    fun label(before: Int): String = when {
        before == 0 -> t("android.calendar.alert.at_time", "At time of event")
        before == 604800 -> t("android.calendar.alert.week", "1 week before")
        before % 86400 == 0 -> t("android.calendar.alert.days", "{n, plural, one {# day} other {# days}} before", mapOf("n" to before / 86400))
        before % 3600 == 0 -> t("android.calendar.alert.hours", "{n, plural, one {# hour} other {# hours}} before", mapOf("n" to before / 3600))
        else -> t("android.calendar.alert.minutes", "{n, plural, one {# minute} other {# minutes}} before", mapOf("n" to maxOf(1, before / 60)))
    }
}

/** A change to a repeating event: only this occurrence, or the whole series. */
enum class CalScope(val wire: String) { THIS("this"), ALL("all") }

/** What the editor holds for an event: new, or a copy of one being changed. */
data class CalEventDraft(
    val calendar: String,
    val title: String = "",
    val allDay: Boolean = false,
    /** For an all-day event, midnight of its first day; its last day is [end] (inclusive in the editor). */
    val start: LocalDateTime,
    val end: LocalDateTime,
    val timeZone: String? = null,
    val location: String = "",
    val notes: String = "",
    val url: String = "",
    val repeatState: CalRepeatState = CalRepeatState(),
    /** A rule the editor can't show, kept unless the repeat is changed here. */
    val keptRule: String? = null,
    val originalRepeat: CalRepeatState? = null,
    val alerts: List<Int> = emptyList(),
    val attendees: List<String> = emptyList(),
    val busy: Boolean = true,
    val zone: ZoneId = ZoneId.systemDefault(),
) {
    /** The rule to send. */
    val rrule: String?
        get() = if (originalRepeat != null && originalRepeat == repeatState && keptRule != null) keptRule else repeatState.rrule

    /** [start] and [end] as the server takes them: dates (end the day after the last) or moments. */
    val wire: Pair<String, String>
        get() {
            if (allDay) {
                val s = start.toLocalDate()
                val last = maxOf(s, end.toLocalDate())
                return CalDates.day(s) to CalDates.day(last.plusDays(1))
            }
            val s = start.atZone(zone).toInstant()
            val e = maxOf(end.atZone(zone).toInstant(), s)
            return CalDates.moment(s) to CalDates.moment(e)
        }

    /** The JSON the server takes; `series = false` (this occurrence only) leaves the rule out. */
    fun body(series: Boolean): MutableMap<String, JsonElement> {
        val (s, e) = wire
        val b = linkedMapOf<String, JsonElement>(
            "title" to JsonPrimitive(title), "start" to JsonPrimitive(s), "end" to JsonPrimitive(e), "allDay" to JsonPrimitive(allDay),
            "location" to JsonPrimitive(location), "notes" to JsonPrimitive(notes), "url" to JsonPrimitive(url),
            "alerts" to JsonArray(alerts.map { JsonObject(mapOf("before" to JsonPrimitive(it))) }),
            "attendees" to JsonArray(attendees.map { JsonPrimitive(it) }),
            "busy" to JsonPrimitive(busy),
        )
        b["timeZone"] = if (allDay) JsonNull else JsonPrimitive(timeZone ?: zone.id)
        if (series) b["rrule"] = rrule?.let { JsonPrimitive(it) } ?: JsonNull
        return b
    }

    val valid: Boolean get() = title.isNotBlank() && !end.isBefore(start)

    companion object {
        /** A new event at [start]: an hour long, or the day when [allDay]. */
        fun new(calendar: String, start: LocalDateTime, allDay: Boolean = false, zone: ZoneId = ZoneId.systemDefault()): CalEventDraft {
            val s = if (allDay) start.toLocalDate().atStartOfDay() else start
            return CalEventDraft(calendar = calendar, allDay = allDay, start = s, end = if (allDay) s else s.plusHours(1), timeZone = zone.id, repeatState = CalRepeatState.of(null, s.toLocalDate()), zone = zone)
        }

        /** The editor's copy of an event (an all-day one shows its last day, not the day after). */
        fun of(e: CalEvent, zone: ZoneId = ZoneId.systemDefault()): CalEventDraft {
            val s = LocalDateTime.ofInstant(e.startAt(zone), zone)
            var end = LocalDateTime.ofInstant(e.endAt(zone), zone)
            if (e.isAllDay) end = maxOf(s, end.minusDays(1))
            val state = CalRepeatState.of(e.`repeat` ?: e.rrule?.let { CalRepeat.ofRule(it) }, s.toLocalDate())
            return CalEventDraft(
                calendar = e.calendarId, title = e.title, allDay = e.isAllDay, start = s, end = end,
                timeZone = e.timeZone ?: if (e.isAllDay) null else zone.id, location = e.location, notes = e.notes, url = e.url,
                repeatState = state, keptRule = e.rrule, originalRepeat = state, alerts = e.alerts.map { it.before },
                attendees = e.attendees.map { it.sub }, busy = e.busy, zone = zone,
            )
        }
    }
}

/** Moving a whole series from one of its occurrences (the web's `shiftSeries`). */
object CalShift {
    /** The series' own start and end, shifted as the occurrence was (wire formats in and out). */
    fun series(series: CalEvent, occurrence: CalEvent, newStart: String, newEnd: String, zone: ZoneId): Pair<String, String> {
        if (occurrence.isAllDay) {
            fun days(a: Instant, b: Instant) = java.time.temporal.ChronoUnit.DAYS.between(a.atZone(zone).toLocalDate(), b.atZone(zone).toLocalDate())
            val ds = days(occurrence.startAt(zone), CalDates.instant(newStart, zone) ?: occurrence.startAt(zone))
            val de = days(occurrence.endAt(zone), CalDates.instant(newEnd, zone) ?: occurrence.endAt(zone))
            val s = series.startAt(zone).atZone(zone).toLocalDate().plusDays(ds)
            val e = series.endAt(zone).atZone(zone).toLocalDate().plusDays(de)
            return CalDates.day(s) to CalDates.day(e)
        }
        val ds = (CalDates.instant(newStart, zone) ?: occurrence.startAt(zone)).epochSecond - occurrence.startAt(zone).epochSecond
        val de = (CalDates.instant(newEnd, zone) ?: occurrence.endAt(zone)).epochSecond - occurrence.endAt(zone).epochSecond
        return CalDates.moment(series.startAt(zone).plusSeconds(ds)) to CalDates.moment(series.endAt(zone).plusSeconds(de))
    }
}
