package app.ownwing.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import kotlin.math.floor
import kotlin.math.pow

/**
 * Everything a room needs, worked out from its app's one bright colour: the flat [paint] of the frame and what stands
 * [on] it, the same colour as [text], its [soft] ground, and the bright [piece] itself (the floating button, a piece
 * already in place). A port of `app()` in docs/brand/system/tokens.mjs; `RoomColorsTest` holds the two together.
 */
data class RoomColors(val piece: Color, val paint: DayNight, val on: DayNight, val text: DayNight, val soft: DayNight) {
    companion object {
        private val ink = Brand.ink.day
        private val white = Brand.onInk.day
        private val night = Brand.ground.night
        private val cache = HashMap<Color, RoomColors>()

        /** OwnWing's own pages: its paint, its blue as text; the pale blue of the wing where an app has its bright colour. */
        val OwnWing = RoomColors(Color(0xFFA9C4FF), Brand.paint, Brand.onPaint, Brand.blueText, Brand.blueSoft)

        fun of(c: Color): RoomColors = synchronized(cache) { cache.getOrPut(c) { work(c) } }

        private fun work(given: Color): RoomColors {
            // a colour too dark to carry ink is lightened first, so any extension's one colour works
            val c = until(given, white, listOf(ink), 4.5)
            val soft = DayNight(mix(c, white, 0.82), mix(c, Brand.surface.night, 0.76))
            fun grounds(dark: Boolean) = listOf(Brand.surface.of(dark), Brand.ground.of(dark), Brand.well.of(dark), soft.of(dark))
            return RoomColors(
                piece = c,
                paint = DayNight(c, until(mix(c, night, 0.3), night, listOf(white), 5.2)),
                on = DayNight(ink, white),
                text = DayNight(until(mix(c, ink, 0.1), ink, grounds(false), 4.6), until(mix(c, white, 0.1), white, grounds(true), 4.6)),
                soft = soft,
            )
        }

        /** The first step from [from] towards [to] that reads at [min] on every one of [grounds]. */
        private fun until(from: Color, to: Color, grounds: List<Color>, min: Double): Color {
            var t = 0.0
            while (t <= 1) {
                val c = mix(from, to, t)
                if (grounds.all { contrast(c, it) >= min }) return c
                t += 0.02
            }
            return to
        }

        private fun channels(c: Color): IntArray { val v = c.toArgb(); return intArrayOf((v shr 16) and 0xFF, (v shr 8) and 0xFF, v and 0xFF) }

        internal fun mix(a: Color, b: Color, t: Double): Color {
            val x = channels(a)
            val y = channels(b)
            val m = IntArray(3) { floor(x[it] + (y[it] - x[it]) * t + 0.5).toInt() }
            return Color(m[0], m[1], m[2])
        }

        private fun luminance(c: Color): Double {
            val (r, g, b) = channels(c).map { v -> (v / 255.0).let { if (it <= 0.04045) it / 12.92 else ((it + 0.055) / 1.055).pow(2.4) } }
            return 0.2126 * r + 0.7152 * g + 0.0722 * b
        }

        internal fun contrast(a: Color, b: Color): Double {
            val x = luminance(a)
            val y = luminance(b)
            return (maxOf(x, y) + 0.05) / (minOf(x, y) + 0.05)
        }
    }
}
