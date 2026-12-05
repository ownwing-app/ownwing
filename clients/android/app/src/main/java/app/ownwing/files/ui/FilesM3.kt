package app.ownwing.files.ui

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.animateFloatingActionButton
import androidx.compose.ui.Modifier
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.unit.dp
import app.ownwing.files.FilesKind

/**
 * Files' own pieces of the M3 Expressive look (the shared set is `ui/`): the tonal colours of the
 * file types, the segmented shapes of a lazy list's rows, and the scroll connection that
 * collapses the FAB.
 */

/** The shape of row [index] of [count] in a segmented list that is lazy: 20 dp outside, 4 dp between rows. */
fun segmentShape(index: Int, count: Int): Shape {
    val outer = 20.dp
    val inner = 4.dp
    val top = if (index == 0) outer else inner
    val bottom = if (index == count - 1) outer else inner
    return RoundedCornerShape(topStart = top, topEnd = top, bottomStart = bottom, bottomEnd = bottom)
}

/** Tracks the scroll direction: [visible] turns false while the list scrolls down and true on the way back up. */
@Stable
class FabScroll : NestedScrollConnection {
    var visible by mutableStateOf(true)
        private set

    override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
        if (available.y < -4f) visible = false else if (available.y > 4f) visible = true
        return Offset.Zero
    }

    fun show() { visible = true }
}

@Composable
fun rememberFabScroll(): FabScroll = remember { FabScroll() }

/** The FAB (or its menu) shrinks away while the list scrolls down and grows back on the way up. */
@Composable
fun Modifier.animateFabVisibility(visible: Boolean): Modifier =
    this.animateFloatingActionButton(visible = visible, alignment = androidx.compose.ui.Alignment.BottomEnd)
