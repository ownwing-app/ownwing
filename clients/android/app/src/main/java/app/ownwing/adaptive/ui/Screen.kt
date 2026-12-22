package app.ownwing.adaptive.ui

import app.ownwing.ui.isDark
import app.ownwing.ui.warning
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.boundsInWindow
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ScrollState
import androidx.compose.ui.layout.positionInParent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.layout.size
import androidx.compose.material3.IconButton
import androidx.compose.material3.LargeTopAppBar
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import java.io.File
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.adaptive.ActionHost
import app.ownwing.adaptive.ToastAction
import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.doc.ScreenDocument
import app.ownwing.adaptive.expr.Evaluator
import app.ownwing.adaptive.expr.Values
import app.ownwing.adaptive.model.Phase
import app.ownwing.adaptive.model.Scope
import app.ownwing.adaptive.model.ScreenModel
import app.ownwing.adaptive.net.Transport
import app.ownwing.core.t
import app.ownwing.ui.EmptyState
import app.ownwing.ui.OwnWingSearchBar
import app.ownwing.app.NotificationsBell
import app.ownwing.ui.TitledTopBar
import app.ownwing.ui.RootTopBar
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** What only the phone can do for a screen: the browser, the share sheet, the clipboard, haptics, the fingerprint, the store. */
interface AdaptiveEnvironment {
    fun openUrl(url: String)
    fun share(title: String?, text: String?, url: String?)
    fun copy(text: String)
    fun haptic(style: String)
    /** A fresh check of the person for [reason]; null when they back out. */
    suspend fun stepUp(reason: String): String?
    fun update()
    /** The install's own basemap (Photos' `/map/` with the phone's Photos session); null: the pins on a plain plate. */
    fun basemap(): Basemap? = null
    /** Whether TalkBack (or another screen reader) is on: toasts stay twice as long. */
    fun screenReaderOn(): Boolean = false
    /** A downloaded [file] to the person: `save` through [saver] (the system's save dialog), `share` the share sheet. False when they cancel the save. */
    suspend fun deliver(file: File, name: String, mime: String, mode: String, saver: (suspend (String) -> android.net.Uri?)?): Boolean
    /** Revision 4: `env.notifications`, `granted`, `denied`, `default` or `unsupported`. */
    fun notificationStatus(): String = "unsupported"
    /** Revision 4's `allowNotifications`: asks unless already decided; true when notifications show, null when it can't ask. */
    suspend fun allowNotifications(): Boolean? = null
}

class ConfirmRequest(val title: String, val message: String?, val confirm: String?, val cancel: String?, val destructive: Boolean) {
    val answer = CompletableDeferred<Boolean>()
}

/** The host of one screen: actions run through it; its dialogs and toasts are drawn by [AdaptiveScreen]. */
class ScreenHostImpl(
    override val model: ScreenModel,
    private val scope: CoroutineScope,
    private val navigator: AdaptiveNavigator,
    private val environment: AdaptiveEnvironment,
    private val baseAccent: Color?,
    override val appName: String,
    val snackbar: SnackbarHostState,
    private val files: File,
) : ScreenHost, ScrollTargets {
    /** The document's own `accent` (revision 3), replacing the extension's colour on this screen. */
    var accentOverride by mutableStateOf<Color?>(null)
    override val accent: Color? get() = accentOverride ?: baseAccent
    /** The key shortcuts of the screen (README § 4.4): the document's, the toolbar's, the buttons'. */
    val shortcuts = ShortcutRouter()
    /** Whether a text field has focus: a shortcut without `mod`, `ctrl` or `alt` waits. */
    var textFocus = false
    /** Asks where to keep a downloaded file; null when the activity can't (previews). */
    var saver: (suspend (String) -> android.net.Uri?)? = null
    private val captures = HashMap<String, () -> Unit>()
    private val temps = ArrayList<File>()

    fun registerCapture(field: String, open: () -> Unit) { captures[field] = open }
    fun unregisterCapture(field: String) { captures.remove(field) }

    override suspend fun capture(field: String) {
        // an `onAppear` runs once the sources are in, the field may be a frame away
        for (i in 0 until 15) { captures[field]?.let { it(); return }; delay(100) }
    }

    override fun tempFile(): File { files.mkdirs(); return File.createTempFile("dlf", ".tmp", files).also { temps += it } }

    /** The screen went: its downloads' temporary files are deleted. */
    fun cleanup() { temps.forEach { it.delete() }; temps.clear() }

    override fun wrote() = navigator.wrote()

    override suspend fun deliver(file: File, name: String, mime: String, mode: String): Boolean {
        val safe = name.replace(Regex("[\\\\/:*?\"<>|\\u0000-\\u001f]"), "_").ifBlank { "download" }
        return environment.deliver(file, safe, mime, mode, saver)
    }
    override val transport: Transport get() = model.transport
    override val offline: Boolean get() = model.offline
    override val animation = AnimationBus()
    override val basemap: Basemap? get() = environment.basemap()
    var confirm by mutableStateOf<ConfirmRequest?>(null)
    private class Scroll(val state: ScrollState, val scope: CoroutineScope, val viewport: () -> Int)
    private val scrolls = ArrayList<Scroll>()
    val targets = HashMap<String, androidx.compose.ui.layout.LayoutCoordinates>()

    override fun setState(path: String, value: Any?, animate: Map<String, Any?>?) { animated(animate) { model.state.set(path, value) } }
    override fun setStates(values: Map<String, Any?>, animate: Map<String, Any?>?) { animated(animate) { for ((k, v) in values) model.state.set(k, v) } }

    /** A `set` with `animate`: blocks animate what it changes with that animation for a moment (README § 4.5). */
    private fun animated(animate: Map<String, Any?>?, change: () -> Unit) {
        if (animate != null) {
            animation.spec = animate
            scope.launch { delay(((animate["duration"] as? Double) ?: 300.0).toLong() + 400); if (animation.spec === animate) animation.spec = null }
        }
        change()
    }

    override fun refresh(sources: List<String>?) = model.refresh(sources)
    override suspend fun more(source: String) = model.more(source)
    override suspend fun navigate(to: String, present: String) = navigator.navigate(to, present)
    override fun replaceScreen(documentJson: String) = model.replace(documentJson)
    override fun back() = navigator.back()
    override fun open(url: String) = environment.openUrl(url)
    override fun share(title: String?, text: String?, url: String?) = environment.share(title, text, url)
    override fun copy(text: String) = environment.copy(text)
    override fun haptic(style: String) = environment.haptic(style)
    override fun toast(message: String, style: String, action: ToastAction?, durationMs: Long?) {
        // one at a time: a new toast replaces the last; the time doubles with a screen reader on (README § 4.5)
        val base = durationMs ?: if (action != null) 6000L else 4000L
        val ms = if (environment.screenReaderOn()) base * 2 else base
        scope.launch {
            snackbar.currentSnackbarData?.dismiss()
            val timer = launch { delay(ms); snackbar.currentSnackbarData?.dismiss() }
            val r = snackbar.showSnackbar(message, actionLabel = action?.label, withDismissAction = false, duration = SnackbarDuration.Indefinite)
            timer.cancel()
            if (r == androidx.compose.material3.SnackbarResult.ActionPerformed && action != null) navigator.runDetached { action.run() }
        }
    }
    override suspend fun confirm(title: String, message: String?, confirm: String?, cancel: String?, destructive: Boolean): Boolean {
        val r = ConfirmRequest(title, message, confirm, cancel, destructive)
        this.confirm = r
        return try { r.answer.await() } finally { this.confirm = null }
    }
    override suspend fun stepUp(reason: String): String? = environment.stepUp(reason)
    override suspend fun allowNotifications(): Boolean? {
        val r = environment.allowNotifications()
        model.env.notifications.value = environment.notificationStatus()
        return r
    }
    override fun update() = environment.update()
    override fun launch(block: suspend () -> Unit) { scope.launch { block() } }
    override fun launchNow(block: suspend () -> Unit) { scope.launch(Dispatchers.Main.immediate, start = CoroutineStart.UNDISPATCHED) { block() } }

    private class Lazy(val state: androidx.compose.foundation.lazy.LazyListState, val indexOf: (String) -> Int?, val scope: CoroutineScope)
    private val lazies = ArrayList<Lazy>()

    override fun registerLazy(state: androidx.compose.foundation.lazy.LazyListState, indexOf: (String) -> Int?, scope: CoroutineScope) { lazies.add(Lazy(state, indexOf, scope)) }
    override fun unregisterLazy(state: androidx.compose.foundation.lazy.LazyListState) { lazies.removeAll { it.state === state } }

    override fun scrollTo(id: String, anchor: String, animate: Boolean) {
        // an item of a lazy list: by its index, composed or not
        for (l in lazies.asReversed()) {
            val index = l.indexOf(id) ?: continue
            l.scope.launch {
                val info = l.state.layoutInfo
                val item = info.visibleItemsInfo.firstOrNull { it.index == index }?.size ?: 0
                val offset = LazyScroll.offset(anchor, info.viewportEndOffset - info.viewportStartOffset, item)
                if (animate) l.state.animateScrollToItem(index, offset) else l.state.scrollToItem(index, offset)
            }
            return
        }
        val sc = scrolls.lastOrNull() ?: return
        val target = targets[id] ?: return
        sc.scope.launch {
            // `anchor`: the block's start, centre or end at the viewport's, as in a lazy list
            val delta = target.positionInParent().y.toInt() + LazyScroll.offset(anchor, sc.viewport(), target.size.height)
            if (animate) sc.state.animateScrollTo(sc.state.value + delta) else sc.state.scrollTo(sc.state.value + delta)
        }
    }

    override fun register(state: ScrollState, scope: CoroutineScope, viewport: () -> Int) { scrolls.add(Scroll(state, scope, viewport)) }
    override fun unregister(state: ScrollState) { scrolls.removeAll { it.state === state } }
}

/** Where `navigate` and `back` go: the stack of the extension's screens (README § 4.5). */
interface AdaptiveNavigator {
    suspend fun navigate(to: String, present: String)
    fun back()
    /** A write (an `http` other than `GET`) succeeded on a screen of the extension: its accessory refreshes (README § 2.1). */
    fun wrote()
    /** Runs [block] beyond the screen that asked: a toast's button outlives a screen that has gone. */
    fun runDetached(block: suspend () -> Unit)
}

private val BODY_SCROLLS = setOf("list", "settings", "form", "tabs", "scroll", "detail")

/** A body that isn't scrollable is put in a vertical scroll (README § 5.4), unless it already places a scroll or a growing block itself. */
private fun needsScroll(body: Block): Boolean {
    if (body.type in BODY_SCROLLS) return false
    val kids = body.blocks("children")
    if (kids.any { it.type in BODY_SCROLLS || it.has("grow") }) return false
    if (body.type == "if" || body.type == "switch") return false
    return true
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AdaptiveScreen(
    model: ScreenModel,
    navigator: AdaptiveNavigator,
    environment: AdaptiveEnvironment,
    accent: Color?,
    appName: String,
    isRoot: Boolean,
    inSheet: Boolean,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
    accessory: AccessoryHost? = null,
) {
    val p = palette()
    val scope = rememberCoroutineScope()
    val snackbar = accessory?.host?.snackbar ?: remember { SnackbarHostState() }
    val config = LocalConfiguration.current
    val context = LocalContext.current
    val host = remember(model) { ScreenHostImpl(model, scope, navigator, environment, accent, appName, snackbar, File(context.cacheDir, "adaptive-downloads")) }
    // `download` with `save`: the system's save dialog, one launcher per screen
    if (androidx.activity.compose.LocalActivityResultRegistryOwner.current != null) {
        var waiting by remember { mutableStateOf<CompletableDeferred<android.net.Uri?>?>(null) }
        val create = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.CreateDocument("*/*")) { uri -> waiting?.complete(uri); waiting = null }
        host.saver = { name -> CompletableDeferred<android.net.Uri?>().also { waiting = it; create.launch(name) }.await() }
    }
    DisposableEffect(host) { onDispose { host.cleanup() } }
    // env: the size (a first guess from the screen; the body's own measure follows), the colour scheme, motion and the minute
    if (!inSheet) LaunchedEffect(model) { if (model.env.height.value == 640.0) model.env.setScreen(config.screenWidthDp.toDouble(), config.screenHeightDp.toDouble()) }
    // revision 4: `env.notifications`, read again each time the app returns (the person may have changed it in Settings)
    if (!isPreview()) {
        val lifecycle = androidx.lifecycle.compose.LocalLifecycleOwner.current.lifecycle
        DisposableEffect(lifecycle, model) {
            val watch = androidx.lifecycle.LifecycleEventObserver { _, e -> if (e == androidx.lifecycle.Lifecycle.Event.ON_RESUME) model.env.notifications.value = environment.notificationStatus() }
            lifecycle.addObserver(watch)
            onDispose { lifecycle.removeObserver(watch) }
        }
    }
    // an ambient screen has its own light or dark, dark by default (README § 2.3, AmbientLook)
    val ambientShown = !inSheet && (model.phase as? Phase.Ready)?.doc?.let { app.ownwing.adaptive.AmbientSpec.of(it.raw["ambient"]) } != null
    val ambientLight = ambientShown && AmbientLook.light(context, model.ext.id, isPreview()).value
    model.env.colorScheme.value = if (ambientShown) (if (ambientLight) "light" else "dark") else if (p.isDark) "dark" else "light"
    model.env.reducedMotion.value = remember(context) { runCatching { android.provider.Settings.Global.getFloat(context.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f }.getOrDefault(false) }
    LaunchedEffect(model) {
        while (model.env.ticking) {
            model.env.now.value = java.time.Instant.now().truncatedTo(java.time.temporal.ChronoUnit.SECONDS).toString()
            delay(60_000L - System.currentTimeMillis() % 60_000L)
        }
    }
    LaunchedEffect(model) { model.load() }
    val phase = model.phase
    LaunchedEffect(phase) {
        if (phase is Phase.Ready) {
            model.awaitFirstValues()
            Ctx(host, model.root).run(phase.doc.onAppear)
        }
    }
    DisposableEffect(model) { onDispose { model.stop() } }

    val ctx = Ctx(host, model.root)
    val doc = (phase as? Phase.Ready)?.doc
    val title = doc?.title?.let { ctx.v(it)?.let { v -> Values.str(v) } } ?: ""
    val subtitle = doc?.subtitle?.let { ctx.v(it)?.let { v -> Values.str(v) } }
    // revision 3: the document's `accent` replaces the extension's colour on this screen, and the shortcuts of the document and its toolbar
    val docAccent = doc?.accent?.let { Tokens.color(ctx.v(it), p, null) }
    androidx.compose.runtime.SideEffect { host.accentOverride = docAccent }
    if (doc != null) DocumentShortcuts(doc, ctx, host)
    val accent = host.accent
    val large = doc?.largeTitle == true && !inSheet
    val scroll = if (large) TopAppBarDefaults.exitUntilCollapsedScrollBehavior() else TopAppBarDefaults.pinnedScrollBehavior()

    // revision 4: an ambient screen (README § 2.3) draws its body alone, full screen
    val ambient = if (inSheet) null else doc?.let { app.ownwing.adaptive.AmbientSpec.of(it.raw["ambient"]) }
    if (ambient != null) CompositionLocalProviders(accent, host) {
        AmbientScreen(ambient, doc!!, title, ctx, host, snackbar, measure = true, onClose = onClose)
        host.confirm?.let { ConfirmDialog(it) }
    } else CompositionLocalProviders(accent, host) {
        Scaffold(
            modifier = modifier.shortcutKeys(host).then(if (large) Modifier.nestedScroll(scroll.nestedScrollConnection) else Modifier),
            containerColor = p.surface,
            snackbarHost = { SnackbarHost(snackbar) },
            // the pill above the home bar; a `tabs` body draws it above its navigation bar instead (LocalAccessory)
            bottomBar = { if (accessory != null && !inSheet && doc?.body?.type != "tabs") AccessoryPill(accessory) },
            topBar = {
                val nav: @Composable () -> Unit = { IconButton(onClick = onClose) { Icon(AdaptiveIcons.of(if (inSheet) "close" else "arrowStart"), t("android.adaptive.back", "Back")) } }
                // the extension's own Notifications, from the host (its screens don't draw it): a bell on its first screen
                val actions: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {
                    if (doc != null) Toolbar(doc, ctx)
                    if (isRoot && !inSheet) NotificationsBell(model.ext.id)
                }
                if (large) RootTopBar(title, subtitle?.takeIf { it.isNotEmpty() }, scroll, navigationIcon = nav, actions = actions)
                else TitledTopBar(title, subtitle, scroll, nav, actions)
            },
        ) { pad ->
            Box(Modifier.fillMaxSize().padding(pad)) {
                when (phase) {
                    is Phase.Loading -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { androidx.compose.material3.LoadingIndicator(color = accent ?: p.primary) }
                    is Phase.TooNew -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { Placeholder(ctx) }
                    is Phase.TooLarge -> Message(t("android.adaptive.too_large", "This screen is too large."), null) {}
                    is Phase.Failed -> Message(phase.message, t("android.adaptive.retry", "Try again")) { model.reload() }
                    is Phase.SignedOut -> Message(t("android.adaptive.signed_out", "You're signed out of {app}.", mapOf("app" to appName)), t("android.adaptive.retry", "Try again")) { model.reload() }
                    is Phase.Ready -> androidx.compose.runtime.CompositionLocalProvider(LocalAccessory provides accessory.takeIf { !inSheet && doc?.body?.type == "tabs" }) { ScreenBody(doc!!, ctx, host, measure = !inSheet) }
                }
            }
        }
        host.confirm?.let { ConfirmDialog(it) }
    }
}

@Composable
private fun CompositionLocalProviders(accent: Color?, host: ScreenHostImpl, content: @Composable () -> Unit) =
    androidx.compose.runtime.CompositionLocalProvider(LocalAccent provides accent, LocalAnimation provides host.animation, content = content)

/**
 * The document's body under the bar: the offline banner and the search field ([chrome]), then the body, scrolled when it
 * doesn't scroll itself. With [measure], the space it gets is `env.width`, `env.height` and `env.orientation` (§ 5.6), so a
 * turn of the phone re-evaluates what reads them.
 */
@Composable
internal fun ScreenBody(doc: ScreenDocument, ctx: Ctx, host: ScreenHostImpl, measure: Boolean, chrome: Boolean = true) {
    val p = palette()
    val model = ctx.model
    var query by remember(model) { mutableStateOf("") }
    val search = doc.search?.takeIf { chrome }
    val bind = search?.get("bind") as? String
    LaunchedEffect(query) { if (bind != null) { delay(300); model.state.set(bind, query) } }
    Column(Modifier.fillMaxSize()) {
        if (model.offline && chrome) OfflineBanner(model, ctx)
        if (search != null) {
            OwnWingSearchBar(
                query = query, onQueryChange = { query = it },
                placeholder = ctx.v(search["placeholder"]) as? String ?: t("android.adaptive.search", "Search"),
                onSearch = { search["onSubmit"]?.let { ctx.run(it) } },
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
            )
        }
        BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
            if (measure && constraints.hasBoundedWidth && constraints.hasBoundedHeight) {
                model.env.setScreen(maxWidth.value.toDouble(), maxHeight.value.toDouble())
            }
            val body = doc.body
            if (needsScroll(body)) {
                val st = rememberScrollState(if (LocalStartAtEnd.current) Int.MAX_VALUE else 0)
                var viewport by remember { mutableStateOf(0) }
                DisposableEffect(st) { host.register(st, kotlinx.coroutines.MainScope()) { viewport }; onDispose { host.unregister(st) } }
                val vp = remember { ScreenViewport() }
                Box(Modifier.fillMaxSize().onSizeChanged { viewport = it.height }.androidx_viewport(vp).verticalScroll(st)) { androidx.compose.runtime.CompositionLocalProvider(LocalUnbounded provides true, LocalScrollAxes provides ScrollAxes.Vertical, LocalScreenViewport provides vp) { RenderBlock(body, ctx, Modifier.fillMaxWidth()) } }
            } else RenderBlock(body, ctx, Modifier.fillMaxSize())
        }
    }
}

@Composable
private fun OfflineBanner(model: ScreenModel, ctx: Ctx) {
    val p = palette()
    val at = model.cachedAt
    val time = at?.let { Evaluator.evaluate("formatRelative(v)", mapOf("v" to it), model.env).value as? String }
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp).clip(MaterialTheme.shapes.large).background(p.secondaryContainer).padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(AdaptiveIcons.of("warning"), null, Modifier.size(20.dp), tint = p.onSecondaryContainer)
        Text(if (time != null) t("android.adaptive.offline_updated", "Offline · updated {time}", mapOf("time" to time)) else t("android.adaptive.offline", "Offline"), color = p.onSecondaryContainer, style = MaterialTheme.typography.bodyMedium)
    }
}

@Composable
private fun Message(text: String, action: String?, onAction: () -> Unit) {
    EmptyState(AdaptiveIcons.of("warning"), text, modifier = Modifier.fillMaxSize(), action = action?.let { it to onAction })
}

@Composable
private fun ConfirmDialog(r: ConfirmRequest) {
    val p = palette()
    AlertDialog(
        onDismissRequest = { r.answer.complete(false) },
        icon = if (r.destructive) ({ Icon(AdaptiveIcons.of("warning"), null, tint = p.error) }) else null,
        title = { Text(r.title) },
        text = r.message?.let { { Text(it) } },
        confirmButton = { TextButton(onClick = { r.answer.complete(true) }) { Text(r.confirm ?: t("android.adaptive.ok", "OK"), color = if (r.destructive) p.error else p.primary) } },
        dismissButton = { TextButton(onClick = { r.answer.complete(false) }) { Text(r.cancel ?: t("android.adaptive.cancel", "Cancel")) } },
    )
}

/** The navigation bar's buttons: `primary` icons, the `secondary` ones and menus in the overflow "…" (README § 4.4). */
@Composable
private fun Toolbar(doc: ScreenDocument, ctx: Ctx) {
    val items = doc.toolbar.filter { !it.containsKey("if") || Values.truthy(ctx.v(it["if"])) }
    val primary = items.filter { it["placement"] != "secondary" }
    val secondary = items.filter { it["placement"] == "secondary" }
    for (it in primary) ToolbarButton(it, ctx)
    if (secondary.isNotEmpty()) {
        var open by remember { mutableStateOf(false) }
        Box {
            IconButton(onClick = { open = true }) { Icon(AdaptiveIcons.of("more"), t("android.adaptive.more", "More")) }
            DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
                MenuItems(secondary.map { s -> if (s["menu"] != null) s + ("items" to s["menu"]) else s }, ctx) { open = false }
            }
        }
    }
}

/** The toolbar's and the document's shortcuts (README § 4.4): items, their menus, then the `shortcuts` list. */
@Composable
private fun DocumentShortcuts(doc: ScreenDocument, ctx: Ctx, host: ScreenHostImpl) {
    fun visible(m: Map<*, *>) = !m.containsKey("if") || Values.truthy(ctx.v(m["if"]))
    fun walk(items: List<*>, prefix: String, out: MutableList<Triple<String, Map<*, *>, Boolean>>) {
        items.forEachIndexed { i, x ->
            val m = x as? Map<*, *> ?: return@forEachIndexed
            out += Triple("$prefix$i", m, false)
            (m["menu"] as? List<*>)?.let { walk(it, "$prefix$i/", out) }
            (m["items"] as? List<*>)?.let { walk(it, "$prefix$i/", out) }
        }
    }
    val all = ArrayList<Triple<String, Map<*, *>, Boolean>>()
    walk(doc.toolbar, "toolbar/", all)
    for ((id, m, _) in all) {
        val keys = m["shortcut"] as? String ?: continue
        RegisterShortcut(host, id, keys, { visible(m) && ctx.v(m["disabled"]) != true }) { ctx.run(m["action"]) }
    }
    doc.shortcuts.forEachIndexed { i, sc ->
        RegisterShortcut(host, "shortcuts/$i", sc["keys"] as? String, { visible(sc) }) { ctx.run(sc["action"]) }
    }
}

@Composable
private fun ToolbarButton(item: Map<String, Any?>, ctx: Ctx) {
    val label = ctx.v(item["label"])?.let { Values.str(it) } ?: ""
    val icon = ctx.v(item["icon"]) as? String
    val disabled = ctx.v(item["disabled"]) == true
    val menu = item["menu"] as? List<*>
    val badge = badgeText(ctx.v(item["badge"]))
    var open by remember { mutableStateOf(false) }
    Box {
        val click = { if (menu != null) open = true else ctx.run(item["action"]) }
        WithBadge(badge, label) {
            if (icon != null) IconButton(onClick = click, enabled = !disabled) { Icon(AdaptiveIcons.of(icon), label) }
            else TextButton(onClick = click, enabled = !disabled) { Text(label, style = MaterialTheme.typography.labelLarge) }
        }
        if (menu != null) DropdownMenu(expanded = open, onDismissRequest = { open = false }) { MenuItems(menu, ctx) { open = false } }
    }
}

/** Where the screen's own scroll shows (window coordinates): a `table` pins its header and footer to it. */
class ScreenViewport { var top by mutableStateOf(0f); var bottom by mutableStateOf(0f) }
val LocalScreenViewport = androidx.compose.runtime.compositionLocalOf<ScreenViewport?> { null }
private fun Modifier.androidx_viewport(vp: ScreenViewport): Modifier = this.onGloballyPositioned { val r = it.boundsInWindow(); vp.top = r.top; vp.bottom = r.bottom }
