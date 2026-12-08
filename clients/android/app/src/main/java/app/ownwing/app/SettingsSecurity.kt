package app.ownwing.app

import app.ownwing.ui.LoadingState
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import androidx.compose.material3.MaterialTheme
import android.content.Intent
import android.net.Uri
import android.text.format.Formatter
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import app.ownwing.core.Agent
import app.ownwing.core.AdminGroup
import app.ownwing.core.AdminPerson
import app.ownwing.core.AgentList
import app.ownwing.core.AppPassword
import app.ownwing.core.AppPasswordCreated
import app.ownwing.core.OwnWingID
import app.ownwing.core.TotpBegin
import app.ownwing.core.addPerson
import app.ownwing.core.adminGroups
import app.ownwing.core.adminPeople
import app.ownwing.core.agents
import app.ownwing.core.appPasswords
import app.ownwing.core.createAppPassword
import app.ownwing.core.deleteGroup
import app.ownwing.core.disconnectAgent
import app.ownwing.core.editAgent
import app.ownwing.core.editPerson
import app.ownwing.core.myStorage
import app.ownwing.core.revokeAppPassword
import app.ownwing.core.saveGroup
import app.ownwing.core.setPersonPaused
import app.ownwing.core.t
import app.ownwing.core.totpBegin
import app.ownwing.core.totpConfirm
import app.ownwing.core.totpEnabled
import app.ownwing.core.totpOff
import app.ownwing.security.BiometricCancelled
import app.ownwing.security.AppLock
import app.ownwing.security.activity
import app.ownwing.ui.Avatar
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingSwitch
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import java.text.DateFormat
import java.util.Date

// Sign-in & security, admin and accounts: the iPhone's AppPasswordsView, AgentsView, TwoStepView,
// PeopleView, GroupsView, StorageViews and AccountSwitcher, in Android's idiom.

internal class Held<T>(val value: T)

/** Loads on open and again after [reload]; the page's content gets the answer, or the sentence that says what went wrong. */
@Composable
internal fun <T> Loaded(load: suspend () -> T, content: @Composable (value: T, reload: () -> Unit) -> Unit) {
    var version by remember { mutableIntStateOf(0) }
    var held by remember { mutableStateOf<Held<T>?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(version) {
        try {
            held = Held(load())
            error = null
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            error = e.sentence
        }
    }
    error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
    val h = held
    if (h != null) content(h.value) { version++ }
    else if (error == null) LoadingState()
}

internal fun day(ms: Long?): String = ms?.takeIf { it > 0 }?.let { DateFormat.getDateInstance(DateFormat.MEDIUM).format(Date(it)) } ?: "—"

internal fun appName(id: String) = ModuleIDs.title(id)

private object ModuleIDs {
    fun title(id: String) = app.ownwing.core.ModuleID.of(id)?.title ?: id.replaceFirstChar { it.uppercase() }
}

internal fun roleLabel(role: String?) = when (role) {
    "read" -> t("android.access.read", "Read")
    "write" -> t("android.access.write", "Read and write")
    else -> t("android.access.off", "Off")
}

private fun nextRole(role: String?) = when (role) { null -> "read"; "read" -> "write"; else -> null }

internal fun kindName(kind: String) = when (kind) {
    "admin" -> t("android.settings.kind.admin", "Admin")
    "child" -> t("android.settings.kind.child", "Child")
    "guest" -> t("android.settings.kind.guest", "Guest")
    else -> t("android.settings.kind.member", "Member")
}

/** Runs an action that may ask for a fresh check; a cancelled prompt says nothing. */
internal fun AppModel.attempt(scope: kotlinx.coroutines.CoroutineScope, fail: (String) -> Unit, done: () -> Unit = {}, block: suspend () -> Unit) {
    scope.launch {
        try {
            block()
            done()
        } catch (e: CancellationException) {
            throw e
        } catch (e: BiometricCancelled) {
            // the person backed out
        } catch (e: Exception) {
            fail(e.sentence)
        }
    }
}

// --- App passwords ---

@Composable
fun AppPasswordsPage(app: AppModel) {
    Loaded({ app.ownwingID.appPasswords() }) { list, reload ->
        val scope = rememberCoroutineScope()
        var error by remember { mutableStateOf<String?>(null) }
        var adding by remember { mutableStateOf(false) }
        var revoke by remember { mutableStateOf<AppPassword?>(null) }
        var created by remember { mutableStateOf<AppPasswordCreated?>(null) }
        error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
        OwnWingGroup(
            footer = t("android.apppw.footer", "For calendar, reminders and contacts apps that can't sign in with OwnWing: a password for each, that you can end here."),
        ) {
            list.passwords.forEach { p ->
                val last = if (p.lastUsedAt == null) t("android.apppw.never", "Never used") else day(p.lastUsedAt)
                OwnWingRow(p.name, value = last, onClick = { revoke = p })
            }
            OwnWingRow(t("android.apppw.new", "New App Password"), titleColor = MaterialTheme.colorScheme.primary, onClick = { adding = true })
        }
        if (adding) {
            val roles = remember { mutableStateListOf<Pair<String, String?>>().apply { addAll(list.apps.map { it to "write" }) } }
            var name by remember { mutableStateOf("") }
            AlertDialog(
                onDismissRequest = { adding = false },
                title = { Text(t("android.apppw.new", "New App Password")) },
                text = {
                    Column(Modifier.verticalScroll(rememberScrollState())) {
                        OutlinedTextField(name, { name = it }, singleLine = true, label = { Text(t("android.apppw.name", "Name, like Alice's tablet")) })
                        roles.forEachIndexed { i, (id, role) ->
                            OwnWingRow(appName(id), value = roleLabel(role), onClick = { roles[i] = id to nextRole(role) })
                        }
                    }
                },
                confirmButton = {
                    TextButton(enabled = name.isNotBlank() && roles.any { it.second != null }, onClick = {
                        val apps = roles.filter { it.second != null }.associate { it.first to it.second!! }
                        adding = false
                        app.attempt(scope, { error = it }) {
                            created = app.confirmed(t("android.apppw.reason", "Make an app password")) { tok -> app.ownwingID.createAppPassword(name.trim(), apps, tok) }
                            reload()
                        }
                    }) { Text(t("android.apppw.create", "Create")) }
                },
                dismissButton = { TextButton(onClick = { adding = false }) { Text(t("android.settings.cancel", "Cancel")) } },
            )
        }
        revoke?.let { p ->
            AlertDialog(
                onDismissRequest = { revoke = null },
                title = { Text(p.name) },
                text = { Text(t("android.apppw.revoke_text", "Apps using this password can't sign in any more.")) },
                confirmButton = {
                    TextButton(onClick = {
                        revoke = null
                        app.attempt(scope, { error = it }) {
                            app.confirmed(t("android.apppw.revoke_reason", "End an app password")) { tok -> app.ownwingID.revokeAppPassword(p.id, tok) }
                            reload()
                        }
                    }) { Text(t("android.apppw.revoke", "Revoke"), color = MaterialTheme.colorScheme.error) }
                },
                dismissButton = { TextButton(onClick = { revoke = null }) { Text(t("android.settings.cancel", "Cancel")) } },
            )
        }
        created?.let { c ->
            AlertDialog(
                onDismissRequest = { created = null },
                title = { Text(c.appPassword.name) },
                text = {
                    Column {
                        Text(t("android.apppw.created_text", "Type this password into the app, with the username {user}. It is shown once.", mapOf("user" to c.username)))
                        Text(c.password, color = MaterialTheme.colorScheme.onSurface, modifier = Modifier.padding(top = 12.dp))
                    }
                },
                confirmButton = { TextButton(onClick = { created = null }) { Text(t("android.apppw.done", "Done")) } },
            )
        }
    }
}

// --- Connected agents ---

@Composable
fun AgentsPage(app: AppModel) {
    Loaded({ app.ownwingID.agents() }) { list, reload ->
        val scope = rememberCoroutineScope()
        var error by remember { mutableStateOf<String?>(null) }
        var editing by remember { mutableStateOf<Agent?>(null) }
        error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
        OwnWingGroup(
            footer = t("android.agents.footer", "Coding agents you connected through OwnWing's MCP address. Each one gets only the apps you give it; disconnecting ends it at once."),
        ) {
            if (list.agents.isEmpty()) OwnWingRow(t("android.agents.none", "No agents connected."))
            list.agents.forEachIndexed { i, a ->
                val summary = a.apps.entries.joinToString(", ") { "${appName(it.key)}: ${roleLabel(it.value)}" }.ifEmpty { t("android.agents.no_apps", "No apps") }
                OwnWingRow(a.name, value = summary, onClick = { editing = a })
            }
        }
        editing?.let { a -> AgentEditor(a, list, onDismiss = { editing = null }, onSave = { apps, admin ->
            editing = null
            app.attempt(scope, { error = it }) {
                app.confirmed(t("android.agents.reason", "Change what {agent} can do", mapOf("agent" to a.name))) { tok -> app.ownwingID.editAgent(a.id, apps, admin, tok) }
                reload()
            }
        }, onDisconnect = {
            editing = null
            app.attempt(scope, { error = it }) {
                app.confirmed(t("android.agents.disconnect_reason", "Disconnect {agent}", mapOf("agent" to a.name))) { tok -> app.ownwingID.disconnectAgent(a.id, tok) }
                reload()
            }
        }) }
    }
}

/** "On this computer (127.0.0.1)", "On another computer" or "In the app cursor:": where the agent runs (web `runsOn`). */
private fun runsOn(a: Agent): String? = when {
    a.remote -> t("android.agents.runs_remote", "On another computer (you paste a code into it)")
    a.host.isEmpty() -> null
    a.loopback -> t("android.agents.runs_loopback", "On this computer ({host})", mapOf("host" to a.host))
    else -> t("android.agents.runs_app", "In the app {host}", mapOf("host" to a.host))
}

@Composable
private fun AgentEditor(a: Agent, list: AgentList, onDismiss: () -> Unit, onSave: (Map<String, String>, Boolean) -> Unit, onDisconnect: () -> Unit) {
    val roles = remember { mutableStateListOf<Pair<String, String?>>().apply { addAll(list.apps.map { it.id to a.apps[it.id] }) } }
    var admin by remember { mutableStateOf(a.admin) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(a.name) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                Text(
                    listOfNotNull(runsOn(a), a.lastUsedAt?.let { t("android.agents.last_used", "Last used {date}", mapOf("date" to day(it))) }).joinToString(" · "),
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                a.lastAction?.let { Text(t("android.agents.last_action", "Last: {tool} in {app}", mapOf("tool" to (it.tool ?: ""), "app" to appName(it.app ?: ""))), color = MaterialTheme.colorScheme.onSurfaceVariant) }
                if (roles.size > 1) {
                    // one choice for every app; "Mixed" while they differ
                    val kinds = roles.map { it.second }.distinct()
                    val mixed = kinds.size > 1
                    OwnWingRow(
                        t("android.agents.all_apps", "All apps"),
                        value = if (mixed) t("android.agents.mixed", "Mixed") else roleLabel(kinds.firstOrNull()),
                        onClick = { val next = if (mixed) "read" else nextRole(kinds.firstOrNull()); roles.indices.forEach { roles[it] = roles[it].first to next } },
                    )
                }
                roles.forEachIndexed { i, (id, role) ->
                    OwnWingRow(appName(id), value = roleLabel(role), onClick = { roles[i] = id to nextRole(role) })
                }
                if (list.canAdmin) OwnWingRow(t("android.agents.admin", "Manage OwnWing"), trailing = { OwnWingSwitch(admin, { admin = it }) })
            }
        },
        confirmButton = { TextButton(onClick = { onSave(roles.filter { it.second != null }.associate { it.first to it.second!! }, admin) }) { Text(t("android.agents.save", "Save")) } },
        dismissButton = { TextButton(onClick = onDisconnect) { Text(t("android.agents.disconnect", "Disconnect"), color = MaterialTheme.colorScheme.error) } },
    )
}

// --- Two-step codes ---

@Composable
fun TwoStepPage(app: AppModel) {
    val context = LocalContext.current
    Loaded({ app.ownwingID.totpEnabled() }) { enabled, reload ->
        val scope = rememberCoroutineScope()
        var error by remember { mutableStateOf<String?>(null) }
        var begin by remember { mutableStateOf<TotpBegin?>(null) }
        var code by remember { mutableStateOf("") }
        var off by remember { mutableStateOf(false) }
        error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
        OwnWingGroup(
            footer = t("android.twostep.footer", "A 6-digit code from an authenticator app, asked after your passcode every time you sign in."),
        ) {
            OwnWingRow(t("android.twostep.status", "Two-Step Codes"), value = if (enabled) t("android.settings.on", "On") else t("android.settings.off", "Off"))
            if (enabled) {
                if (app.person?.kind != "child") OwnWingRow(t("android.twostep.turn_off", "Turn Off"), titleColor = MaterialTheme.colorScheme.error, onClick = { off = true })
            } else {
                OwnWingRow(t("android.twostep.turn_on", "Turn On"), titleColor = MaterialTheme.colorScheme.primary, onClick = {
                    app.attempt(scope, { error = it }) {
                        begin = app.confirmed(t("android.twostep.reason", "Turn on two-step codes")) { tok -> app.ownwingID.totpBegin(tok) }
                        code = ""
                    }
                })
            }
        }
        begin?.let { b ->
            AlertDialog(
                onDismissRequest = { begin = null },
                title = { Text(t("android.twostep.setup", "Set up an authenticator")) },
                text = {
                    Column(Modifier.verticalScroll(rememberScrollState())) {
                        Text(t("android.twostep.key", "Open your authenticator app with the button below, or type this key into it:"))
                        Text(b.secret.chunked(4).joinToString(" "), color = MaterialTheme.colorScheme.onSurface, modifier = Modifier.padding(vertical = 8.dp))
                        TextButton(onClick = { runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(b.uri))) } }) { Text(t("android.twostep.open", "Open Authenticator App")) }
                        OutlinedTextField(code, { code = it }, singleLine = true, label = { Text(t("android.twostep.first_code", "The first 6-digit code")) }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number))
                    }
                },
                confirmButton = {
                    TextButton(enabled = code.filter { it.isDigit() }.length == 6, onClick = {
                        app.attempt(scope, { error = it }) {
                            app.ownwingID.totpConfirm(code.filter { it.isDigit() })
                            begin = null
                            reload()
                        }
                    }) { Text(t("android.twostep.confirm", "Turn On")) }
                },
                dismissButton = { TextButton(onClick = { begin = null }) { Text(t("android.settings.cancel", "Cancel")) } },
            )
        }
        if (off) {
            AlertDialog(
                onDismissRequest = { off = false },
                title = { Text(t("android.twostep.off_title", "Turn off two-step codes?")) },
                text = { Text(t("android.twostep.off_text", "Signing in will need only your passcode.")) },
                confirmButton = {
                    TextButton(onClick = {
                        off = false
                        app.attempt(scope, { error = it }) {
                            app.confirmed(t("android.twostep.off_reason", "Turn off two-step codes")) { tok -> app.ownwingID.totpOff(tok) }
                            reload()
                        }
                    }) { Text(t("android.twostep.turn_off", "Turn Off"), color = MaterialTheme.colorScheme.error) }
                },
                dismissButton = { TextButton(onClick = { off = false }) { Text(t("android.settings.cancel", "Cancel")) } },
            )
        }
    }
}

// --- App lock ---

/** The lock's row: a switch; turning it on asks for the fingerprint or face once, to know it works. */
@Composable
fun AppLockRow(app: AppModel, icon: @Composable () -> Unit) {
    val activity = LocalContext.current.activity()
    val scope = rememberCoroutineScope()
    var note by remember { mutableStateOf<String?>(null) }
    OwnWingRow(
        t("android.settings.app_lock", "App Lock"), icon = icon,
        trailing = {
            OwnWingSwitch(app.lock.enabled, { on ->
                if (!on) app.lock.turn(false)
                else if (activity == null || !AppLock.available(activity)) note = t("android.settings.app_lock_none", "Set up a fingerprint, a face or a screen lock in the phone's settings first.")
                else scope.launch {
                    if (AppLock.authenticate(activity, t("android.settings.app_lock", "App Lock"), t("android.settings.app_lock_reason", "Confirm it's you to turn on the lock."))) app.lock.turn(true)
                }
            })
        },
    )
    note?.let { ErrorBanner(it) }
}

// --- Storage ---

@Composable
fun StoragePage(app: AppModel) {
    val context = LocalContext.current
    Loaded({ app.ownwingID.myStorage() }) { s, _ ->
        fun size(b: Long) = Formatter.formatShortFileSize(context, b)
        OwnWingGroup(
            footer = s.quotaBytes?.let { t("android.storage.quota", "Your limit is {size}. It is a reminder, not a wall.", mapOf("size" to size(it))) },
        ) {
            s.apps.forEach { a -> OwnWingRow(a.name, value = size(a.bytes)) }
            OwnWingRow(t("android.storage.total", "Total"), value = size(s.total))
        }
        if (s.unavailable.isNotEmpty()) Text(t("android.storage.unavailable", "Not answering: {apps}", mapOf("apps" to s.unavailable.joinToString(", ") { appName(it) })), color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

// --- Accounts on a shared phone ---

@Composable
fun AccountsPage(app: AppModel, nav: Nav) {
    val current = app.person?.username
    OwnWingGroup(footer = t("android.accounts.footer", "Everyone signed in on this phone. Each has their own apps, tokens and fingerprint or face unlock key; switching never asks for a passcode again.")) {
        app.accounts.list.forEach { a ->
            OwnWingRow(a.name, value = "@${a.username}", icon = { Avatar(a.name, a.sub.ifEmpty { a.username }, 40.dp) }, onClick = {
                if (a.username != current) { app.switchTo(a.username); nav.home() }
            }, trailing = { if (a.username == current) androidx.compose.material3.RadioButton(true, null) })
        }
        OwnWingRow(t("android.accounts.add", "Add Account"), titleColor = MaterialTheme.colorScheme.primary, onClick = { app.addAccount(); nav.home() })
    }
}
