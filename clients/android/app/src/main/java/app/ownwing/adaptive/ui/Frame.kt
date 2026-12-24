package app.ownwing.adaptive.ui

import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import app.ownwing.ui.DropdownMenu
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.layoutId
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.expr.Values
import kotlin.math.roundToInt

/** An animation as the document says it (README § 3, Animation) in Compose. */
fun animationSpec(a: Any?, reducedMotion: Boolean): AnimationSpec<Float>? {
    val m = a as? Map<*, *> ?: return null
    val type = m["type"] as? String ?: return null
    if (type == "none" || reducedMotion) return null
    val duration = ((m["duration"] as? Double) ?: 300.0).coerceIn(0.0, 2000.0).toInt()
    val bounce = ((m["bounce"] as? Double) ?: 0.0).coerceIn(0.0, 1.0).toFloat()
    return when (type) {
        "spring" -> {
            val w = 2 * Math.PI / (Math.max(duration, 50) / 1000.0)
            spring(dampingRatio = 1f - bounce, stiffness = (w * w).toFloat().coerceIn(Spring.StiffnessVeryLow, 20000f))
        }
        "ease" -> tween(duration, easing = FastOutSlowInEasing)
        "linear" -> tween(duration, easing = LinearEasing)
        else -> null
    }
}

@Composable
fun animF(target: Float, spec: AnimationSpec<Float>?): Float = if (spec == null) target else animateFloatAsState(target, spec, label = "adaptive").value

/** A child of `absolute`: where it sits, evaluated when laid out (so a drag only re-runs layout). */
class FrameData(val frame: (boxW: Double, boxH: Double) -> FrameRect?, val z: () -> Float)
class FrameRect(val x: Double?, val y: Double?, val width: Double?, val height: Double?)

fun shapeOf(b: Block, ctx: Ctx): Shape? {
    val r = Tokens.radius(ctx.p(b, "cornerRadius")) ?: return null
    return if (r >= 900.dp) RoundedCornerShape(percent = 50) else RoundedCornerShape(r)
}

/** The common properties of every block (README § 4.1), drawn around [content]. */
@Composable
fun Frame(b: Block, ctx: Ctx, modifier: Modifier, content: @Composable () -> Unit) {
    val p = palette()
    val accent = ctx.host.accent
    val dir = LocalLayoutDirection.current
    val density = LocalDensity.current
    val reduced = ctx.model.env.reducedMotion.value
    val blockAnim = if (b.has("animate")) animationSpec(ctx.v(b["animate"]), reduced) else null
    val spec = blockAnim ?: animationSpec(ctx.host.animation.spec, reduced)
    var dragging by remember { mutableStateOf(false) }
    var menuOpen by remember { mutableStateOf(false) }

    var m: Modifier = modifier
    val frameScope = androidx.compose.runtime.rememberCoroutineScope()
    val framer = remember { AnimatedFrame() }
    val specNow = androidx.compose.runtime.rememberUpdatedState(spec)
    if (ctx.inAbsolute && b.has("frame")) {
        val fr = b["frame"] as? Map<*, *>
        if (fr != null) {
            m = m.layoutId(FrameData(
                frame = { bw, bh ->
                    val c = ctx.child("box" to linkedMapOf<String, Any?>("width" to bw, "height" to bh))
                    framer.at(FrameRect(c.v(fr["x"]) as? Double, c.v(fr["y"]) as? Double, c.v(fr["width"]) as? Double, c.v(fr["height"]) as? Double), specNow.value, frameScope)
                },
                z = { (ctx.p(b, "zIndex") as? Double)?.toFloat() ?: 0f },
            ))
        }
    }
    // sizes
    val w = ctx.p(b, "width"); val h = ctx.p(b, "height")
    if (w == "fill") m = m.fillMaxWidth() else if (w is Double) m = m.width(w.dp)
    if (h == "fill") m = m.fillMaxHeight() else if (h is Double) m = m.height(h.dp)
    val maxW = if (b.type == "richtext") null else ctx.p(b, "maxWidth"); val maxH = ctx.p(b, "maxHeight")
    val minW = ctx.num(b, "minWidth"); val minH = ctx.num(b, "minHeight")
    if (minW != null || minH != null || maxW != null || maxH != null) {
        val mw = when (maxW) { is Double -> maxW.dp; "readable" -> Tokens.READABLE.dp; else -> Dp.Unspecified }
        val mh = when (maxH) { is Double -> maxH.dp; else -> Dp.Unspecified }
        m = m.sizeIn(minWidth = minW?.dp ?: Dp.Unspecified, minHeight = minH?.dp ?: Dp.Unspecified, maxWidth = mw, maxHeight = mh)
        if (maxW == "fill") m = m.fillMaxWidth()
    }
    ctx.num(b, "aspectRatio")?.takeIf { it > 0 }?.let { m = m.aspectRatio(it.toFloat()) }

    // visual only
    val opacity = animF((ctx.num(b, "opacity") ?: 1.0).toFloat().coerceIn(0f, 1f), spec)
    val disabled = ctx.bool(b, "disabled")
    val off = ctx.p(b, "offset") as? Map<*, *>
    val ox = animF(((off?.get("x") as? Double) ?: 0.0).toFloat(), spec)
    val oy = animF(((off?.get("y") as? Double) ?: 0.0).toFloat(), spec)
    val rot = animF((ctx.num(b, "rotation") ?: 0.0).toFloat(), spec)
    val sc = animF((ctx.num(b, "scale") ?: 1.0).toFloat(), spec)
    if (ox != 0f || oy != 0f) {
        val s = if (dir == androidx.compose.ui.unit.LayoutDirection.Rtl) -1 else 1
        m = m.offset { IntOffset((ox * density.density * s).roundToInt(), (oy * density.density).roundToInt()) }
    }
    if (opacity != 1f || disabled || rot != 0f || sc != 1f) {
        m = m.graphicsLayer { alpha = if (disabled) opacity * 0.4f else opacity; rotationZ = rot; scaleX = sc; scaleY = sc }
    }
    m = m.blockTransition(b["transition"] as? String, reduced)
    if (!ctx.inAbsolute) ctx.num(b, "zIndex")?.let { m = m.zIndex(it.toFloat()) }

    // background, corner radius, border, shadow, clip
    // (a button with its own background keeps a button's round ends, as on the web and the iPhone)
    val shape = shapeOf(b, ctx) ?: if (b.type == "button") androidx.compose.foundation.shape.CircleShape else androidx.compose.ui.graphics.RectangleShape
    val shadow = when (ctx.p(b, "shadow")) { "sm" -> 2.dp; "md" -> 6.dp; "lg" -> 14.dp; else -> 0.dp }
    if (shadow > 0.dp) m = m.shadow(shadow, shape, clip = false)
    val bg = ctx.fill(b, "background", p, dir == androidx.compose.ui.unit.LayoutDirection.Rtl)
    if (bg != null) { if (bg.solid != null) m = m.background(animColor(bg.solid, spec), shape) else m = m.fillBackground(bg, shape) }
    // the ink rule: a gradient background picks the ink of its whole subtree; a plain one ends it
    val ink = if (b.has("background")) bg?.ink() else LocalInk.current
    (ctx.p(b, "border") as? Map<*, *>)?.let { bd ->
        val bc = Tokens.color(bd["color"], p, accent) ?: Tokens.color("line", p, accent)!!
        m = m.border(((bd["width"] as? Double) ?: 1.0).dp, bc, shape)
    }
    if (ctx.bool(b, "clip")) m = m.clip(shape)

    // gestures, then the content inset
    val menu = b["menu"] as? List<*>
    if (b.has("id")) { val id = b["id"] as? String; val h = ctx.host as? ScreenHostImpl; if (id != null && h != null) m = m.androidx_target(id, h) }
    m = m.blockGestures(b, ctx, hasMenu = menu != null, onMenu = { menuOpen = true }, dragging = { dragging = it })
    m = m.blockSemantics(b, ctx, menu)
    Tokens.padding(ctx.p(b, "padding"), dir)?.let { m = m.padding(it) }

    Box(m, propagateMinConstraints = true) {
        CompositionLocalProvider(LocalLeaving provides false, LocalInk provides ink) { content() }
        if (menu != null) {
            DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) { MenuItems(menu, ctx) { menuOpen = false } }
        }
    }
}

@Composable
private fun animColor(c: androidx.compose.ui.graphics.Color, spec: AnimationSpec<Float>?): androidx.compose.ui.graphics.Color {
    if (spec == null) return c
    return androidx.compose.animation.animateColorAsState(c, label = "adaptive.colour").value
}

/** TalkBack and VoiceOver's words (README § 9). */
@Composable
fun Modifier.blockSemantics(b: Block, ctx: Ctx, menu: List<*>?): Modifier {
    val a = b["a11y"] as? Map<*, *>
    val tap = b["onTap"]
    val drag = b["onDrag"]
    if (a == null && tap == null && menu == null && drag == null) return this
    val label = (ctx.v(a?.get("label")) as? String)
    val hint = (ctx.v(a?.get("hint")) as? String)
    val value = (ctx.v(a?.get("value")) as? String)
    val hidden = ctx.v(a?.get("hidden")) == true
    val role = a?.get("role") as? String
    if (hidden) return this.clearAndSetSemantics { }
    val actions = ArrayList<CustomAccessibilityAction>()
    if (menu != null) flatMenu(menu, ctx).forEach { (l, act) -> actions += CustomAccessibilityAction(l) { ctx.run(act); true } }
    return this.semantics(mergeDescendants = label != null || tap != null) {
        if (label != null) contentDescription = label
        if (value != null) stateDescription = value
        when (role) { "header" -> heading(); "button" -> this.role = Role.Button; "link" -> this.role = Role.Button; "image" -> this.role = Role.Image; "toggle" -> this.role = Role.Switch }
        if (tap != null) onClick(label = hint) { ctx.run(tap, emptyMap()); true }
        if (actions.isNotEmpty()) customActions = actions
    }
}

fun flatMenu(items: List<*>, ctx: Ctx): List<Pair<String, Any?>> {
    val out = ArrayList<Pair<String, Any?>>()
    for (i in items) {
        val m = i as? Map<*, *> ?: continue
        if (m.containsKey("if") && !Values.truthy(ctx.v(m["if"]))) continue
        val label = ctx.v(m["label"]) as? String ?: continue
        val sub = m["items"] as? List<*>
        if (sub != null) out += flatMenu(sub, ctx) else if (m["action"] != null) out += label to m["action"]
    }
    return out
}

private fun Modifier.androidx_target(id: String, host: ScreenHostImpl): Modifier = this.onGloballyPositioned { host.targets[id] = it }
