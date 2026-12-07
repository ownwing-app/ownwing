package app.ownwing.app

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameMillis
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * Home's entrance as it plays: [elapsed] the ms since Home appeared (read while drawing, so only the layers move,
 * nothing recomposes), [reduced] the system's reduced motion (no movement or scale, a 200 ms fade together).
 * [HubEntrance.DONE] is the finished picture.
 */
class HubArrival(val elapsed: () -> Float, val reduced: Boolean = false)

/** One element at one moment: its opacity, how far below its place it still is (dp), its scale. */
data class Arrive(val alpha: Float, val rise: Float = 0f, val scale: Float = 1f)

/**
 * The choreography of `.claude/skills/ownwing-design/references/home.md` § Arriving, the same on the web and the
 * iPhone: when each part starts (ms), how long it takes and how far it rises. Pure: given the time, the frame.
 */
object HubEntrance {
    /** Any time past the end: everything in place. */
    const val DONE = 10_000f

    /** The strong ease-out, cubic-bezier(0.23, 1, 0.32, 1). */
    private val strong = CubicBezierEasing(0.23f, 1f, 0.32f, 1f)
    /** CSS `ease-out`, for the glow. */
    private val easeOut = CubicBezierEasing(0f, 0f, 0.58f, 1f)

    private fun progress(t: Float, start: Float, duration: Float): Float = ((t - start) / duration).coerceIn(0f, 1f)

    /** Reduced motion: the whole page fades in over 200 ms, nothing moves. */
    private fun fade(t: Float) = Arrive(progress(t, 0f, 200f))

    private fun rise(t: Float, start: Float, duration: Float, distance: Float, reduced: Boolean): Arrive {
        if (reduced) return fade(t)
        val p = strong.transform(progress(t, start, duration))
        return Arrive(p, distance * (1f - p))
    }

    /** The accent glow: 0 → 1 and 1.15 → 1 over 900 ms; with reduced motion there at once. */
    fun glow(t: Float, reduced: Boolean): Arrive {
        if (reduced) return Arrive(1f)
        val p = easeOut.transform(progress(t, 0f, 900f))
        return Arrive(p, 0f, 1.15f - 0.15f * p)
    }

    /** The top row (date, avatar): opacity over 300 ms from the start. */
    fun topRow(t: Float, reduced: Boolean): Arrive = if (reduced) fade(t) else Arrive(progress(t, 0f, 300f))

    /** The greeting's [line] (0: the hour's greeting, 1: the name): at 120 and 220 ms, 20 dp, 560 ms. */
    fun greetingLine(line: Int, t: Float, reduced: Boolean) = rise(t, 120f + 100f * line, 560f, 20f, reduced)
    fun search(t: Float, reduced: Boolean) = rise(t, 420f, 420f, 12f, reduced)

    /** A section title (Today, Workspace, More apps), at [at]: opacity over 300 ms. */
    fun title(at: Float, t: Float, reduced: Boolean): Arrive = if (reduced) fade(t) else Arrive(progress(t, at, 300f))

    const val TODAY_AT = 540f
    /** Today's [i]th card (Next, Calendar, Reminders): 70 ms after the title and each other; 18 dp, scale 0.96 → 1, 520 ms. */
    fun todayCardAt(i: Int): Float = TODAY_AT + 70f * (i + 1)
    fun todayCard(i: Int, t: Float, reduced: Boolean): Arrive {
        if (reduced) return fade(t)
        val p = strong.transform(progress(t, todayCardAt(i), 520f))
        return Arrive(p, 18f * (1f - p), 0.96f + 0.04f * p)
    }

    /** A count on a Today card counting up from 0 with its card, 700 ms ease-out; with reduced motion the number at once. */
    fun count(n: Int, at: Float, t: Float, reduced: Boolean): Int =
        if (reduced) n else Math.round(n * strong.transform(progress(t, at, 700f)))

    /** Where the apps start: Workspace's title at 760 ms, then its cards 40 ms apart, then More apps'. */
    const val APPS_AT = 760f

    /** An app card, at [at]: opacity over 300 ms, scale 0.9 → 1 on a spring (response 0.5 s, damping 0.75) that overshoots a little. */
    fun card(at: Float, t: Float, reduced: Boolean): Arrive {
        if (reduced) return fade(t)
        if (t <= at) return Arrive(0f, 0f, 0.9f)
        return Arrive(progress(t, at, 300f), 0f, 0.9f + 0.1f * spring((t - at) / 1000f))
    }

    /** A search result row, [r]th in reading order: 30 ms apart, 10 dp, 300 ms. */
    fun resultRow(r: Int, t: Float, reduced: Boolean) = rise(t, 30f * r, 300f, 10f, reduced)
    fun resultsEnd(rows: Int): Float = 30f * rows + 300f

    /** A damped spring from 0 to 1 after [seconds]: response 0.5 s (ω = 2π / 0.5, stiffness ≈ 160), damping ratio 0.75. */
    fun spring(seconds: Float): Float {
        val zeta = 0.75
        val omega = 2 * Math.PI / 0.5
        val wd = omega * sqrt(1 - zeta * zeta)
        val s = seconds.toDouble()
        return (1 - exp(-zeta * omega * s) * (cos(wd * s) + zeta / sqrt(1 - zeta * zeta) * sin(wd * s))).toFloat()
    }
}

/** A clock in ms from when [key] last changed, ticking with the frames up to [until] then [HubEntrance.DONE]; still at DONE unless [run]. */
@Composable
internal fun rememberHubClock(key: Any?, run: Boolean, until: Float): State<Float> {
    val t = remember(key) { mutableFloatStateOf(if (run) 0f else HubEntrance.DONE) }
    LaunchedEffect(key) {
        if (!run) return@LaunchedEffect
        val start = withFrameMillis { it }
        while (t.floatValue < until) withFrameMillis { now -> t.floatValue = (now - start).toFloat() }
        t.floatValue = HubEntrance.DONE
    }
    return t
}
