package app.ownwing.scan

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.Paint
import android.graphics.pdf.PdfDocument
import app.ownwing.files.Quad
import app.ownwing.files.ScanEdges
import java.io.File

/*
 * Scanning documents without Google's scanner (it needs Play services): the phone's own camera takes a
 * page, the paper is found (`ScanEdges`, pure), the page straightened and the pages joined in one PDF.
 * Shared by Files' "Scan documents" and the adaptive screens' `photo` field with `scan: true`.
 */

fun decode(f: File, max: Int): Bitmap? {
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeFile(f.path, bounds)
    var sample = 1
    while (bounds.outWidth / (sample * 2) >= max || bounds.outHeight / (sample * 2) >= max) sample *= 2
    val bmp = BitmapFactory.decodeFile(f.path, BitmapFactory.Options().apply { inSampleSize = sample }) ?: return null
    // the camera's orientation
    val rot = runCatching { androidx.exifinterface.media.ExifInterface(f.path).rotationDegrees }.getOrDefault(0)
    return if (rot == 0) bmp else Bitmap.createBitmap(bmp, 0, 0, bmp.width, bmp.height, android.graphics.Matrix().apply { postRotate(rot.toFloat()) }, true)
}

/** Pages → one PDF (A4 width, each page as tall as its picture), with the framework's `PdfDocument`. */
object ScanPdf {
    fun write(pages: List<File>, out: File, blackAndWhite: Boolean, quads: List<Quad?> = emptyList()): File {
        val doc = PdfDocument()
        val paint = Paint(Paint.FILTER_BITMAP_FLAG).apply {
            if (blackAndWhite) {
                // grey, then contrast up: paper white, ink black
                val m = ColorMatrix().apply { setSaturation(0f) }
                val c = 1.6f; val t = (-0.5f * c + 0.5f) * 255f
                m.postConcat(ColorMatrix(floatArrayOf(c, 0f, 0f, 0f, t, 0f, c, 0f, 0f, t, 0f, 0f, c, 0f, t, 0f, 0f, 0f, 1f, 0f)))
                colorFilter = ColorMatrixColorFilter(m)
            }
        }
        pages.forEachIndexed { i, f ->
            val whole = decode(f, 2200) ?: return@forEachIndexed
            val bmp = quads.getOrNull(i)?.let { ScanCrop.crop(whole, it) } ?: whole
            val w = 595
            val h = (w.toFloat() * bmp.height / bmp.width).toInt().coerceAtLeast(1)
            val page = doc.startPage(PdfDocument.PageInfo.Builder(w, h, i + 1).create())
            page.canvas.drawBitmap(bmp, null, android.graphics.Rect(0, 0, w, h), paint)
            doc.finishPage(page)
            if (bmp !== whole) whole.recycle()
            bmp.recycle()
        }
        out.outputStream().use { doc.writeTo(it) }
        doc.close()
        return out
    }
}

/** The Android half of edge detection: pixels in and out around the pure [ScanEdges]. */
object ScanCrop {
    /** The paper in a photo, found on a small copy of it, or null. */
    fun detect(f: File): Quad? {
        val bmp = decode(f, 400) ?: return null
        val (w, h) = ScanEdges.downscale(bmp.width, bmp.height)
        val small = if (w == bmp.width) bmp else Bitmap.createScaledBitmap(bmp, w, h, true)
        val px = IntArray(w * h)
        small.getPixels(px, 0, w, 0, 0, w, h)
        val gray = IntArray(px.size) { val c = px[it]; ((c shr 16 and 255) * 299 + (c shr 8 and 255) * 587 + (c and 255) * 114) / 1000 }
        if (small !== bmp) small.recycle()
        bmp.recycle()
        return ScanEdges.detect(gray, w, h)
    }

    /** The page straightened: the quad's corners stretched onto a rectangle, with a perspective transform. */
    fun crop(src: Bitmap, q: Quad): Bitmap {
        val (w0, h0) = q.outputSize(src.width, src.height)
        val scale = minOf(1f, 2200f / maxOf(w0, h0))
        val w = (w0 * scale).toInt().coerceAtLeast(1); val h = (h0 * scale).toInt().coerceAtLeast(1)
        val from = FloatArray(8)
        q.corners.forEachIndexed { i, p -> from[i * 2] = (p.x * src.width).toFloat(); from[i * 2 + 1] = (p.y * src.height).toFloat() }
        val to = floatArrayOf(0f, 0f, w.toFloat(), 0f, w.toFloat(), h.toFloat(), 0f, h.toFloat())
        val m = android.graphics.Matrix().apply { setPolyToPoly(from, 0, to, 0, 4) }
        val out = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        Canvas(out).drawBitmap(src, m, Paint(Paint.FILTER_BITMAP_FLAG))
        return out
    }
}

/** The adaptive `photo` field's scanner (README § 4.12.3): the pages' photos in, one PDF or one JPEG per page out. */
object DocumentScan {
    /** Each photo cropped to its paper when it finds one, then written as one PDF (`pdf`) or as a JPEG per page. */
    fun pages(photos: List<File>, outDir: File, name: String, pdf: Boolean): List<File> {
        outDir.mkdirs()
        val quads = photos.map { ScanCrop.detect(it) }
        if (pdf) return listOf(ScanPdf.write(photos, File(outDir, "$name.pdf"), false, quads))
        return photos.mapIndexed { i, f ->
            val whole = decode(f, 2200) ?: return@mapIndexed null
            val bmp = quads[i]?.let { ScanCrop.crop(whole, it) } ?: whole
            val out = File(outDir, if (photos.size == 1) "$name.jpg" else "$name ${i + 1}.jpg")
            out.outputStream().use { bmp.compress(Bitmap.CompressFormat.JPEG, 90, it) }
            if (bmp !== whole) whole.recycle()
            bmp.recycle()
            out
        }.filterNotNull()
    }
}
