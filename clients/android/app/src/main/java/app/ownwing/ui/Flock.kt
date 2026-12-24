package app.ownwing.ui

import androidx.annotation.DrawableRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.coerceAtLeast
import androidx.compose.ui.unit.coerceIn
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import app.ownwing.R

/** The birds of the quiet screens (book/4-flock.md), one a screen, each with its own job. */
enum class Bird(@param:DrawableRes internal val art: Int, internal val ratio: Float) {
    /** nothing here yet */
    Owen(R.drawable.flock_owen, 510f / 430f),
    /** no results */
    Think(R.drawable.flock_owen_think, 560f / 440f),
    /** all done */
    Cheer(R.drawable.flock_owen_cheer, 510f / 440f),
    /** the server isn't answering */
    Sleep(R.drawable.flock_owen_sleep, 570f / 460f),
    /** locked, private */
    Luna(R.drawable.flock_luna, 380f / 400f),
    /** backup, uploads */
    Bill(R.drawable.flock_bill, 660f / 486f),
    /** people, sharing */
    Nest(R.drawable.flock_nest, 830f / 410f),
}

/** How far under the paint's edge a bird's drawing ends, so its feet stand on the paint. */
private val Feet = 24.dp

/**
 * A quiet moment: the [bird] standing on the floor, and on the paint under it [content], centred. It fills the height it is
 * given (the floor [level] of the way down) and scrolls when large text needs more; in a list or a small place, where
 * there is no height to fill, it is a picture of its own with the sheet's corners. Full screen, the frame around it goes on the ground with it.
 */
@Composable
fun FloorScene(bird: Bird, modifier: Modifier = Modifier, level: Float = 0.42f, birdHeight: Dp = 210.dp, content: @Composable ColumnScope.() -> Unit) {
    val room = MaterialTheme.room
    val frame = LocalRoomFrame.current
    BoxWithConstraints(modifier) {
        val bounded = constraints.hasBoundedHeight
        val tall = bounded && maxHeight >= 320.dp
        if (tall && frame != null) DisposableEffect(frame) { frame.moments++; onDispose { frame.moments-- } }
        val bird1 = if (tall) (maxHeight * 0.36f).coerceIn(96.dp, birdHeight) else 150.dp
        // a wide bird on a narrow screen gives up height
        val h = minOf(bird1, (maxWidth - 32.dp) / bird.ratio)
        val floor = if (tall) (maxHeight * level).coerceAtLeast(h - Feet + 12.dp) else h - Feet + 24.dp
        val scroll = rememberScrollState()
        Column(
            (if (tall) Modifier.fillMaxHeight() else Modifier.clip(MaterialTheme.shapes.extraLarge)).fillMaxWidth()
                // the paint runs to the bottom however far the words are scrolled
                .drawBehind {
                    drawRect(room.ground)
                    val y = (floor.toPx() - scroll.value).coerceAtLeast(0f)
                    drawRect(room.paint, Offset(0f, y), Size(size.width, size.height - y))
                }
                .let { if (bounded) it.verticalScroll(scroll) else it },
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Box(Modifier.fillMaxWidth().height(floor).zIndex(1f), contentAlignment = Alignment.BottomCenter) {
                Image(painterResource(bird.art), null, Modifier.offset(y = Feet).height(h).aspectRatio(bird.ratio, matchHeightConstraintsFirst = true))
            }
            CompositionLocalProvider(LocalContentColor provides room.onPaint) {
                Column(
                    Modifier.widthIn(max = 480.dp).fillMaxWidth().padding(start = 24.dp, end = 24.dp, top = if (tall) 48.dp else 40.dp, bottom = 32.dp),
                    horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp), content = content,
                )
            }
        }
    }
}

/** The words of a moment: a big [title] and one sentence. */
@Composable
fun ColumnScope.MomentText(title: String, text: String?) {
    val on = LocalContentColor.current
    Text(title, style = MaterialTheme.typography.headlineLarge, color = on, textAlign = TextAlign.Center, modifier = Modifier.semantics { heading() })
    if (text != null) Text(text, style = MaterialTheme.typography.bodyLarge, color = on, textAlign = TextAlign.Center, modifier = Modifier.widthIn(max = 340.dp))
}

/** Nothing here (yet, or for these words), or something went wrong: a [bird], a [title], one sentence and at most one button. */
@Composable
fun EmptyState(title: String, text: String? = null, modifier: Modifier = Modifier, bird: Bird = Bird.Owen, action: Pair<String, () -> Unit>? = null) {
    FloorScene(bird, modifier.fillMaxWidth()) {
        MomentText(title, text)
        if (action != null) InkButton(action.first, action.second, Modifier.padding(top = 12.dp))
    }
}

/** The house as a picture, for the first screens. */
@Composable
fun HousePicture(height: Dp, modifier: Modifier = Modifier) {
    Image(painterResource(R.drawable.flock_house), null, modifier.height(height).aspectRatio(480f / 446f, matchHeightConstraintsFirst = true))
}

@Composable
fun OwenWithKey(height: Dp, modifier: Modifier = Modifier) {
    Image(painterResource(R.drawable.flock_owen_key), null, modifier.height(height).aspectRatio(690f / 430f, matchHeightConstraintsFirst = true))
}
