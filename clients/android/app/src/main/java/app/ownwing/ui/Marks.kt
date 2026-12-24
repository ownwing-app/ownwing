package app.ownwing.ui

import android.graphics.BitmapFactory
import androidx.annotation.DrawableRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import app.ownwing.R
import app.ownwing.core.Http
import app.ownwing.core.ModuleID
import java.util.concurrent.ConcurrentHashMap
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.Request

/*
 * The logos (docs/brand/system/assets.mjs draws them): OwnWing's stands free, an app's is its symbol on a tile of its colour
 * with the ink line.
 */

/** OwnWing's own logo, [height] tall: never in a box, a circle or a tile. */
@Composable
fun OwnWingMark(height: Dp = 36.dp) {
    Image(painterResource(R.drawable.mark_ownwing), null, Modifier.height(height).aspectRatio(104f / 82f, matchHeightConstraintsFirst = true))
}

/** OwnWing's logo among the apps' square ones: inside the same [size]. */
@Composable
fun OwnWingTileMark(size: Dp = 40.dp) {
    Box(Modifier.size(size), contentAlignment = Alignment.Center) { OwnWingMark(size * 0.78f) }
}

/** Settings' own logo, among the apps on Home. */
@Composable
fun SettingsMark(size: Dp = 40.dp) {
    Image(painterResource(R.drawable.mark_settings), null, Modifier.size(size))
}

/** A core module's logo. */
@Composable
fun ModuleMark(m: ModuleID, size: Dp = 40.dp) {
    Image(painterResource(markOf(m)), null, Modifier.size(size))
}

@DrawableRes
private fun markOf(m: ModuleID): Int = when (m) {
    ModuleID.PHOTOS -> R.drawable.mark_photos
    ModuleID.FILES -> R.drawable.mark_files
    ModuleID.NOTES -> R.drawable.mark_notes
    ModuleID.CALENDAR -> R.drawable.mark_calendar
    ModuleID.REMINDERS -> R.drawable.mark_reminders
    ModuleID.CONTACTS -> R.drawable.mark_contacts
}

/**
 * The logo of an extension or a web app: the PNG of its manifest icon at [mark] (`/api/apps`' `mark`, public), drawn as a
 * tile already and kept once loaded; until then, or without one, [MonogramMark].
 */
@Composable
fun AppMark(name: String, color: String?, mark: String?, size: Dp = 40.dp) {
    val shown = rememberMark(mark)
    if (shown != null) MarkImage(shown, size) else MonogramMark(name, color, size)
}

@Composable
fun rememberMark(url: String?): ImageBitmap? {
    val bitmap by produceState(url?.let { MarkCache.cached(it) }, url) {
        if (value == null && url != null) value = MarkCache.load(url)
    }
    return bitmap
}

/** A logo already in hand. */
@Composable
fun MarkImage(bitmap: ImageBitmap, size: Dp) {
    Image(bitmap, null, contentScale = ContentScale.Fit, modifier = Modifier.size(size))
}

/** An app with no picture: the first letter of its [name] on a tile of its [color], with the line of every logo. */
@Composable
fun MonogramMark(name: String, color: String?, size: Dp) {
    // the drawings' own measures on their 120 units: the line 4.6 wide, half of it from the edge, corners of 28
    val unit = size / 120
    Box(
        Modifier.size(size).clip(RoundedCornerShape(unit * 30.3f)).background(RoomColors.of(ModuleSeed.of(color)).piece)
            .border(unit * 4.6f, Brand.ink.day, RoundedCornerShape(unit * 30.3f)),
        contentAlignment = Alignment.Center,
    ) { Letter(name, size * 0.5f) }
}

/** The first letter of an app's name, [height] tall whatever the font scale: it must stay inside its tile. */
@Composable
fun Letter(name: String, height: Dp) {
    val size = with(LocalDensity.current) { height.toSp() }
    Text(name.trim().take(1).uppercase(), color = Brand.ink.day, fontFamily = BrandFont.display, fontSize = size, lineHeight = size)
}

/** The extensions' logos, by address, for as long as the app runs. */
object MarkCache {
    private val marks = ConcurrentHashMap<String, ImageBitmap>()

    fun cached(url: String): ImageBitmap? = marks[url]

    suspend fun load(url: String): ImageBitmap? = marks[url] ?: withContext(Dispatchers.IO) {
        runCatching {
            Http.execute(Request.Builder().url(url).get().build()).use { res ->
                if (!res.isSuccessful) null
                else res.body?.bytes()?.let { BitmapFactory.decodeByteArray(it, 0, it.size) }?.asImageBitmap()
            }
        }.getOrNull()?.also { marks[url] = it }
    }
}
