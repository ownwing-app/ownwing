package app.ownwing.adaptive.ui

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.PointerInputScope
import kotlinx.coroutines.withTimeoutOrNull

/** README § 4.6: `onLongPress` runs after 500 ms (the system's long press is 400; a screen feels the same on every platform). */
const val LONG_PRESS_MS = 500L

/** What became of a pointer that went down: held for the time, let go in place, or taken (moved off, consumed, cancelled). */
sealed interface Hold {
    data object Held : Hold
    class Released(val up: PointerInputChange) : Hold
    data object Cancelled : Hold
}

suspend fun AwaitPointerEventScope.awaitHold(down: PointerInputChange, ms: Long = LONG_PRESS_MS): Hold {
    val slop = viewConfiguration.touchSlop
    val ended: Hold? = withTimeoutOrNull(ms) {
        var result: Hold = Hold.Cancelled
        while (true) {
            val ev = awaitPointerEvent()
            val ch = ev.changes.firstOrNull { it.id == down.id } ?: break
            if (ch.isConsumed) break
            if (!ch.pressed) { result = Hold.Released(ch); break }
            if ((ch.position - down.position).getDistance() > slop) break
        }
        result
    }
    return ended ?: Hold.Held
}

/** A tap, and a long press at [ms]; with no [onLong] a long hold is still a tap on release. */
suspend fun PointerInputScope.detectTapOrLongPress(onTap: ((Offset) -> Unit)?, onLong: ((Offset) -> Unit)?, ms: Long = LONG_PRESS_MS) {
    awaitEachGesture {
        val down = awaitFirstDown()
        when (val h = awaitHold(down, ms)) {
            is Hold.Released -> { h.up.consume(); onTap?.invoke(h.up.position) }
            Hold.Cancelled -> {}
            Hold.Held -> if (onLong != null) {
                onLong(down.position)
                waitForUpOrCancellation()?.consume()
            } else {
                val up = waitForUpOrCancellation()
                if (up != null) { up.consume(); onTap?.invoke(up.position) }
            }
        }
    }
}
