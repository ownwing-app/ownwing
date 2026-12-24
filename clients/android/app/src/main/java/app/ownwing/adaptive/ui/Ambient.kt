package app.ownwing.adaptive.ui

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.view.WindowManager
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import app.ownwing.adaptive.AmbientShift
import app.ownwing.adaptive.AmbientSpec
import app.ownwing.adaptive.doc.ScreenDocument
import app.ownwing.core.t
import app.ownwing.ui.OwnWingTheme
import app.ownwing.ui.room
import kotlinx.coroutines.delay

/**
 * Whether an app's ambient screens are light (README § 2.3): they are dark by default, whatever the app's or the phone's
 * appearance; the sun or moon beside Close switches them, remembered on this device per app, and changes nothing else.
 * One state per app for the process, so the screen's `env.colorScheme` and its drawing agree.
 */
object AmbientLook {
    private val states = mutableMapOf<String, androidx.compose.runtime.MutableState<Boolean>>()
    private fun prefs(context: Context) = context.getSharedPreferences("ownwing.ambient", Context.MODE_PRIVATE)

    fun light(context: Context, app: String, preview: Boolean = false): androidx.compose.runtime.MutableState<Boolean> =
        states.getOrPut(app) { mutableStateOf(!preview && runCatching { prefs(context).getBoolean("light.$app", false) }.getOrDefault(false)) }

    /** Tests and previews: this app's ambient screens light or dark, on this device's memory only. */
    fun set(app: String, light: Boolean) {
        states.getOrPut(app) { mutableStateOf(light) }.value = light
    }

    fun flip(context: Context, app: String) {
        val s = light(context, app)
        s.value = !s.value
        runCatching { prefs(context).edit().putBoolean("light.$app", s.value).apply() }
    }
}

/** What the person did last on an ambient screen: read by its gesture loop, which outlives compositions. */
private class AmbientTouch {
    var last by mutableLongStateOf(0L)
    var dimmed by mutableStateOf(false)
    var closeShown by mutableStateOf(false)
}

private tailrec fun Context.activity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.activity()
    else -> null
}

/**
 * An ambient screen (README § 2.3): full screen with no chrome (the system bars hidden until a swipe), kept awake while in
 * front, on the canvas colour (true black in the dark appearance); the body dims after `dim` seconds without a touch (the
 * touch that wakes it reaches no block), moves a few points each minute against burn-in, and a touch shows a Close button
 * for three seconds. The back gesture closes it like any screen. The title stays for TalkBack.
 */
@Composable
fun AmbientScreen(spec: AmbientSpec, doc: ScreenDocument, title: String, ctx: Ctx, host: ScreenHostImpl, snackbar: SnackbarHostState, measure: Boolean, onClose: () -> Unit) {
    val preview = isPreview()
    val context = LocalContext.current
    val app = host.model.ext.id
    val light = AmbientLook.light(context, app, preview).value
    val view = LocalView.current
    if (!preview) DisposableEffect(view, spec.keepAwake) {
        val window = view.context.activity()?.window
        val bars = window?.let { WindowCompat.getInsetsController(it, view) }
        bars?.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        bars?.hide(WindowInsetsCompat.Type.systemBars())
        if (spec.keepAwake) window?.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        onDispose {
            bars?.show(WindowInsetsCompat.Type.systemBars())
            window?.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
    }
    val touch = remember { AmbientTouch().also { it.last = System.currentTimeMillis() } }
    // dims after `dim` seconds without a touch; each touch starts the wait again
    if (spec.dimSeconds > 0 && !preview) LaunchedEffect(touch.last) {
        touch.dimmed = false
        delay(spec.dimSeconds * 1000L)
        touch.dimmed = true
    }
    LaunchedEffect(touch.last, touch.closeShown) { if (touch.closeShown) { delay(AmbientSpec.CLOSE_MS); touch.closeShown = false } }
    // every minute, the next step of the burn-in cycle (from the wall clock, so it is the same on every device)
    var minute by remember { mutableLongStateOf(if (preview) Fixed.now(ctx.model.env["now"]) else System.currentTimeMillis()) }
    if (spec.shift && !preview) LaunchedEffect(Unit) {
        while (true) {
            minute = System.currentTimeMillis()
            delay(Math.max(1000L, AmbientShift.nextMove(minute) - System.currentTimeMillis()))
        }
    }
    // never mirrored: x points to the right edge in right-to-left too (README § 2.3), hence `absoluteOffset`
    val (dx, dy) = if (spec.shift) AmbientShift.at(minute) else 0.0 to 0.0
    val alpha by animateFloatAsState(if (touch.dimmed) AmbientSpec.DIMMED else 1f, tween(if (touch.dimmed) 1200 else 200), label = "ambient.dim")

    // its own appearance in the app's colour: dark (true black) unless switched to light
    OwnWingTheme(appearance = if (light) "light" else "dark") { MaterialTheme(MaterialTheme.colorScheme.let { if (light) it else it.copy(surface = Color.Black, background = Color.Black) }) {
        val paint = MaterialTheme.room.paint
        if (host.accent != paint) host.accent = paint
        Box(
            Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface).semantics { paneTitle = title }.pointerInput(touch) {
                awaitPointerEventScope {
                    var swallowing = false
                    while (true) {
                        // seen before the blocks: the touch that wakes a dimmed screen is kept from them
                        val e = awaitPointerEvent(PointerEventPass.Initial)
                        if (e.type == PointerEventType.Press) {
                            if (touch.dimmed) swallowing = true
                            touch.dimmed = false
                            touch.last = System.currentTimeMillis()
                            touch.closeShown = true
                        } else if (e.type == PointerEventType.Move && e.changes.none { it.pressed }) {
                            // a mouse moving over it shows the Close button too
                            touch.closeShown = true
                            touch.last = System.currentTimeMillis()
                        }
                        if (swallowing) e.changes.forEach { it.consume() }
                        if (e.changes.none { it.pressed }) swallowing = false
                    }
                }
            },
        ) {
            Box(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.displayCutout).absoluteOffset(dx.dp, dy.dp).graphicsLayer { this.alpha = alpha }) {
                ScreenBody(doc, ctx, host, measure = measure, chrome = false)
            }
            AnimatedVisibility(touch.closeShown, Modifier.align(Alignment.TopEnd).windowInsetsPadding(WindowInsets.displayCutout).padding(12.dp), enter = fadeIn(), exit = fadeOut()) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilledTonalIconButton(onClick = { AmbientLook.flip(context, app); touch.last = System.currentTimeMillis() }) {
                        Icon(AdaptiveIcons.of(if (light) "moon" else "sun"), if (light) t("android.adaptive.ambient.dark", "Dark") else t("android.adaptive.ambient.light", "Light"))
                    }
                    FilledTonalIconButton(onClick = onClose) { Icon(AdaptiveIcons.of("close"), t("android.adaptive.close", "Close")) }
                }
            }
            SnackbarHost(snackbar, Modifier.align(Alignment.BottomCenter))
        }
    } }
}
