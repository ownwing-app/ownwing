package app.ownwing.app

import android.graphics.BitmapFactory
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import app.ownwing.core.HomeText
import app.ownwing.core.HubTodayItem
import app.ownwing.core.ModuleID
import app.ownwing.core.SearchHit
import app.ownwing.core.WorkspaceResults
import app.ownwing.core.WorkspaceSearch
import app.ownwing.core.appLocale
import app.ownwing.core.hub
import app.ownwing.core.search
import app.ownwing.core.t
import app.ownwing.core.thumb
import app.ownwing.ui.AppMark
import app.ownwing.ui.ModuleAccountMenu
import app.ownwing.ui.ModuleMark
import app.ownwing.ui.ModuleSeed
import app.ownwing.ui.SettingsMark
import java.time.Instant
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The apps anyone can add (what Add an app opens). */
private const val COMMUNITY_APPS = "https://ownwing.app/apps/"

/** OwnWing's apps on Home, in their fixed order (the web's and the iPhone's). */
internal val HomeOrder = listOf(ModuleID.PHOTOS, ModuleID.FILES, ModuleID.CALENDAR, ModuleID.NOTES, ModuleID.CONTACTS, ModuleID.REMINDERS)

/**
 * Home, one screen on the web, the iPhone and here: the greeting with the avatar, the search field (OwnWing searches
 * every app), the app library, then Today (from OwnWing). This wires the model; [HubLayout] draws it.
 */
@Composable
fun HubScreen(app: AppModel, nav: Nav) {
    val scope = rememberCoroutineScope()
    var refreshing by remember { mutableStateOf(false) }
    var today by remember { mutableStateOf<List<HubTodayItem>>(emptyList()) }
    var text by remember { mutableStateOf("") }
    var asking by remember { mutableStateOf(false) }
    var found by remember { mutableStateOf<WorkspaceResults?>(null) }
    val query = WorkspaceSearch.query(text)

    suspend fun loadToday() {
        today = try { app.ownwingID.hub().today } catch (e: CancellationException) { throw e } catch (_: Exception) { today }
    }
    LaunchedEffect(app.signedIn) { loadToday() }
    LaunchedEffect(query) {
        found = null
        if (query == null) { asking = false; return@LaunchedEffect }
        asking = true
        delay(WorkspaceSearch.DEBOUNCE_MS)
        found = try { app.ownwingID.search(query) } catch (e: CancellationException) { throw e } catch (_: Exception) {
            // OwnWing didn't answer: nothing was searched
            WorkspaceResults(unavailable = app.directory.map { it.id })
        }
        asking = false
    }

    fun appName(id: String) = app.directory.firstOrNull { it.id == id }?.name ?: ModuleID.of(id)?.title ?: id
    fun mark(id: String): @Composable (Dp) -> Unit = { size -> AppMarkOf(app, id, size) }

    /** A hit or a Today line: [openFound], as a notification opens. */
    fun open(appId: String, url: String, origin: String?, kind: String, title: String, subtitle: String?) =
        openFound(app, nav, appId, url, origin, kind, title, subtitle)

    val results = query?.let { q ->
        val r = found
        HubResults(
            query = q, searching = asking || r == null,
            groups = r?.groups.orEmpty().filter { it.items.isNotEmpty() }.map { g ->
                HubResultGroup(g.app, g.name.ifEmpty { appName(g.app) }, mark(g.app), g.items.map { h -> resultRow(app, g.app, h) { open(g.app, h.url, g.url, h.kind, h.title, h.subtitle) } })
            },
            unavailable = r?.unavailable.orEmpty().map(::appName),
        )
    }

    val day = hubToday(today, System.currentTimeMillis(), ZoneId.systemDefault(), ::mark) { i -> open(i.app, i.url, null, i.kind, i.title, i.subtitle) }

    val apps = homeApps(
        core = HomeOrder.filter { it in app.modules }.map { m -> HubApp("module-${m.id}", m.title, mark(m.id), app.inbox.unread(m.id), dimmed = app.connected[m] != true) { nav.push(Screen.Module(m)) } },
        others = app.directory.filter { ModuleID.of(it.id) == null }.map { e ->
            HubApp("${if (e.ui != null) "adaptive" else "web"}-${e.id}", e.name, mark(e.id), app.inbox.unread(e.id)) {
                if (e.ui != null) nav.push(Screen.Adaptive(e.id)) else nav.openUrl(e.url)
            }
        },
        settings = { nav.push(Screen.Settings()) },
    )

    // the entrance plays once a session (app start, sign-in), not on coming back from an app or Settings
    val play = remember { !app.homeArrived }
    LaunchedEffect(Unit) { app.homeArrived = true }
    val context = LocalContext.current
    val reduced = remember(context) {
        runCatching { android.provider.Settings.Global.getFloat(context.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f }.getOrDefault(false)
    }
    val clock = rememberHubClock(Unit, play, HubEntrance.end(apps.size))

    val person = app.account?.user ?: app.person
    val hour = LocalDateTime.now().hour
    val first = HomeText.firstName(person?.name?.takeIf { it.isNotBlank() } ?: person?.username)
    HubLayout(
        hello = HomeText.hello(hour), name = first, spoken = HomeText.greeting(hour, first),
        date = dateLine(),
        avatar = { ModuleAccountMenu(settings = { nav.push(Screen.Settings()) }, showAllApps = false) },
        query = text, onQuery = { text = it },
        asleep = hour < 5,
        results = results, today = day, apps = apps, onAddApp = { nav.openUrl(COMMUNITY_APPS) },
        emptyText = if (apps.size <= 1) t("android.hub.no_apps", "No apps yet. Your OwnWing admin chooses which apps you get.") else null,
        refreshing = refreshing,
        onRefresh = { refreshing = true; scope.launch { app.refreshAccount(); app.connectAll(); loadToday(); refreshing = false } },
        arrival = HubArrival({ clock.value }, reduced),
        bell = { NotificationsBellButton(app.inbox.unread, { nav.push(Screen.Notifications()) }) },
    )
}

/** The library in order: OwnWing's own apps, the extensions as the launcher lists them, then Settings. */
internal fun homeApps(core: List<HubApp>, others: List<HubApp>, settings: () -> Unit): List<HubApp> =
    core + others + HubApp("settings", t("android.settings.title", "Settings"), { SettingsMark(it) }, open = settings)

private fun resultRow(app: AppModel, appId: String, h: SearchHit, open: () -> Unit): HubResultRow {
    val thumb = h.thumb?.takeIf { it.isNotEmpty() }
    return HubResultRow(
        "$appId/${h.id}", h.title, h.subtitle?.takeIf { it.isNotEmpty() },
        thumb?.let { path -> suspend { withContext(Dispatchers.Default) { app.ownwingID.thumb(path).let { BitmapFactory.decodeByteArray(it, 0, it.size)?.asImageBitmap() } } } },
    ) { open() }
}

/** An app's mark by id: its module's, else the launcher's colour and initial. */
@Composable
private fun AppMarkOf(app: AppModel, id: String, size: Dp) {
    val m = ModuleID.of(id)
    if (m != null) ModuleMark(m, size)
    else {
        val e = app.directory.firstOrNull { it.id == id }
        AppMark(e?.name ?: id, e?.color, e?.mark, size)
    }
}

/** Lines under Next, before `{n} more today`. */
private const val TODAY_LINES = 4

/** Today from OwnWing's `today`: Next is its first event, else its first reminder; then the rest of the day in its order. */
internal fun hubToday(items: List<HubTodayItem>, now: Long, zone: ZoneId, mark: (String) -> @Composable (Dp) -> Unit, open: (HubTodayItem) -> Unit): HubToday {
    // OwnWing's Today holds only what is still to come, so its first event is the next one (as on the web and the iPhone)
    val next = items.firstOrNull { !it.isReminder } ?: items.firstOrNull()
    fun line(i: HubTodayItem) = HubLine(
        "${i.app}/${i.id}", mark(i.app), ModuleID.of(i.app)?.let(ModuleSeed::of) ?: ModuleSeed.of(null as String?),
        whenText(i, now, zone), i.title, i.subtitle?.takeIf { it.isNotEmpty() },
    ) { open(i) }
    val rest = items.filter { it !== next }
    return HubToday(next?.let(::line), rest.take(TODAY_LINES).map(::line), (rest.size - TODAY_LINES).coerceAtLeast(0))
}

/** A Today line's end: the time (`9:00 AM`), `All day`, `Overdue`, or `Today` for a reminder with no time. */
internal fun whenText(i: HubTodayItem, now: Long, zone: ZoneId): String {
    if (i.overdue(now, zone)) return t("android.hub.today.overdue", "Overdue")
    if (i.allDay && !i.isReminder) return t("android.hub.today.all_day", "All day")
    val ms = i.time?.takeUnless { i.allDay } ?: return t("android.hub.today.today", "Today")
    return DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT).withLocale(appLocale).format(Instant.ofEpochMilli(ms).atZone(zone))
}

/** The date alone, weekday + month + day in the person's language (`Sunday, December 6`). */
private fun dateLine(): String {
    val locale = appLocale
    return LocalDateTime.now().format(DateTimeFormatter.ofPattern(android.text.format.DateFormat.getBestDateTimePattern(locale, "EEEEMMMMd"), locale))
}
