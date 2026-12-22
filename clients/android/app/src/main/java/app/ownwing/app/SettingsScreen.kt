package app.ownwing.app

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import app.ownwing.BuildConfig
import app.ownwing.core.Device
import app.ownwing.core.DeviceKind
import app.ownwing.core.Http
import app.ownwing.core.LanguageRules
import app.ownwing.core.ModuleID
import app.ownwing.core.t
import app.ownwing.ui.PlainIcon
import app.ownwing.ui.AppMark
import app.ownwing.ui.Avatar
import app.ownwing.ui.CookieAvatar
import app.ownwing.ui.EmptyState
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.LoadingState
import app.ownwing.ui.ModuleLook
import app.ownwing.ui.ModuleMark
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingMark
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingSwitch
import app.ownwing.ui.OwnWingTile
import app.ownwing.ui.EmphasizedRootTopBar
import app.ownwing.ui.TonalPushedTopBar
import app.ownwing.ui.rememberRootScrollBehavior
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.launch
import java.text.DateFormat
import java.util.Date

/** Settings' pages, the iPhone's `SettingsPage` (the same pages as the iPhone and OwnWing's web page; the home is Android 16 Settings'). */
sealed interface SettingsPage {
    data object Main : SettingsPage
    data object Profile : SettingsPage
    data class App(val module: ModuleID) : SettingsPage
    data object Devices : SettingsPage
    data object Appearance : SettingsPage
    data object Notifications : SettingsPage
    data object Language : SettingsPage
    data object OwnWingID : SettingsPage
    data object About : SettingsPage
    data object Sync : SettingsPage
    data object TwoStep : SettingsPage
    data object AppPasswords : SettingsPage
    data object Agents : SettingsPage
    data object Storage : SettingsPage
    data object People : SettingsPage
    data object Groups : SettingsPage
    data object Accounts : SettingsPage
    data class PersonSheet(val sub: String) : SettingsPage
    data class Audit(val sub: String?) : SettingsPage
    data object Applications : SettingsPage
    data class ApplicationDetail(val id: String) : SettingsPage
    data object Passcode : SettingsPage
    data object Activity : SettingsPage
    data object Passkeys : SettingsPage
}

@Composable
fun SettingsScreen(app: AppModel, nav: Nav, page: SettingsPage) {
    LaunchedEffect(Unit) { app.refreshAccount() }
    BoxWithConstraints(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface)) {
        if (maxWidth < 600.dp) {
            SettingsPane(app, nav, page, onBack = nav.pop)
        } else {
            // list-detail: the list stays on the left, the page it opened on the right
            val stack = app.navStack
            val replace: (SettingsPage) -> Unit = { target ->
                while (stack.size > 1 && (stack.last() as? Screen.Settings)?.page.let { it != null && it != SettingsPage.Main }) stack.removeAt(stack.lastIndex)
                stack.add(Screen.Settings(target)); Unit
            }
            val below = (stack.getOrNull(stack.size - 2) as? Screen.Settings)?.page
            Row(Modifier.fillMaxSize()) {
                Box(Modifier.width(380.dp).fillMaxHeight()) { SettingsPane(app, nav, SettingsPage.Main, onBack = nav.home, go = replace) }
                Box(
                    Modifier.weight(1f).fillMaxHeight().padding(top = 8.dp, end = 8.dp, bottom = 8.dp).clip(MaterialTheme.shapes.extraLarge)
                        .background(MaterialTheme.colorScheme.surfaceContainerLow),
                ) {
                    if (page == SettingsPage.Main) EmptyState(Sym.Tune, t("android.settings.title", "Settings"), modifier = Modifier.align(Alignment.Center))
                    else SettingsPane(app, nav, page, onBack = if (below != null && below != SettingsPage.Main) nav.pop else null, container = MaterialTheme.colorScheme.surfaceContainerLow)
                }
            }
        }
    }
}

private fun title(app: AppModel, page: SettingsPage): String = when (page) {
    SettingsPage.Main -> t("android.settings.title", "Settings")
    SettingsPage.Profile -> app.person?.name ?: t("android.settings.profile", "Profile")
    is SettingsPage.App -> page.module.title
    SettingsPage.Devices -> t("android.settings.devices", "Devices")
    SettingsPage.Appearance -> t("android.settings.appearance", "Appearance")
    SettingsPage.Notifications -> t("android.notifications.title", "Notifications")
    SettingsPage.Language -> t("android.settings.language", "Language")
    SettingsPage.OwnWingID -> t("android.settings.ownwing_id", "OwnWing")
    SettingsPage.About -> t("android.settings.about", "About")
    SettingsPage.Sync -> t("android.settings.sync", "Sync with Android Apps")
    SettingsPage.TwoStep -> t("android.settings.two_step", "Two-Step Codes")
    SettingsPage.AppPasswords -> t("android.settings.app_passwords", "App Passwords")
    SettingsPage.Agents -> t("android.settings.agents", "Connected Agents")
    SettingsPage.Storage -> t("android.settings.storage", "Storage")
    SettingsPage.People -> t("android.settings.people", "People")
    SettingsPage.Groups -> t("android.settings.groups", "Groups")
    SettingsPage.Accounts -> t("android.settings.accounts", "Accounts")
    is SettingsPage.PersonSheet -> t("android.settings.people", "People")
    is SettingsPage.Audit -> t("android.audit.title", "Activity")
    SettingsPage.Applications -> t("android.settings.applications", "Applications & Sites")
    is SettingsPage.ApplicationDetail -> t("android.sso.application", "Application")
    SettingsPage.Passcode -> t("android.settings.passcode", "Change Passcode")
    SettingsPage.Activity -> t("android.settings.activity", "Recent Activity")
    SettingsPage.Passkeys -> t("android.settings.passkeys", "Passkeys")
}

/** One page of Settings under its bar: the large "Settings" bar for the first page, a start-aligned one for the rest. */
@Composable
private fun SettingsPane(
    app: AppModel, nav: Nav, page: SettingsPage, onBack: (() -> Unit)?, go: ((SettingsPage) -> Unit)? = null,
    container: androidx.compose.ui.graphics.Color = MaterialTheme.colorScheme.surface,
) {
    val root = page == SettingsPage.Main
    val scroll = if (root) rememberRootScrollBehavior() else TopAppBarDefaults.pinnedScrollBehavior()
    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        containerColor = container,
        topBar = {
            if (root) EmphasizedRootTopBar(
                title(app, page), scrollBehavior = scroll,
                navigationIcon = { IconButton(onBack ?: {}, Modifier.testTag("settings.back")) { Icon(Sym.ArrowBack, t("android.settings.back", "Back")) } },
            )
            else TonalPushedTopBar(title(app, page), onBack, scroll, container)
        },
    ) { pad ->
        Column(Modifier.fillMaxSize().padding(pad).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 8.dp).navigationBarsPadding()) {
            when (page) {
                SettingsPage.Main -> MainPage(app, nav, go ?: { nav.push(Screen.Settings(it)) })
                SettingsPage.Profile -> ProfilePage(app)
                is SettingsPage.App -> AppPage(app, nav, page.module)
                SettingsPage.Devices -> DevicesPage(app)
                SettingsPage.Appearance -> AppearancePage(app)
                SettingsPage.Notifications -> NotificationSettingsPage(app)
                SettingsPage.Language -> LanguagePage(app)
                SettingsPage.OwnWingID -> OwnWingIDPage(app, nav)
                SettingsPage.About -> AboutPage()
                SettingsPage.Sync -> SyncPage(app)
                SettingsPage.TwoStep -> TwoStepPage(app)
                SettingsPage.AppPasswords -> AppPasswordsPage(app)
                SettingsPage.Agents -> AgentsPage(app)
                SettingsPage.Storage -> StoragePage(app)
                SettingsPage.People -> PeoplePage(app, nav)
                SettingsPage.Groups -> GroupsPage(app)
                SettingsPage.Accounts -> AccountsPage(app, nav)
                is SettingsPage.PersonSheet -> PersonSheetPage(app, nav, page.sub)
                is SettingsPage.Audit -> AuditPage(app, page.sub)
                SettingsPage.Applications -> ApplicationsPage(app, nav)
                is SettingsPage.ApplicationDetail -> ApplicationDetailPage(app, nav, page.id)
                SettingsPage.Passcode -> PasscodePage(app)
                SettingsPage.Activity -> ActivityPage(app)
                SettingsPage.Passkeys -> PasskeysPage(app, nav)
            }
        }
    }
}

@Composable
private fun MainPage(app: AppModel, nav: Nav, go: (SettingsPage) -> Unit) {
    val scope = rememberCoroutineScope()
    val account = app.account
    val person = app.person
    val home = SettingsHome(
        name = person?.name, username = person?.username, sub = person?.sub,
        accounts = app.accounts.list.size,
        apps = app.modules.map { m -> SettingsApp("module-${m.id}", m.title, app.problem(m), { ModuleMark(m, 40.dp) }) { go(SettingsPage.App(m)) } } +
            app.adaptiveApps.map { e -> SettingsApp("adaptive-${e.id}", e.name, null, { AppMark(ModuleLook.of(e.color), null, e.name, size = 40.dp) }) { nav.push(Screen.Adaptive(e.id)) } } +
            app.webApps.map { e -> SettingsApp("web-${e.id}", e.name, null, { AppMark(ModuleLook.of(e.color), null, e.name, size = 40.dp) }) { nav.openUrl(e.url) } },
        passkeys = account?.passkeys?.toString(),
        twoStep = account?.mfa?.let { if (it) t("android.settings.on", "On") else t("android.settings.off", "Off") },
        devices = account?.let { (it.devices.size + (it.browsers?.size ?: 0)).toString() },
        showPasscode = person?.kind != "child", admin = app.isAdmin, syncOn = app.syncOn,
        appearance = appearanceLabel(app.appearance),
        language = LanguageRules.match(app.language)?.name ?: t("android.settings.language.automatic", "Automatic"),
        host = app.ownwingIDHost, version = BuildConfig.VERSION_NAME, idMark = { OwnWingMark(40.dp) },
        faceRow = { icon -> FaceSignInRow(app, icon) }, lockRow = { icon -> AppLockRow(app, icon) },
        search = { q -> SettingsSearch(app, nav, q) },
    )
    SettingsHomeContent(home, go) { scope.launch { app.signOut(); nav.home() } }
}

internal fun appearanceLabel(v: String) = when (v) {
    "light" -> t("android.settings.appearance.light", "Light")
    "dark" -> t("android.settings.appearance.dark", "Dark")
    else -> t("android.settings.appearance.automatic", "Automatic")
}

@Composable
private fun ProfilePage(app: AppModel) {
    val person = app.person ?: return
    Column(Modifier.fillMaxWidth().padding(vertical = 12.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        CookieAvatar(person.name, person.sub, 112.dp)
        Text(person.name, color = MaterialTheme.colorScheme.onSurface, style = MaterialTheme.typography.headlineMediumEmphasized, modifier = Modifier.padding(top = 8.dp))
        Text("@${person.username}", color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyLarge)
    }
    OwnWingGroup(footer = if (person.isOwner) t("android.settings.profile.owner_about", "You run this server: you have every app, and you manage people.") else null) {
        OwnWingRow(t("android.settings.profile.name", "Name"), value = person.name)
        OwnWingRow(t("android.settings.profile.username", "Username"), value = person.username)
        OwnWingRow(t("android.settings.profile.account", "Account"), value = kindLabel(person.kind))
    }
}

private fun kindLabel(kind: String) = when (kind) {
    "admin" -> t("android.settings.kind.admin", "Admin")
    "child" -> t("android.settings.kind.child", "Child")
    "guest" -> t("android.settings.kind.guest", "Guest")
    else -> t("android.settings.kind.member", "Member")
}

@Composable
private fun AppPage(app: AppModel, nav: Nav, m: ModuleID) {
    val scope = rememberCoroutineScope()
    var typed by remember { mutableStateOf(app.servers.typed(m)?.toString() ?: "") }
    var error by remember { mutableStateOf<String?>(null) }
    OwnWingGroup {
        OwnWingRow(t("android.settings.app.open", "Open {app}", mapOf("app" to m.title)), icon = { ModuleMark(m, size = 40.dp) }, onClick = { nav.home(); nav.push(Screen.Module(m)) })
        OwnWingRow(t("android.settings.app.status", "Status"), value = app.problem(m) ?: t("android.settings.connected", "Connected"))
    }
    OwnWingGroup(
        header = t("android.settings.server", "Server"),
        footer = if (app.servers.typed(m) != null) t("android.settings.app.server_typed", "Typed on this phone. Clear it to use the address OwnWing gives.") else t("android.settings.app.server_given", "From OwnWing. Type another address to use that one instead."),
    ) {
        OwnWingTile {
            androidx.compose.material3.TextField(
                value = typed,
                onValueChange = { typed = it },
                placeholder = { Text(app.servers.url(m)?.toString() ?: "files.example.com") },
                singleLine = true,
                shape = MaterialTheme.shapes.large,
                colors = androidx.compose.material3.TextFieldDefaults.colors(focusedIndicatorColor = androidx.compose.ui.graphics.Color.Transparent, unfocusedIndicatorColor = androidx.compose.ui.graphics.Color.Transparent, focusedContainerColor = MaterialTheme.colorScheme.surfaceContainerHigh, unfocusedContainerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
                modifier = Modifier.fillMaxWidth().padding(12.dp),
            )
        }
        OwnWingRow(t("android.settings.app.use_address", "Use This Address"), titleColor = MaterialTheme.colorScheme.primary, onClick = {
            val url = if (typed.isBlank()) null else Http.parseAddress(typed)
            if (typed.isNotBlank() && url == null) error = t("android.signin.enter_address", "Enter an address, like ownwing.example.com.")
            else { error = null; scope.launch { app.setServer(m, url) } }
        })
    }
    error?.let { ErrorBanner(it) }
}

private fun date(ms: Double?): String = ms?.let { DateFormat.getDateInstance(DateFormat.MEDIUM).format(Date(it.toLong())) } ?: "—"

@Composable
private fun DevicesPage(app: AppModel) {
    val a = app.account
    if (a == null) {
        LoadingState()
        return
    }
    a.thisDevice?.let { d ->
        OwnWingGroup(header = t("android.settings.devices.this", "This phone")) { DeviceRow(d) }
    }
    OwnWingGroup(
        header = t("android.settings.devices.others", "Other devices and browsers"),
        footer = t("android.settings.devices.manage_footer", "Sign a device out in a browser, at {host}.", mapOf("host" to app.ownwingIDHost)),
    ) {
        val others = a.others
        val browsers = a.browsers ?: emptyList()
        if (others.isEmpty() && browsers.isEmpty()) OwnWingRow(t("android.settings.devices.nowhere", "Nowhere else."))
        others.forEachIndexed { i, d -> DeviceRow(d) }
        browsers.forEachIndexed { i, b ->
            OwnWingRow(t("android.settings.devices.browser_on", "{browser} on {device}", mapOf("browser" to b.browser, "device" to DeviceKind.name(b.device))), value = date(b.lastUsedAt ?: b.createdAt))
        }
    }
}

@Composable
private fun DeviceRow(d: Device) {
    OwnWingRow(d.name, value = "${DeviceKind.name(d.kind)} · ${date(d.lastUsedAt ?: d.createdAt)}", icon = { PlainIcon(Sym.Devices) })
}

@Composable
private fun AppearancePage(app: AppModel) {
    OwnWingGroup(footer = t("android.settings.appearance.footer", "Automatic follows the phone. The choice is one for every OwnWing app, on this phone and on the web.")) {
        val options = listOf("system", "light", "dark")
        options.forEachIndexed { i, v ->
            OwnWingRow(appearanceLabel(v), onClick = { app.chooseAppearance(v) }, trailing = {
                androidx.compose.material3.RadioButton(app.appearance == v, { app.chooseAppearance(v) })
            })
        }
    }
    if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.S) {
        OwnWingGroup(footer = t("android.settings.wallpaper_colors.footer", "Draw every OwnWing app in the colours of your wallpaper instead of each app's own. This phone only.")) {
            OwnWingRow(
                t("android.settings.wallpaper_colors", "Wallpaper colours"),
                onClick = { app.chooseWallpaperColors(!app.wallpaperColors) },
                trailing = { OwnWingSwitch(app.wallpaperColors, { app.chooseWallpaperColors(it) }) },
            )
        }
    }
}

@Composable
private fun OwnWingIDPage(app: AppModel, nav: Nav) {
    OwnWingGroup(footer = t("android.settings.ownwing_id_footer", "Where this phone signs in. To use another server, sign out first.")) {
        OwnWingRow(t("android.settings.address", "Address"), value = app.serverAddress?.toString(), icon = { PlainIcon(Sym.Lock) })
        OwnWingRow(t("android.settings.profile.browser", "OwnWing in your browser"), onClick = { app.serverAddress?.let { nav.openUrl(it.toString()) } })
    }
}

@Composable
private fun AboutPage() {
    OwnWingGroup(footer = t("android.settings.about_footer", "OwnWing is free software: your agentic private cloud.")) {
        OwnWingRow(t("android.settings.version", "Version"), value = "${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE})")
        OwnWingRow(t("android.settings.app_id", "Application ID"), value = BuildConfig.APPLICATION_ID)
    }
}
