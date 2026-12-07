package app.ownwing.app

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.ripple
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.ownwing.core.t
import app.ownwing.ui.ConfirmDialog
import app.ownwing.ui.SettingsIcon
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingSearchBar
import app.ownwing.ui.SettingsHue
import app.ownwing.ui.rememberPressShape
import app.ownwing.ui.symbols.Sym

/** An app's row in Settings: its mark, its name and what is wrong with it, if anything. */
class SettingsApp(val key: String, val title: String, val value: String?, val mark: @Composable () -> Unit, val onClick: () -> Unit)

/** What Settings' first page shows, apart from the model (the screenshots build one by hand). */
class SettingsHome(
    val name: String?, val username: String?, val sub: String?,
    val accounts: Int, val apps: List<SettingsApp>,
    val passkeys: String?, val twoStep: String?, val devices: String?, val showPasscode: Boolean,
    val admin: Boolean, val syncOn: Boolean, val appearance: String, val language: String,
    val host: String, val version: String, val idMark: @Composable () -> Unit,
    /** the fingerprint and app-lock rows draw themselves (they ask the system); each gets the icon to lead with */
    val faceRow: @Composable (@Composable () -> Unit) -> Unit, val lockRow: @Composable (@Composable () -> Unit) -> Unit,
    val search: @Composable (String) -> Unit,
)

/**
 * Android 16's Settings: a profile card, the search bar, then segmented groups whose rows lead with coloured
 * circles. [go] opens a page; [signOut] runs once confirmed.
 */
@Composable
fun SettingsHomeContent(h: SettingsHome, go: (SettingsPage) -> Unit, signOut: () -> Unit) {
    val c = MaterialTheme.colorScheme
    var query by remember { mutableStateOf("") }
    var confirmSignOut by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth()) {
        if (h.name != null) ProfileCard(h.name, h.username ?: "", h.sub ?: "", Modifier.padding(bottom = 12.dp)) { go(SettingsPage.Profile) }
        OwnWingSearchBar(query, { query = it }, t("android.settings.search", "Search"), Modifier.padding(bottom = 16.dp).testTag("settings.search"))
        if (query.isNotBlank()) { h.search(query); return@Column }
        OwnWingGroup {
            OwnWingRow(t("android.settings.accounts", "Accounts"), value = h.accounts.takeIf { it > 1 }?.toString(), icon = { SettingsIcon(Sym.Person, SettingsHue.Blue) }, onClick = { go(SettingsPage.Accounts) })
        }
        OwnWingGroup(
            header = t("android.settings.apps", "Apps"),
            footer = t("android.settings.apps_footer", "Each app's own settings, and the server it talks to. Which apps you have is up to your OwnWing admin."),
        ) {
            h.apps.forEach { a -> OwnWingRow(a.title, value = a.value, icon = a.mark, onClick = a.onClick) }
        }
        OwnWingGroup(
            header = t("android.settings.security_header", "Sign-in & security"),
            footer = t("android.settings.security_footer", "Passkeys, two-step codes and devices are your OwnWing account everywhere."),
        ) {
            OwnWingRow(t("android.settings.passkeys", "Passkeys"), value = h.passkeys, icon = { SettingsIcon(Sym.Key, SettingsHue.Purple) }, onClick = { go(SettingsPage.Passkeys) })
            OwnWingRow(t("android.settings.two_step", "Two-Step Codes"), value = h.twoStep, icon = { SettingsIcon(Sym.Security, SettingsHue.Blue) }, onClick = { go(SettingsPage.TwoStep) })
            OwnWingRow(t("android.settings.app_passwords", "App Passwords"), icon = { SettingsIcon(Sym.Password, SettingsHue.Green) }, onClick = { go(SettingsPage.AppPasswords) })
            OwnWingRow(t("android.settings.agents", "Connected Agents"), icon = { SettingsIcon(Sym.SmartToy, SettingsHue.Pink) }, onClick = { go(SettingsPage.Agents) })
            if (h.showPasscode) OwnWingRow(t("android.settings.passcode", "Change Passcode"), icon = { SettingsIcon(Sym.VpnKey, SettingsHue.Grey) }, onClick = { go(SettingsPage.Passcode) })
            h.faceRow { SettingsIcon(Sym.Fingerprint, SettingsHue.Teal) }
            OwnWingRow(t("android.settings.activity", "Recent Activity"), icon = { SettingsIcon(Sym.History, SettingsHue.Orange) }, onClick = { go(SettingsPage.Activity) })
            h.lockRow { SettingsIcon(Sym.Lock, SettingsHue.Purple) }
            OwnWingRow(t("android.settings.devices", "Devices"), value = h.devices, icon = { SettingsIcon(Sym.Devices, SettingsHue.Blue) }, onClick = { go(SettingsPage.Devices) })
        }
        if (h.admin) OwnWingGroup(
            header = t("android.settings.admin", "Your OwnWing"),
            footer = t("android.settings.admin_footer", "You run this server: people, what each can open, and groups."),
        ) {
            OwnWingRow(t("android.settings.people", "People"), icon = { SettingsIcon(Sym.Person, SettingsHue.Orange) }, onClick = { go(SettingsPage.People) })
            OwnWingRow(t("android.settings.groups", "Groups"), icon = { SettingsIcon(Sym.Groups, SettingsHue.Yellow) }, onClick = { go(SettingsPage.Groups) })
            OwnWingRow(t("android.settings.applications", "Applications & Sites"), icon = { SettingsIcon(Sym.Public, SettingsHue.Green) }, onClick = { go(SettingsPage.Applications) })
        }
        OwnWingGroup(
            header = t("android.settings.general", "General"),
            footer = t("android.settings.general_footer", "Appearance is one setting for every app, here and on the web."),
        ) {
            OwnWingRow(t("android.settings.sync", "Sync with Android Apps"), value = if (h.syncOn) t("android.settings.on", "On") else null, icon = { SettingsIcon(Sym.Sync, SettingsHue.Green) }, onClick = { go(SettingsPage.Sync) })
            OwnWingRow(t("android.settings.storage", "Storage"), icon = { SettingsIcon(Sym.Storage, SettingsHue.Orange) }, onClick = { go(SettingsPage.Storage) })
            OwnWingRow(t("android.settings.appearance", "Appearance"), value = h.appearance, icon = { SettingsIcon(Sym.Contrast, SettingsHue.Purple) }, onClick = { go(SettingsPage.Appearance) })
            OwnWingRow(t("android.notifications.title", "Notifications"), icon = { SettingsIcon(Sym.Notifications, SettingsHue.Pink) }, onClick = { go(SettingsPage.Notifications) }, modifier = Modifier.testTag("settings.notifications"))
            OwnWingRow(t("android.settings.language", "Language"), value = h.language, icon = { SettingsIcon(Sym.Language, SettingsHue.Teal) }, onClick = { go(SettingsPage.Language) })
        }
        OwnWingGroup(
            header = t("android.settings.server", "Server"),
            footer = t("android.settings.server_footer", "OwnWing talks only to your own server. Nothing goes anywhere else."),
        ) {
            OwnWingRow(t("android.settings.ownwing_id", "OwnWing"), value = h.host, icon = h.idMark, onClick = { go(SettingsPage.OwnWingID) })
            OwnWingRow(t("android.settings.about", "About"), value = h.version, icon = { SettingsIcon(Sym.Info, SettingsHue.Grey) }, onClick = { go(SettingsPage.About) })
        }
        OwnWingGroup(footer = t("android.settings.footer_private_host", "OwnWing · {host} · private to your server", mapOf("host" to h.host))) {
            OwnWingRow(t("android.settings.sign_out", "Sign Out"), titleColor = c.error, onClick = { confirmSignOut = true })
        }
    }
    if (confirmSignOut) ConfirmDialog(
        title = t("android.settings.sign_out_title", "Sign out of OwnWing?"),
        text = t("android.settings.sign_out_message", "Every app on this phone signs out. Your files stay on your server."),
        confirm = t("android.settings.sign_out", "Sign Out"), cancel = t("android.settings.cancel", "Cancel"),
        onConfirm = { confirmSignOut = false; signOut() }, onDismiss = { confirmSignOut = false },
        icon = Sym.Lock,
    )
}

/** The top of Settings: who you are, in a card on `primaryContainer` whose avatar is a `Cookie9Sided`. */
@Composable
private fun ProfileCard(name: String, username: String, sub: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val c = MaterialTheme.colorScheme
    val source = remember { MutableInteractionSource() }
    val shape = rememberPressShape(source, 28.dp, 16.dp)
    Row(
        modifier.fillMaxWidth().clip(shape).background(c.primaryContainer).clickable(source, ripple(), onClick = onClick).padding(20.dp).testTag("settings.profile"),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        val initials = name.split(' ', '-').filter { it.isNotBlank() }.take(2).joinToString("") { it.take(1).uppercase() }.ifEmpty { "?" }
        Box(Modifier.size(72.dp).clip(MaterialShapes.Cookie9Sided.toShape()).background(c.primary), contentAlignment = Alignment.Center) {
            Text(initials, style = MaterialTheme.typography.headlineSmallEmphasized, color = c.onPrimary)
        }
        Column(Modifier.weight(1f)) {
            Text(name, style = MaterialTheme.typography.titleLargeEmphasized, color = c.onPrimaryContainer, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text("@$username", style = MaterialTheme.typography.bodyMedium, color = c.onPrimaryContainer.copy(alpha = 0.78f), maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}
