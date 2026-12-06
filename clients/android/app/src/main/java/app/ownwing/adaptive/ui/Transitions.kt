package app.ownwing.adaptive.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** How long a block takes to enter or leave (README § 4.1 `transition`). */
const val TRANSITION_MS = 250

/** True while a block that left the document is drawn once more, fading out: its [Frame] plays the leave. */
val LocalLeaving = compositionLocalOf { false }

/** The look of a block at [p] (0 = away, 1 = shown) for `opacity`, `scale` and `slide`; `none` is always shown. */
object TransitionMath {
    fun active(kind: String?): Boolean = kind == "opacity" || kind == "scale" || kind == "slide"
    fun alpha(kind: String, p: Float): Float = when (kind) { "opacity", "slide" -> p; else -> 1f }
    fun scale(kind: String, p: Float): Float = if (kind == "scale") p else 1f
    /** `slide` comes from the bottom edge: a share of the block's height. */
    fun slide(kind: String, p: Float): Float = if (kind == "slide") 1f - p else 0f
}

/** Enter (from the first frame) and leave (while [LocalLeaving]) of a block with a `transition`. */
@Composable
fun Modifier.blockTransition(kind: String?, reducedMotion: Boolean): Modifier {
    if (!TransitionMath.active(kind) || reducedMotion) return this
    val k = kind!!
    val leaving = LocalLeaving.current
    val progress = remember { Animatable(0f) }
    LaunchedEffect(leaving) { progress.animateTo(if (leaving) 0f else 1f, tween(TRANSITION_MS, easing = FastOutSlowInEasing)) }
    return this.graphicsLayer {
        val p = progress.value
        alpha = TransitionMath.alpha(k, p)
        val s = TransitionMath.scale(k, p)
        scaleX = s; scaleY = s
        translationY = TransitionMath.slide(k, p) * size.height
    }
}

/** Where the items that left go back so they can play their `transition` out (README § 4.1). */
object LeavingMath {
    /** [now] with each key of [leaving] put back right after the key that stood before it in [order] (the last output), flagged true. */
    fun <K> merge(order: List<K>, now: List<K>, leaving: Set<K>): List<Pair<K, Boolean>> {
        val out = now.mapTo(ArrayList<Pair<K, Boolean>>()) { it to false }
        for ((i, k) in order.withIndex()) {
            if (k !in leaving || out.any { it.first == k }) continue
            var at = 0
            for (j in i - 1 downTo 0) { val idx = out.indexOfFirst { it.first == order[j] }; if (idx >= 0) { at = idx + 1; break } }
            out.add(at, k to true)
        }
        return out
    }
}

private class LeavingState {
    var real: List<Slot> = emptyList()
    var order: List<Any> = emptyList()
    val held = mutableStateMapOf<Any, Slot>()
}

/**
 * [slots] with the ones that just dropped out (a `repeat` item that went, a `switch` case that was
 * replaced) kept in place for one more transition when their block has a `transition`: they are
 * drawn leaving, then go. Without a `transition`, or with reduced motion, they simply go.
 */
@Composable
fun leavingSlots(slots: List<Slot>, ctx: Ctx): List<Slot> {
    val reduced = ctx.model.env.reducedMotion.value
    val st = remember { LeavingState() }
    val scope = rememberCoroutineScope()
    val now = slots.mapTo(HashSet()) { it.key }
    val gone = if (reduced) emptyList() else st.real.filter { it.key !in now && it.key !in st.held && TransitionMath.active(it.block["transition"] as? String) }
    val byKey = HashMap<Any, Slot>().apply { putAll(st.held); for (g in gone) put(g.key, g) }
    val leaving = byKey.keys.filter { it !in now }.toSet()
    val merged = if (leaving.isEmpty()) slots.map { it.key to false } else LeavingMath.merge(st.order, slots.map { it.key }, leaving)
    val live = slots.associateBy { it.key }
    val out = if (leaving.isEmpty()) slots else merged.map { (k, l) -> if (l) byKey.getValue(k).let { Slot(it.block, it.ctx.asLeaving(), it.key) } else live.getValue(k) }
    SideEffect {
        st.real = slots
        st.order = merged.map { it.first }
        if (gone.isNotEmpty()) {
            for (g in gone) st.held[g.key] = g
            scope.launch { delay(TRANSITION_MS.toLong()); for (g in gone) st.held.remove(g.key) }
        }
    }
    // one that came back meanwhile is no longer held
    SideEffect { for (k in now) st.held.remove(k) }
    return out
}

/**
 * Draws [content] while [visible]; when it turns false the content stays one more transition
 * (drawn with [LocalLeaving]) so its `transition` plays out, then goes. Without a `transition`
 * it simply comes and goes.
 */
@Composable
fun Presence(visible: Boolean, kind: String?, reducedMotion: Boolean, content: @Composable () -> Unit) {
    if (!TransitionMath.active(kind) || reducedMotion) { if (visible) content(); return }
    var shown by remember { mutableStateOf(visible) }
    var leaving by remember { mutableStateOf(false) }
    val last = remember { arrayOfNulls<@Composable () -> Unit>(1) }
    if (visible) last[0] = content
    LaunchedEffect(visible) {
        if (visible) { leaving = false; shown = true }
        else if (shown) { leaving = true; delay(TRANSITION_MS.toLong()); shown = false; leaving = false }
    }
    if (visible || shown) CompositionLocalProvider(LocalLeaving provides (leaving && !visible)) { (if (visible) content else last[0])?.invoke() }
}

/** A value of an `absolute` child's `frame` that animates to each new target while a spec is on (README § 5.3: the frame is animatable). */
class AnimatedValue {
    private var anim: Animatable<Float, androidx.compose.animation.core.AnimationVector1D>? = null
    private var target: Float? = null

    /** The value to lay out with now: [v] itself with no [spec]; else the animation's current step toward [v]. */
    fun at(v: Double?, spec: AnimationSpec<Float>?, scope: CoroutineScope): Double? {
        if (v == null) { anim = null; target = null; return null }
        val f = v.toFloat()
        val a = anim
        if (a == null) { anim = Animatable(f); target = f; return v }
        if (target == f) return if (spec != null && a.isRunning) a.value.toDouble() else v
        target = f
        if (spec == null) { scope.launch { a.snapTo(f) }; return v }
        scope.launch { a.animateTo(f, spec) }
        return a.value.toDouble()
    }
}

class AnimatedFrame {
    val x = AnimatedValue(); val y = AnimatedValue(); val w = AnimatedValue(); val h = AnimatedValue()
    fun at(r: FrameRect, spec: AnimationSpec<Float>?, scope: CoroutineScope) = FrameRect(x.at(r.x, spec, scope), y.at(r.y, spec, scope), w.at(r.width, spec, scope), h.at(r.height, spec, scope))
}

/** True where nothing native can run (an IDE preview, a Paparazzi picture): players and maps draw a still stand-in. */
val LocalPreview = compositionLocalOf { false }

/** A still picture of lists and scrolls at their end (the screenshot tests): what the bars over them leave to see. */
val LocalStartAtEnd = compositionLocalOf { false }

@Composable
fun isPreview(): Boolean = LocalPreview.current || androidx.compose.ui.platform.LocalInspectionMode.current
