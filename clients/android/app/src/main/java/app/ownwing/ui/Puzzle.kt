package app.ownwing.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp

/*
 * A counted amount drawn as pieces joined together (Reminders' day, a backup). The geometry is `jig()` in
 * docs/brand/flock/flock.js, in its units.
 */

private const val LineWidth = 3.5f

private class Edges(val top: Int, val right: Int, val bottom: Int, val left: Int)

/** A piece from (0, 0): each edge out (1), in (-1) or straight (0). */
private fun jig(w: Float, h: Float, e: Edges, knob: Float, neck: Float, x: Float, y: Float): Path {
    val p = StringBuilder("M0 0")
    fun arc(s: Int, tx: Float, ty: Float) { p.append("A$knob $knob 0 1 ${if (s > 0) 1 else 0} $tx $ty") }
    if (e.top != 0) { p.append("H${x - neck}"); arc(e.top, x + neck, 0f) }
    p.append("H$w")
    if (e.right != 0) { p.append("V${y - neck}"); arc(e.right, w, y + neck) }
    p.append("V$h")
    if (e.bottom != 0) { p.append("H${x + neck}"); arc(e.bottom, x - neck, h) }
    p.append("H0")
    if (e.left != 0) { p.append("V${y + neck}"); arc(e.left, 0f, y - neck) }
    p.append("Z")
    return PathParser().parsePathString(p.toString()).toPath()
}

private fun DrawScope.piece(p: Path, fill: Color, width: Float = LineWidth, line: Color = Brand.ink.day) {
    drawPath(p, fill)
    drawPath(p, line, style = Stroke(width, cap = StrokeCap.Round, join = StrokeJoin.Round))
}

/** The most pieces that can be counted at a glance: a larger amount is a [Meter]. */
const val MaxSteps = 14

/** A counted amount as a row of pieces joined together: [done] of [total] (up to [MaxSteps]) are in: white on the paint, the app's own colour on the ground of a quiet moment. */
@Composable
fun PuzzleSteps(done: Int, total: Int, modifier: Modifier = Modifier, height: Dp = 34.dp) {
    val room = MaterialTheme.room
    val dark = MaterialTheme.colorScheme.isDark
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val frame = LocalRoomFrame.current
    Canvas(modifier.fillMaxWidth().height(height + 6.dp)) {
        val filled = if (dark || frame?.quiet == true) room.piece else Color.White
        val s = density
        val w = (size.width / s - 6f) / total
        val h = height.value
        val knob = minOf(6f, h * 0.18f, w * 0.22f)
        withTransform({ if (rtl) scale(-1f, 1f); scale(s, s, Offset.Zero); translate(3f, 3f) }) {
            // from the last to the first: a piece's knob lies over the next one
            for (i in total - 1 downTo 0) {
                val p = jig(w, h, Edges(0, if (i < total - 1) 1 else 0, 0, if (i > 0) -1 else 0), knob, knob * 0.6f, w / 2, h / 2)
                withTransform({ translate(i * w, 0f) }) { piece(p, if (i < done) filled else room.paint, 3f, room.onPaint) }
            }
        }
    }
}
