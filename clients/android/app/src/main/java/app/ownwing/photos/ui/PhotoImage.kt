package app.ownwing.photos.ui

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.setValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import app.ownwing.core.ApiClient
import app.ownwing.core.Http
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.Request

/** Decoded pictures kept in memory (an eighth of the heap), keyed by address. */
object PhotoCache {
    private val lru = object : LruCache<String, Bitmap>((Runtime.getRuntime().maxMemory() / 8).toInt()) {
        override fun sizeOf(key: String, value: Bitmap) = value.byteCount
    }

    operator fun get(key: String): Bitmap? = lru.get(key)

    /** Signing out: the next person on a shared phone sees nothing of the last one's. */
    fun clear() = lru.evictAll()

    suspend fun load(client: ApiClient, path: String, query: Map<String, String> = emptyMap(), maxPixel: Int = 0): Bitmap? {
        val url = client.url(path, query).toString()
        val key = "$url#$maxPixel"
        lru.get(key)?.let { return it }
        val bytes = withContext(Dispatchers.IO) {
            runCatching {
                val r = Request.Builder().url(url).apply { for ((k, v) in client.authHeaders()) header(k, v) }.build()
                Http.client.newCall(r).execute().use { res -> if (res.isSuccessful) res.body?.bytes() else null }
            }.getOrNull()
        } ?: return null
        val bmp = withContext(Dispatchers.Default) { decode(bytes, maxPixel) } ?: return null
        lru.put(key, bmp)
        return bmp
    }

    /** Decodes with a sample size so that no side is much larger than [maxPixel] (0 = as is). */
    fun decode(bytes: ByteArray, maxPixel: Int): Bitmap? {
        val opts = BitmapFactory.Options()
        if (maxPixel > 0) {
            opts.inJustDecodeBounds = true
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, opts)
            var sample = 1
            while (maxOf(opts.outWidth, opts.outHeight) / (sample * 2) >= maxPixel) sample *= 2
            opts.inJustDecodeBounds = false
            opts.inSampleSize = sample
        }
        return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, opts)
    }
}

/** Previews and screenshot tests: a picture for a path without fetching anything (a generated placeholder bitmap, never a real photo). */
val LocalPhotoPreview = androidx.compose.runtime.staticCompositionLocalOf<((String) -> Bitmap?)?> { null }

/** A picture from Photos' server, with the colour it averages to while it loads. */
@Composable
fun RemoteImage(
    client: ApiClient,
    path: String,
    modifier: Modifier = Modifier,
    placeholder: Color = NoPicture,
    scale: ContentScale = ContentScale.Crop,
    query: Map<String, String> = emptyMap(),
    maxPixel: Int = 0,
) {
    val preview = LocalPhotoPreview.current
    val cacheKey = if (preview != null) path else "${client.url(path, query)}#$maxPixel"
    var loaded by remember(cacheKey) { mutableStateOf(if (preview != null) preview(path) else PhotoCache[cacheKey]) }
    LaunchedEffect(cacheKey) { if (loaded == null && preview == null) loaded = PhotoCache.load(client, path, query, maxPixel) }
    val bmp = loaded
    Box(if (bmp == null) modifier.background(placeholder) else modifier) {
        if (bmp != null) Image(bmp.asImageBitmap(), null, modifier = Modifier.matchParentSize(), contentScale = scale)
    }
}

/** Where a picture is still on its way: the same on the sheet and in the viewer's dark room. */
private val NoPicture = app.ownwing.ui.Brand.ink3.day.copy(alpha = 0.25f)

fun colorOf(rgb: Long?): Color = rgb?.let { Color(0xFF000000 or (it and 0xFFFFFF)) } ?: NoPicture
