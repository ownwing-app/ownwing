package app.ownwing.calendar

import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId

/** Dragging in the day and week timeline: snapping to 15 minutes, moving, resizing, creating (the web's `views.tsx` drag). */
object CalDrag {
    const val STEP = 15
    const val MIN_LENGTH = 15

    /** [minutes] rounded to the nearest [STEP]. */
    fun snap(minutes: Double): Int = (Math.round(minutes / STEP) * STEP).toInt()

    /** The minute of the day at [y] pixels down a day column [hourPx] tall per hour, clamped to the day. */
    fun minuteAt(y: Float, hourPx: Float): Int = snap(y / hourPx * 60.0).coerceIn(0, 24 * 60)

    /** A move by [dMinutes] and [dDays]: the same length. */
    fun moved(start: LocalDateTime, end: LocalDateTime, dMinutes: Int, dDays: Int): Pair<LocalDateTime, LocalDateTime> =
        start.plusMinutes(dMinutes.toLong()).plusDays(dDays.toLong()) to end.plusMinutes(dMinutes.toLong()).plusDays(dDays.toLong())

    /** The end dragged by [dMinutes], never closer than [MIN_LENGTH] to the start. */
    fun resized(start: LocalDateTime, end: LocalDateTime, dMinutes: Int): LocalDateTime =
        maxOf(end.plusMinutes(dMinutes.toLong()), start.plusMinutes(MIN_LENGTH.toLong()))

    /** An event drawn from [a] to [b] (minutes of [day], either order): at least [MIN_LENGTH], ends by midnight. */
    fun created(day: LocalDate, a: Int, b: Int): Pair<LocalDateTime, LocalDateTime> {
        val from = minOf(a, b).coerceIn(0, 24 * 60 - MIN_LENGTH)
        val to = maxOf(maxOf(a, b), from + MIN_LENGTH).coerceAtMost(24 * 60)
        return day.atStartOfDay().plusMinutes(from.toLong()) to day.atStartOfDay().plusMinutes(to.toLong())
    }

    /** How many whole day columns a horizontal drag of [dx] pixels crosses. */
    fun daysFor(dx: Float, columnPx: Float): Int = if (columnPx <= 0f) 0 else Math.round(dx / columnPx)
}

/** The year view: twelve months, each a grid, and the days that hold events. */
object CalYear {
    fun months(year: Int): List<LocalDate> = (1..12).map { LocalDate.of(year, it, 1) }

    /** The last day an event touches (an event ending at midnight doesn't touch that day). */
    fun lastDay(e: CalEvent, zone: ZoneId): LocalDate {
        val s = e.startAt(zone)
        val en = e.endAt(zone)
        return CalDates.day(if (en > s) en.minusSeconds(1) else s, zone)
    }

    /** The days of [year] that hold at least one event of [events]. */
    fun busyDays(events: List<CalEvent>, year: Int, zone: ZoneId): Set<LocalDate> {
        val out = HashSet<LocalDate>()
        val jan = LocalDate.of(year, 1, 1)
        val end = LocalDate.of(year + 1, 1, 1)
        for (e in events) {
            var d = maxOf(CalDates.day(e.startAt(zone), zone), jan)
            val last = minOf(lastDay(e, zone), end.minusDays(1))
            while (!d.isAfter(last)) { out += d; d = d.plusDays(1) }
        }
        return out
    }
}

/** Free/busy of the people an event invites, over its day (`GET /api/freebusy`). */
object CalBusy {
    /** A busy stretch as fractions (0..1) of the day starting at [dayStart]; stretches off the day are dropped. */
    data class Bar(val from: Double, val to: Double)

    fun bars(busy: List<CalSpan>, dayStart: Instant, dayEnd: Instant, zone: ZoneId): List<Bar> {
        val len = (dayEnd.epochSecond - dayStart.epochSecond).toDouble()
        if (len <= 0) return emptyList()
        return busy.mapNotNull { s ->
            val a = CalDates.instant(s.start, zone) ?: return@mapNotNull null
            val b = CalDates.instant(s.end, zone) ?: return@mapNotNull null
            val f = ((maxOf(a, dayStart).epochSecond - dayStart.epochSecond) / len).coerceIn(0.0, 1.0)
            val t = ((minOf(b, dayEnd).epochSecond - dayStart.epochSecond) / len).coerceIn(0.0, 1.0)
            if (t > f) Bar(f, t) else null
        }
    }

    /** True when any stretch overlaps [start, end). */
    fun busyThen(busy: List<CalSpan>, start: Instant, end: Instant, zone: ZoneId): Boolean = busy.any { s ->
        val a = CalDates.instant(s.start, zone) ?: return@any false
        val b = CalDates.instant(s.end, zone) ?: return@any false
        a < end && b > start
    }
}

/** What Calendar's search field shows: events by title, the server ranks. */
object CalFind {
    /** The day a search hit is on (`date` is ms since 1970, the shared search shape; a day or a moment before), for opening the day view there. */
    fun day(item: CalSearchItem, zone: ZoneId): LocalDate? = item.date?.let { d ->
        if (d.isNotEmpty() && d.all { it.isDigit() }) CalDates.day(java.time.Instant.ofEpochMilli(d.toLong()), zone)
        else if (CalDates.isDay(d)) runCatching { LocalDate.parse(d) }.getOrNull() else CalDates.instant(d, zone)?.let { CalDates.day(it, zone) }
    }
}
