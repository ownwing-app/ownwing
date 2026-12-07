package app.ownwing.app

import app.ownwing.ui.PlainIcon
import app.ownwing.ui.OwnWingSwitch
import app.ownwing.ui.LoadingState
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.AlertDialog
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.core.AuditEvent
import app.ownwing.core.DeviceKind
import app.ownwing.core.Http
import app.ownwing.core.LanguageRules
import app.ownwing.core.OwnWingText
import app.ownwing.core.SettingsSearchRules
import app.ownwing.core.adminPeople
import app.ownwing.core.Tone
import app.ownwing.core.activity
import app.ownwing.core.changePasscode
import app.ownwing.core.t
import app.ownwing.core.verifyPasscode
import app.ownwing.security.BiometricCancelled
import app.ownwing.security.activity
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.symbols.Sym
import java.text.DateFormat
import java.util.Date
import java.util.Locale
import kotlinx.coroutines.launch

// The person's own sign-in settings: passcode, recent activity, passkeys, "Sign in with fingerprint",
// and the language. The iPhone's AccountView, TwoStepView's neighbours and LanguagePage.

private fun when_(ms: Double?) = ms?.takeIf { it > 0 }?.let { DateFormat.getDateInstance(DateFormat.MEDIUM).format(Date(it.toLong())) } ?: "—"

/** Change your passcode (OwnWing refuses it for a child's account). */
@Composable
fun PasscodePage(app: AppModel) {
    val scope = rememberCoroutineScope()
    var current by remember { mutableStateOf("") }
    var next by remember { mutableStateOf("") }
    var again by remember { mutableStateOf("") }
    var error by remember { mutableStateOf<String?>(null) }
    var done by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    val mismatch = again.isNotEmpty() && again != next
    val ok = current.isNotEmpty() && next.length >= 8 && next == again
    PasscodeField(t("android.passcode.current", "Current passcode"), current) { current = it; done = false }
    PasscodeField(t("android.passcode.new", "New passcode"), next) { next = it; done = false }
    PasscodeField(t("android.passcode.again", "New passcode again"), again) { again = it; done = false }
    Text(
        when {
            mismatch -> t("android.passcode.mismatch", "The two don't match.")
            done -> t("android.passcode.changed", "Your passcode is changed.")
            else -> t("android.passcode.footer", "At least 8 characters. Signing in with a fingerprint keeps asking for this one until you turn it on again.")
        },
        color = if (mismatch) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(horizontal = 4.dp, vertical = 4.dp),
    )
    error?.let { ErrorBanner(it, Modifier.padding(top = 8.dp)) }
    OwnWingGroup {
        OwnWingRow(t("android.passcode.change", "Change Passcode"), titleColor = if (ok && !busy) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline, onClick = if (!ok || busy) null else ({
            busy = true
            error = null
            scope.launch {
                try {
                    app.ownwingID.changePasscode(current, next)
                    // the fingerprint sign-in kept the old one: it is dropped, and asked for again
                    app.keyAccount?.let { app.faceSignIn.clear(it) }
                    current = ""; next = ""; again = ""; done = true
                } catch (e: Exception) {
                    error = e.sentence
                }
                busy = false
            }
        }))
    }
}

@Composable
private fun PasscodeField(label: String, value: String, set: (String) -> Unit) {
    OutlinedTextField(value, set, singleLine = true, label = { Text(label) }, visualTransformation = PasswordVisualTransformation(), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password), modifier = Modifier.fillMaxWidth().padding(bottom = 8.dp))
}

/** Your own sign-ins and changes, newest first, in words. */
@Composable
fun ActivityPage(app: AppModel) {
    Loaded({ app.ownwingID.activity(40) }) { events, _ ->
        val me = app.person?.sub
        val names = remember { me?.let { mapOf(it to OwnWingText.you()) } ?: emptyMap() }
        OwnWingGroup(footer = t("android.activity.footer", "Sign-ins and changes to your account. If one isn't you, change your passcode.")) {
            if (events.isEmpty()) OwnWingRow(t("android.audit.none", "Nothing yet."))
            events.forEachIndexed { i, e -> ActivityRow(e, names) }
        }
    }
}

@Composable
private fun ActivityRow(e: AuditEvent, names: Map<String, String>) {
    val (text, tone) = OwnWingText.describe(e, names)
    OwnWingRow(
        text, supporting = DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(Date(e.at)),
        titleColor = if (tone == Tone.OFF) MaterialTheme.colorScheme.error else null,
    )
}

/** Passkeys, each with the devices it has signed in on (an iCloud or Google passkey is one passkey on every device of theirs). */
@Composable
fun PasskeysPage(app: AppModel, nav: Nav) {
    val a = app.account
    if (a == null) {
        LoadingState()
        return
    }
    OwnWingGroup(
        footer = t("android.passkeys.footer", "A passkey signs you in to OwnWing in a browser. Add or remove one in a browser, at {host}: a passkey needs the browser's own prompt.", mapOf("host" to app.ownwingIDHost)),
    ) {
        if (a.passkeyList.isEmpty()) OwnWingRow(t("android.passkeys.none", "No passkeys."))
        a.passkeyList.forEachIndexed { i, k ->
            val used = k.usedOn.sortedByDescending { it.lastUsedAt ?: 0.0 }.joinToString(", ") { DeviceKind.name(it.device) }
            val detail = buildList {
                add(t("android.passkeys.added", "Added {date}", mapOf("date" to when_(k.createdAt))))
                if (used.isNotEmpty()) add(t("android.passkeys.used_on", "Used on {devices}", mapOf("devices" to used)))
                if (k.synced) add(t("android.passkeys.synced", "Synced between devices"))
            }.joinToString(" · ")
            OwnWingRow(k.name.ifEmpty { t("android.passkeys.passkey", "Passkey") }, supporting = detail, icon = { PlainIcon(Sym.Key) })
        }
    }
    OwnWingGroup {
        OwnWingRow(t("android.passkeys.manage", "Manage Passkeys in the Browser"), titleColor = MaterialTheme.colorScheme.primary, onClick = { app.serverAddress?.let { nav.openUrl(Http.join(it, "/account").toString()) } })
    }
}

/** The "Sign in with fingerprint" row of Settings › Sign-in & security: the passcode kept behind this phone's fingerprint or face. */
@Composable
fun FaceSignInRow(app: AppModel, icon: @Composable () -> Unit) {
    val activity = LocalContext.current.activity()
    val user = app.keyAccount ?: return
    val scope = rememberCoroutineScope()
    var on by remember(user) { mutableStateOf(app.faceSignIn.isOn(user)) }
    var asking by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    if (activity == null || !app.faceSignIn.available(activity)) return
    OwnWingRow(t("android.settings.face_sign_in", "Sign in with Fingerprint"), icon = icon, trailing = {
        OwnWingSwitch(on, { want -> if (want) asking = true else { app.faceSignIn.clear(user); on = false } })
    })
    error?.let { ErrorBanner(it, Modifier.padding(8.dp)) }
    if (asking) {
        var passcode by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { asking = false },
            title = { Text(t("android.settings.face_sign_in", "Sign in with Fingerprint")) },
            text = {
                Column {
                    Text(t("android.settings.face_sign_in_text", "Your passcode is kept on this phone behind your fingerprint. Type it once to turn this on."))
                    OutlinedTextField(passcode, { passcode = it }, singleLine = true, label = { Text(t("android.signin.passcode", "Passcode")) }, visualTransformation = PasswordVisualTransformation(), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password), modifier = Modifier.padding(top = 8.dp))
                }
            },
            confirmButton = {
                TextButton(enabled = passcode.isNotEmpty(), onClick = {
                    asking = false
                    app.attempt(scope, { error = it }) {
                        app.ownwingID.verifyPasscode(passcode)
                        app.faceSignIn.save(activity, user, passcode, t("android.settings.face_sign_in", "Sign in with Fingerprint"), t("android.settings.face_sign_in_prompt", "Keep your passcode behind your fingerprint"), t("android.settings.cancel", "Cancel"))
                        on = true
                    }
                }) { Text(t("android.settings.turn_on", "Turn On")) }
            },
            dismissButton = { TextButton(onClick = { asking = false }) { Text(t("android.settings.cancel", "Cancel")) } },
        )
    }
}

// --- Language ---

/** The catalogs the app has, by their own names ("Français"), with the tags OwnWing keeps. */
internal fun languageChoices(context: android.content.Context): List<Pair<String, String>> {
    val files = (runCatching { context.assets.list("locales")?.toList() }.getOrNull() ?: emptyList()).map { it.removeSuffix(".json") }
    return files.map { code -> val tag = LanguageRules.tagFor(code); tag to Locale.forLanguageTag(tag).let { it.getDisplayName(it).replaceFirstChar { c -> c.uppercase() } } }.sortedBy { it.second.lowercase() }
}

@Composable
fun LanguagePage(app: AppModel) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var error by remember { mutableStateOf<String?>(null) }
    var picking by remember { mutableStateOf(false) }
    val choices = remember { languageChoices(context) }
    OwnWingGroup(footer = t("android.settings.language.footer2", "Same as phone follows the language you set for this phone. Same as my OwnWing account speaks the language you picked for your account, so this phone and the web agree.")) {
        listOf("phone" to t("android.settings.language.same_phone", "Same as phone"), "account" to t("android.settings.language.same_account", "Same as my OwnWing account")).forEachIndexed { i, (v, label) ->
            OwnWingRow(label, onClick = { app.chooseLanguageSource(v) }, trailing = { if (app.languageSource == v) androidx.compose.material3.RadioButton(true, null) })
        }
    }
    if (app.signedIn) OwnWingGroup(
        header = t("android.settings.language.account_header", "My OwnWing account"),
        footer = error ?: t("android.settings.language.account_footer", "One language for every OwnWing app, on this phone and on the web. Automatic follows each device's own language."),
    ) {
        val name = if (app.accountLocale.isEmpty()) t("android.settings.language.automatic", "Automatic") else choices.firstOrNull { it.first == app.accountLocale }?.second ?: app.accountLocale
        OwnWingRow(t("android.settings.language.account", "Account language"), value = name, onClick = { picking = true })
    }
    if (picking) ChoiceDialog(
        t("android.settings.language.account", "Account language"),
        listOf("" to t("android.settings.language.automatic", "Automatic")) + choices,
        app.accountLocale,
        { tag -> error = null; app.attempt(scope, { error = t("android.settings.language.failed", "Couldn't change the language. Try again.") }) { app.setAccountLanguage(tag) } },
        { picking = false },
    )
}

// --- Search in Settings (the iPhone's SettingsSearch): pages and rows, your apps, for admins people ---

private data class Hit(val title: String, val detail: String?, val page: SettingsPage?, val module: app.ownwing.core.ModuleID? = null, val words: String = "")

/** What matches [query] among Settings' pages, the person's apps and, for admins, people; case and accents ignored. */
@Composable
fun SettingsSearch(app: AppModel, nav: Nav, query: String) {
    val pages = remember {
        listOf(
            Hit(t("android.settings.accounts", "Accounts"), null, SettingsPage.Accounts, words = settingsWords("accounts")),
            Hit(t("android.settings.passkeys", "Passkeys"), t("android.settings.security_header", "Sign-in & security"), SettingsPage.Passkeys, words = settingsWords("passkeys")),
            Hit(t("android.settings.two_step", "Two-Step Codes"), t("android.settings.security_header", "Sign-in & security"), SettingsPage.TwoStep, words = settingsWords("two-step")),
            Hit(t("android.settings.passcode", "Change Passcode"), t("android.settings.security_header", "Sign-in & security"), SettingsPage.Passcode, words = settingsWords("passcode")),
            Hit(t("android.settings.face_sign_in", "Sign in with Fingerprint"), t("android.settings.security_header", "Sign-in & security"), SettingsPage.Passcode, words = settingsWords("passkeys")),
            Hit(t("android.settings.activity", "Recent Activity"), t("android.settings.security_header", "Sign-in & security"), SettingsPage.Activity, words = settingsWords("activity")),
            Hit(t("android.settings.app_passwords", "App Passwords"), t("android.settings.security_header", "Sign-in & security"), SettingsPage.AppPasswords, words = settingsWords("app-passwords")),
            Hit(t("android.settings.agents", "Connected Agents"), t("android.settings.security_header", "Sign-in & security"), SettingsPage.Agents, words = settingsWords("agents")),
            Hit(t("android.settings.devices", "Devices"), t("android.settings.security_header", "Sign-in & security"), SettingsPage.Devices, words = settingsWords("devices")),
            Hit(t("android.settings.sync", "Sync with Android Apps"), t("android.settings.general", "General"), SettingsPage.Sync, words = settingsWords("sync")),
            Hit(t("android.settings.storage", "Storage"), t("android.settings.general", "General"), SettingsPage.Storage, words = settingsWords("storage")),
            Hit(t("android.settings.appearance", "Appearance"), t("android.settings.general", "General"), SettingsPage.Appearance, words = settingsWords("appearance")),
            Hit(t("android.notifications.title", "Notifications"), t("android.settings.general", "General"), SettingsPage.Notifications, words = settingsWords("notifications")),
            Hit(t("android.notifications.alerts_device", "Alerts on this device"), t("android.notifications.title", "Notifications"), SettingsPage.Notifications, words = settingsWords("notifications")),
            Hit(t("android.settings.language", "Language"), t("android.settings.general", "General"), SettingsPage.Language, words = settingsWords("language")),
            Hit(t("android.settings.ownwing_id", "OwnWing"), t("android.settings.server", "Server"), SettingsPage.OwnWingID, words = settingsWords("server")),
            Hit(t("android.settings.about", "About"), null, SettingsPage.About, words = settingsWords("server")),
        ) + if (app.isAdmin) listOf(
            Hit(t("android.settings.people", "People"), t("android.settings.admin", "Your OwnWing"), SettingsPage.People, words = settingsWords("people")),
            Hit(t("android.settings.groups", "Groups"), t("android.settings.admin", "Your OwnWing"), SettingsPage.Groups, words = settingsWords("groups")),
            Hit(t("android.settings.applications", "Applications & Sites"), t("android.settings.admin", "Your OwnWing"), SettingsPage.Applications, words = settingsWords("applications")),
        ) else emptyList()
    }
    var people by remember { mutableStateOf<List<app.ownwing.core.AdminPerson>>(emptyList()) }
    LaunchedEffect(app.isAdmin) { if (app.isAdmin) runCatching { app.ownwingID.adminPeople() }.onSuccess { people = it } }
    val hits = remember(query, people, app.directory) {
        val apps = app.modules.map { Hit(it.title, t("android.settings.apps", "Apps"), SettingsPage.App(it), it) } +
            app.adaptiveApps.map { Hit(it.name, t("android.settings.apps", "Apps"), null) } + app.webApps.map { Hit(it.name, t("android.settings.apps", "Apps"), null) }
        val folk = people.map { Hit(it.name, "@${it.username}", SettingsPage.PersonSheet(it.sub)) }
        (pages + apps + folk).filter { SettingsSearchRules.matches(query, "${it.title} ${it.detail ?: ""} ${it.words}") }
    }
    OwnWingGroup {
        if (hits.isEmpty()) OwnWingRow(t("android.settings.search_none", "No results."))
        hits.forEachIndexed { i, h -> OwnWingRow(h.title, value = h.detail, onClick = h.page?.let { p -> { nav.push(Screen.Settings(p)) } }) }
    }
}

/**
 * The words people use for each place in Settings, beyond what its row says: the web's (settingsWords.ts) and the
 * iPhone's, in the same English, so "animation" finds Appearance and "2FA" two-step codes on every system.
 */
private fun settingsWords(id: String): String = when (id) {
    "accounts" -> t("android.settings.words.accounts", "switch account, add account, sign in, another server")
    "passcode" -> t("android.settings.words.passcode", "password, PIN, change password, sign in, log in")
    "passkeys" -> t("android.settings.words.passkeys", "Face ID, Touch ID, fingerprint, Windows Hello, biometrics, security key")
    "two-step" -> t("android.settings.words.two_step", "2FA, two-factor, authenticator, one-time code, OTP, verification")
    "devices" -> t("android.settings.words.devices", "phones, computers, sessions, signed in, sign out, log out, logout")
    "app-passwords" -> t("android.settings.words.app_passwords", "CalDAV, CardDAV, WebDAV, Thunderbird, DAVx5, sync, API key, token")
    "agents" -> t("android.settings.words.agents", "AI, MCP, Claude, Codex, coding agent, assistant, LLM")
    "appearance" -> t("android.settings.words.appearance", "theme, dark mode, light mode, colours, animation, motion, display, look")
    "notifications" -> t("android.settings.words.notifications", "notifications, alerts, bell, badge, push, unread, inbox, notify")
    "language" -> t("android.settings.words.language", "translation, locale, region, English, French, Arabic")
    "activity" -> t("android.settings.words.activity", "history, log, audit, sign-ins, events")
    "storage" -> t("android.settings.words.storage", "space, quota, disk, usage, full, size")
    "sync" -> t("android.settings.words.sync", "calendar, contacts, reminders, CalDAV, CardDAV, phone sync")
    "people" -> t("android.settings.words.people", "users, family, members, accounts, invite, add someone")
    "groups" -> t("android.settings.words.groups", "teams, family, roles")
    "applications" -> t("android.settings.words.applications", "SSO, single sign-on, OpenID, OAuth, clients") + ", " + t("android.settings.words.sites", "proxy, forward auth, protected sites")
    "server" -> t("android.settings.words.server", "address, URL, certificate, version, about")
    else -> ""
}

