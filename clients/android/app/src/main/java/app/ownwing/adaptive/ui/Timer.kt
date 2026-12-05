package app.ownwing.adaptive.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.repeatOnLifecycle
import app.ownwing.adaptive.Durations
import app.ownwing.adaptive.TimerMath
import app.ownwing.adaptive.TimerSpec
import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.expr.CldrHolder
import app.ownwing.adaptive.expr.instantMillis
import app.ownwing.core.t
import kotlinx.coroutines.delay

/**
 * `timer` (README § 4.7): the text is computed from the device's clock at each tick, never counted up, so there is no drift.
 * A `LaunchedEffect` sleeps to the next whole wall-clock second at which the text changes (while the app is on screen); the
 * inputs are expressions, read again when composing, so a data refresh is picked up at once.
 */
@Composable
fun TimerBlock(b: Block, ctx: Ctx) {
    val p = palette()
    val env = ctx.model.env
    val locale = env["locale"] as? String ?: "en-US"
    val cldr = CldrHolder.cldr ?: return
    val countdown = b.has("until")
    val spec = TimerSpec(
        countdown = countdown,
        at = instantMillis(ctx.p(b, if (countdown) "until" else "since"), env),
        running = if (b.has("running")) ctx.bool(b, "running", true) else true,
        base = ctx.num(b, "base") ?: 0.0,
    )
    val format = ctx.str(b, "format")?.takeIf { it in Durations.FORMATS } ?: "auto"
    val preview = isPreview()
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    if (preview) now = Fixed.now(env["now"])
    val specNow by rememberUpdatedState(spec)
    val lifecycle = if (preview) null else LocalLifecycleOwner.current.lifecycle
    if (lifecycle != null) LaunchedEffect(spec, format, lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (true) {
                val t = System.currentTimeMillis()
                now = t
                val next = TimerMath.nextChange(specNow, t, format) ?: break
                delay(Math.max(1L, next - System.currentTimeMillis()))
            }
        }
    }
    val text = TimerMath.text(spec, now, format, locale, cldr) ?: ""
    val base = Tokens.text(ctx.str(b, "style"))
    val style = base.copy(
        color = ctx.textColor(b, "color", p, p.onSurface)!!,
        fontWeight = Tokens.weight(ctx.p(b, "weight")) ?: base.fontWeight,
        fontFeatureSettings = "tnum",
    )
    val align = when (ctx.str(b, "align")) { "center" -> TextAlign.Center; "end" -> TextAlign.End; else -> TextAlign.Start }
    val label = ((b["a11y"] as? Map<*, *>)?.get("label"))?.let { ctx.v(it) as? String }
    val valueOverride = ((b["a11y"] as? Map<*, *>)?.get("value"))?.let { ctx.v(it) as? String }
    // one element, never a live region: read when focused. Its words are made when the accessibility tree asks (from the clock then, not from state).
    // it takes the width only to align inside it: at the start it wraps its text, so a row's other blocks (an accessory's buttons) keep their room
    val wide = if (align == TextAlign.Start) Modifier else Modifier.fillMaxWidth()
    Box(
        wide.semantics(mergeDescendants = true) {
            val at = System.currentTimeMillis()
            val shown = TimerMath.shown(specNow, at, format)
            val words = valueOverride ?: spoken(shown, locale)
            val paused = if (specNow.running) null else t("android.adaptive.timer_paused", "paused")
            contentDescription = listOfNotNull(label, words, paused).joinToString(", ")
        },
    ) {
        Text(text, style = style, textAlign = align, maxLines = 1, modifier = wide.clearAndSetSemantics { })
    }
}

internal object Fixed {
    fun now(x: Any?): Long = (app.ownwing.adaptive.expr.Dates.parse(x) as? app.ownwing.adaptive.expr.Dates.Parsed.Instant)?.ms ?: System.currentTimeMillis()
}

/** "1 hour, 5 minutes, 9 seconds" in the person's language (ICU's WIDE measure format). */
private fun spoken(ms: Double, locale: String): String {
    val secs = Math.floor(Math.max(0.0, ms) / 1000).toLong()
    return CldrHolder.cldr?.spokenDuration(secs / 3600, (secs / 60) % 60, secs % 60, locale) ?: ""
}
