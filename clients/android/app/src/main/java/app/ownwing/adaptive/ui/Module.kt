package app.ownwing.adaptive.ui

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.view.HapticFeedbackConstants
import android.view.View
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.height
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewModelScope
import app.ownwing.adaptive.doc.FileScreenCache
import app.ownwing.adaptive.doc.ScreenCache
import app.ownwing.adaptive.model.EnvStore
import app.ownwing.adaptive.model.PersistStore
import app.ownwing.adaptive.model.ExtensionInfo
import app.ownwing.adaptive.model.ScreenModel
import app.ownwing.adaptive.model.Phase
import app.ownwing.adaptive.net.Files
import app.ownwing.adaptive.net.Paths
import app.ownwing.adaptive.net.HttpTransport
import app.ownwing.adaptive.net.Transport
import app.ownwing.app.AppModel
import app.ownwing.app.Nav
import app.ownwing.core.AppEntry
import app.ownwing.core.Http
import app.ownwing.core.OwnWingJson
import app.ownwing.core.t
import app.ownwing.security.BiometricCancelled
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import okhttp3.Request
import java.io.File
import java.util.Calendar

/** The stack of one extension's screens: pushed, in sheets, replaced (README § 4.5). */
class AdaptiveStack(
    private val entryPath: String,
    private val make: (String) -> ScreenModel,
    private val cache: ScreenCache?,
    private val offline: () -> Boolean,
    private val exit: () -> Unit,
    private val toast: (String) -> Unit,
    private val scope: CoroutineScope,
) : AdaptiveNavigator {
    class Entry(val path: String, val present: String, val model: ScreenModel)

    /** The extension's accessory (README § 2.1), alive while any of its screens is: refreshed after every write on any screen. */
    var accessory: ScreenModel? = null

    override fun wrote() { accessory?.refresh(null) }
    override fun runDetached(block: suspend () -> Unit) { scope.launch { block() } }

    val entries = mutableStateListOf(Entry(entryPath, "push", make(entryPath)))

    override suspend fun navigate(to: String, present: String) {
        // offline: only to screens that were kept (README § 12)
        if (offline() && cache?.has(to) != true) { toast(t("android.adaptive.offline_screen", "You're offline. This screen isn't saved on this phone.")); return }
        val e = Entry(to, present, make(to))
        if (present == "replace" && entries.size > 1) { entries.removeAt(entries.lastIndex).model.stop(); entries.add(e) }
        else if (present == "replace") { entries[0].model.stop(); entries[0] = e }
        else entries.add(e)
    }

    override fun back() {
        if (entries.size > 1) entries.removeAt(entries.lastIndex).model.stop() else exit()
    }

    fun stopAll() { entries.forEach { it.model.stop() }; accessory?.stop(); accessory = null }
}

/**
 * One adaptive extension on this phone (an app OwnWing ID lists with `ui`): it signs in as a native
 * module would, trading OwnWing ID's token for the app's, then `POST /api/auth/phone`
 * (README § 1.2), and draws the screens its server describes.
 */
class AdaptiveExtension(private val app: AppModel, val entry: AppEntry) {
    val accent: Color = app.adaptiveAccent(entry)
    private val base = Http.parseAddress(entry.url)
    private val key = "module.${entry.id}"
    @Volatile private var session: String? = app.secrets.load(key)
    private val mutex = Mutex()
    private val env: EnvStore = EnvStore(fixedEnv())
    val scope: CoroutineScope get() = app.viewModelScope

    val cacheDir: File = app.adaptiveCacheDir(entry.id)
    val cache = FileScreenCache(cacheDir)

    val transport: Transport? = base?.let {
        HttpTransport(it, { session }, { renew() }, { java.util.Locale.getDefault().toLanguageTag() }, { java.util.TimeZone.getDefault().id })
    }

    private fun fixedEnv(): Map<String, Any?> {
        val ctx = app.getApplication<android.app.Application>()
        val first = when (Calendar.getInstance().firstDayOfWeek) { Calendar.SUNDAY -> 7.0; else -> (Calendar.getInstance().firstDayOfWeek - 1).toDouble() }
        val person = app.person
        return linkedMapOf(
            "locale" to java.util.Locale.getDefault().toLanguageTag(), "timeZone" to java.util.TimeZone.getDefault().id,
            "now" to java.time.Instant.now().truncatedTo(java.time.temporal.ChronoUnit.SECONDS).toString(),
            "firstWeekday" to first, "hour12" to !android.text.format.DateFormat.is24HourFormat(ctx), "platform" to "android",
            "decimal" to (if (java.text.DecimalFormatSymbols.getInstance(java.util.Locale.getDefault()).decimalSeparator == ',') "," else "."),
            "app" to linkedMapOf("id" to entry.id, "name" to entry.name, "color" to entry.color),
            "person" to linkedMapOf("sub" to person?.sub, "name" to person?.name, "username" to person?.username),
        )
    }

    /** OwnWing ID's token → the extension's session. On first use and when it answers 401. */
    suspend fun renew(): String = mutex.withLock {
        val token = app.ownwingID.token(entry.id)
        val b = base ?: throw java.io.IOException("no address")
        val body = buildJsonObject { put("token", token); put("deviceName", app.deviceName) }
        val s = withContext(Dispatchers.IO) {
            val req = Request.Builder().url(Http.join(b, "/api/auth/phone")).post(Http.jsonBody(body)).header("Accept", "application/json").header("X-OwnWing-UI", "1").header("X-OwnWing-Platform", "android").build()
            Http.execute(req).use { res ->
                val text = res.body?.string() ?: ""
                if (!res.isSuccessful) throw java.io.IOException(Http.message(text) ?: "sign-in ${res.code}")
                OwnWingJson.parseToJsonElement(text).jsonObject["session"]!!.jsonPrimitive.content
            }
        }
        session = s
        app.secrets.save(key, s)
        s
    }

    fun forget() { session = null; app.secrets.save(key, null); stack?.stopAll(); stack = null }

    private fun info() = ExtensionInfo(entry.id, entry.name, entry.color, linkedMapOf("sub" to app.person?.sub, "name" to app.person?.name, "username" to app.person?.username))

    private val persist = PersistStore(File(cacheDir.parentFile, "${entry.id}.persist.json"))

    fun model(path: String): ScreenModel = ScreenModel(path, info(), transport ?: throw IllegalStateException("no address"), cache, env, scope, persist)

    var stack: AdaptiveStack? = null
    fun stack(exit: () -> Unit, toast: (String) -> Unit): AdaptiveStack = stack ?: AdaptiveStack(entry.ui?.entry ?: "/", ::model, cache, { env.offline.value }, exit, toast, scope).also { stack = it }
}

/** What the accessory's actions do (README § 2.1): `navigate` pushes in the stack of the screen on top, `back` does nothing, `set` stays in its own state. */
class AccessoryNavigator(private val stack: AdaptiveStack) : AdaptiveNavigator {
    override suspend fun navigate(to: String, present: String) = stack.navigate(to, present)
    override fun back() {}
    override fun wrote() = stack.wrote()
    override fun runDetached(block: suspend () -> Unit) = stack.runDetached(block)
}

/** The phone's side of the actions. */
class AndroidEnvironment(private val context: Context, private val view: View, private val app: AppModel, private val ext: AppEntry, private val nav: Nav) : AdaptiveEnvironment {
    override fun openUrl(url: String) {
        // another OwnWing app with a native module opens there
        val other = app.directory.firstOrNull { it.id != ext.id && url.startsWith(it.url.trimEnd('/')) }
        val m = other?.let { app.nativeScreen(it) }
        if (m != null) nav.push(m) else nav.openUrl(url)
    }

    override fun share(title: String?, text: String?, url: String?) {
        val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, listOfNotNull(text, url).joinToString("\n")).also { i -> title?.let { i.putExtra(Intent.EXTRA_SUBJECT, it) } }
        context.startActivity(Intent.createChooser(send, title).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    override fun copy(text: String) {
        (context.getSystemService(Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager).setPrimaryClip(android.content.ClipData.newPlainText("", text))
    }

    override fun haptic(style: String) {
        val c = when (style) {
            "success" -> if (android.os.Build.VERSION.SDK_INT >= 30) HapticFeedbackConstants.CONFIRM else HapticFeedbackConstants.VIRTUAL_KEY
            "error" -> if (android.os.Build.VERSION.SDK_INT >= 30) HapticFeedbackConstants.REJECT else HapticFeedbackConstants.LONG_PRESS
            "warning", "heavy" -> HapticFeedbackConstants.LONG_PRESS
            "light", "medium" -> HapticFeedbackConstants.KEYBOARD_TAP
            else -> if (android.os.Build.VERSION.SDK_INT >= 30) HapticFeedbackConstants.CLOCK_TICK else HapticFeedbackConstants.KEYBOARD_TAP
        }
        view.performHapticFeedback(c)
    }

    override suspend fun stepUp(reason: String): String? = try { app.stepUpToken(ext.id, reason) } catch (_: BiometricCancelled) { null }

    override fun screenReaderOn(): Boolean = (context.getSystemService(Context.ACCESSIBILITY_SERVICE) as? android.view.accessibility.AccessibilityManager)?.isTouchExplorationEnabled == true

    override suspend fun deliver(file: File, name: String, mime: String, mode: String, saver: (suspend (String) -> Uri?)?): Boolean {
        if (mode == "share") {
            val uri = androidx.core.content.FileProvider.getUriForFile(context, "${context.packageName}.files", file)
            val send = Intent(Intent.ACTION_SEND).setType(mime).putExtra(Intent.EXTRA_STREAM, uri).putExtra(Intent.EXTRA_TITLE, name).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            context.startActivity(Intent.createChooser(send, name).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            return true
        }
        val target = saver?.invoke(name) ?: return false
        withContext(Dispatchers.IO) { context.contentResolver.openOutputStream(target)?.use { out -> file.inputStream().use { it.copyTo(out) } } }
        return true
    }

    override fun basemap(): Basemap? {
        val c = app.photos.client
        val url = c.baseUrl?.toString() ?: return null
        return if (c.bearer == null) null else Basemap(url, { c.authHeaders() })
    }

    override fun update() {
        val pkg = context.packageName
        runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("market://details?id=$pkg")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
            .onFailure { nav.openUrl("https://ownwing.app") }
    }
}

/** The adaptive extension's screens on the phone: the hub card opens this (README § 1). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AdaptiveApp(app: AppModel, id: String, nav: Nav) {
    val ext = remember(id) { app.adaptive(id) }
    if (ext == null) { nav.pop(); return }
    val context = LocalContext.current
    val view = LocalView.current
    val env = remember(ext) { AndroidEnvironment(context, view, app, ext.entry, nav) }
    var message by remember { mutableStateOf<String?>(null) }
    val stack = remember(ext) { ext.stack(exit = { nav.pop() }, toast = { message = it }) }
    LaunchedEffect(ext) { Files.read = { uri -> context.contentResolver.openInputStream(Uri.parse(uri))?.use { it.readBytes() } } }
    BackHandler { stack.back() }
    val accessory = ext.entry.ui?.accessory?.takeIf { Paths.valid(it) }?.let { path ->
        val model = remember(ext) { ext.model(path).also { stack.accessory = it } }
        val scope = androidx.compose.runtime.rememberCoroutineScope()
        val host = remember(model) { ScreenHostImpl(model, scope, AccessoryNavigator(stack), env, ext.accent, ext.entry.name, androidx.compose.material3.SnackbarHostState(), File(context.cacheDir, "adaptive-downloads")) }
        LaunchedEffect(model) { model.load() }
        val phase = model.phase
        LaunchedEffect(phase) { if (phase is Phase.Ready) { model.awaitFirstValues(); Ctx(host, model.root).run(phase.doc.onAppear) } }
        androidx.compose.runtime.DisposableEffect(model) { onDispose { model.stop(); host.cleanup(); if (stack.accessory === model) stack.accessory = null } }
        AccessoryHost(model, host)
    }
    val entries = stack.entries
    val baseIndex = entries.indexOfLast { it.present != "sheet" }.coerceAtLeast(0)
    val base = entries[baseIndex]
    androidx.compose.runtime.key(base) {
        AdaptiveScreen(base.model, stack, env, ext.accent, ext.entry.name, isRoot = baseIndex == 0, inSheet = false, onClose = { stack.back() }, accessory = accessory)
    }
    val config = LocalConfiguration.current
    for (e in entries.drop(baseIndex + 1)) androidx.compose.runtime.key(e) {
        val st = rememberModalBottomSheetState(skipPartiallyExpanded = true)
        ModalBottomSheet(onDismissRequest = { stack.back() }, sheetState = st, containerColor = OwnWingBg()) {
            AdaptiveScreen(e.model, stack, env, ext.accent, ext.entry.name, isRoot = false, inSheet = true, onClose = { stack.back() }, modifier = Modifier.height((config.screenHeightDp * 0.9).dp))
        }
    }
    message?.let { m -> LaunchedEffect(m) { android.widget.Toast.makeText(context, m, android.widget.Toast.LENGTH_SHORT).show(); message = null } }
}

@Composable
private fun OwnWingBg(): Color = palette().surface
