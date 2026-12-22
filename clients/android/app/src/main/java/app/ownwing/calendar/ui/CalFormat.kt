package app.ownwing.calendar.ui

import androidx.compose.ui.graphics.Color
import app.ownwing.calendar.CalCalendar
import app.ownwing.calendar.CalEvent
import app.ownwing.calendar.CalDates
import app.ownwing.core.appLocale
import app.ownwing.core.t
import app.ownwing.ui.parseHex
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale

/** Dates and times as the phone's language writes them. */
object CalFormat {
    private val locale: Locale get() = appLocale
    private fun skeleton(skeleton: String): DateTimeFormatter =
        DateTimeFormatter.ofPattern(android.text.format.DateFormat.getBestDateTimePattern(locale, skeleton), locale)

    fun time(i: Instant, zone: ZoneId): String = DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT).withLocale(locale).format(i.atZone(zone))
    fun monthYear(d: LocalDate): String = skeleton("MMMMyyyy").format(d)
    fun monthName(d: LocalDate): String = skeleton("MMMM").format(d)
    fun dayLong(d: LocalDate): String = skeleton("EEEEMMMMd").format(d)
    fun dayShort(d: LocalDate): String = skeleton("EEEMMMd").format(d)
    fun dayYear(d: LocalDate): String = skeleton("EEEMMMdyyyy").format(d)
    fun weekday(d: LocalDate): String = skeleton("EEE").format(d)
    fun dayNumber(d: LocalDate): String = d.dayOfMonth.toString()
    fun hour(h: Int): String = DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT).withLocale(locale).format(java.time.LocalTime.of(h % 24, 0))
    fun range(a: LocalDate, b: LocalDate): String = if (a.month == b.month && a.year == b.year) skeleton("MMMd").format(a) + " – " + b.dayOfMonth else skeleton("MMMd").format(a) + " – " + skeleton("MMMd").format(b)

    /** "10:00 – 11:00", "All day", "Dec 26 – Dec 28" for an event as it is on [day]. */
    fun whenText(e: CalEvent, zone: ZoneId): String {
        val s = e.startAt(zone)
        val en = e.endAt(zone)
        if (e.isAllDay) {
            val first = CalDates.day(s, zone)
            val last = maxOf(first, CalDates.day(en, zone).minusDays(1))
            return if (first == last) t("android.calendar.all_day", "All day") else range(first, last)
        }
        val sd = CalDates.day(s, zone)
        val ed = CalDates.day(en, zone)
        return if (sd == ed) "${time(s, zone)} – ${time(en, zone)}" else "${dayShort(sd)} ${time(s, zone)} – ${dayShort(ed)} ${time(en, zone)}"
    }

    fun color(e: CalEvent, calendars: List<CalCalendar>): Color = parseHex(calendars.firstOrNull { it.id == e.calendarId }?.color)
}
