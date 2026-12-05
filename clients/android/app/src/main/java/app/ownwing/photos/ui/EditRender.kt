package app.ownwing.photos.ui

import android.graphics.Bitmap
import android.graphics.Matrix
import app.ownwing.photos.EditMath
import app.ownwing.photos.PhotoEdit
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * The editor's on-device renderer: geometry with a [Matrix] (the server's order: quarter turns, flip,
 * straighten, then the crop), the adjustments on the CPU with [EditMath] (the tested port of the
 * server's math), over a copy of the photo sized for the screen.
 */
object EditRender {
    /** Quarter turns, flip and straighten; the crop too when [applyCrop]. */
    fun geometry(src: Bitmap, e: PhotoEdit, applyCrop: Boolean): Bitmap {
        var b = src
        val turns = ((e.turns % 4) + 4) % 4
        val m = Matrix()
        if (turns != 0) m.postRotate(90f * turns)
        if (e.flip) m.postScale(-1f, 1f)
        if (!m.isIdentity) b = Bitmap.createBitmap(b, 0, 0, b.width, b.height, m, true)
        if (abs(e.straighten) > 0.05) {
            val deg = e.straighten.coerceIn(-45.0, 45.0)
            val (iw, ih) = EditMath.inscribed(b.width.toDouble(), b.height.toDouble(), deg)
            val r = Matrix().apply { postRotate(deg.toFloat(), b.width / 2f, b.height / 2f) }
            val rotated = Bitmap.createBitmap(b, 0, 0, b.width, b.height, r, true)
            val w = iw.roundToInt().coerceIn(1, rotated.width); val h = ih.roundToInt().coerceIn(1, rotated.height)
            b = Bitmap.createBitmap(rotated, (rotated.width - w) / 2, (rotated.height - h) / 2, w, h)
        }
        val c = e.crop
        if (applyCrop && c != null && c.size == 4) {
            val x = (c[0].coerceIn(0.0, 1.0) * b.width).toInt().coerceAtMost(b.width - 1)
            val y = (c[1].coerceIn(0.0, 1.0) * b.height).toInt().coerceAtMost(b.height - 1)
            val w = (c[2].coerceIn(0.0, 1.0) * b.width).roundToInt().coerceIn(1, b.width - x)
            val h = (c[3].coerceIn(0.0, 1.0) * b.height).roundToInt().coerceIn(1, b.height - y)
            if (w < b.width || h < b.height) b = Bitmap.createBitmap(b, x, y, w, h)
        }
        return b
    }

    /** The adjustments (and the filter) over [src]; [src] itself when they change nothing. */
    fun shade(src: Bitmap, e: PhotoEdit, alive: () -> Unit = {}): Bitmap {
        val (eff, mono) = EditMath.effective(e)
        if (!EditMath.adjusting(eff, mono)) return src
        val w = src.width; val h = src.height
        val px = IntArray(w * h)
        src.getPixels(px, 0, w, 0, 0, w, h)
        val levels = if (eff.auto) EditMath.autoLevels(EditMath.histogram(px)) else EditMath.Levels.NONE
        val shade = EditMath.Shade(eff, mono, levels, w.toDouble(), h.toDouble())
        for (y in 0 until h) {
            if (y % 64 == 0) alive()
            val row = y * w
            for (x in 0 until w) {
                val p = px[row + x]
                px[row + x] = shade.pixel((p shr 16) and 255, (p shr 8) and 255, p and 255, x, y)
            }
        }
        return Bitmap.createBitmap(px, w, h, Bitmap.Config.ARGB_8888)
    }

    /** The photo no larger than [max] on its long side. */
    fun scaled(src: Bitmap, max: Int): Bitmap {
        val s = max.toFloat() / maxOf(src.width, src.height)
        if (s >= 1f) return src
        return Bitmap.createScaledBitmap(src, (src.width * s).roundToInt().coerceAtLeast(1), (src.height * s).roundToInt().coerceAtLeast(1), true)
    }
}

/** The edit's tools and what each reads and writes (the iPhone's `EditorScreen.Tool`). */
enum class EditTool(val id: String) {
    AUTO("auto"), EXPOSURE("exposure"), BRILLIANCE("brilliance"), HIGHLIGHTS("highlights"), SHADOWS("shadows"), CONTRAST("contrast"),
    BRIGHTNESS("brightness"), BLACKS("blacks"), SATURATION("saturation"), VIBRANCE("vibrance"), WARMTH("warmth"), TINT("tint"), VIGNETTE("vignette");

    fun value(e: PhotoEdit): Double = when (this) {
        AUTO -> if (e.auto) 1.0 else 0.0
        EXPOSURE -> e.exposure; BRILLIANCE -> e.brilliance; HIGHLIGHTS -> e.highlights; SHADOWS -> e.shadows; CONTRAST -> e.contrast
        BRIGHTNESS -> e.brightness; BLACKS -> e.blacks; SATURATION -> e.saturation; VIBRANCE -> e.vibrance; WARMTH -> e.warmth
        TINT -> e.tint; VIGNETTE -> e.vignette
    }

    fun with(e: PhotoEdit, v: Double): PhotoEdit = when (this) {
        AUTO -> e.copy(auto = v > 0.5)
        EXPOSURE -> e.copy(exposure = v); BRILLIANCE -> e.copy(brilliance = v); HIGHLIGHTS -> e.copy(highlights = v); SHADOWS -> e.copy(shadows = v)
        CONTRAST -> e.copy(contrast = v); BRIGHTNESS -> e.copy(brightness = v); BLACKS -> e.copy(blacks = v); SATURATION -> e.copy(saturation = v)
        VIBRANCE -> e.copy(vibrance = v); WARMTH -> e.copy(warmth = v); TINT -> e.copy(tint = v); VIGNETTE -> e.copy(vignette = v)
    }
}

/** The edit as drawn and saved: muted tools at zero. */
fun PhotoEdit.withMuted(muted: Set<EditTool>): PhotoEdit = muted.fold(this) { e, t -> t.with(e, 0.0) }

/** The crop of an edit as a rectangle, the whole image without one. */
fun PhotoEdit.cropRect(): DoubleArray = crop?.takeIf { it.size == 4 }?.toDoubleArray() ?: doubleArrayOf(0.0, 0.0, 1.0, 1.0)

/** A crop that covers everything is no crop. */
fun cropOrNull(r: DoubleArray): List<Double>? = if (r[0] <= 0.001 && r[1] <= 0.001 && r[2] >= 0.998 && r[3] >= 0.998) null else r.toList()

/** The crop rectangle after dragging one of its corners to ([mx], [my]) (the opposite one stays), keeping [k] = height / width (normalised) when given. */
fun dragCorner(fx: Double, fy: Double, mx: Double, my: Double, k: Double?): DoubleArray {
    val sx = if (mx >= fx) 1 else -1
    val sy = if (my >= fy) 1 else -1
    var nw = minOf(abs(mx - fx), if (sx > 0) 1 - fx else fx)
    var nh = minOf(abs(my - fy), if (sy > 0) 1 - fy else fy)
    if (k != null) {
        var h2 = nw * k
        if (h2 > nh) { nw = nh / k; h2 = nh }
        nh = h2
    }
    nw = nw.coerceAtLeast(0.05); nh = nh.coerceAtLeast(0.05)
    return doubleArrayOf(if (sx > 0) fx else fx - nw, if (sy > 0) fy else fy - nh, nw, nh)
}

/** The biggest centred rectangle of ratio [r] (width / height) inside an image of [imgW] x [imgH]: [x, y, w, h] normalised. */
fun centredCrop(imgW: Double, imgH: Double, r: Double): DoubleArray {
    val k = imgW / imgH / r
    val w = minOf(1.0, 1 / k)
    val h = w * k
    return doubleArrayOf((1 - w) / 2, (1 - h) / 2, w, h)
}
