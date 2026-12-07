package app.ownwing.app

import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.ownwing.core.NotificationAppSetting
import app.ownwing.core.notificationSettings
import app.ownwing.core.setNotificationsOn
import app.ownwing.core.t
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.LoadingState
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingSwitch
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

/** An app in Settings › Notifications as drawn: its [mark] (40 dp), its name, its switch. */
class NotificationSettingRow(val app: String, val name: String, val on: Boolean, val mark: @Composable (Dp) -> Unit)

/**
 * Settings › Notifications (the design's references/notifications.md § Settings), drawn from plain data:
 * `Alerts on this device` with its footer (the system's refusal and `Open Settings` when it said no), then `Apps`,
 * each with its mark and a switch ([apps] null while loading).
 */
@Composable
fun NotificationSettingsContent(
    alerts: Boolean, refused: Boolean, onAlerts: (Boolean) -> Unit, openSettings: () -> Unit,
    apps: List<NotificationSettingRow>?, error: String?, onApp: (NotificationSettingRow, Boolean) -> Unit,
) {
    OwnWingGroup(
        footer = if (refused) t("android.notifications.refused", "Alerts are turned off in the system's Settings.")
        else t("android.notifications.alerts_footer", "OwnWing checks for new notifications while it's open, and on phones in the background."),
    ) {
        OwnWingRow(
            t("android.notifications.alerts_device", "Alerts on this device"), onClick = { onAlerts(!alerts) },
            trailing = { OwnWingSwitch(alerts, onAlerts) }, modifier = Modifier.testTag("notifications.alerts"),
        )
    }
    if (refused) TextButton(openSettings, Modifier.padding(start = 4.dp, bottom = 16.dp).testTag("notifications.open_settings")) {
        Text(t("android.notifications.open_settings", "Open Settings"))
    }
    if (error != null) ErrorBanner(error, Modifier.padding(bottom = 16.dp))
    if (apps == null) { if (error == null) LoadingState(); return }
    OwnWingGroup(
        header = t("android.notifications.apps", "Apps"),
        footer = t("android.notifications.apps_footer", "An app that's off sends you nothing. What it sent before stays until you clear it."),
    ) {
        for (a in apps) OwnWingRow(
            a.name, icon = { a.mark(40.dp) }, onClick = { onApp(a, !a.on) },
            trailing = { OwnWingSwitch(a.on, { onApp(a, it) }) }, modifier = Modifier.testTag("notifications.app.${a.app}"),
        )
    }
}

/** The page on OwnWing: the apps' switches are the person's (every system); the alerts switch is this phone's. */
@Composable
fun NotificationSettingsPage(app: AppModel) {
    val scope = rememberCoroutineScope()
    val alerts = rememberAlertsControl(app)
    var apps by remember { mutableStateOf<List<NotificationAppSetting>?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(Unit) {
        try { apps = app.ownwingID.notificationSettings().apps } catch (e: CancellationException) { throw e } catch (e: Exception) { error = e.sentence }
    }
    NotificationSettingsContent(
        alerts = alerts.checked, refused = alerts.refused,
        onAlerts = { on -> if (on) alerts.turnOn() else alerts.turnOff() }, openSettings = alerts::openSettings,
        apps = apps?.map { a -> NotificationSettingRow(a.app, a.name, a.on) { size -> NotificationMark(app, a.app, a.name, a.color, size) } },
        error = error,
        onApp = { row, on ->
            val before = apps
            apps = before?.map { if (it.app == row.app) it.copy(on = on) else it }
            scope.launch {
                try { apps = app.ownwingID.setNotificationsOn(row.app, on).apps; error = null }
                catch (e: CancellationException) { throw e } catch (e: Exception) { apps = before; error = e.sentence }
            }
        },
    )
}
