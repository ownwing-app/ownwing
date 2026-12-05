package app.ownwing.adaptive.expr

/** `formatNumber`'s options, already checked (packages/contracts/ui/README.md § 8.4). */
data class NumberOptions(
    val style: String = "decimal",
    val minDecimals: Int? = null,
    val maxDecimals: Int? = null,
    val grouping: Boolean = true,
    val currency: String? = null,
    val signAlways: Boolean = false,
)

/**
 * The platform's CLDR data behind the three `format*` helpers. Android's implementation is
 * `AndroidCldr` (`android.icu`, in the app); the JVM tests use ICU4J (`com.ibm.icu`), the same API
 * under another package. The words may differ slightly between CLDR versions: the vectors that test
 * them are `loose`.
 */
interface Cldr {
    /** A wall clock in a style's ICU skeleton (`yMMMd`, `jmm`, …), in [locale] (BCP 47); [hour12] overrides the locale's 12/24-hour habit. */
    fun formatDate(wall: Dates.Fields, skeleton: String, locale: String, hour12: Boolean?): String

    /** [x] with the options; a failure to apply them (decimals that don't fit the style) is a null. */
    fun formatNumber(x: Double, o: NumberOptions, locale: String): String?

    /** "in 3 days", "yesterday", "now": [seconds] from now and the calendar [days] between today and the date. */
    fun formatRelative(seconds: Double, days: Int, locale: String): String

    /** [n] in the locale's digits, no grouping, at least [minDigits] integer digits (`formatDuration`'s clock parts). */
    fun digits(n: Long, minDigits: Int, locale: String): String

    /** The text between the hour and the minute of the locale's 24-hour time (":" when there is none). */
    fun timeSeparator(locale: String): String

    /** [n] of a `second`, `minute` or `hour` in the narrow unit width ("5s", "1 min"), no grouping. */
    fun unitNarrow(n: Long, unit: String, locale: String): String

    /** "1 hour, 5 minutes, 9 seconds" in the WIDE width, leaving out what is 0 (all 0: "0 seconds"). */
    fun spokenDuration(hours: Long, minutes: Long, seconds: Long, locale: String): String
}

object CldrHolder {
    /** Set by the app at start (`AndroidCldr`) and by the tests. */
    @Volatile var cldr: Cldr? = null
}

/** Each date style: its ICU skeleton (README § 8.4). */
val DATE_STYLES: Map<String, String> = mapOf(
    "date" to "yMMMd", "dateLong" to "yMMMMEEEEd", "dateShort" to "yMd", "dayMonth" to "MMMd", "weekdayDay" to "EEEd",
    "monthYear" to "yMMMM", "month" to "LLLL", "monthShort" to "LLL", "weekday" to "EEEE", "weekdayShort" to "EEE",
    "weekdayNarrow" to "EEEEE", "time" to "jmm", "hour" to "j", "datetime" to "yMMMdjmm",
)

/** The skeleton with `j` replaced when the device chose 12 or 24 hours. */
fun hourSkeleton(skeleton: String, hour12: Boolean?): String = when (hour12) {
    true -> skeleton.replace('j', 'h')
    false -> skeleton.replace('j', 'H')
    null -> skeleton
}

/** The unit rules of `formatRelative` (README § 8.4): a quantity and its unit, then the engine words it. */
fun relativeParts(seconds: Double, days: Int): Pair<Int, String> {
    val a = Math.abs(seconds)
    fun round(v: Double) = (Math.signum(v) * Math.floor(Math.abs(v) + 0.5)).toInt()
    if (a < 45) return 0 to "second"
    if (a < 45 * 60) return round(seconds / 60) to "minute"
    if (a < 22 * 3600) return round(seconds / 3600) to "hour"
    val d = Math.abs(days)
    if (d < 7) return days to "day"
    if (d < 31) return (days / 7) to "week"
    if (d < 365) return (days / 30) to "month"
    return (days / 365) to "year"
}
