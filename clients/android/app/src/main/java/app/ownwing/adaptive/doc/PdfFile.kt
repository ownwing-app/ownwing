package app.ownwing.adaptive.doc

import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.os.ParcelFileDescriptor
import android.util.LruCache
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import java.io.File

/**
 * A PDF on disk drawn by `android.graphics.pdf.PdfRenderer` (README § 4.8): one page open at a time (a mutex), each page rendered to an
 * `ARGB_8888` bitmap whose longer side is at most 4,096 px, at most 8 bitmaps held. The file lives in the app's cache and goes with [close].
 */
class PdfFile private constructor(val dir: File, val file: File, private val pfd: ParcelFileDescriptor, private val renderer: PdfRenderer, val sizes: List<Pair<Int, Int>>) {
    val count: Int get() = sizes.size
    private val mutex = Mutex()
    private val cache = object : LruCache<String, Bitmap>(MAX_BITMAPS) {}

    /** Page [i] (0-based) at [widthPx] wide (the height keeps the page's proportions; the longer side is cut to [MAX_SIDE]). */
    suspend fun render(i: Int, widthPx: Int): Bitmap {
        val (pw, ph) = sizes[i]
        var w = Math.max(1, widthPx)
        var h = Math.max(1, Math.round(w.toLong() * ph / pw.toFloat()))
        val longer = Math.max(w, h)
        if (longer > MAX_SIDE) { val k = MAX_SIDE.toFloat() / longer; w = Math.max(1, (w * k).toInt()); h = Math.max(1, (h * k).toInt()) }
        val key = "$i@$w"
        cache.get(key)?.let { return it }
        return mutex.withLock {
            cache.get(key) ?: run {
                val page = renderer.openPage(i)
                try {
                    Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).also { it.eraseColor(Color.WHITE); page.render(it, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY); cache.put(key, it) }
                } finally { page.close() }
            }
        }
    }

    fun close() {
        try { renderer.close() } catch (_: Exception) {}
        try { pfd.close() } catch (_: Exception) {}
        dir.deleteRecursively()
    }

    companion object {
        const val MAX_BITMAPS = 8
        const val MAX_SIDE = 4096
        const val MAX_PAGES = 500

        sealed interface Failure { data object Password : Failure; data object Corrupt : Failure; data object TooManyPages : Failure }
        class Failed(val why: Failure) : Exception()

        /** Opens the bytes as a PDF in [dir] (named [name]); a password-protected, corrupt or over-long file is a [Failed]. */
        fun open(dir: File, name: String, bytes: ByteArray): PdfFile {
            dir.mkdirs()
            val f = File(dir, name)
            f.writeBytes(bytes)
            try {
                val pfd = ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY)
                val r = try { PdfRenderer(pfd) } catch (e: SecurityException) { pfd.close(); throw Failed(Failure.Password) } catch (e: Exception) { pfd.close(); throw Failed(Failure.Corrupt) }
                if (r.pageCount > MAX_PAGES) { r.close(); pfd.close(); throw Failed(Failure.TooManyPages) }
                if (r.pageCount == 0) { r.close(); pfd.close(); throw Failed(Failure.Corrupt) }
                val sizes = (0 until r.pageCount).map { i -> val p = r.openPage(i); try { p.width to p.height } finally { p.close() } }
                return PdfFile(dir, f, pfd, r, sizes)
            } catch (e: Failed) { dir.deleteRecursively(); throw e } catch (e: Exception) { dir.deleteRecursively(); throw Failed(Failure.Corrupt) }
        }
    }
}
