package app.ownwing.app

import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import android.Manifest
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import app.ownwing.core.ModuleID
import app.ownwing.core.t
import app.ownwing.sync.SyncAccount
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.SwitchRow

/** Is Android's own Calendar and Contacts synced with this OwnWing (the account is on the phone)? */
val AppModel.syncOn: Boolean get() = person?.username?.let { SyncAccount.account(getApplication(), it) } != null

/**
 * Settings › Sync with Android Apps: one account on the phone keeps Android's Calendar and Contacts
 * (and Tasks, with OpenTasks installed) in step with OwnWing's, both ways.
 */
@Composable
fun SyncPage(app: AppModel) {
    val context = LocalContext.current
    val who = app.person?.username
    var on by remember(who) { mutableStateOf(who != null && SyncAccount.account(context, who) != null) }
    val calendar = app.connected[ModuleID.CALENDAR] == true
    val contacts = app.connected[ModuleID.CONTACTS] == true
    val tasksAvailable = SyncAccount.available(context, SyncAccount.TASKS_AUTHORITY)
    fun enable() {
        val who = app.person?.username ?: return
        SyncAccount.enable(context, who, app.ownwingIDHost)
        on = true
    }
    val permissions = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { granted ->
        if (granted[Manifest.permission.WRITE_CALENDAR] == true || granted[Manifest.permission.WRITE_CONTACTS] == true) enable()
    }
    OwnWingGroup(footer = t("android.settings.sync.footer", "Your calendars and contacts appear in Android's own Calendar and Contacts apps, and changes made in either place show in both. It signs in as this phone, with no app password.")) {
        SwitchRow(t("android.settings.sync.toggle", "Sync Calendar and Contacts"), on, { want ->
            if (want) permissions.launch(arrayOf(Manifest.permission.READ_CALENDAR, Manifest.permission.WRITE_CALENDAR, Manifest.permission.READ_CONTACTS, Manifest.permission.WRITE_CONTACTS) + if (tasksAvailable) arrayOf("org.dmfs.permission.READ_TASKS", "org.dmfs.permission.WRITE_TASKS") else emptyArray())
            else { who?.let { SyncAccount.disable(context, it) }; on = false }
        })
        if (on) OwnWingRow(t("android.settings.sync.now", "Sync Now"), onClick = { SyncAccount.syncNow(context) })
    }
    OwnWingGroup(
        header = t("android.settings.sync.what", "What syncs"),
        footer = if (tasksAvailable) null else t("android.settings.sync.tasks_footer", "Reminders reach Android's tasks through OpenTasks (free, on F-Droid). Install it, then turn sync off and on again. Until then Reminders stay in this app."),
    ) {
        OwnWingRow(t("android.module.calendar", "Calendar"), value = status(calendar))
        OwnWingRow(t("android.module.contacts", "Contacts"), value = status(contacts))
        OwnWingRow(t("android.module.reminders", "Reminders"), value = if (tasksAvailable) t("android.settings.sync.opentasks", "Through OpenTasks") else t("android.settings.sync.in_app", "In the app only"))
    }
}

private fun status(connected: Boolean) = if (connected) t("android.settings.sync.ready", "Ready") else t("android.settings.sync.not_connected", "Not connected")
