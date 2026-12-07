package app.ownwing.adaptive

import app.ownwing.adaptive.expr.Cldr

/** `formatDuration` (packages/contracts/ui/README.md § 8.4, Durations) and the `timer` block's arithmetic (§ 4.7); pure, held to `durations` and `timers` in vectors.json. */
object Durations {
    val FORMATS = listOf("auto", "hms", "hm", "ms", "compact")
    const val MAX_MS = 8.64e15

    /** A duration in milliseconds as text; null for an unknown format or a duration beyond [MAX_MS]. Negative is 0, the rest rounds down. */
    fun format(ms: Double, format: String, locale: String, cldr: Cldr): String? {
        if (format !in FORMATS || ms > MAX_MS) return null
        val total = if (ms > 0) ms else 0.0
        val secs = Math.floor(total / 1000).toLong()
        val sep by lazy { cldr.timeSeparator(locale) }
        fun digits(n: Long, min: Int) = cldr.digits(n, min, locale)
        if (format == "compact") {
            val h = secs / 3600; val m = (secs / 60) % 60; val s = secs % 60
            fun unit(n: Long, u: String) = cldr.unitNarrow(n, u, locale)
            return when {
                secs < 60 -> unit(s, "second")
                secs < 3600 -> if (m > 0 && s > 0) "${unit(m, "minute")} ${unit(s, "second")}" else unit(m, "minute")
                else -> if (m > 0) "${unit(h, "hour")} ${unit(m, "minute")}" else unit(h, "hour")
            }
        }
        if (format == "hm") {
            val mins = Math.floor(total / 60000).toLong()
            return digits(mins / 60, 1) + sep + digits(mins % 60, 2)
        }
        if (format == "ms" || (format == "auto" && secs < 3600)) return digits(secs / 60, 1) + sep + digits(secs % 60, 2)
        return digits(secs / 3600, 1) + sep + digits((secs / 60) % 60, 2) + sep + digits(secs % 60, 2)
    }
}

/** A timer's inputs after its expressions are evaluated. */
data class TimerSpec(
    /** true: the block has `until` (a countdown) */
    val countdown: Boolean,
    /** the value of `since` or `until` in epoch ms; null when it gave nothing */
    val at: Long?,
    val running: Boolean,
    /** count up: ms already counted; countdown: ms left while not running */
    val base: Double,
)

object TimerMath {
    private fun unitOf(format: String, v: Double) = if (format == "hm" || (format == "compact" && v >= 3_600_000)) 60_000.0 else 1000.0

    /** The exact value in milliseconds (never negative), before rounding for display. */
    fun millis(t: TimerSpec, now: Long): Double {
        val base = if (t.base.isFinite()) Math.max(0.0, t.base) else 0.0
        val at = t.at
        if (!t.running || at == null) return base
        return if (t.countdown) Math.max(0.0, (at - now).toDouble()) else base + Math.max(0L, now - at)
    }

    /** A count up rounds down to the format's unit, a countdown up (so it reads 0 only once it has finished). */
    fun shown(t: TimerSpec, now: Long, format: String): Double {
        val v = millis(t, now)
        val unit = unitOf(format, v)
        return if (t.countdown) Math.ceil(v / unit) * unit else Math.floor(v / unit) * unit
    }

    fun text(t: TimerSpec, now: Long, format: String, locale: String, cldr: Cldr): String? = Durations.format(shown(t, now, format), format, locale, cldr)

    fun nextSecond(now: Long): Long = (Math.floorDiv(now, 1000L) + 1) * 1000

    /**
     * Revision 4: the share of a timer's `ring` that is drawn at [now], 0 to 1 (README § 4.7; the SDK's `ringFraction`,
     * held to `timers.ring` in vectors.json). The value the digits show (to the second, format `auto`) over [total], clamped;
     * a countdown's value is what is left and a count up's what has passed, so the other reading ([show]) is `1 -` it. A
     * [total] that isn't positive gives 0: the track alone.
     */
    fun ringFraction(t: TimerSpec, now: Long, total: Double?, show: String?): Double {
        if (total == null || !total.isFinite() || total <= 0) return 0.0
        val f = (shown(t, now, "auto") / total).coerceIn(0.0, 1.0)
        val remaining = (show ?: "remaining") == "remaining"
        return if (t.countdown == remaining) f else 1 - f
    }

    /** The first whole wall-clock second after [now] at which the text differs, or null when it never will. */
    fun nextChange(t: TimerSpec, now: Long, format: String): Long? {
        val at = t.at
        if (!t.running || at == null) return null
        val v = millis(t, now)
        val unit = unitOf(format, v)
        val wait: Double
        if (t.countdown) {
            if (v <= 0) return null
            wait = v - (Math.ceil(v / unit) * unit - unit)
        } else {
            val ahead = Math.max(0L, at - now).toDouble()
            wait = ahead + unit - (v % unit)
        }
        return Math.max(nextSecond(now), (Math.ceil((now + wait) / 1000) * 1000).toLong())
    }
}
