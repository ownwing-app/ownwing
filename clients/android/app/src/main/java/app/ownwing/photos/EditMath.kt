package app.ownwing.photos

import kotlinx.serialization.Serializable
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.ln
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt

/** `GET/POST /api/asset/{id}/edit`: what the editor changes (the iPhone's `PhotoEdit`; every field defaults). */
@Serializable
data class PhotoEdit(
    /** Normalised crop of the straightened image: [x, y, w, h] in 0…1. */
    val crop: List<Double>? = null,
    /** Quarter turns clockwise. */
    val turns: Int = 0,
    /** Small rotation in degrees (-45…45). */
    val straighten: Double = 0.0,
    val exposure: Double = 0.0,
    val contrast: Double = 0.0,
    val highlights: Double = 0.0,
    val shadows: Double = 0.0,
    val warmth: Double = 0.0,
    val saturation: Double = 0.0,
    val auto: Boolean = false,
    /** Mirror left to right (after the quarter turns). */
    val flip: Boolean = false,
    val brilliance: Double = 0.0,
    val brightness: Double = 0.0,
    val blacks: Double = 0.0,
    val vibrance: Double = 0.0,
    val tint: Double = 0.0,
    val vignette: Double = 0.0,
    /** A named look ([FILTERS]) under the adjustments, at [filter_amount] (0…1). */
    val filter: String? = null,
    val filter_amount: Double = 1.0,
) {
    val isIdentity: Boolean get() = this == PhotoEdit()

    companion object {
        val FILTERS = listOf("vivid", "vivid-warm", "vivid-cool", "dramatic", "dramatic-warm", "dramatic-cool", "mono", "silvertone", "noir")
    }
}

/** `GET /api/asset/{id}/edit`. */
@Serializable data class EditState(val edit: PhotoEdit? = null)

/** `GET /api/asset/{id}/lines`: where each line of text sits on the photo (Live Text). */
@Serializable data class AssetLines(val lines: List<TextLine> = emptyList())

@Serializable
data class TextLine(
    /** The text, words separated by single spaces. */
    val t: String = "",
    /** 8 numbers: corners in reading order (top-left, top-right, bottom-right, bottom-left) as x, y fractions of the picture. */
    val q: List<Double> = emptyList(),
    val w: List<List<Double>>? = null,
    /** 1 = right to left (Arabic). */
    val r: Int? = null,
) {
    val isRightToLeft: Boolean get() = r == 1
    val words: List<String> get() = t.split(' ').filter { it.isNotEmpty() }
    val corners: List<Pair<Double, Double>>? get() = if (q.size == 8) (0 until 4).map { q[2 * it] to q[2 * it + 1] } else null
}

/**
 * The editor's adjustment math, ported line for line from the server's renderer
 * (`apps/photos/server/src/edit.rs`) and the iPhone's `EditMath.swift`, so the on-device preview
 * looks like what Save writes. `PhotosEditTest` checks it against `packages/contracts/photos/edit-golden.json`.
 */
object EditMath {
    data class Levels(val black: Double = 0.0, val white: Double = 1.0, val gamma: Double = 1.0) {
        companion object { val NONE = Levels() }
    }

    class Look(
        val exposure: Double = 0.0, val contrast: Double = 0.0, val highlights: Double = 0.0, val shadows: Double = 0.0,
        val saturation: Double = 0.0, val vibrance: Double = 0.0, val warmth: Double = 0.0, val tint: Double = 0.0,
        val blacks: Double = 0.0, val vignette: Double = 0.0, val mono: Double = 0.0,
    )

    fun look(name: String): Look {
        val vivid = Look(contrast = 0.12, saturation = 0.12, vibrance = 0.4)
        fun dramatic(w: Double = 0.0) = Look(contrast = 0.32, highlights = -0.35, shadows = -0.15, saturation = -0.18, blacks = 0.15, vignette = 0.18, warmth = w)
        return when (name) {
            "vivid" -> vivid
            "vivid-warm" -> Look(contrast = 0.12, saturation = 0.12, vibrance = 0.4, warmth = 0.38, tint = 0.05)
            "vivid-cool" -> Look(contrast = 0.12, saturation = 0.12, vibrance = 0.4, warmth = -0.38)
            "dramatic" -> dramatic()
            "dramatic-warm" -> dramatic(0.32)
            "dramatic-cool" -> dramatic(-0.32)
            "mono" -> Look(contrast = 0.08, mono = 1.0)
            "silvertone" -> Look(contrast = 0.18, highlights = -0.25, shadows = 0.12, warmth = 0.06, mono = 1.0)
            "noir" -> Look(contrast = 0.55, highlights = -0.1, blacks = 0.3, vignette = 0.3, mono = 1.0)
            else -> Look()
        }
    }

    /** The adjustments with the filter and brilliance folded in (what the renderer applies), and mono. */
    fun effective(e: PhotoEdit): Pair<PhotoEdit, Double> {
        var o = e
        var mono = 0.0
        val f = e.filter
        if (f != null && f in PhotoEdit.FILTERS) {
            val l = look(f)
            val a = clamp(e.filter_amount, 0.0, 1.0)
            o = o.copy(
                exposure = o.exposure + l.exposure * a, contrast = o.contrast + l.contrast * a,
                highlights = o.highlights + l.highlights * a, shadows = o.shadows + l.shadows * a,
                saturation = o.saturation + l.saturation * a, vibrance = o.vibrance + l.vibrance * a,
                warmth = o.warmth + l.warmth * a, tint = o.tint + l.tint * a, blacks = o.blacks + l.blacks * a,
                vignette = o.vignette + l.vignette * a,
            )
            mono = l.mono * a
        }
        o = o.copy(
            shadows = o.shadows + o.brilliance * 0.55,
            highlights = o.highlights - o.brilliance * 0.4,
            contrast = o.contrast + o.brilliance * 0.08,
        )
        return o to mono
    }

    /** False when the server leaves the pixels untouched. */
    fun adjusting(e: PhotoEdit, mono: Double): Boolean =
        e.auto || mono > 1e-3 || listOf(e.exposure, e.contrast, e.highlights, e.shadows, e.warmth, e.saturation, e.brightness, e.blacks, e.vibrance, e.tint, e.vignette).any { abs(it) > 1e-3 }

    /** Largest axis-aligned rectangle inside a w x h image rotated by [deg]. */
    fun inscribed(w: Double, h: Double, deg: Double): Pair<Double, Double> {
        val a = abs(deg * Math.PI / 180)
        val s = sin(a); val c = cos(a)
        val long = if (w >= h) w else h
        val short = if (w >= h) h else w
        val wr: Double; val hr: Double
        if (short <= 2 * s * c * long || abs(s - c) < 1e-10) {
            val x = 0.5 * short
            if (w >= h) { wr = x / s; hr = x / c } else { wr = x / c; hr = x / s }
        } else {
            val c2 = c * c - s * s
            wr = (w * c - h * s) / c2; hr = (h * c - w * s) / c2
        }
        return abs(wr) to abs(hr)
    }

    /** Tone curve for one 8-bit value ([e] from [effective]). */
    fun tone(v: Double, e: PhotoEdit, lv: Levels): Double {
        var x = clamp((v / 255 - lv.black) / max(lv.white - lv.black, 1e-3), 0.0, 1.0)
        x = x.pow(lv.gamma)
        x *= 2.0.pow(e.exposure * 1.5)
        if (e.blacks > 0) {
            val bp = e.blacks * 0.15
            x = max((x - bp) / (1 - bp), 0.0)
        } else if (e.blacks < 0) {
            val l = -e.blacks * 0.12
            x = x * (1 - l) + l
        }
        if (abs(e.brightness) > 1e-3) x = clamp(x, 0.0, 1.0).pow(1 / (1 + e.brightness * 0.6))
        val c = 1 + e.contrast * 0.6
        x = (x - 0.5) * c + 0.5
        x += e.shadows * 0.35 * cube(1 - x) * sqrt(clamp(x, 0.0, 1.0))
        x += e.highlights * 0.35 * cube(x) * sqrt(clamp(1 - x, 0.0, 1.0))
        return clamp(x, 0.0, 1.0) * 255
    }

    /** The 256-entry tone LUT, applied to each channel. */
    fun lut(e: PhotoEdit, lv: Levels): IntArray = IntArray(256) { Math.floor(tone(it.toDouble(), e, lv) + 0.5).toInt().coerceIn(0, 255) }

    /** The histogram auto levels reads: [bands] bytes per pixel, the first three RGB. */
    fun histogram(px: ByteArray, bands: Int): IntArray {
        val hist = IntArray(256)
        var i = 0
        while (i + bands <= px.size) {
            val y = (0.2126 * (px[i].toInt() and 255) + 0.7152 * (px[i + 1].toInt() and 255) + 0.0722 * (px[i + 2].toInt() and 255)).toInt()
            hist[min(y, 255)]++
            i += bands
        }
        return hist
    }

    /** The histogram of ARGB pixels. */
    fun histogram(argb: IntArray): IntArray {
        val hist = IntArray(256)
        for (p in argb) {
            val y = (0.2126 * ((p shr 16) and 255) + 0.7152 * ((p shr 8) and 255) + 0.0722 * (p and 255)).toInt()
            hist[min(y, 255)]++
        }
        return hist
    }

    /** Levels for auto-enhance: black and white points at 0.4% / 99.6%, gamma toward a 0.46 mean. */
    fun autoLevels(hist: IntArray): Levels {
        val n = hist.sum()
        fun at(q: Double): Double {
            val target = (n * q).toInt()
            var acc = 0
            for ((i, h) in hist.withIndex()) { acc += h; if (acc >= target) return i / 255.0 }
            return 1.0
        }
        val b = min(at(0.004), 0.2); val w = max(at(0.996), 0.8)
        var sum = 0.0
        for ((i, h) in hist.withIndex()) sum += clamp((i / 255.0 - b) / (w - b), 0.0, 1.0) * h
        val mean = sum / max(n, 1)
        val gamma = if (mean > 0.02 && mean < 0.98) clamp(ln(0.46) / ln(mean), 0.7, 1.4) else 1.0
        return Levels(b, w, gamma)
    }

    /** The per-pixel step after the LUT: warmth, tint, saturation, vibrance, mono and the vignette, for a width x height image. */
    class Shade(e: PhotoEdit, val mono: Double, lv: Levels, width: Double, height: Double) {
        val lut = lut(e, lv)
        private val sat = max(1 + e.saturation + (if (e.auto) 0.06 else 0.0), 0.0)
        private val vib = e.vibrance
        private val warm = e.warmth * 14
        private val tint = e.tint * 10
        private val vig = clamp(e.vignette, -1.0, 1.0)
        private val cx = width / 2
        private val cy = height / 2
        private val invDiag = 1 / max(sqrt(cx * cx + cy * cy), 1.0)

        /** One pixel at column [x], row [yrow] (top-left origin), as r, g, b in 0…255 packed into an ARGB int. */
        fun pixel(cr: Int, cg: Int, cb: Int, x: Int, yrow: Int): Int {
            var r = lut[cr] + warm + tint * 0.5
            var g = lut[cg] + warm * 0.25 - tint
            var bl = lut[cb] - warm + tint * 0.5
            val y = 0.2126 * r + 0.7152 * g + 0.0722 * bl
            var s = sat
            if (abs(vib) > 1e-3) {
                val mx = max(r, max(g, bl)); val mn = min(r, min(g, bl))
                val cur = if (mx > 0) (mx - mn) / mx else 0.0
                s *= 1 + vib * (1 - cur) * 0.9
            }
            s *= 1 - mono
            r = y + (r - y) * s; g = y + (g - y) * s; bl = y + (bl - y) * s
            if (abs(vig) > 1e-3) {
                val dy = (yrow - cy) * invDiag
                val dx = (x - cx) * invDiag
                val d = sqrt(dx * dx + dy * dy)
                var t = clamp((d - 0.35) / 0.65, 0.0, 1.0)
                t = t * t * (3 - 2 * t)
                if (vig > 0) {
                    val k = 1 - vig * 0.65 * t
                    r *= k; g *= k; bl *= k
                } else {
                    val k = -vig * 0.6 * t
                    r += (255 - r) * k; g += (255 - g) * k; bl += (255 - bl) * k
                }
            }
            return (0xFF shl 24) or (clamp(r, 0.0, 255.0).toInt() shl 16) or (clamp(g, 0.0, 255.0).toInt() shl 8) or clamp(bl, 0.0, 255.0).toInt()
        }
    }

    fun clamp(v: Double, lo: Double, hi: Double) = min(max(v, lo), hi)
    private fun cube(v: Double) = v * v * v
}
