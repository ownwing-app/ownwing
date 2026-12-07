package app.ownwing.files

import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** A point as a fraction of the picture's width and height (0..1), so a quad outlives any resize. */
data class Pt(val x: Double, val y: Double)

/** A page's corners, top left, top right, bottom right, bottom left, as fractions of the picture. */
data class Quad(val tl: Pt, val tr: Pt, val br: Pt, val bl: Pt) {
    val corners: List<Pt> get() = listOf(tl, tr, br, bl)

    /** Area as a fraction of the picture (shoelace). */
    val area: Double get() {
        val c = corners
        var s = 0.0
        for (i in c.indices) { val a = c[i]; val b = c[(i + 1) % 4]; s += a.x * b.y - b.x * a.y }
        return abs(s) / 2
    }

    /** Output size in pixels for a picture of [width] x [height]: the longer of each pair of opposite edges. */
    fun outputSize(width: Int, height: Int): Pair<Int, Int> {
        fun d(a: Pt, b: Pt) = hypot((a.x - b.x) * width, (a.y - b.y) * height)
        return max(d(tl, tr), d(bl, br)).roundToInt().coerceAtLeast(1) to max(d(tl, bl), d(tr, br)).roundToInt().coerceAtLeast(1)
    }
}

/**
 * Finds the page in a photo of a document, on a small grey picture, with no libraries (JVM-tested):
 * blur, split paper from table at Otsu's threshold, keep the biggest blob, and take its four extreme
 * corners. When no blob looks like a page it says null and the photo is used whole.
 */
object ScanEdges {
    /** A page smaller than this share of the picture is more likely a mark on the table. */
    const val MIN_AREA = 0.2
    /** A blob covering this much of the picture is the picture, not a page on a table. */
    const val MAX_AREA = 0.97

    /** [gray]: [width] x [height] luminance, 0..255, row by row. */
    fun detect(gray: IntArray, width: Int, height: Int): Quad? {
        if (width < 8 || height < 8 || gray.size < width * height) return null
        val smooth = blur(blur(gray, width, height), width, height)
        val level = otsu(smooth)
        for (paperBright in booleanArrayOf(true, false)) {
            val mask = BooleanArray(width * height) { (smooth[it] > level) == paperBright }
            val blob = biggest(mask, width, height) ?: continue
            val q = corners(blob, width, height) ?: continue
            if (q.area in MIN_AREA..MAX_AREA && convex(q)) return q
        }
        return null
    }

    /** Size to shrink a [w] x [h] picture to before [detect]: its longer side [target] pixels. */
    fun downscale(w: Int, h: Int, target: Int = 200): Pair<Int, Int> {
        val s = target.toDouble() / max(w, h)
        return if (s >= 1) w to h else max(1, (w * s).roundToInt()) to max(1, (h * s).roundToInt())
    }

    /** 3x3 box blur, edges clamped. */
    fun blur(src: IntArray, w: Int, h: Int): IntArray {
        val out = IntArray(w * h)
        for (y in 0 until h) for (x in 0 until w) {
            var s = 0
            for (dy in -1..1) for (dx in -1..1) s += src[min(h - 1, max(0, y + dy)) * w + min(w - 1, max(0, x + dx))]
            out[y * w + x] = s / 9
        }
        return out
    }

    /** Otsu's threshold: the grey level that best separates dark from light. */
    fun otsu(gray: IntArray): Int {
        val hist = IntArray(256)
        for (g in gray) hist[g.coerceIn(0, 255)]++
        val total = gray.size.toDouble()
        var sum = 0.0
        for (i in 0 until 256) sum += i * hist[i]
        var sumB = 0.0; var wB = 0.0; var best = 0.0; var level = 127
        for (t in 0 until 256) {
            wB += hist[t]
            if (wB == 0.0) continue
            val wF = total - wB
            if (wF == 0.0) break
            sumB += t * hist[t]
            val between = wB * wF * (sumB / wB - (sum - sumB) / wF).let { it * it }
            if (between > best) { best = between; level = t }
        }
        return level
    }

    /** The pixels (indexes) of the biggest 4-connected blob of true. */
    private fun biggest(mask: BooleanArray, w: Int, h: Int): IntArray? {
        val seen = BooleanArray(mask.size)
        val queue = IntArray(mask.size)
        var best: IntArray? = null
        for (start in mask.indices) {
            if (!mask[start] || seen[start]) continue
            var head = 0; var tail = 0
            queue[tail++] = start; seen[start] = true
            while (head < tail) {
                val i = queue[head++]
                val x = i % w; val y = i / w
                if (x > 0 && mask[i - 1] && !seen[i - 1]) { seen[i - 1] = true; queue[tail++] = i - 1 }
                if (x < w - 1 && mask[i + 1] && !seen[i + 1]) { seen[i + 1] = true; queue[tail++] = i + 1 }
                if (y > 0 && mask[i - w] && !seen[i - w]) { seen[i - w] = true; queue[tail++] = i - w }
                if (y < h - 1 && mask[i + w] && !seen[i + w]) { seen[i + w] = true; queue[tail++] = i + w }
            }
            if (tail > (best?.size ?: 0)) best = queue.copyOfRange(0, tail)
        }
        return best?.takeIf { it.size >= mask.size * MIN_AREA * 0.5 }
    }

    /** The blob's four extreme points: smallest x+y is the top left, largest x-y the top right, and so on. */
    private fun corners(blob: IntArray, w: Int, h: Int): Quad? {
        var tl = blob[0]; var tr = blob[0]; var br = blob[0]; var bl = blob[0]
        fun sum(i: Int) = i % w + i / w
        fun diff(i: Int) = i % w - i / w
        for (i in blob) {
            if (sum(i) < sum(tl)) tl = i
            if (sum(i) > sum(br)) br = i
            if (diff(i) > diff(tr)) tr = i
            if (diff(i) < diff(bl)) bl = i
        }
        // pixel centres, then fractions; the page's outer edge is half a pixel beyond its last pixel
        fun pt(i: Int, dx: Double, dy: Double) = Pt(((i % w) + 0.5 + dx) / w, ((i / w) + 0.5 + dy) / h)
        val q = Quad(pt(tl, -0.5, -0.5), pt(tr, 0.5, -0.5), pt(br, 0.5, 0.5), pt(bl, -0.5, 0.5))
        return q.takeIf { it.corners.all { p -> p.x in -0.01..1.01 && p.y in -0.01..1.01 } }
    }

    /** Whether the corners go round one way without crossing. */
    fun convex(q: Quad): Boolean {
        val c = q.corners
        var sign = 0
        for (i in 0 until 4) {
            val a = c[i]; val b = c[(i + 1) % 4]; val d = c[(i + 2) % 4]
            val cross = (b.x - a.x) * (d.y - b.y) - (b.y - a.y) * (d.x - b.x)
            val s = if (cross > 0) 1 else if (cross < 0) -1 else 0
            if (s == 0) continue
            if (sign == 0) sign = s else if (s != sign) return false
        }
        return sign != 0
    }
}
