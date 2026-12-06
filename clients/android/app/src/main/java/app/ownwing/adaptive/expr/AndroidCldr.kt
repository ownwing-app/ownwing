package app.ownwing.adaptive.expr

import android.icu.text.CompactDecimalFormat
import android.icu.text.DateTimePatternGenerator
import android.icu.text.DecimalFormat
import android.icu.text.NumberFormat
import android.icu.text.MeasureFormat
import android.icu.number.NumberFormatter
import android.icu.number.Precision
import android.icu.util.Measure
import android.icu.util.MeasureUnit
import android.icu.text.RelativeDateTimeFormatter
import android.icu.text.RelativeDateTimeFormatter.AbsoluteUnit
import android.icu.text.RelativeDateTimeFormatter.Direction
import android.icu.text.RelativeDateTimeFormatter.RelativeUnit
import android.icu.text.SimpleDateFormat
import android.icu.util.Currency
import android.icu.util.TimeZone
import android.icu.util.ULocale
import java.math.BigDecimal

/**
 * The format helpers on Android's own ICU (`android.icu`, API 24+): the same skeletons
 * (`DateTimePatternGenerator`, what `DateFormat.getBestDateTimePattern` uses), half away from zero
 * rounding, the locale's digits. The JVM tests run the same rules on ICU4J (`Icu4jCldr` in the test
 * sources, one package away).
 */
class AndroidCldr : Cldr {
    override fun formatDate(wall: Dates.Fields, skeleton: String, locale: String, hour12: Boolean?): String {
        val loc = ULocale.forLanguageTag(locale)
        val pattern = DateTimePatternGenerator.getInstance(loc).getBestPattern(hourSkeleton(skeleton, hour12))
        val f = SimpleDateFormat(pattern, loc)
        f.timeZone = TimeZone.getTimeZone("UTC")
        return f.format(java.util.Date(Dates.fieldsToUtc(wall)))
    }

    override fun formatNumber(x: Double, o: NumberOptions, locale: String): String? {
        val loc = ULocale.forLanguageTag(locale)
        if (o.style == "compact") {
            val f = CompactDecimalFormat.getInstance(loc, CompactDecimalFormat.CompactStyle.SHORT)
            return f.format(x)
        }
        val nf = when (o.style) {
            "percent" -> NumberFormat.getPercentInstance(loc)
            "currency" -> NumberFormat.getCurrencyInstance(loc).also { it.currency = Currency.getInstance(o.currency) }
            else -> NumberFormat.getNumberInstance(loc)
        }
        val dflt = nf.minimumFractionDigits to nf.maximumFractionDigits
        var min: Int
        var max: Int
        if (o.style == "decimal") {
            min = o.minDecimals ?: 0
            max = o.maxDecimals ?: Math.max(3, min)
        } else {
            min = o.minDecimals ?: dflt.first
            max = o.maxDecimals ?: dflt.second
            if (o.minDecimals != null && o.maxDecimals == null) max = Math.max(dflt.second, min)
            if (o.maxDecimals != null && o.minDecimals == null) min = Math.min(dflt.first, max)
        }
        if (min > max) return null
        nf.minimumFractionDigits = min
        nf.maximumFractionDigits = max
        nf.isGroupingUsed = o.grouping
        if (nf is DecimalFormat) nf.roundingMode = BigDecimal.ROUND_HALF_UP
        if (o.signAlways && nf is DecimalFormat) {
            val scaled = if (o.style == "percent") x * 100 else x
            val rounded = BigDecimal(scaled.toString()).setScale(max, java.math.RoundingMode.HALF_UP)
            if (rounded.signum() > 0) nf.positivePrefix = "+" + nf.positivePrefix
        }
        return nf.format(x)
    }

    override fun formatRelative(seconds: Double, days: Int, locale: String): String {
        val f = RelativeDateTimeFormatter.getInstance(ULocale.forLanguageTag(locale))
        val (n, unit) = relativeParts(seconds, days)
        if (unit == "second") return f.format(Direction.PLAIN, AbsoluteUnit.NOW)
        val abs = when (unit) { "day" -> AbsoluteUnit.DAY; "week" -> AbsoluteUnit.WEEK; "month" -> AbsoluteUnit.MONTH; "year" -> AbsoluteUnit.YEAR; else -> null }
        if (abs != null && Math.abs(n) <= 1) {
            val dir = when (n) { -1 -> Direction.LAST; 0 -> Direction.THIS; else -> Direction.NEXT }
            f.format(dir, abs)?.let { return it }
        }
        val rel = when (unit) {
            "minute" -> RelativeUnit.MINUTES; "hour" -> RelativeUnit.HOURS; "day" -> RelativeUnit.DAYS
            "week" -> RelativeUnit.WEEKS; "month" -> RelativeUnit.MONTHS; else -> RelativeUnit.YEARS
        }
        return f.format(Math.abs(n).toDouble(), if (n < 0) Direction.LAST else Direction.NEXT, rel)
    }

    override fun digits(n: Long, minDigits: Int, locale: String): String {
        val f = NumberFormat.getIntegerInstance(ULocale.forLanguageTag(locale))
        f.isGroupingUsed = false
        f.minimumIntegerDigits = minDigits
        f.maximumFractionDigits = 0
        return f.format(n)
    }

    override fun timeSeparator(locale: String): String {
        val pattern = DateTimePatternGenerator.getInstance(ULocale.forLanguageTag(locale)).getBestPattern("Hmm")
        // the literal between the hour field and the minute field (quotes unwrapped)
        val h = pattern.lastIndexOfAny(charArrayOf('H', 'k', 'h', 'K'))
        val m = pattern.indexOf('m')
        if (h < 0 || m <= h + 1) return ":"
        val between = pattern.substring(h + 1, m).replace("'", "")
        return between.ifEmpty { ":" }
    }

    private fun noGrouping(loc: ULocale): NumberFormat = NumberFormat.getIntegerInstance(loc).also { it.isGroupingUsed = false; it.maximumFractionDigits = 0 }

    override fun unitNarrow(n: Long, unit: String, locale: String): String {
        val loc = ULocale.forLanguageTag(locale)
        val u = when (unit) { "hour" -> MeasureUnit.HOUR; "minute" -> MeasureUnit.MINUTE; else -> MeasureUnit.SECOND }
        // NumberFormatter is what the web's Intl uses for `unitDisplay: "narrow"` (API 30+); before it, MeasureFormat's narrow width
        if (android.os.Build.VERSION.SDK_INT >= 30) {
            return NumberFormatter.with().unit(u).unitWidth(NumberFormatter.UnitWidth.NARROW).precision(Precision.integer())
                .grouping(NumberFormatter.GroupingStrategy.OFF).locale(loc).format(n).toString()
        }
        return MeasureFormat.getInstance(loc, MeasureFormat.FormatWidth.NARROW, noGrouping(loc)).format(Measure(n, u))
    }

    override fun spokenDuration(hours: Long, minutes: Long, seconds: Long, locale: String): String {
        val loc = ULocale.forLanguageTag(locale)
        val parts = ArrayList<Measure>()
        if (hours > 0) parts += Measure(hours, MeasureUnit.HOUR)
        if (minutes > 0) parts += Measure(minutes, MeasureUnit.MINUTE)
        if (seconds > 0 || parts.isEmpty()) parts += Measure(seconds, MeasureUnit.SECOND)
        return MeasureFormat.getInstance(loc, MeasureFormat.FormatWidth.WIDE, noGrouping(loc)).formatMeasures(*parts.toTypedArray())
    }
}
