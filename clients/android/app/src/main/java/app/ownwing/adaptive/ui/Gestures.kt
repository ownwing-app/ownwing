package app.ownwing.adaptive.ui

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import app.ownwing.adaptive.doc.Block

/** The nearest `absolute` ancestor's coordinates: gesture positions are reported in them (README § 4.6). */
val LocalAbsolute = compositionLocalOf<State<LayoutCoordinates?>?> { null }

/** The axes of the scroll views around a block: a drag on a scroll's axis starts only after a long press. */
val LocalScrollAxes = compositionLocalOf { ScrollAxes.None }

enum class ScrollAxes { None, Vertical, Horizontal, Both;
    fun conflicts(dragAxis: String) = when (this) { None -> false; Both -> true; Vertical -> dragAxis != "x"; Horizontal -> dragAxis != "y" }
}

private class Hit(var coords: LayoutCoordinates?)

/** `onTap`, `onLongPress`, `onDrag`, `onPinch` of a block (README § 4.6). */
@Composable
fun Modifier.blockGestures(b: Block, ctx: Ctx, hasMenu: Boolean, onMenu: () -> Unit, dragging: (Boolean) -> Unit): Modifier {
    val tap = b["onTap"]
    val long = b["onLongPress"]
    val drag = b["onDrag"] as? Map<*, *>
    val pinch = b["onPinch"] as? Map<*, *>
    if (tap == null && long == null && drag == null && pinch == null && !hasMenu) return this
    val disabled = ctx.bool(b, "disabled")
    if (disabled) return this
    val density = LocalDensity.current.density
    val abs = LocalAbsolute.current
    val axes = LocalScrollAxes.current
    var coords by remember { mutableStateOf<LayoutCoordinates?>(null) }
    val c = rememberUpdatedState(ctx)
    val menuCb = rememberUpdatedState(onMenu)
    val dragCb = rememberUpdatedState(dragging)

    /** A point in the block's coordinates → the `absolute` ancestor's (else the block's own), in points. */
    fun point(local: Offset): Pair<Double, Double> {
        val a = abs?.value
        val me = coords
        val p = if (a != null && me != null && a.isAttached && me.isAttached) a.localPositionOf(me, local) else local
        return (p.x / density).toDouble() to (p.y / density).toDouble()
    }

    var m = this.onGloballyPositioned { coords = it }
    if (tap != null || long != null || hasMenu) {
        m = m.pointerInput(tap != null, long != null, hasMenu) {
            detectTapOrLongPress(
                onTap = if (tap != null) { off -> val (x, y) = point(off); c.value.runNow(c.value.block(b, "onTap"), mapOf("event" to mapOf("x" to x, "y" to y))) } else null,
                onLong = if (long != null || hasMenu) { off ->
                    if (long != null) { val (x, y) = point(off); c.value.runNow(c.value.block(b, "onLongPress"), mapOf("event" to mapOf("x" to x, "y" to y))) }
                    if (hasMenu) menuCb.value()
                } else null,
            )
        }
    }
    if (drag != null) {
        val axis = c.value.v(drag["axis"]) as? String ?: "both"
        val minDistance = ((c.value.v(drag["minDistance"]) as? Double) ?: 8.0) * density
        val long = (c.value.v(drag["activation"]) as? String) == "longPress" || axes.conflicts(axis)
        m = m.pointerInput(axis, long) {
            awaitEachGesture {
                val down = awaitFirstDown(requireUnconsumed = false)
                var origin = down.position
                if (long) {
                    if (awaitHold(down) !is Hold.Held) return@awaitEachGesture
                    origin = down.position
                } else {
                    // wait for the pointer to travel minDistance along the axis
                    var moved = Offset.Zero
                    while (true) {
                        val ev = awaitPointerEvent(PointerEventPass.Main)
                        val ch = ev.changes.firstOrNull { it.id == down.id } ?: return@awaitEachGesture
                        if (ch.isConsumed || !ch.pressed) return@awaitEachGesture
                        moved = ch.position - down.position
                        val ax = Math.abs(moved.x); val ay = Math.abs(moved.y)
                        val reached = when (axis) { "x" -> ax >= minDistance && ax > ay; "y" -> ay >= minDistance && ay > ax; else -> Math.hypot(ax.toDouble(), ay.toDouble()) >= minDistance }
                        if (reached) { ch.consume(); break }
                        // the other way on a one-axis drag: not for us (a scroll's)
                        if ((axis == "x" && ay >= minDistance && ay > ax) || (axis == "y" && ax >= minDistance && ax > ay)) return@awaitEachGesture
                    }
                }
                val tracker = VelocityTracker()
                fun event(pos: Offset): MutableMap<String, Any?> {
                    val d = pos - origin
                    val (x, y) = point(pos)
                    return linkedMapOf("dx" to (d.x / density).toDouble().let { if (axis == "y") 0.0 else it }, "dy" to (d.y / density).toDouble().let { if (axis == "x") 0.0 else it }, "x" to x, "y" to y)
                }
                dragCb.value(true)
                val cur = c.value
                val d = (cur.block(b, "onDrag") as? Map<*, *>)
                cur.runNow(d?.get("start"), mapOf("event" to event(origin)))
                var last = origin
                var ended = false
                try {
                    while (true) {
                        val ev = awaitPointerEvent(PointerEventPass.Main)
                        val ch = ev.changes.firstOrNull { it.id == down.id }
                        if (ch == null) { c.value.runNow(d?.get("cancel"), mapOf("event" to event(last))); return@awaitEachGesture }
                        if (!ch.pressed) {
                            val v = tracker.calculateVelocity()
                            val e = event(ch.position)
                            e["vx"] = (v.x / density).toDouble(); e["vy"] = (v.y / density).toDouble()
                            ended = true
                            c.value.runNow(d?.get("end"), mapOf("event" to e))
                            ch.consume()
                            return@awaitEachGesture
                        }
                        if (ch.isConsumed && ch.positionChange() == Offset.Zero && false) { c.value.runNow(d?.get("cancel"), mapOf("event" to event(last))); return@awaitEachGesture }
                        tracker.addPosition(ch.uptimeMillis, ch.position)
                        last = ch.position
                        c.value.runNow(d?.get("change"), mapOf("event" to event(ch.position)))
                        ch.consume()
                    }
                } finally {
                    if (!ended) { /* the system took the gesture: `cancel` ran above or the scope was cancelled */ }
                    dragCb.value(false)
                }
            }
        }
    }
    if (pinch != null) {
        m = m.pointerInput(Unit) {
            awaitEachGesture {
                awaitFirstDown(requireUnconsumed = false)
                var scale = 1f
                var centre = Offset.Zero
                var active = false
                val p = c.value.block(b, "onPinch") as? Map<*, *>
                do {
                    val ev = awaitPointerEvent()
                    if (ev.changes.count { it.pressed } >= 2) {
                        val z = ev.calculateZoom()
                        centre = ev.calculateCentroid()
                        if (z != 1f) {
                            scale *= z
                            active = true
                            val (x, y) = point(centre)
                            c.value.runNow(p?.get("change"), mapOf("event" to mapOf("scale" to scale.toDouble(), "x" to x, "y" to y)))
                            ev.changes.forEach { it.consume() }
                        }
                    }
                } while (ev.changes.any { it.pressed })
                if (active) { val (x, y) = point(centre); c.value.runNow(p?.get("end"), mapOf("event" to mapOf("scale" to scale.toDouble(), "x" to x, "y" to y))) }
            }
        }
    }
    return m
}

/** The block's property as the document sent it, for an action that is evaluated when it runs. */
internal fun Ctx.block(b: Block, key: String): Any? = b[key]
