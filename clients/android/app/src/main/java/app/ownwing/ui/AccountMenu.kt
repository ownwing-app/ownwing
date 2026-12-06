package app.ownwing.ui

import androidx.compose.foundation.clickable
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.ownwing.app.AppModel
import app.ownwing.app.Nav
import app.ownwing.app.Screen
import app.ownwing.app.SettingsPage
import app.ownwing.core.t
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.launch

/** What the account menu needs from the screen around a module (provided once, where the app opens a module). */
class AccountHost(val app: AppModel, val nav: Nav)

val LocalAccountHost = compositionLocalOf<AccountHost?> { null }

/** A module's own item in the menu, shown before Settings (Photos' Backup). */
class AccountItem(val title: String, val icon: ImageVector, val onClick: () -> Unit)

/** One person signed in on this phone, as the account sheet lists them. */
class AccountEntry(val name: String, val username: String, val sub: String)

/**
 * The avatar every module shows at the top right (the iPhone's `ModuleAccountMenu`) and what it opens:
 * Google's account switcher, a bottom sheet (the person large, "Manage your OwnWing account", the other
 * accounts on a shared phone, Add another account, then the module's own items, its Settings, All apps and
 * Sign out of OwnWing). Light or dark, the language, the fingerprint and devices live only in Your OwnWing account.
 */
@Composable
fun ModuleAccountMenu(settings: () -> Unit, extra: List<AccountItem> = emptyList(), tint: androidx.compose.ui.graphics.Color? = null, showAllApps: Boolean = true, avatarSize: androidx.compose.ui.unit.Dp? = null) {
    val host = LocalAccountHost.current ?: return
    val c = MaterialTheme.colorScheme
    val scope = rememberCoroutineScope()
    var open by remember { mutableStateOf(false) }
    var confirm by remember { mutableStateOf(false) }
    val person = host.app.account?.user ?: host.app.person
    val others = host.app.accounts.list.filter { it.username != person?.username }
    if (avatarSize != null && person != null) {
        // Home: the avatar alone at its own size, at the end of the greeting (the web's and the iPhone's)
        val label = t("android.photos.account", "Your account")
        androidx.compose.foundation.layout.Box(
            Modifier.clip(androidx.compose.foundation.shape.CircleShape).clickable { open = true }
                .semantics { contentDescription = label },
        ) { Avatar(person.name, person.sub, avatarSize, own = true) }
    } else IconButton({ open = true }, Modifier.padding(horizontal = 4.dp)) {
        if (person != null) Avatar(person.name, person.sub, 32.dp) else Icon(Sym.AccountCircle, t("android.photos.account", "Your account"), tint = tint ?: c.primary)
    }
    if (open) {
        val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
        fun then(action: () -> Unit) { scope.launch { sheet.hide() }.invokeOnCompletion { open = false; action() } }
        ModalBottomSheet(onDismissRequest = { open = false }, sheetState = sheet) {
            AccountSheetContent(
                current = person?.let { AccountEntry(it.name, it.username, it.sub) },
                others = others.map { AccountEntry(it.name, it.username, it.sub.ifEmpty { it.username }) },
                extra = extra.map { e -> AccountItem(e.title, e.icon) { then(e.onClick) } },
                showAllApps = showAllApps,
                onManage = { then { host.nav.push(Screen.Settings(SettingsPage.Profile)) } },
                onSwitch = { u -> then { host.app.switchTo(u); host.nav.home() } },
                onAdd = { then { host.app.addAccount(); host.nav.home() } },
                onSettings = { then(settings) },
                onAllApps = { then { host.nav.home() } },
                onSignOut = { then { confirm = true } },
            )
        }
    }
    if (confirm) ConfirmDialog(
        title = t("android.photos.sign_out_title", "Sign out of OwnWing?"),
        text = t("android.account_menu.sign_out_note", "This signs you out of every OwnWing app on this phone and clears what they saved here. Your things stay on your server."),
        confirm = t("android.photos.sign_out", "Sign out"), cancel = t("android.photos.cancel", "Cancel"),
        onConfirm = { confirm = false; scope.launch { host.app.signOut(); host.nav.home() } }, onDismiss = { confirm = false },
        icon = Sym.Logout,
    )
}

/** The sheet's content, apart from the sheet itself (the screenshots draw it on a plain surface). */
@Composable
fun AccountSheetContent(
    current: AccountEntry?, others: List<AccountEntry>, extra: List<AccountItem>, showAllApps: Boolean,
    onManage: () -> Unit, onSwitch: (String) -> Unit, onAdd: () -> Unit, onSettings: () -> Unit, onAllApps: () -> Unit, onSignOut: () -> Unit,
) {
    val c = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(start = 16.dp, end = 16.dp, bottom = 24.dp)) {
        if (current != null) Column(Modifier.fillMaxWidth().padding(bottom = 16.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(4.dp)) {
            CookieAvatar(current.name, current.sub, 88.dp)
            Text(current.name, style = MaterialTheme.typography.titleLargeEmphasized, color = c.onSurface, modifier = Modifier.padding(top = 8.dp), textAlign = TextAlign.Center)
            Text("@${current.username}", style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant)
            OutlinedButton(onClick = onManage, shapes = ButtonDefaults.shapes(), modifier = Modifier.padding(top = 12.dp)) { Text(t("android.account_menu.manage", "Manage your OwnWing account")) }
        }
        OwnWingGroup {
            for (o in others) OwnWingRow(
                o.name, supporting = "@${o.username}", icon = { Avatar(o.name, o.sub, 40.dp) }, onClick = { onSwitch(o.username) },
                modifier = Modifier.testTag("account.switch.${o.username}"),
            )
            OwnWingRow(t("android.account_menu.add_account", "Add another account"), icon = { IconTile(Sym.PersonAdd) }, onClick = onAdd)
        }
        OwnWingGroup {
            for (e in extra) OwnWingRow(e.title, icon = { IconTile(e.icon, container = c.secondaryContainer, content = c.onSecondaryContainer) }, onClick = e.onClick)
            OwnWingRow(t("android.photos.settings", "Settings"), icon = { IconTile(Sym.Settings, container = c.secondaryContainer, content = c.onSecondaryContainer) }, onClick = onSettings)
            if (showAllApps) OwnWingRow(t("android.photos.all_apps", "All apps"), icon = { IconTile(Sym.Apps, container = c.secondaryContainer, content = c.onSecondaryContainer) }, onClick = onAllApps)
        }
        OwnWingGroup {
            OwnWingRow(t("android.photos.sign_out_ownwing", "Sign out of OwnWing"), titleColor = c.error, icon = { IconTile(Sym.Logout, container = c.errorContainer, content = c.onErrorContainer) }, onClick = onSignOut)
        }
    }
}
