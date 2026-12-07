package app.ownwing.ui

import android.graphics.BitmapFactory
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.core.Http
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.Request
import java.util.concurrent.ConcurrentHashMap
import kotlin.math.min

/*
 * Home's own pieces: the same parts as on the web and the iPhone (the design's references/home.md) in Android's
 * look: the pressing card and the app card, an app's mark in the launcher's circle.
 */

/** A card that presses to 0.97 (Home's Today and app cards); taps go through at once. */
@Composable
fun PressCard(onClick: () -> Unit, color: Color, modifier: Modifier = Modifier, content: @Composable androidx.compose.foundation.layout.BoxScope.() -> Unit) {
    val source = remember { MutableInteractionSource() }
    val down by source.collectIsPressedAsState()
    val scale by animateFloatAsState(if (down) 0.97f else 1f, MaterialTheme.motionScheme.fastSpatialSpec(), label = "card-press")
    Box(
        modifier.graphicsLayer { scaleX = scale; scaleY = scale }.clip(HomeCard).background(color)
            .clickable(source, indication = null, onClick = onClick).padding(14.dp),
        content = content,
    )
}

/** Home's card corners: Material's `largeIncreased` (20 dp), the segmented lists' outer corner. */
val HomeCard = androidx.compose.foundation.shape.RoundedCornerShape(20.dp)

/**
 * An app on Home as a card: the card [color], 104 dp high, its [mark] (a 44 dp circle) at the top start and its [name]
 * (15 sp semibold, one line) at the bottom start. A [dimmed] app (connecting, failed, not set up) is drawn at 40 % and still opens.
 */
@Composable
fun AppCard(name: String, dimmed: Boolean, onClick: () -> Unit, color: Color, modifier: Modifier = Modifier, mark: @Composable () -> Unit) {
    PressCard(onClick, color, modifier.height(104.dp).alpha(if (dimmed) 0.4f else 1f)) {
        Box(Modifier.align(Alignment.TopStart)) { mark() }
        Text(
            name, style = MaterialTheme.typography.titleMedium.copy(fontSize = 15.sp, lineHeight = 20.sp, fontWeight = FontWeight.SemiBold),
            color = MaterialTheme.colorScheme.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.align(Alignment.BottomStart),
        )
    }
}

/** A picture already in hand, in the launcher's circle (an extension's loaded mark). */
@Composable
fun MarkImage(bitmap: ImageBitmap, size: Dp) {
    Image(bitmap, null, contentScale = ContentScale.Crop, modifier = Modifier.size(size).clip(CircleShape))
}

/** An app with no picture: the first letter of its [name], white and semibold, on its launcher [color], in the launcher's circle. */
@Composable
fun MonogramMark(name: String, color: String?, size: Dp) {
    val fontSize = with(LocalDensity.current) { (size * 0.46f).toSp() }
    Box(Modifier.size(size).clip(CircleShape).background(parseHex(color, Color(0xFF8E8E93))), contentAlignment = Alignment.Center) {
        Text(name.trim().take(1).uppercase(), color = Color.White, fontWeight = FontWeight.SemiBold, fontSize = fontSize, lineHeight = fontSize)
    }
}

/**
 * An extension's (or a web app's) mark on Home: the PNG of its manifest icon at [mark] (`/api/apps`' `mark`, public),
 * loaded once and kept, in the launcher's circle; until then, or without one, [MonogramMark].
 */
@Composable
fun ExtensionMark(name: String, color: String?, mark: String?, size: Dp) {
    val bitmap by produceState(mark?.let { MarkCache.cached(it) }, mark) {
        if (value == null && mark != null) value = MarkCache.load(mark)
    }
    val shown = bitmap
    if (shown != null) MarkImage(shown, size) else MonogramMark(name, color, size)
}

/** The extensions' marks, by address, for as long as the app runs. */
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
