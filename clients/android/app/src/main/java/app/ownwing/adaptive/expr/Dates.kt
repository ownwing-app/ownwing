package app.ownwing.adaptive.expr

import java.time.LocalDateTime
import java.time.ZoneId

/**
 * Dates for the expression language (packages/contracts/ui/README.md § 8.4 Dates), a port of the reference
 * `packages/sdk/typescript/src/ui/dates.ts`. Values are ISO 8601 strings in three forms: a date, a local
 * date-time (a wall clock in the person's zone) and an instant. A wall clock a DST change skips
 * moves later by the gap, one it repeats takes the earlier instant: java.time's
 * `ZonedDateTime.ofLocal`, which is used directly.
 */
object Dates {
    data class Fields(val y: Int, val mo: Int, val d: Int, val h: Int = 0, val mi: Int = 0, val s: Int = 0, val ms: Int = 0)

    sealed interface Parsed {
        data class Date(val f: Fields) : Parsed
        data class Local(val f: Fields) : Parsed
        data class Instant(val ms: Long) : Parsed
    }

    const val MIN_YEAR = 1
    const val MAX_YEAR = 9999

    private val DATE = Regex("^(\\d{4})-(\\d{2})-(\\d{2})$")
    private val DATETIME = Regex("^(\\d{4})-(\\d{2})-(\\d{2})T(\\d{2}):(\\d{2})(?::(\\d{2})(?:\\.(\\d{1,9}))?)?(Z|[+-]\\d{2}:\\d{2})?$")

    fun isLeap(y: Int) = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0

    fun monthLength(y: Int, mo: Int): Int = intArrayOf(31, if (isLeap(y)) 29 else 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31)[mo - 1]

    /** Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's days_from_civil). */
    fun daysFromCivil(y0: Int, m: Int, d: Int): Long {
        val y = (y0 - if (m <= 2) 1 else 0).toLong()
        val era = Math.floorDiv(y, 400L)
        val yoe = y - era * 400
        val doy = (153 * (m + (if (m > 2) -3 else 9)) + 2) / 5 + d - 1
        val doe = yoe * 365 + yoe / 4 - yoe / 100 + doy
        return era * 146097 + doe - 719468
    }

    data class Civil(val y: Int, val mo: Int, val d: Int)

    fun civilFromDays(z0: Long): Civil {
        val z = z0 + 719468
        val era = Math.floorDiv(z, 146097L)
        val doe = z - era * 146097
        val yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365
        val doy = doe - (365 * yoe + yoe / 4 - yoe / 100)
        val mp = (5 * doy + 2) / 153
        val d = doy - (153 * mp + 2) / 5 + 1
        val mo = mp + if (mp < 10) 3 else -9
        return Civil((yoe + era * 400 + if (mo <= 2) 1 else 0).toInt(), mo.toInt(), d.toInt())
    }

    /** The fields as if they were UTC, in milliseconds since the epoch. */
    fun fieldsToUtc(f: Fields): Long = daysFromCivil(f.y, f.mo, f.d) * 86400000L + f.h * 3600000L + f.mi * 60000L + f.s * 1000L + f.ms

    fun utcToFields(ms: Long): Fields {
        val days = Math.floorDiv(ms, 86400000L)
        var rest = ms - days * 86400000L
        val c = civilFromDays(days)
        val h = (rest / 3600000L).toInt()
        rest -= h * 3600000L
        val mi = (rest / 60000L).toInt()
        rest -= mi * 60000L
        val s = (rest / 1000L).toInt()
        return Fields(c.y, c.mo, c.d, h, mi, s, (rest - s * 1000L).toInt())
    }

    /** One of the three forms, or null. */
    fun parse(v: Any?): Parsed? {
        if (v !is String) return null
        DATE.matchEntire(v)?.let { m ->
            val f = Fields(m.groupValues[1].toInt(), m.groupValues[2].toInt(), m.groupValues[3].toInt())
            return if (valid(f)) Parsed.Date(f) else null
        }
        val m = DATETIME.matchEntire(v) ?: return null
        val g = m.groupValues
        val frac = if (g[7].isNotEmpty()) Math.floor(("0." + g[7]).take(5).toDouble() * 1000 + 1e-9).toInt() else 0
        val f = Fields(g[1].toInt(), g[2].toInt(), g[3].toInt(), g[4].toInt(), g[5].toInt(), if (g[6].isNotEmpty()) g[6].toInt() else 0, frac)
        if (!valid(f)) return null
        val zone = g[8]
        if (zone.isEmpty()) return Parsed.Local(f)
        var ms = fieldsToUtc(f)
        if (zone != "Z") {
            val sign = if (zone[0] == '-') -1 else 1
            val oh = zone.substring(1, 3).toInt()
            val om = zone.substring(4, 6).toInt()
            if (oh > 23 || om > 59) return null
            ms -= sign * (oh * 3600000L + om * 60000L)
        }
        return Parsed.Instant(ms)
    }

    private fun valid(f: Fields) =
        f.y in MIN_YEAR..MAX_YEAR && f.mo in 1..12 && f.d in 1..monthLength(f.y, f.mo) && f.h <= 23 && f.mi <= 59 && f.s <= 59

    private fun pad(n: Int, w: Int = 2) = n.toString().padStart(w, '0')

    fun formatLocalDate(y: Int, mo: Int, d: Int) = "${pad(y, 4)}-${pad(mo)}-${pad(d)}"
    fun formatLocalDate(f: Fields) = formatLocalDate(f.y, f.mo, f.d)
    fun formatLocal(f: Fields) = "${formatLocalDate(f)}T${pad(f.h)}:${pad(f.mi)}:${pad(f.s)}${if (f.ms != 0) "." + pad(f.ms, 3) else ""}"

    fun formatInstant(ms: Long): String? {
        val f = utcToFields(ms)
        if (f.y < MIN_YEAR || f.y > MAX_YEAR) return null
        return formatLocal(f) + "Z"
    }

    // --- time zones ---

    private val zoneIds: Set<String> by lazy { ZoneId.getAvailableZoneIds() }

    /** Whether the platform knows this IANA zone. */
    fun validZone(tz: String): Boolean = tz in zoneIds

    /** The zone's offset from UTC at this instant, in milliseconds. */
    fun offsetAt(ms: Long, tz: String): Long =
        ZoneId.of(tz).rules.getOffset(java.time.Instant.ofEpochMilli(ms)).totalSeconds * 1000L

    /** The wall clock of an instant in a zone. */
    fun toZone(ms: Long, tz: String): Fields = utcToFields(ms + offsetAt(ms, tz))

    /** The instant of a wall clock in a zone: a skipped time moves later by the gap, a repeated one takes the earlier instant. */
    fun fromZone(f: Fields, tz: String): Long {
        val ldt = LocalDateTime.of(f.y, f.mo, f.d, f.h, f.mi, f.s, f.ms * 1_000_000)
        return ldt.atZone(ZoneId.of(tz)).toInstant().toEpochMilli()
    }
}
