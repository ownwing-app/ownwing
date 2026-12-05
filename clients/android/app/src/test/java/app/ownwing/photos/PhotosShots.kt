package app.ownwing.photos

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Shader
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import app.cash.paparazzi.DeviceConfig
import app.ownwing.core.ApiClient
import app.ownwing.core.ModuleID
import app.ownwing.core.OwnWingJson
import app.ownwing.photos.ui.LocalPhotoPreview
import app.ownwing.photos.ui.PhotosModel
import app.ownwing.photos.ui.PhotosNavigationBar
import app.ownwing.photos.ui.PhotosRail
import app.ownwing.photos.ui.PhotosTab
import app.ownwing.photos.ui.RAIL_FROM_DP
import app.ownwing.ui.OwnWingSnackbar
import app.ownwing.ui.OwnWingTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import okhttp3.HttpUrl.Companion.toHttpUrl
import java.io.File

/**
 * Photos' screens as still pictures (`app/src/test/snapshots/images/`): fixture data from packages/contracts/photos/ and
 * generated placeholder bitmaps (never real photos), in OwnWing's Photos colours: light, dark, a 200 % font scale,
 * Arabic right to left and an 840 dp window with the rail. Look at them after changing `photos/ui/`.
 */
object PhotosShots {
    val phone: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenHeight = 2400)
    val wide: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenWidth = 2310, screenHeight = 1980)

    fun fixture(name: String): String = File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", "photos/$name").readText()
    inline fun <reified T> decode(name: String): T = OwnWingJson.decodeFromString(fixture(name))

    /** A model that fetches nothing: the pictures come from [placeholder] through `LocalPhotoPreview`. */
    @Composable
    fun model(): PhotosModel {
        val scope = remember { CoroutineScope(Dispatchers.Unconfined) }
        val client = remember { ApiClient("http://photos.example.com/".toHttpUrl()) }
        return remember { PhotosModel(PhotosAPI(client), client, scope, OwnWingSnackbar(SnackbarHostState(), scope, "Undo")) }
    }

    /** n photos over a few days, of several shapes: a video, a favourite, a Live Photo among them. */
    fun items(n: Int = 48, firstDay: Long = 20_400, days: Int = 5): List<TimelineItem> = List(n) { i ->
        val shapes = listOf(4000 to 3000, 3000 to 4000, 4000 to 4000, 4000 to 2250, 3000 to 4000, 4000 to 3000)
        val (w, h) = shapes[i % shapes.size]
        val day = firstDay - (i * days / n)
        TimelineItem(
            id = (i + 1).toLong(), key = (i + 1).toLong(), taken = day * 86400 + 36000 - i * 90L, width = w, height = h,
            duration = if (i % 11 == 4) 37 else 0, flags = (if (i % 11 == 4) 1 else 0) or (if (i % 7 == 3) 4 else 0) or (if (i % 13 == 6) 2 else 0), flags2 = 0,
            color = placeholderColor(i.toLong()),
        )
    }

    fun placeholderColor(seed: Long): Long {
        val hsv = floatArrayOf(((seed * 47) % 360).toFloat(), 0.45f, 0.8f)
        return android.graphics.Color.HSVToColor(hsv).toLong() and 0xFFFFFF
    }

    /** A generated picture for a path: a sky gradient, a sun, two hills. Deterministic. */
    fun placeholder(path: String): Bitmap {
        val h = path.hashCode().toLong() and 0x7fffffff
        val bmp = Bitmap.createBitmap(192, 192, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        fun hsv(hue: Float, s: Float, v: Float) = android.graphics.Color.HSVToColor(floatArrayOf(hue, s, v))
        val hue = (h % 360).toFloat()
        val p = Paint(Paint.ANTI_ALIAS_FLAG)
        p.shader = LinearGradient(0f, 0f, 0f, 192f, hsv(hue, 0.35f, 0.95f), hsv((hue + 40) % 360, 0.5f, 0.75f), Shader.TileMode.CLAMP)
        c.drawRect(0f, 0f, 192f, 192f, p)
        p.shader = null
        p.color = hsv((hue + 60) % 360, 0.15f, 1f)
        c.drawCircle(40f + (h % 100), 50f + (h / 7 % 40), 22f, p)
        p.color = hsv((hue + 180) % 360, 0.5f, 0.45f)
        c.drawPath(Path().apply { moveTo(0f, 192f); lineTo(0f, 120f + (h % 20)); quadTo(70f, 80f, 130f, 130f); lineTo(192f, 100f); lineTo(192f, 192f); close() }, p)
        p.color = hsv((hue + 200) % 360, 0.6f, 0.3f)
        c.drawPath(Path().apply { moveTo(0f, 192f); lineTo(0f, 160f); quadTo(90f, 120f, 192f, 165f); lineTo(192f, 192f); close() }, p)
        return bmp
    }

    /** The theme of Photos (its orange), [appearance] light or dark, the placeholder pictures on, and the module's chrome around [content]. */
    @Composable
    fun Frame(appearance: String, content: @Composable () -> Unit) {
        // ICU plurals as the app has them (the phone's ICU; here ICU4J)
        app.ownwing.core.I18n.formatter = { pattern, vars -> com.ibm.icu.text.MessageFormat(pattern, java.util.Locale.ENGLISH).format(vars) }
        OwnWingTheme(appearance, module = ModuleID.PHOTOS) {
            CompositionLocalProvider(LocalPhotoPreview provides { placeholder(it) }) {
                Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface, content = content)
            }
        }
    }

    /** What PhotosApp puts around a root tab: the navigation bar below, or the rail from 600 dp. */
    @Composable
    fun Shell(tab: PhotosTab, content: @Composable () -> Unit) {
        val rail = LocalConfiguration.current.screenWidthDp >= RAIL_FROM_DP
        Row(Modifier.fillMaxSize()) {
            if (rail) PhotosRail(tab) {}
            Column(Modifier.weight(1f)) {
                Box(Modifier.weight(1f)) { content() }
                if (!rail) PhotosNavigationBar(tab) {}
            }
        }
    }

    fun dayLabels(): Map<Long, String> = mapOf(20_400L to "Montréal", 20_399L to "Lac Saint-Jean", 20_397L to "Québec")
}
