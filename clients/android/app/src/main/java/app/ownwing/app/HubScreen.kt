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
import androidx.compose.ui.unit.dp
import app.ownwing.core.HomeText
import app.ownwing.core.HubTodayItem
import app.ownwing.core.ModuleID
import app.ownwing.core.SearchHit
import app.ownwing.core.WorkspaceResults
import app.ownwing.core.WorkspaceSearch
import app.ownwing.core.hub
import app.ownwing.core.search
import app.ownwing.core.t
import app.ownwing.core.thumb
import app.ownwing.ui.ExtensionMark
import app.ownwing.ui.ModuleAccountMenu
import app.ownwing.ui.ModuleMark
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.time.Instant
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

/** OwnWing's apps on Home, in their fixed order (the web's and the iPhone's). */
private val HomeOrder = listOf(ModuleID.PHOTOS, ModuleID.FILES, ModuleID.NOTES, ModuleID.CALENDAR, ModuleID.REMINDERS, ModuleID.CONTACTS)

/**
 * Home, one screen on the web, the iPhone and here (the design's references/home.md): the greeting with the
 * avatar, the search field (OwnWing ID searches every app), Today (from OwnWing ID), then the apps. This wires
 * the model; [HubLayout] draws it.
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
            // OwnWing ID didn't answer: nothing was searched
            WorkspaceResults(unavailable = app.directory.map { it.id })
        }
        asking = false
    }

    fun appName(id: String) = app.directory.firstOrNull { it.id == id }?.name ?: ModuleID.of(id)?.title ?: id
    fun mark(id: String): @Composable (Dp) -> Unit = { size -> AppMarkOf(app, id, size) }

    /** A hit or a Today line: its module when this person has it (Files at the item), an adaptive extension's screens, else the browser. */
    fun open(appId: String, url: String, folderName: String) {
        val m = ModuleID.of(appId)
        when {
            m != null && m in app.modules -> {
                if (m == ModuleID.FILES) app.pendingFilesLink = WorkspaceSearch.path(url) to folderName
                nav.push(Screen.Module(m))
            }
            app.adaptiveApps.any { it.id == appId } -> nav.push(Screen.Adaptive(appId))
            url.isNotEmpty() -> nav.openUrl(url)
        }
    }

    val results = query?.let { q ->
        val r = found
        HubResults(
            query = q, searching = asking || r == null,
            groups = r?.groups.orEmpty().filter { it.items.isNotEmpty() }.map { g ->
                HubResultGroup(g.app, g.name.ifEmpty { appName(g.app) }, mark(g.app), g.items.map { h -> resultRow(app, g.app, h, ::open) })
            },
            unavailable = r?.unavailable.orEmpty().map(::appName),
        )
    }

    /** A count card's app: its module when this person has it, else its address in the browser. */
    fun openApp(id: String) {
        val m = ModuleID.of(id)
        if (m != null && m in app.modules) nav.push(Screen.Module(m)) else app.directory.firstOrNull { it.id == id }?.let { nav.openUrl(it.url) }
    }
    val todayBento = hubToday(today, System.currentTimeMillis(), ZoneId.systemDefault(), ::appName, ::mark, { i -> open(i.app, i.url, "") }, ::openApp)

    val modules = HomeOrder.filter { it in app.modules }.map { m ->
        HubTile("module-${m.id}", m.title, app.connected[m] != true, { nav.push(Screen.Module(m)) }) { ModuleMark(m, TileMark, squircle = true) }
    }
    val others = app.directory.filter { ModuleID.of(it.id) == null }.map { e ->
        val go = { if (e.ui != null) nav.push(Screen.Adaptive(e.id)) else nav.openUrl(e.url) }
        HubTile("${if (e.ui != null) "adaptive" else "web"}-${e.id}", e.name, false, go) { ExtensionMark(e.name, e.color, e.mark, TileMark) }
    }

    // the entrance plays once a session (app start, sign-in), not on coming back from an app or Settings
    val play = remember { !app.homeArrived }
    LaunchedEffect(Unit) { app.homeArrived = true }
    val context = LocalContext.current
    val reduced = remember(context) {
        runCatching { android.provider.Settings.Global.getFloat(context.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f }.getOrDefault(false)
    }
    val clock = rememberHubClock(Unit, play, 2500f)

    val person = app.account?.user ?: app.person
    val hour = LocalDateTime.now().hour
    val first = HomeText.firstName(person?.name?.takeIf { it.isNotBlank() } ?: person?.username)
    HubLayout(
        hello = HomeText.hello(hour), name = first, spoken = HomeText.greeting(hour, first),
        date = dateLine(),
        avatar = { ModuleAccountMenu(settings = { nav.push(Screen.Settings()) }, showAllApps = false, avatarSize = 40.dp) },
        query = text, onQuery = { text = it },
        results = results, today = todayBento, workspace = modules, more = others,
        refreshing = refreshing,
        onRefresh = { refreshing = true; scope.launch { app.refreshAccount(); app.connectAll(); loadToday(); refreshing = false } },
        arrival = HubArrival({ clock.value }, reduced),
    )
}

private fun resultRow(app: AppModel, appId: String, h: SearchHit, open: (String, String, String) -> Unit): HubResultRow {
    val thumb = h.thumb?.takeIf { it.isNotEmpty() }
    return HubResultRow(
        "$appId/${h.id}", h.title, h.subtitle?.takeIf { it.isNotEmpty() },
        thumb?.let { path -> suspend { withContext(Dispatchers.Default) { app.ownwingID.thumb(path).let { BitmapFactory.decodeByteArray(it, 0, it.size)?.asImageBitmap() } } } },
    ) { open(appId, h.url, if (h.kind == "folder") h.title else h.subtitle ?: "") }
}

/** An app's mark by id: its module's, else the launcher's colour and initial. */
@Composable
private fun AppMarkOf(app: AppModel, id: String, size: Dp) {
    val m = ModuleID.of(id)
    if (m != null) ModuleMark(m, size, squircle = true)
    else {
        val e = app.directory.firstOrNull { it.id == id }
        ExtensionMark(e?.name ?: id, e?.color, e?.mark, size)
    }
}

/**
 * Today's bento from OwnWing ID's `today`: Next is its first event, else its first reminder; then a
 * count card for Calendar (the events) and for Reminders (the reminders due), each only when it has something.
 */
internal fun hubToday(
    items: List<HubTodayItem>, now: Long, zone: ZoneId, appName: (String) -> String, mark: (String) -> @Composable (Dp) -> Unit,
    open: (HubTodayItem) -> Unit, openApp: (String) -> Unit,
): HubToday {
    // OwnWing ID's Today holds only what is still to come, so its first event is the next one (as on the web and the iPhone)
    val next = items.firstOrNull { !it.isReminder } ?: items.firstOrNull { it.isReminder }
    val events = items.count { !it.isReminder }
    val reminders = items.count { it.isReminder }
    return HubToday(
        next?.let { n -> HubNext("${n.app}/${n.id}", mark(n.app), whenText(n, now, zone), n.title, n.subtitle?.takeIf { it.isNotEmpty() }) { open(n) } },
        listOfNotNull(
            events.takeIf { it > 0 }?.let { n ->
                HubCount("calendar", appName("calendar"), mark("calendar"), n, t("android.hub.events_today", "{n, plural, one {event today} other {events today}}", mapOf("n" to n))) { openApp("calendar") }
            },
            reminders.takeIf { it > 0 }?.let { n ->
                HubCount("reminders", appName("reminders"), mark("reminders"), n, t("android.hub.reminders_due", "{n, plural, one {reminder due} other {reminders due}}", mapOf("n" to n))) { openApp("reminders") }
            },
        ),
    )
}

/** A Today line's end: the time (`9:00 AM`), `All day`, `Overdue`, or `Today` for a reminder with no time. */
internal fun whenText(i: HubTodayItem, now: Long, zone: ZoneId): String {
    if (i.overdue(now)) return t("android.hub.today.overdue", "Overdue")
    if (i.allDay) return t("android.hub.today.all_day", "All day")
    val ms = i.time ?: return t("android.hub.today.today", "Today")
    return DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT).withLocale(java.util.Locale.getDefault()).format(Instant.ofEpochMilli(ms).atZone(zone))
}

/** The date alone, weekday + month + day in the person's language (`Sunday, December 6`). */
private fun dateLine(): String {
    val locale = java.util.Locale.getDefault()
    return LocalDateTime.now().format(DateTimeFormatter.ofPattern(android.text.format.DateFormat.getBestDateTimePattern(locale, "EEEEMMMMd"), locale))
}
