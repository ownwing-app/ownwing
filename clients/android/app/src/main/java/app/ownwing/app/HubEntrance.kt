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
 * Home's choreography, the same on the web and the iPhone: when each part starts (ms), how long it takes and how far it
 * rises: the words, then the apps' logos land one after the other. Pure: given the time, the frame.
 */
object HubEntrance {
    /** Any time past the end: everything in place. */
    const val DONE = 10_000f

    /** The strong ease-out, cubic-bezier(0.23, 1, 0.32, 1). */
    private val strong = CubicBezierEasing(0.23f, 1f, 0.32f, 1f)

    private fun progress(t: Float, start: Float, duration: Float): Float = ((t - start) / duration).coerceIn(0f, 1f)

    /** Reduced motion: the whole page fades in over 200 ms, nothing moves. */
    private fun fade(t: Float) = Arrive(progress(t, 0f, 200f))

    private fun rise(t: Float, start: Float, duration: Float, distance: Float, reduced: Boolean): Arrive {
        if (reduced) return fade(t)
        val p = strong.transform(progress(t, start, duration))
        return Arrive(p, distance * (1f - p))
    }

    /** The top row: opacity over 300 ms from the start. */
    fun topRow(t: Float, reduced: Boolean): Arrive = if (reduced) fade(t) else Arrive(progress(t, 0f, 300f))

    /** The date, then the greeting (80 ms), then the field (160): 20 dp, 560 ms. */
    fun date(t: Float, reduced: Boolean) = rise(t, 0f, 560f, 20f, reduced)
    fun greeting(t: Float, reduced: Boolean) = rise(t, 80f, 560f, 20f, reduced)
    fun search(t: Float, reduced: Boolean) = rise(t, 160f, 560f, 20f, reduced)

    /** Owen lands on his perch. */
    fun owen(t: Float, reduced: Boolean) = land(300f, -28f, t, reduced)

    /** The [i]th logo lands in its place: from 240 ms, 40 ms after each other. */
    fun appAt(i: Int): Float = 240f + 40f * i
    fun app(i: Int, t: Float, reduced: Boolean) = land(appAt(i), -28f, t, reduced)

    const val TODAY_AT = 500f
    fun today(t: Float, reduced: Boolean) = rise(t, TODAY_AT, 520f, 20f, reduced)
    fun end(apps: Int): Float = maxOf(appAt(apps) + 1400f, TODAY_AT + 520f)

    private fun land(at: Float, from: Float, t: Float, reduced: Boolean): Arrive {
        if (reduced) return fade(t)
        if (t <= at) return Arrive(0f, from)
        return Arrive(progress(t, at, 120f), from * (1f - spring((t - at) / 1000f)))
    }

    /** A search result row, [r]th in reading order: 30 ms apart, 10 dp, 300 ms. */
    fun resultRow(r: Int, t: Float, reduced: Boolean) = rise(t, 30f * r, 300f, 10f, reduced)
    fun resultsEnd(rows: Int): Float = 30f * rows + 300f

    /** A damped spring from 0 to 1 after [seconds]: response 0.5 s (ω = 2π / 0.5), bounce 0.42 (damping ratio 0.58). */
    fun spring(seconds: Float): Float {
        val zeta = 0.58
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
