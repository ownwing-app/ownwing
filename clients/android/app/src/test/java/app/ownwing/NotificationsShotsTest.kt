package app.ownwing

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.cash.paparazzi.Paparazzi
import app.ownwing.app.NotificationMark
import app.ownwing.app.NotificationSettingRow
import app.ownwing.app.NotificationSettingsContent
import app.ownwing.app.NotificationsActions
import app.ownwing.app.NotificationsContent
import app.ownwing.app.NotificationsUi
import app.ownwing.app.notificationDays
import app.ownwing.core.AppNotification
import app.ownwing.core.Envelope
import app.ownwing.core.I18n
import app.ownwing.core.ModuleID
import app.ownwing.core.NotificationAction
import app.ownwing.core.NotificationList
import app.ownwing.core.NotificationSettings
import app.ownwing.core.OwnWingJson
import app.ownwing.core.t
import app.ownwing.ui.OwnWingTheme
import app.ownwing.ui.TonalPushedTopBar
import org.junit.After
import org.junit.Rule
import org.junit.Test
import java.io.File
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.util.Locale
import java.util.TimeZone

/**
 * Notifications as still pictures (`app.ownwing_Notifications*`): the inbox (grouped by app within a day, the alerts
 * banner), Files' own place (from its bell), Settings › Notifications; light and dark. Home's bell is in [HubShots].
 */
object NotificationsShots {
    init { I18n.formatter = { pattern, vars -> com.ibm.icu.text.MessageFormat(pattern, Locale.ENGLISH).format(vars) } }
    private const val NOW = HubShots.NOW
    private const val MIN = 60_000L
    private fun contract(path: String) = File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", path)

    /** OwnWing's answer (packages/contracts/notifications/list.json, last night) with this morning's and last week's in front and behind. */
    private val list: NotificationList by lazy {
        val l = OwnWingJson.decodeFromString(Envelope.serializer(NotificationList.serializer()), contract("notifications/list.json").readText()).data!!
        val today = listOf(
            AppNotification("n_today1", "calendar", "event.soon", "Team sync in 15 minutes", "10:00 AM · Room 2", "https://calendar.example.com/event/alice/work/sync", NOW - 5 * MIN),
            AppNotification("n_today2", "files", "storage.low", "Your drive is almost full", "1.8 GB left of 100 GB. Empty the trash or free up space.", "https://files.example.com/storage", NOW - 42 * MIN),
            AppNotification("n_today3", "files", "link.opened", "Someone opened “Holiday plans”", null, "https://files.example.com/drive/12", NOW - 95 * MIN, read = true),
            AppNotification("n_today4", "photos", "memory", "A year ago today", "12 photos from Lisbon", "https://photos.example.com/search?q=Lisbon", NOW - 130 * MIN, read = true,
                actions = listOf(NotificationAction("open", "Open album", "https://photos.example.com/search?q=Lisbon"))),
        )
        val older = listOf(
            AppNotification("n_old1", "files", "share", "Sam shared “Recipes” with you", "A folder, can view", "https://files.example.com/drive/7", NOW - 4 * 24 * 60 * MIN, read = true),
        )
        l.copy(items = today + l.items + older, unread = l.unread + 2)
    }

    private fun name(id: String) = list.apps.firstOrNull { it.app == id }?.name ?: ModuleID.of(id)?.title ?: id
    private fun mark(id: String): @Composable (Dp) -> Unit = { size -> NotificationMark(null, id, name(id), list.apps.firstOrNull { it.app == id }?.color, size) }

    private fun ui(app: String?, banner: Boolean): NotificationsUi {
        val items = list.items.filter { app == null || it.app == app }
        val days = notificationDays(
            items, byApp = app == null, today = Instant.ofEpochMilli(NOW).atZone(ZoneOffset.UTC).toLocalDate(), zone = ZoneOffset.UTC, locale = Locale.US,
            name = ::name, mark = ::mark,
            formatDate = { d: LocalDate, year: Boolean -> d.format(DateTimeFormatter.ofPattern(if (year) "EEEE, MMMM d, y" else "EEEE, MMMM d", Locale.US)) },
        )
        return NotificationsUi(days, items.count { !it.read }, loading = false, error = null, more = false, banner = banner)
    }

    @Composable
    fun Inbox(dark: Boolean) {
        TimeZone.setDefault(TimeZone.getTimeZone("UTC"))
        OwnWingTheme(if (dark) "dark" else "light") {
            NotificationsContent(ui(null, banner = true), NotificationsActions(), onBack = {}, trailing = {})
        }
    }

    @Composable
    fun Empty(dark: Boolean) {
        OwnWingTheme(if (dark) "dark" else "light") {
            NotificationsContent(NotificationsUi(emptyList(), 0, loading = false, error = null, more = false, banner = false), NotificationsActions(), onBack = {})
        }
    }

    /** Files' own Notifications, opened from the bell in Files' top bar: the same rows with no app headings, in Files' colours. */
    @Composable
    fun FilesPlace(dark: Boolean) {
        OwnWingTheme(if (dark) "dark" else "light", module = ModuleID.FILES) {
            NotificationsContent(ui("files", banner = false), NotificationsActions(), onBack = {})
        }
    }

    /** Files' top bar on its first screen: search, the bell with Files' unread count, the avatar. */
    @Composable
    fun FilesBar(dark: Boolean) {
        OwnWingTheme(if (dark) "dark" else "light", module = ModuleID.FILES) {
            Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) {
                app.ownwing.ui.RootTopBar(t("android.files.my_drive", "My Drive"), actions = {
                    androidx.compose.material3.IconButton({}) { androidx.compose.material3.Icon(app.ownwing.ui.symbols.Sym.Search, null) }
                    app.ownwing.app.NotificationsBellButton(2, {})
                    androidx.compose.material3.IconButton({}) { app.ownwing.ui.Avatar("Alice Martin", "a", 32.dp) }
                })
            }
        }
    }

    @Composable
    fun Settings(dark: Boolean, refused: Boolean = false) {
        val s = OwnWingJson.decodeFromString(Envelope.serializer(NotificationSettings.serializer()), contract("notifications/settings.json").readText()).data!!
        OwnWingTheme(if (dark) "dark" else "light") {
            Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) {
                Column(Modifier.fillMaxSize()) {
                    TonalPushedTopBar(t("android.notifications.title", "Notifications"), onBack = {}, scrollBehavior = null, container = MaterialTheme.colorScheme.surface)
                    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 8.dp)) {
                        NotificationSettingsContent(
                            alerts = !refused, refused = refused, onAlerts = {}, openSettings = {},
                            apps = s.apps.map { a -> NotificationSettingRow(a.app, a.name, a.on) { size -> NotificationMark(null, a.app, a.name, a.color, size) } },
                            error = null, onApp = { _, _ -> },
                        )
                    }
                }
            }
        }
    }

    private val zone: TimeZone = TimeZone.getDefault()
    fun restore() = TimeZone.setDefault(zone)
}

class NotificationsLightShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = HubShots.phone, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @After fun reset() { NotificationsShots.restore() }
    @Test fun inbox() = paparazzi.snapshot("notifications_inbox_light") { NotificationsShots.Inbox(false) }
    @Test fun empty() = paparazzi.snapshot("notifications_empty_light") { NotificationsShots.Empty(false) }
    @Test fun filesPlace() = paparazzi.snapshot("notifications_files_light") { NotificationsShots.FilesPlace(false) }
    @Test fun filesBar() = paparazzi.snapshot("notifications_files_bar_light") { NotificationsShots.FilesBar(false) }
    @Test fun settings() = paparazzi.snapshot("notifications_settings_light") { NotificationsShots.Settings(false) }
    @Test fun settingsRefused() = paparazzi.snapshot("notifications_settings_refused_light") { NotificationsShots.Settings(false, refused = true) }
}

class NotificationsDarkShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = HubShots.phone, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)
    @After fun reset() { NotificationsShots.restore() }
    @Test fun inbox() = paparazzi.snapshot("notifications_inbox_dark") { NotificationsShots.Inbox(true) }
    @Test fun filesPlace() = paparazzi.snapshot("notifications_files_dark") { NotificationsShots.FilesPlace(true) }
    @Test fun filesBar() = paparazzi.snapshot("notifications_files_bar_dark") { NotificationsShots.FilesBar(true) }
    @Test fun settings() = paparazzi.snapshot("notifications_settings_dark") { NotificationsShots.Settings(true) }
}
