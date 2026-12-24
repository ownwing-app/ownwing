package app.ownwing.app

import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import app.ownwing.core.AppNotification
import app.ownwing.core.ModuleID
import app.ownwing.core.NotificationAction
import app.ownwing.core.NotificationApp
import app.ownwing.core.NotificationsRules
import app.ownwing.core.OWNWING_APP
import app.ownwing.core.appLocale
import app.ownwing.core.clearNotifications
import app.ownwing.core.markNotificationsRead
import app.ownwing.core.notifications
import app.ownwing.core.t
import app.ownwing.ui.AppMark
import app.ownwing.ui.ConfirmDialog
import app.ownwing.ui.DropdownMenu
import app.ownwing.ui.Bird
import app.ownwing.ui.EmptyState
import app.ownwing.ui.LoadingState
import app.ownwing.ui.LocalAccountHost
import app.ownwing.ui.ModuleMark
import app.ownwing.ui.OwnWingRefresh
import app.ownwing.ui.OwnWingTileMark
import app.ownwing.ui.RoomScaffold
import app.ownwing.ui.RootTopBar
import app.ownwing.ui.room
import app.ownwing.ui.segmentShape
import app.ownwing.ui.symbols.Sym
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

// The inbox and each app's Notifications place, one screen (the design's references/notifications.md § The list):
// a large top app bar with the overflow (Mark all as read, Clear all), the alerts banner, the rows by day (and by app
// within a day in the inbox) as segmented lists, swipe to Clear or Mark as read, paging as the end comes into view.

/** A row as drawn: the notification, its time (`2:14 PM`) and its app's [mark]. */
class NotificationRowUi(val n: AppNotification, val time: String, val mark: @Composable (Dp) -> Unit)

/** One app's rows within a day: [name] and [mark] head them in the inbox; null in an app's own place (no heading). */
class NotificationGroupUi(val key: String, val name: String?, val mark: (@Composable (Dp) -> Unit)?, val rows: List<NotificationRowUi>)

/** A day: `Today`, `Yesterday` or its date, then its groups. */
class NotificationDayUi(val key: String, val title: String, val groups: List<NotificationGroupUi>)

/** What the list shows. [banner]: `Get alerts on this phone?`; [more]: another page waits (it loads as the end shows). */
class NotificationsUi(
    val days: List<NotificationDayUi>, val unread: Int, val loading: Boolean, val error: String?, val more: Boolean,
    val banner: Boolean, val refreshing: Boolean = false,
) {
    val isEmpty: Boolean get() = days.isEmpty()
}

/** What the list's parts do. */
class NotificationsActions(
    val open: (AppNotification) -> Unit = {}, val action: (AppNotification, NotificationAction) -> Unit = { _, _ -> },
    val read: (AppNotification) -> Unit = {}, val clear: (AppNotification) -> Unit = {},
    val readAll: () -> Unit = {}, val clearAll: () -> Unit = {}, val more: () -> Unit = {}, val refresh: () -> Unit = {},
    val turnOn: () -> Unit = {}, val notNow: () -> Unit = {},
)

/**
 * The days of [items] as the list draws them ([NotificationsRules.days]): grouped by app within a day when [byApp] (the
 * inbox), the headings' names and marks from [name] and [mark]; [formatDate] writes a day that isn't today or yesterday.
 */
fun notificationDays(
    items: List<AppNotification>, byApp: Boolean, today: LocalDate, zone: ZoneId, locale: Locale,
    name: (String) -> String, mark: (String) -> @Composable (Dp) -> Unit, formatDate: (LocalDate, Boolean) -> String,
): List<NotificationDayUi> {
    val time = DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT).withLocale(locale)
    return NotificationsRules.days(items, zone, byApp).map { d ->
        NotificationDayUi(
            d.date.toString(), NotificationsRules.dayTitle(d.date, today, formatDate),
            d.groups.map { g ->
                NotificationGroupUi(
                    "${d.date}/${g.app ?: "all"}", g.app?.let(name), g.app?.let(mark),
                    g.items.map { n -> NotificationRowUi(n, time.format(Instant.ofEpochMilli(n.time).atZone(zone)), mark(n.app)) },
                )
            },
        )
    }
}

/** An app's mark by id: its module's, OwnWing's own, an extension's (the launcher's picture), else its initial on its colour. */
@Composable
fun NotificationMark(app: AppModel?, id: String, name: String, color: String?, size: Dp) {
    val m = ModuleID.of(id)
    when {
        m != null -> ModuleMark(m, size)
        id == OWNWING_APP -> OwnWingTileMark(size)
        else -> {
            val e = app?.directory?.firstOrNull { it.id == id }
            AppMark(e?.name ?: name, e?.color ?: color, e?.mark, size)
        }
    }
}

/**
 * The bell: `Notifications` with the unread [count] as a badge (ink on the wall, `99+` above 99, none at 0); read aloud as
 * `Notifications, {count} unread`.
 */
@Composable
fun NotificationsBellButton(count: Int, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val room = MaterialTheme.room
    val badge = NotificationsRules.badge(count)
    val label = if (count > 0) t("android.notifications.bell_unread", "Notifications, {count} unread", mapOf("count" to count)) else t("android.notifications.title", "Notifications")
    IconButton(onClick, modifier.testTag("notifications.bell").semantics { contentDescription = label }) {
        BadgedBox(badge = { if (badge != null) Badge(containerColor = room.ink, contentColor = room.onInk) { Text(badge) } }) {
            Icon(Sym.Notifications, null)
        }
    }
}

/** A module's bell (its root screens' top app bar, before the avatar): its own unread count, opening its Notifications. */
@Composable
fun NotificationsBell(appId: String) {
    val host = LocalAccountHost.current ?: return
    NotificationsBellButton(host.app.inbox.unread(appId), { host.nav.push(Screen.Notifications(appId)) })
}

/** The list's picture, drawn from plain data (the screenshots draw it without a server). [onBack] null: no back arrow. */
@Composable
fun NotificationsContent(ui: NotificationsUi, act: NotificationsActions, onBack: (() -> Unit)?, modifier: Modifier = Modifier, trailing: @Composable RowScope.() -> Unit = {}) {
    val c = MaterialTheme.colorScheme
    val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    var menu by remember { mutableStateOf(false) }
    var confirm by remember { mutableStateOf(false) }
    RoomScaffold(
        modifier = modifier.nestedScroll(scroll.nestedScrollConnection).testTag("notifications"),
        contentWindowInsets = WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal),
        topBar = {
            RootTopBar(
                t("android.notifications.title", "Notifications"), scrollBehavior = scroll,
                navigationIcon = onBack?.let { back -> { IconButton(back) { Icon(Sym.ArrowBack, t("android.bars.back", "Back")) } } },
                actions = {
                    if (!ui.isEmpty) Box {
                        IconButton({ menu = true }, Modifier.testTag("notifications.more")) { Icon(Sym.MoreVert, t("android.notifications.more_options", "More options")) }
                        DropdownMenu(menu, { menu = false }) {
                            if (ui.unread > 0) DropdownMenuItem(
                                { Text(t("android.notifications.mark_all_read", "Mark all as read")) }, { menu = false; act.readAll() },
                                leadingIcon = { Icon(Sym.Check, null) },
                            )
                            DropdownMenuItem(
                                { Text(t("android.notifications.clear_all", "Clear all")) }, { menu = false; confirm = true },
                                leadingIcon = { Icon(Sym.DeleteSweep, null) },
                            )
                        }
                    }
                    trailing()
                },
            )
        },
    ) { pad ->
        OwnWingRefresh(ui.refreshing, act.refresh, Modifier.fillMaxSize().padding(pad)) {
            val bottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
            if (ui.isEmpty && !ui.loading && ui.error == null) Column(Modifier.fillMaxSize()) {
                if (ui.banner) Box(Modifier.padding(start = 16.dp, end = 16.dp, top = 16.dp)) { AlertsBanner(act.turnOn, act.notNow) }
                EmptyState(
                    Bird.Quiet,
                    t("android.notifications.empty", "No notifications"),
                    t("android.notifications.empty_text", "When your apps have something to tell you, it shows up here."),
                    Modifier.weight(1f),
                )
            } else LazyColumn(Modifier.fillMaxSize().testTag("notifications.list"), contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 16.dp, bottom = bottom + 24.dp)) {
                if (ui.banner) item(key = "banner") { AlertsBanner(act.turnOn, act.notNow) }
                if (ui.error != null && ui.isEmpty) item(key = "error") { app.ownwing.ui.ErrorBanner(ui.error, Modifier.padding(vertical = 8.dp)) }
                if (ui.isEmpty && ui.loading) item(key = "loading") { LoadingState(Modifier.padding(top = 48.dp)) }
                ui.days.forEachIndexed { di, d ->
                    item(key = "day-${d.key}") {
                        Text(
                            d.title, style = MaterialTheme.typography.titleSmall, color = c.onSurfaceVariant,
                            modifier = Modifier.fillMaxWidth().padding(top = if (di == 0) 0.dp else 16.dp, bottom = 8.dp).semantics { heading() },
                        )
                    }
                    d.groups.forEachIndexed { gi, g ->
                        if (g.name != null && g.mark != null) item(key = "app-${g.key}") { AppHeading(g.name, g.mark, top = if (gi == 0) 0.dp else 12.dp) }
                        g.rows.forEachIndexed { i, r ->
                            item(key = "row-${r.n.id}") {
                                Box(Modifier.padding(top = if (i == 0) 0.dp else 2.dp).animateItem()) {
                                    NotificationRow(r, segmentShape(i == 0, i == g.rows.lastIndex), act)
                                }
                            }
                        }
                    }
                }
                if (ui.more) item(key = "more") {
                    LoadingState()
                    LaunchedEffect(ui.days.sumOf { d -> d.groups.sumOf { it.rows.size } }) { act.more() }
                }
            }
        }
    }
    if (confirm) ConfirmDialog(
        title = t("android.notifications.clear_all_title", "Clear all notifications?"),
        text = t("android.notifications.clear_all_text", "They're removed for good."),
        confirm = t("android.notifications.clear", "Clear"), cancel = t("android.notifications.cancel", "Cancel"),
        onConfirm = { confirm = false; act.clearAll() }, onDismiss = { confirm = false }, icon = Sym.DeleteSweep,
    )
}

/** The banner at the top of the list until it is answered: `Get alerts on this phone?`, `Turn on`, `Not now`. */
@Composable
private fun AlertsBanner(turnOn: () -> Unit, notNow: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Row(
        Modifier.fillMaxWidth().padding(bottom = 8.dp).clip(MaterialTheme.shapes.largeIncreased).background(c.primaryContainer)
            .padding(start = 16.dp, end = 8.dp, top = 12.dp, bottom = 8.dp).testTag("notifications.banner"),
        verticalAlignment = Alignment.Top, horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Icon(Sym.Notifications, null, tint = c.onPrimaryContainer, modifier = Modifier.padding(top = 2.dp))
        Column(Modifier.weight(1f)) {
            Text(t("android.notifications.banner", "Get alerts on this phone?"), style = MaterialTheme.typography.titleSmall, color = c.onPrimaryContainer, modifier = Modifier.padding(top = 4.dp, end = 8.dp))
            Row(Modifier.align(Alignment.End).padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                TextButton(notNow) { Text(t("android.notifications.not_now", "Not now")) }
                TextButton(turnOn) { Text(t("android.notifications.turn_on", "Turn on")) }
            }
        }
    }
}

/** An app's heading within a day, in the inbox: its mark at 20 and its name (13 semibold, secondary). */
@Composable
private fun AppHeading(name: String, mark: @Composable (Dp) -> Unit, top: Dp) {
    Row(
        Modifier.fillMaxWidth().padding(top = top, bottom = 8.dp).semantics(mergeDescendants = true) { heading() },
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        mark(20.dp)
        Text(name, style = MaterialTheme.typography.labelLarge.merge(TextStyle(fontSize = 13.sp, lineHeight = 18.sp, fontWeight = FontWeight.SemiBold)), color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/**
 * A row, one tile of the segmented list: the unread dot, the app's mark (32), the title (two lines at most) with the
 * time at the end of its line, the body (three lines), the actions as small outlined buttons. Swiped towards the start
 * it clears, towards the end it is marked read; a tap opens it.
 */
@Composable
private fun NotificationRow(r: NotificationRowUi, shape: Shape, act: NotificationsActions) {
    val c = MaterialTheme.colorScheme
    val n = r.n
    val readLabel = t("android.notifications.mark_read", "Mark as read")
    val clearLabel = t("android.notifications.clear", "Clear")
    val state = rememberSwipeToDismissBoxState()
    val scope = rememberCoroutineScope()
    SwipeToDismissBox(
        state = state,
        onDismiss = { v ->
            when (v) {
                SwipeToDismissBoxValue.EndToStart -> act.clear(n)
                SwipeToDismissBoxValue.StartToEnd -> { act.read(n); scope.launch { state.reset() } }
                else -> {}
            }
        },
        modifier = Modifier.clip(shape),
        enableDismissFromStartToEnd = !n.read,
        enableDismissFromEndToStart = true,
        backgroundContent = {
            val dir = state.dismissDirection
            if (dir != SwipeToDismissBoxValue.Settled) {
                val reading = dir == SwipeToDismissBoxValue.StartToEnd
                Row(
                    Modifier.fillMaxSize().background(if (reading) c.primaryContainer else c.errorContainer).padding(horizontal = 24.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = if (reading) Arrangement.Start else Arrangement.End,
                ) {
                    Icon(if (reading) Sym.Check else Sym.Delete, if (reading) readLabel else clearLabel, tint = if (reading) c.onPrimaryContainer else c.onErrorContainer)
                }
            }
        },
    ) {
        Row(
            Modifier.fillMaxWidth().background(c.surfaceContainer)
                .clickable { act.open(n) }
                .semantics {
                    customActions = listOfNotNull(
                        if (!n.read) CustomAccessibilityAction(readLabel) { act.read(n); true } else null,
                        CustomAccessibilityAction(clearLabel) { act.clear(n); true },
                    )
                }
                .heightIn(min = 72.dp).padding(start = 12.dp, end = 16.dp, top = 12.dp, bottom = 12.dp)
                .testTag("notifications.row.${n.id}"),
            verticalAlignment = Alignment.Top,
        ) {
            // the unread dot sits in its own slot, so read and unread marks line up
            Box(Modifier.width(8.dp).height(32.dp), contentAlignment = Alignment.Center) {
                if (!n.read) Box(Modifier.size(8.dp).clip(CircleShape).background(c.primary))
            }
            Spacer(Modifier.width(8.dp))
            r.mark(32.dp)
            Column(Modifier.weight(1f).padding(start = 16.dp)) {
                Row(verticalAlignment = Alignment.Top) {
                    Text(
                        n.title, style = MaterialTheme.typography.titleSmall.merge(TextStyle(fontSize = 15.sp, lineHeight = 20.sp, fontWeight = FontWeight.SemiBold)),
                        color = if (n.read) c.onSurfaceVariant else c.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f),
                    )
                    Text(r.time, style = MaterialTheme.typography.labelMedium.merge(TextStyle(fontSize = 13.sp, lineHeight = 20.sp, fontWeight = FontWeight.Normal, fontFeatureSettings = "tnum")), color = c.onSurfaceVariant, maxLines = 1, modifier = Modifier.padding(start = 8.dp))
                }
                n.body?.takeIf { it.isNotEmpty() }?.let { body ->
                    Text(body, style = MaterialTheme.typography.bodyMedium.merge(TextStyle(fontSize = 15.sp, lineHeight = 20.sp)), color = c.onSurfaceVariant, maxLines = 3, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 2.dp))
                }
                if (n.actions.isNotEmpty()) FlowRow(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    for (a in n.actions.take(3)) FilledTonalButton(
                        { act.action(n, a) }, Modifier.heightIn(min = 32.dp), contentPadding = ButtonDefaults.ExtraSmallContentPadding,
                    ) { Text(a.title, style = MaterialTheme.typography.labelLarge) }
                }
            }
        }
    }
}

/**
 * The list on a server: the inbox ([appId] null, grouped by app within a day) or one app's place. Asks OwnWing for 50 at
 * a time, again when the open app's look found something new ([NotificationsCenter.revision]); reading and clearing
 * change the list at once and then OwnWing; a tap opens the notification the way a search hit opens and marks it read.
 */
@Composable
fun NotificationsScreen(app: AppModel, nav: Nav, appId: String?, onBack: (() -> Unit)?, trailing: @Composable RowScope.() -> Unit = {}) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val items = remember(appId) { mutableStateListOf<AppNotification>() }
    var apps by remember(appId) { mutableStateOf<List<NotificationApp>>(emptyList()) }
    var next by remember(appId) { mutableStateOf<Long?>(null) }
    var loading by remember(appId) { mutableStateOf(true) }
    var refreshing by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var unread by remember(appId) { mutableStateOf(0) }
    val alerts = rememberAlertsControl(app)

    suspend fun load() {
        try {
            val list = app.ownwingID.notifications(app = appId, limit = NotificationsRules.PAGE)
            items.clear(); items.addAll(list.items); apps = list.apps; next = list.next; unread = list.unread; error = null
            if (appId == null) app.inbox.counts(list)
        } catch (e: CancellationException) { throw e } catch (e: Exception) { error = e.sentence }
        loading = false
    }
    suspend fun more() {
        val before = next ?: return
        try {
            val list = app.ownwingID.notifications(app = appId, before = before, limit = NotificationsRules.PAGE)
            items.addAll(list.items.filter { n -> items.none { it.id == n.id } }); next = list.next
        } catch (e: CancellationException) { throw e } catch (_: Exception) { next = null }
    }
    LaunchedEffect(appId, app.inbox.revision) { load() }

    /** A change made here, then OwnWing; the counts follow, and a failure reloads what OwnWing holds. */
    fun change(ids: List<String>?, block: suspend () -> Unit) {
        if (ids != null) NotificationAlerts.dismiss(context, ids) else NotificationAlerts.dismissAll(context, appId)
        scope.launch {
            try { block() } catch (e: CancellationException) { throw e } catch (_: Exception) { load() }
            app.inbox.recount()
        }
    }
    fun read(n: AppNotification) {
        if (n.read) return
        val i = items.indexOfFirst { it.id == n.id }
        if (i >= 0) items[i] = items[i].copy(read = true)
        unread = (unread - 1).coerceAtLeast(0)
        change(listOf(n.id)) { app.ownwingID.markNotificationsRead(listOf(n.id)) }
    }
    fun clear(n: AppNotification) {
        items.removeAll { it.id == n.id }
        if (!n.read) unread = (unread - 1).coerceAtLeast(0)
        change(listOf(n.id)) { app.ownwingID.clearNotifications(listOf(n.id)) }
    }
    fun origin(id: String) = apps.firstOrNull { it.app == id }?.url
    val act = NotificationsActions(
        open = { n -> read(n); n.url?.takeIf { it.isNotEmpty() }?.let { openFound(app, nav, n.app, it, origin(n.app)) } },
        action = { n, a -> read(n); if (a.url.isNotEmpty()) openFound(app, nav, n.app, a.url, origin(n.app)) },
        read = ::read, clear = ::clear,
        readAll = {
            for (i in items.indices) if (!items[i].read) items[i] = items[i].copy(read = true)
            unread = 0
            change(null) { app.ownwingID.markNotificationsRead(app = appId) }
        },
        clearAll = { items.clear(); next = null; unread = 0; change(null) { app.ownwingID.clearNotifications(app = appId) } },
        more = { scope.launch { more() } },
        refresh = { refreshing = true; scope.launch { load(); refreshing = false } },
        turnOn = alerts::turnOn, notNow = alerts::notNow,
    )

    val locale = appLocale()
    val zone = ZoneId.systemDefault()
    fun name(id: String) = apps.firstOrNull { it.app == id }?.name?.takeIf { it.isNotEmpty() } ?: app.directory.firstOrNull { it.id == id }?.name ?: ModuleID.of(id)?.title ?: if (id == OWNWING_APP) "OwnWing" else id
    val days = notificationDays(
        items.toList(), byApp = appId == null, today = LocalDate.now(zone), zone = zone, locale = locale, name = ::name,
        mark = { id -> { size -> NotificationMark(app, id, name(id), apps.firstOrNull { it.app == id }?.color, size) } },
        formatDate = { date, year -> date.format(DateTimeFormatter.ofPattern(android.text.format.DateFormat.getBestDateTimePattern(locale, if (year) "EEEEdMMMMy" else "EEEEdMMMM"), locale)) },
    )
    NotificationsContent(
        NotificationsUi(days, unread, loading, error, next != null, alerts.banner, refreshing),
        act, onBack, trailing = trailing,
    )
}

/** The locale times and dates are written in (as Home's date line). */
private fun appLocale(): Locale = appLocale

/**
 * This phone's alerts switch (`Alerts on this device`): wanted here, and allowed by the system; [turnOn] asks Android
 * 13's permission when it isn't given yet (never on load), [refused] when the system said no.
 */
class AlertsControl(
    val wanted: Boolean, val granted: Boolean, val banner: Boolean,
    private val on: () -> Unit, private val off: () -> Unit, private val dismiss: () -> Unit, private val settings: () -> Unit,
) {
    val checked: Boolean get() = wanted && granted
    val refused: Boolean get() = wanted && !granted
    fun turnOn() = on()
    fun turnOff() = off()
    fun notNow() = dismiss()
    fun openSettings() = settings()
}

@Composable
fun rememberAlertsControl(app: AppModel): AlertsControl {
    val context = LocalContext.current
    var revision by remember { mutableStateOf(0) }
    var granted by remember { mutableStateOf(NotificationAlerts.granted(context)) }
    // back from the system's Settings, or the shade: what it says now
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { granted = NotificationAlerts.granted(context) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok -> granted = ok && NotificationAlerts.granted(context); revision++ }
    val prefs = app.prefs
    val wanted = remember(revision) { NotificationAlerts.wanted(prefs) }
    val answered = remember(revision) { NotificationAlerts.bannerAnswered(prefs) }
    return AlertsControl(
        wanted = wanted, granted = granted, banner = !answered,
        on = {
            NotificationAlerts.setWanted(context, true, prefs); revision++
            if (!granted && Build.VERSION.SDK_INT >= 33) ask.launch(android.Manifest.permission.POST_NOTIFICATIONS)
        },
        off = { NotificationAlerts.setWanted(context, false, prefs); revision++ },
        dismiss = { NotificationAlerts.dismissBanner(prefs); revision++ },
        settings = { runCatching { context.startActivity(NotificationAlerts.systemSettings(context)) } },
    )
}
