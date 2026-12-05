package app.ownwing.adaptive.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.ownwing.adaptive.ActionEval
import app.ownwing.adaptive.ActionHost
import app.ownwing.adaptive.ActionRunner
import app.ownwing.adaptive.FrameBudget
import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.expr.Evaluator
import app.ownwing.adaptive.expr.Values
import app.ownwing.adaptive.model.Scope
import app.ownwing.adaptive.model.ScreenModel
import app.ownwing.adaptive.model.Warnings
import androidx.compose.material3.ColorScheme

/** What the renderer asks of the screen it draws in: the action host plus the pieces only the UI layer has. */
interface ScreenHost : ActionHost {
    val model: ScreenModel
    val accent: Color?
    val appName: String
    /** Update the app: the store page of this build. */
    fun update()
    /** The screen's state of an open `menu`, alert and so on lives in the composables; a host only runs actions. */
    fun launch(block: suspend () -> Unit)
    /** Starts at once, on the UI thread, until the first real wait (a `set` in a drag's `change` lands in this frame). */
    fun launchNow(block: suspend () -> Unit)
    val animation: AnimationBus
    /** The install's own basemap for `map` blocks; null where the install has none. */
    val basemap: Basemap?
}

/** The animation an action asked for (`set` with `animate`): blocks animate their visual properties with it for a moment. */
class AnimationBus {
    var spec: Map<String, Any?>? by androidx.compose.runtime.mutableStateOf<Map<String, Any?>?>(null)
}

/**
 * The scope an expression is evaluated in, plus the palette and the host: passed down the blocks;
 * a `repeat`, a form or an `absolute` makes a child with more names (`item`, `form`, `box`).
 */
@Immutable
class Ctx(val host: ScreenHost, val scope: Scope, val inAbsolute: Boolean = false, val inForm: FormState? = null, val leaving: Boolean = false) {
    val model: ScreenModel get() = host.model

    fun child(vars: Map<String, Any?>) = Ctx(host, scope.with(vars), inAbsolute, inForm)
    fun child(vararg pairs: Pair<String, Any?>) = child(mapOf(*pairs))
    /** The same, for a block that was dropped and plays its `transition` out. */
    fun asLeaving() = Ctx(host, scope, inAbsolute, inForm, true)
    fun inAbsolute(box: Map<String, Any?>) = Ctx(host, scope.with("box" to box), true, inForm)
    fun inForm(f: FormState) = Ctx(host, scope.with("form" to f.values), inAbsolute, f)

    /** An expression's value; a string that doesn't start with `=` is itself; lists and maps are evaluated inside. */
    fun v(x: Any?): Any? = when (x) {
        is String -> if (x.startsWith("=")) eval(x.substring(1)) else x
        is List<*> -> x.map { v(it) }
        is Map<*, *> -> LinkedHashMap<String, Any?>().also { m -> for ((k, e) in x) m[k as String] = v(e) }
        else -> x
    }

    fun eval(src: String, extra: Map<String, Any?> = emptyMap()): Any? {
        val s = if (extra.isEmpty()) scope else scope.with(extra)
        // the repeat's item and index are what tell one cell's expression from another's
        var variant = 0
        var sc: Scope? = scope
        while (sc?.parent != null) { variant = 31 * variant + sc.vars.hashCode(); sc = sc.parent }  // not the root: the whole document
        return FrameBudget.main.run(src, variant) {
            val r = Evaluator.evaluate(src, s, model.env)
            if (r.warnings.isNotEmpty()) Warnings.log(src, r.warnings)
            r.value
        }
    }

    /** A property by key, evaluated. */
    fun p(b: Block, key: String): Any? = if (b.has(key)) v(b[key]) else null

    fun str(b: Block, key: String): String? = when (val x = p(b, key)) { null -> null; is String -> x; else -> Values.str(x) }
    fun bool(b: Block, key: String, default: Boolean = false): Boolean = when (val x = p(b, key)) { null -> default; is Boolean -> x; else -> Values.truthy(x) }
    fun num(b: Block, key: String): Double? = p(b, key) as? Double
    fun int(b: Block, key: String, default: Int): Int = (p(b, key) as? Double)?.toInt() ?: default

    fun color(b: Block, key: String, p: ColorScheme, default: Color? = null): Color? = Tokens.color(p(b, key), p, host.accent) ?: default

    /** A colour drawn as text or a glyph: the `accent` token becomes its text variant (4.5:1; `AccentText`); fills use `color`. */
    fun textColor(b: Block, key: String, p: ColorScheme, default: Color? = null): Color? =
        if (p(b, key) == "accent") p.primary else color(b, key, p, default)

    /** Runs a block's gesture or control actions in the background. */
    fun runner() = ActionRunner(host, ActionEval { x, extra -> if (extra.isEmpty()) v(x) else child(extra).v(x) })

    fun run(actions: Any?, extra: Map<String, Any?> = emptyMap()) {
        if (actions == null) return
        val r = runner()
        host.launch { r.run(actions, extra) }
    }

    fun runNow(actions: Any?, extra: Map<String, Any?> = emptyMap()) {
        if (actions == null) return
        val r = runner()
        host.launchNow { r.run(actions, extra) }
    }

    fun space(b: Block, key: String, default: Dp): Dp = Tokens.space(p(b, key)) ?: default
}

val LocalAnimation = compositionLocalOf<AnimationBus?> { null }

/** The size classes and measures of the screen the document is drawn in. */
@Composable
fun dpOrNull(v: Any?): Dp? = (v as? Double)?.dp
