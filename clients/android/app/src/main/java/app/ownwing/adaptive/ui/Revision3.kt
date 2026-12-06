package app.ownwing.adaptive.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isAltPressed
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.nativeKeyCode
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.ownwing.adaptive.Shortcuts
import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.expr.Evaluator
import app.ownwing.adaptive.expr.Values
import app.ownwing.adaptive.model.Phase
import app.ownwing.adaptive.model.ScreenModel

// --- keyboard shortcuts (README § 4.4) ----------------------------------------------------------

/** The shortcuts of one screen: the controls and the document register theirs, [onKeyEvent] runs the one a key press makes. */
class ShortcutRouter {
    private class Entry(val id: Any, val parse: Shortcuts.Parse.Ok, val enabled: () -> Boolean, val run: () -> Unit)
    private val entries = ArrayList<Entry>()
    private val matcher = Shortcuts.Matcher<() -> Unit> { entries.filter { it.enabled() }.map { it.parse to it.run } }

    /** [keys] as an author wrote them for [id]; a refused or empty shortcut is ignored. Replaces what [id] had. */
    fun set(id: Any, keys: String?, enabled: () -> Boolean = { true }, run: () -> Unit) {
        entries.removeAll { it.id == id }
        val p = keys?.let { Shortcuts.parse(it) } as? Shortcuts.Parse.Ok ?: return
        entries += Entry(id, p, enabled, run)
    }

    fun remove(id: Any) { entries.removeAll { it.id == id } }

    fun onKeyEvent(e: KeyEvent, textFocus: Boolean): Boolean {
        if (e.type != KeyEventType.KeyDown) return false
        val name = keyName(e.key) ?: return false
        val out = matcher.feed(Shortcuts.Press(name, e.isCtrlPressed, e.isAltPressed, e.isShiftPressed), System.currentTimeMillis(), textFocus)
        out.fired?.invoke()
        return out.consumed
    }

    companion object {
        fun keyName(k: Key): String? = when (k) {
            Key.Enter, Key.NumPadEnter -> "enter"; Key.Escape -> "escape"; Key.Spacebar -> "space"; Key.Backspace -> "backspace"; Key.Delete -> "delete"
            Key.DirectionUp -> "up"; Key.DirectionDown -> "down"; Key.DirectionLeft -> "left"; Key.DirectionRight -> "right"
            Key.Slash -> "slash"; Key.Period -> "period"; Key.Comma -> "comma"
            Key.F1 -> "f1"; Key.F2 -> "f2"; Key.F3 -> "f3"; Key.F4 -> "f4"; Key.F5 -> "f5"; Key.F6 -> "f6"
            Key.F7 -> "f7"; Key.F8 -> "f8"; Key.F9 -> "f9"; Key.F10 -> "f10"; Key.F11 -> "f11"; Key.F12 -> "f12"
            else -> {
                val c = k.nativeKeyCode
                when (c) {
                    in android.view.KeyEvent.KEYCODE_A..android.view.KeyEvent.KEYCODE_Z -> ('a' + (c - android.view.KeyEvent.KEYCODE_A)).toString()
                    in android.view.KeyEvent.KEYCODE_0..android.view.KeyEvent.KEYCODE_9 -> ('0' + (c - android.view.KeyEvent.KEYCODE_0)).toString()
                    else -> null
                }
            }
        }
    }
}

/** The screen's key handling: runs [host]'s shortcuts. */
fun Modifier.shortcutKeys(host: ScreenHostImpl): Modifier = onPreviewKeyEvent { host.shortcuts.onKeyEvent(it, host.textFocus) }

/** A text field tells the screen it has focus, so a shortcut without a modifier waits. */
fun Modifier.trackTextFocus(host: ScreenHost): Modifier = (host as? ScreenHostImpl)?.let { h -> onFocusChanged { h.textFocus = it.isFocused } } ?: this

/** A control's shortcut (`button`, a toolbar item, a menu item): registered while it is composed. */
@Composable
fun RegisterShortcut(host: ScreenHost, id: Any, keys: String?, enabled: () -> Boolean = { true }, run: () -> Unit) {
    val h = host as? ScreenHostImpl ?: return
    val latest by androidx.compose.runtime.rememberUpdatedState(run)
    val en by androidx.compose.runtime.rememberUpdatedState(enabled)
    DisposableEffect(id, keys) { h.shortcuts.set(id, keys, { en() }) { latest() }; onDispose { h.shortcuts.remove(id) } }
}

// --- toolbar badge (README § 4.4) ----------------------------------------------------------------

/** What a toolbar `badge` shows: null for none, "" for a dot, else its text ("99+" from 100). */
fun badgeText(v: Any?): String? = when (v) {
    null, false -> null
    true -> ""
    is Double -> if (v > 0) (if (v >= 100) "99+" else Values.str(Math.floor(v))) else null
    is String -> v.takeIf { it.isNotEmpty() }?.let { s -> s.take(3) }
    else -> null
}

/** [content] with the badge on it; part of the item's spoken label ("Inbox, 3"). */
@Composable
fun WithBadge(badge: String?, label: String, content: @Composable () -> Unit) {
    if (badge == null) { content(); return }
    BadgedBox(
        badge = { if (badge.isEmpty()) Badge() else Badge { Text(badge) } },
        modifier = Modifier.semantics(mergeDescendants = true) { contentDescription = if (badge.isEmpty()) label else "$label, $badge" },
    ) { content() }
}

// --- counting numbers (README § 4.12.6) ----------------------------------------------------------

/** `text.count`: the number shown with `formatNumber`, counting from the old value to the new over `duration` ms (default 600) with an ease-out. */
@Composable
fun CountingText(count: Map<*, *>, ctx: Ctx, style: TextStyle, align: TextAlign, lines: Int) {
    val value = (count["value"] as? Double) ?: 0.0
    val format = count["format"] as? Map<*, *> ?: emptyMap<String, Any?>()
    val duration = ((count["duration"] as? Double) ?: 600.0).coerceIn(0.0, 2000.0).toInt()
    val reduced = ctx.model.env.reducedMotion.value
    fun fmt(v: Double): String = Evaluator.evaluate("formatNumber(v, f)", mapOf("v" to v, "f" to format), ctx.model.env).value as? String ?: Values.str(v)
    val shown = remember { Animatable(value.toFloat()) }
    var first by remember { mutableStateOf(true) }
    LaunchedEffect(value, duration, reduced) {
        if (first) { first = false; shown.snapTo(value.toFloat()); return@LaunchedEffect }
        if (reduced || duration == 0) shown.snapTo(value.toFloat()) else shown.animateTo(value.toFloat(), tween(duration, easing = FastOutSlowInEasing))
    }
    val final = fmt(value)
    Text(
        if (shown.isRunning) fmt(shown.value.toDouble()) else final, style = style, textAlign = align, maxLines = lines, overflow = TextOverflow.Ellipsis,
        modifier = Modifier.semantics { contentDescription = final },
    )
}

// --- the accessory (README § 2.1) -----------------------------------------------------------------

/**
 * The extension's accessory: a pill above the navigation bar, one line (at most 52 dp, clipped), hidden when it draws nothing
 * (its `body`'s `if` falsy, a `repeat` with no items) or its document failed.
 */
@Composable
fun AccessoryPill(accessory: AccessoryHost) {
    val model = accessory.model
    val ready = model.phase as? Phase.Ready ?: return
    val ctx = Ctx(accessory.host, model.root)
    val body = ready.doc.body
    val draws = !(body.has("if") && !Values.truthy(ctx.p(body, "if"))) && !(body.type == "repeat" && expand(listOf(body), ctx).isEmpty()) &&
        !(body.type == "if" && !Values.truthy(ctx.p(body, "cond")) && body.block("else") == null)
    if (!draws) return
    // the phone's gutter (16) from the sides, 8 from what is below; inside, the pill's own inset (`sm`, 8) as on the web
    // and the iPhone, 44 to 52 tall; the document spaces its parts
    Box(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp).semantics { isTraversalGroup = true }, contentAlignment = Alignment.Center) {
        Surface(Modifier.fillMaxWidth(), shape = RoundedCornerShape(50), color = MaterialTheme.colorScheme.surfaceContainerHigh, tonalElevation = 3.dp, shadowElevation = 2.dp) {
            Box(Modifier.fillMaxWidth().heightIn(min = 44.dp, max = 52.dp).clipToBounds().padding(horizontal = 8.dp), contentAlignment = Alignment.CenterStart, propagateMinConstraints = true) { RenderBlock(body, ctx, Modifier.fillMaxWidth()) }
        }
    }
}

/** The accessory's screen model and the host its actions run through (`navigate` pushes on the screen on top, `back` does nothing). */
class AccessoryHost(val model: ScreenModel, val host: ScreenHostImpl)

/** The screen's accessory, for a `tabs` body to draw above its navigation bar as iOS's tab view does (null elsewhere: the
 * screen's own bottom slot draws it). */
val LocalAccessory = androidx.compose.runtime.compositionLocalOf<AccessoryHost?> { null }
