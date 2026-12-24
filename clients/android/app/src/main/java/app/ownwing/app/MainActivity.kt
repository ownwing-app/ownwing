package app.ownwing.app

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.fragment.app.FragmentActivity
import androidx.lifecycle.repeatOnLifecycle
import app.ownwing.adaptive.expr.AndroidCldr
import app.ownwing.adaptive.expr.CldrHolder
import app.ownwing.adaptive.live.LiveCenter
import app.ownwing.adaptive.ui.AdaptiveApp
import app.ownwing.calendar.ui.CalendarApp
import app.ownwing.contacts.ui.ContactsApp
import app.ownwing.core.I18n
import app.ownwing.core.LanguageRules
import app.ownwing.core.ModuleID
import app.ownwing.core.NotificationsRules
import app.ownwing.core.appLocale
import app.ownwing.core.markNotificationsRead
import app.ownwing.files.ui.FilesApp
import app.ownwing.files.ui.SaveToOwnWingScreen
import app.ownwing.notes.ui.AddToNotesScreen
import app.ownwing.notes.ui.NotesApp
import app.ownwing.photos.ui.BackupPromptDialog
import app.ownwing.photos.ui.PhotosApp
import app.ownwing.reminders.ui.RemindersApp
import app.ownwing.security.LockScreen
import app.ownwing.security.StepUpHost
import app.ownwing.ui.AccountHost
import app.ownwing.ui.AppMark
import app.ownwing.ui.InLanguage
import app.ownwing.ui.LocalAccountHost
import app.ownwing.ui.ModuleSeed
import app.ownwing.ui.OwnWingTheme
import app.ownwing.ui.WithLanguageNotice

class MainActivity : FragmentActivity() {
    private val app: AppModel by viewModels()

    /** The app comes to the foreground: every extension's live activity is fetched again (README § 2.2). */
    override fun onStart() {
        super.onStart()
        if (app.signedIn) LiveCenter.get(this).foreground()
    }

    /** The app lock covers what is on screen the moment the app leaves it. */
    override fun onStop() {
        super.onStop()
        app.lock.background()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        // debug builds: sign in to the dev servers named in dev.json (DevSeed), before the model reads its stores
        if (savedInstanceState == null) DevSeed.apply(this)
        super.onCreate(savedInstanceState)
        Language.load(this)
        enableEdgeToEdge()
        handleShare(intent)
        handleLive(intent)
        handleNotification(intent)
        if (savedInstanceState == null) {
            val stack = DevSeed.route(intent.getStringExtra("route"))
            if (stack.isNotEmpty()) { app.navStack.clear(); app.navStack.add(Screen.Hub); app.navStack.addAll(stack) }
        }
        setContent {
            OwnWingTheme(app.appearance, app.wallpaperColors) {
                androidx.compose.runtime.key(app.languageRevision) { InLanguage(appLocale) { androidx.compose.foundation.layout.Box {
                    Root(app)
                    if (app.signedIn) BackupPromptDialog(app)
                    if (app.signedIn) StepUpHost(app)
                    if (app.signedIn) LockScreen(app.lock)
                } } }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleShare(intent)
        handleLive(intent)
        handleNotification(intent)
    }

    /** A tap on a notification's alert: that notification, opened as the inbox opens it (the summary: the inbox). */
    private fun handleNotification(intent: Intent?) {
        if (intent?.action != NotificationAlerts.OPEN) return
        app.pendingNotification = Triple(intent.getStringExtra(NotificationAlerts.EXTRA_ID), intent.getStringExtra(NotificationAlerts.EXTRA_APP), intent.getStringExtra(NotificationAlerts.EXTRA_URL))
        intent.action = null
    }

    /** A tap on a live activity's notification or alert: that extension's screens, at its `open` screen. */
    private fun handleLive(intent: Intent?) {
        if (intent?.action != OPEN_LIVE) return
        val id = intent.getStringExtra(EXTRA_APP) ?: return
        app.pendingAdaptive = id to intent.getStringExtra(EXTRA_PATH)
        intent.action = null
    }

    companion object {
        const val OPEN_LIVE = "app.ownwing.live.OPEN"
        const val EXTRA_APP = "app"
        const val EXTRA_PATH = "path"
    }

    /** "Save to OwnWing": what another app shared into this one. */
    private fun handleShare(intent: Intent?) {
        val uris: List<Uri> = when (intent?.action) {
            Intent.ACTION_SEND -> listOfNotNull(if (android.os.Build.VERSION.SDK_INT >= 33) intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java) else @Suppress("DEPRECATION") intent.getParcelableExtra(Intent.EXTRA_STREAM))
            Intent.ACTION_SEND_MULTIPLE -> (if (android.os.Build.VERSION.SDK_INT >= 33) intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java) else @Suppress("DEPRECATION") intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM)) ?: emptyList()
            else -> emptyList()
        }
        if (uris.isNotEmpty()) app.incomingShare = uris
        else if (intent?.action == Intent.ACTION_SEND) {
            val words = intent.getStringExtra(Intent.EXTRA_TEXT)
            if (!words.isNullOrBlank()) app.incomingText = (intent.getStringExtra(Intent.EXTRA_SUBJECT) ?: "") to words
        }
        if (intent?.action == Intent.ACTION_SEND || intent?.action == Intent.ACTION_SEND_MULTIPLE) intent.action = null
    }
}

/** Where the app is: the hub, Settings (at a page), or a module. */
sealed interface Screen {
    data object Hub : Screen
    data class Settings(val page: SettingsPage = SettingsPage.Main) : Screen
    data class Module(val module: ModuleID) : Screen
    /** An extension whose screens its server describes (packages/contracts/ui/README.md). */
    data class Adaptive(val id: String) : Screen
    /** The inbox ([app] null, from Home's bell) or one app's Notifications (a module's bell). */
    data class Notifications(val app: String? = null) : Screen
}

/** First launch → the address; signed out → sign in; else the hub and what's open on top of it. */
@Composable
fun Root(app: AppModel) {
    when {
        app.serverAddress == null -> ServerAddressScreen(app)
        !app.signedIn -> SignInScreen(app)
        app.incomingText != null -> app.incomingText?.let { (subject, words) -> AddToNotesScreen(app, subject, words) { opened -> app.incomingText = null; if (opened) app.pendingModule = ModuleID.NOTES } }
        app.incomingShare != null -> app.incomingShare?.let { uris -> SaveToOwnWingScreen(app, uris) { opened -> app.incomingShare = null; if (opened) app.pendingModule = ModuleID.FILES } }
        else -> {
            val stack = app.navStack
            val context = LocalContext.current
            val nav = Nav(
                push = { stack.add(it) },
                pop = { if (stack.size > 1) stack.removeAt(stack.lastIndex) },
                home = { while (stack.size > 1) stack.removeAt(stack.lastIndex) },
                openUrl = { url -> runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) } },
            )
            BackHandler(enabled = stack.size > 1) { nav.pop() }
            app.pendingModule?.let { m -> app.pendingModule = null; stack.add(Screen.Module(m)) }
            // a live activity's tap: the extension's screens on top (they take the screen to open from `pendingAdaptive`)
            app.pendingAdaptive?.let { (id, _) ->
                if (app.adaptiveApps.none { it.id == id }) app.pendingAdaptive = null
                else if (stack.last() != Screen.Adaptive(id)) { stack.removeAll { it == Screen.Adaptive(id) }; stack.add(Screen.Adaptive(id)) }
            }
            NotificationsWatch(app, nav)
            androidx.compose.runtime.CompositionLocalProvider(LocalAccountHost provides AccountHost(app, nav)) {
            when (val s = stack.last()) {
                // the app itself doesn't speak the chosen language: said on Home, once
                Screen.Hub -> WithLanguageNotice("ownwing", "OwnWing", app.prefs, 16.dp, { it in I18n.spoken }) { HubScreen(app, nav) }
                is Screen.Settings -> SettingsScreen(app, nav, s.page)
                is Screen.Adaptive -> {
                    val ext = app.adaptiveApps.firstOrNull { it.id == s.id }
                    val tags = ext?.languages
                    OwnWingTheme(seed = ModuleSeed.of(ext?.color), mark = { AppMark(ext?.name ?: s.id, ext?.color, ext?.mark, it) }) {
                        WithLanguageNotice(s.id, ext?.name ?: s.id, app.prefs, 96.dp, tags?.let { LanguageRules.speaksTags(it) } ?: { true }) {
                            // its screens in its own language, and that language's direction
                            InLanguage(I18n.formats(I18n.among(tags.orEmpty()))) { AdaptiveApp(app, s.id, nav) }
                        }
                    }
                }
                is Screen.Notifications -> {
                    val m = s.app?.let { ModuleID.of(it) }
                    val ext = s.app?.let { id -> app.adaptiveApps.firstOrNull { it.id == id } }
                    when {
                        m != null -> OwnWingTheme(module = m) { NotificationsScreen(app, nav, s.app, nav.pop) }
                        ext != null -> OwnWingTheme(seed = ModuleSeed.of(ext.color), mark = { AppMark(ext.name, ext.color, ext.mark, it) }) { NotificationsScreen(app, nav, s.app, nav.pop) }
                        else -> NotificationsScreen(app, nav, s.app, nav.pop)
                    }
                }
                is Screen.Module -> OwnWingTheme(module = s.module) { when (s.module) {
                    ModuleID.FILES -> FilesApp(app, nav)
                    ModuleID.PHOTOS -> PhotosApp(app, nav)
                    ModuleID.CALENDAR -> CalendarApp(app, nav)
                    ModuleID.REMINDERS -> RemindersApp(app, nav)
                    ModuleID.CONTACTS -> ContactsApp(app, nav)
                    ModuleID.NOTES -> NotesApp(app, nav)
                } }
            }
            }
        }
    }
}

/**
 * While the app is on screen and someone is signed in: a look for what's new every 60 s (the bells' counts, alerts when
 * they are on), the background check kept to the alerts switch, and an alert's tap opening its notification.
 */
@Composable
private fun NotificationsWatch(app: AppModel, nav: Nav) {
    val context = LocalContext.current
    val lifecycle = androidx.lifecycle.compose.LocalLifecycleOwner.current.lifecycle
    val who = app.person?.username
    androidx.compose.runtime.LaunchedEffect(who) {
        NotificationAlerts.schedule(context, app.prefs, signedIn = who != null)
        if (who == null) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(androidx.lifecycle.Lifecycle.State.STARTED) {
            while (true) {
                app.inbox.look(context)
                kotlinx.coroutines.delay(NotificationsRules.POLL_MS)
            }
        }
    }
    val tapped = app.pendingNotification
    androidx.compose.runtime.LaunchedEffect(tapped) {
        val (id, appId, url) = tapped ?: return@LaunchedEffect
        app.pendingNotification = null
        if (id == null || appId == null) { nav.home(); nav.push(Screen.Notifications()); return@LaunchedEffect }
        nav.home()
        runCatching { app.ownwingID.markNotificationsRead(listOf(id)) }
        app.inbox.recount()
        if (!url.isNullOrEmpty()) openFound(app, nav, appId, url, null) else nav.push(Screen.Notifications())
    }
}

/** How a screen moves: push a screen, go back, go home, open an outside page in the browser. */
class Nav(val push: (Screen) -> Unit, val pop: () -> Unit, val home: () -> Unit, val openUrl: (String) -> Unit)

/**
 * The app's language (decision 0024): the one chosen for the person's OwnWing account, one choice for the phones and the web,
 * kept here for the next launch; Automatic (none chosen) is the phone's own. Its catalog from assets/locales, Android's ICU for plurals.
 */
object Language {
    const val KEY = "ownwing.language"

    fun load(context: android.content.Context, prefs: app.ownwing.core.KeyValueStore = Prefs(context)) {
        val list = context.resources.configuration.locales
        I18n.phone = (0 until list.size()).map { list[it].toLanguageTag() }
        I18n.spoken = (runCatching { context.assets.list("locales")?.toSet() }.getOrNull() ?: emptySet()).map { it.removeSuffix(".json") }.toSet() - "en"
        I18n.chosen = prefs.string(KEY).orEmpty()
        val l = LanguageRules.negotiate(I18n.chosen, I18n.phone) { it in I18n.spoken }
        val loc = I18n.formats(l)
        I18n.catalog = if (l.code !in I18n.spoken) emptyMap() else runCatching {
            val text = context.assets.open("locales/${l.code}.json").bufferedReader().use { it.readText() }
            app.ownwing.core.OwnWingJson.decodeFromString<Map<String, String>>(text)
        }.getOrDefault(emptyMap())
        I18n.locale = loc.toLanguageTag()
        I18n.formats = loc
        CldrHolder.cldr = AndroidCldr()
        I18n.formatter = { pattern, vars ->
            android.icu.text.MessageFormat(pattern, android.icu.util.ULocale.forLocale(loc)).format(vars.mapValues { it.value ?: "" })
        }
    }
}
