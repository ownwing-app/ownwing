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
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.core.Http
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.Request
import java.util.concurrent.ConcurrentHashMap
import kotlin.math.min

/*
 * Home's own pieces, drawn the same as on the web and the iPhone (the design's references/home.md): the
 * family's squircle, the pressing card and the app card, an extension's mark.
 */

/**
 * A rounded square with continuous corners (the iPhone's icon shape, the web's mark), the corner [fraction]
 * of the side: the corner curves start 1.53 radii from it, so the edge eases into the curve.
 */
class ContinuousRoundedShape(private val fraction: Float) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline {
        val r = min(min(size.width, size.height) * fraction, min(size.width, size.height) / 2f / 1.52866483f)
        val path = Path()
        // the corners clockwise from the top right; each from its incoming edge to its outgoing one
        val corners = listOf(
            Triple(Offset(size.width, 0f), Offset(1f, 0f), Offset(0f, 1f)),
            Triple(Offset(size.width, size.height), Offset(0f, 1f), Offset(-1f, 0f)),
            Triple(Offset(0f, size.height), Offset(-1f, 0f), Offset(0f, -1f)),
            Triple(Offset(0f, 0f), Offset(0f, -1f), Offset(1f, 0f)),
        )
        corners.forEachIndexed { i, (k, d1, d2) ->
            // u back along the incoming edge, v on along the outgoing one, both in radii
            fun p(u: Float, v: Float) = k - d1 * (u * r) + d2 * (v * r)
            val start = p(1.52866483f, 0f)
            if (i == 0) path.moveTo(start.x, start.y) else path.lineTo(start.x, start.y)
            fun cubic(a: Offset, b: Offset, c: Offset) = path.cubicTo(a.x, a.y, b.x, b.y, c.x, c.y)
            cubic(p(1.08849323f, 0f), p(0.86840689f, 0f), p(0.66993427f, 0.06549600f))
            p(0.63149399f, 0.07491100f).let { path.lineTo(it.x, it.y) }
            cubic(p(0.37282392f, 0.16905899f), p(0.16906013f, 0.37282401f), p(0.07491176f, 0.63149399f))
            cubic(p(0f, 0.86840701f), p(0f, 1.08849299f), p(0f, 1.52866483f))
        }
        path.close()
        return Outline.Generic(path)
    }
}

/** The family's squircle: corners 22.5 % of the side. */
val Squircle: Shape = ContinuousRoundedShape(0.225f)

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

/** Home's card corners. */
val HomeCard = androidx.compose.foundation.shape.RoundedCornerShape(22.dp)

/**
 * An app on Home as a card: the card [color], 104 dp high, its [mark] (a 44 dp squircle) at the top start and its [name]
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

/** A picture already in hand, in the squircle (an extension's loaded mark). */
@Composable
fun SquircleImage(bitmap: ImageBitmap, size: Dp) {
    Image(bitmap, null, contentScale = ContentScale.Crop, modifier = Modifier.size(size).clip(Squircle))
}

/** An app with no picture: the first letter of its [name], white and semibold, on its launcher [color], in the squircle. */
@Composable
fun MonogramMark(name: String, color: String?, size: Dp) {
    val fontSize = with(LocalDensity.current) { (size * 0.46f).toSp() }
    Box(Modifier.size(size).clip(Squircle).background(parseHex(color, Color(0xFF8E8E93))), contentAlignment = Alignment.Center) {
        Text(name.trim().take(1).uppercase(), color = Color.White, fontWeight = FontWeight.SemiBold, fontSize = fontSize, lineHeight = fontSize)
    }
}

/**
 * An extension's (or a web app's) mark on Home: the PNG of its manifest icon at [mark] (`/api/apps`' `mark`, public),
 * loaded once and kept, in the squircle; until then, or without one, [MonogramMark].
 */
@Composable
fun ExtensionMark(name: String, color: String?, mark: String?, size: Dp) {
    val bitmap by produceState(mark?.let { MarkCache.cached(it) }, mark) {
        if (value == null && mark != null) value = MarkCache.load(mark)
    }
    val shown = bitmap
    if (shown != null) SquircleImage(shown, size) else MonogramMark(name, color, size)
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
