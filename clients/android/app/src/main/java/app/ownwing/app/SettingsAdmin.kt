package app.ownwing.app

import app.ownwing.ui.CookieAvatar
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import androidx.compose.material3.MaterialTheme
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.material3.HorizontalDivider
import app.ownwing.core.AdminGroup
import app.ownwing.core.AdminPerson
import app.ownwing.core.AuditEvent
import app.ownwing.core.Catalog
import app.ownwing.core.EraseJob
import app.ownwing.core.OwnWingText
import app.ownwing.core.Tone
import app.ownwing.core.adminGroups
import app.ownwing.core.adminPeople
import app.ownwing.core.audit
import app.ownwing.core.catalog
import app.ownwing.core.deleteGroup
import app.ownwing.core.editPerson
import app.ownwing.core.eraseStart
import app.ownwing.core.eraseStatus
import app.ownwing.core.invite
import app.ownwing.core.newSignInLink
import app.ownwing.core.saveGroup
import app.ownwing.core.setPersonPaused
import app.ownwing.core.t
import app.ownwing.ui.Avatar
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingSwitch
import kotlinx.coroutines.delay
import java.text.DateFormat
import java.util.Date

// People & groups (admins): the iPhone's PeopleView and GroupsView, in Android's idiom. Every change
// asks for a fresh check (a fingerprint, or the passcode) through AppModel.confirmed.

internal fun copyText(context: Context, label: String, text: String) {
    (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText(label, text))
}

internal fun shareText(context: Context, text: String) {
    context.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text), null))
}

/** One choice out of a few: [options] are (value, label); null is "Off" style values. */
@Composable
internal fun <T> ChoiceDialog(title: String, options: List<Pair<T, String>>, selected: T, onPick: (T) -> Unit, onDismiss: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                options.forEachIndexed { i, (v, label) ->
                    OwnWingRow(label, onClick = { onPick(v); onDismiss() }, trailing = {
                        if (v == selected) androidx.compose.material3.RadioButton(true, null)
                    })
                }
            }
        },
        confirmButton = { TextButton(onClick = onDismiss) { Text(t("android.settings.cancel", "Cancel")) } },
    )
}

internal fun kindOptions() = listOf("member", "child", "guest", "admin").map { it to kindName(it) }

private data class PeopleData(val people: List<AdminPerson>, val catalog: Catalog, val groups: List<AdminGroup>)

private suspend fun AppModel.loadPeople() = PeopleData(ownwingID.adminPeople(), ownwingID.catalog(), ownwingID.adminGroups())

@Composable
fun PeoplePage(app: AppModel, nav: Nav) {
    Loaded({ app.loadPeople() }) { data, reload ->
        val scope = rememberCoroutineScope()
        var error by remember { mutableStateOf<String?>(null) }
        var adding by remember { mutableStateOf(false) }
        var shown by remember { mutableStateOf<Pair<String, String>?>(null) }
        error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
        OwnWingGroup(footer = t("android.people.footer", "Tap someone for their apps and roles, a new sign-in link, or to remove them. Everything you change asks for a fingerprint.")) {
            data.people.forEach { p ->
                val status = when (p.status) { "invited" -> t("android.people.invited", "Invited"); "suspended" -> t("android.people.paused", "Paused"); else -> kindName(p.kind) }
                OwnWingRow(p.name, value = status, icon = { Avatar(p.name, p.sub, 40.dp) }, onClick = { nav.push(Screen.Settings(SettingsPage.PersonSheet(p.sub))) })
            }
            OwnWingRow(t("android.people.add", "Add Person"), titleColor = MaterialTheme.colorScheme.primary, onClick = { adding = true })
            OwnWingRow(t("android.people.audit", "Everything that happened"), onClick = { nav.push(Screen.Settings(SettingsPage.Audit(null))) })
        }
        if (adding) {
            var name by remember { mutableStateOf("") }
            var username by remember { mutableStateOf("") }
            var kind by remember { mutableStateOf("member") }
            var picking by remember { mutableStateOf(false) }
            AlertDialog(
                onDismissRequest = { adding = false },
                title = { Text(t("android.people.add", "Add Person")) },
                text = {
                    Column {
                        OutlinedTextField(name, { name = it }, singleLine = true, label = { Text(t("android.people.name", "Name")) })
                        OutlinedTextField(username, { username = it.lowercase().filter { c -> c.isLetterOrDigit() || c == '.' || c == '_' || c == '-' } }, singleLine = true, label = { Text(t("android.settings.profile.username", "Username")) })
                        OwnWingRow(t("android.settings.profile.account", "Account"), value = kindName(kind), onClick = { picking = true })
                    }
                },
                confirmButton = {
                    TextButton(enabled = name.isNotBlank() && username.isNotBlank(), onClick = {
                        adding = false
                        // the apps a new account of this kind starts with, as the web's form fills them
                        val apps = data.catalog.apps.filter { it.ready }.mapNotNull { a -> a.defaults[kind]?.let { a.id to it } }.toMap()
                        app.attempt(scope, { error = it }) {
                            val c = app.confirmed(t("android.people.add_reason", "Add {name}", mapOf("name" to name.trim()))) { tok -> app.ownwingID.invite(username.trim(), name.trim(), kind, apps, tok) }
                            shown = c.person.name to c.setupLink
                            reload()
                        }
                    }) { Text(t("android.people.invite", "Invite")) }
                },
                dismissButton = { TextButton(onClick = { adding = false }) { Text(t("android.settings.cancel", "Cancel")) } },
            )
            if (picking) ChoiceDialog(t("android.settings.profile.account", "Account"), kindOptions(), kind, { kind = it }, { picking = false })
        }
        shown?.let { (name, link) -> LinkDialog(name, link) { shown = null } }
    }
}

/** A one-time sign-in link to hand over: shared, or copied. */
@Composable
internal fun LinkDialog(name: String, link: String, onDone: () -> Unit) {
    val context = LocalContext.current
    AlertDialog(
        onDismissRequest = onDone,
        title = { Text(name) },
        text = { Text(t("android.people.link", "Send them this link to set up their sign-in. It works once, for a few days.")) },
        confirmButton = { TextButton(onClick = { onDone(); shareText(context, link) }) { Text(t("android.people.share", "Share Link")) } },
        dismissButton = {
            Row {
                TextButton(onClick = { copyText(context, "OwnWing", link); onDone() }) { Text(t("android.people.copy", "Copy")) }
                TextButton(onClick = onDone) { Text(t("android.apppw.done", "Done")) }
            }
        },
    )
}

/** One person: kind, the role in each app, groups, sign-in, pause, a new link, removing them for good. */
@Composable
fun PersonSheetPage(app: AppModel, nav: Nav, sub: String) {
    val context = LocalContext.current
    Loaded({ app.loadPeople() }) { data, reload ->
        val p = data.people.firstOrNull { it.sub == sub }
        if (p == null) {
            Text(t("android.people.gone", "No such person."), color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(16.dp))
            return@Loaded
        }
        val scope = rememberCoroutineScope()
        var error by remember { mutableStateOf<String?>(null) }
        var link by remember { mutableStateOf<String?>(null) }
        var choosing by remember { mutableStateOf<String?>(null) }
        var kindPick by remember { mutableStateOf(false) }
        var resetting by remember { mutableStateOf(false) }
        var removing by remember { mutableStateOf(false) }
        val me = app.person?.sub == p.sub
        val reason = t("android.people.edit_reason", "Change {name}", mapOf("name" to p.name))
        fun change(block: suspend (String?) -> Unit) = app.attempt(scope, { error = it }) { app.confirmed(reason) { tok -> block(tok) }; reload() }
        error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
        Column(Modifier.fillMaxWidth().padding(bottom = 16.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
            CookieAvatar(p.name, p.sub, 96.dp)
            Text(p.name, color = MaterialTheme.colorScheme.onSurface, style = MaterialTheme.typography.headlineSmallEmphasized, modifier = Modifier.padding(top = 8.dp))
            Text("@${p.username}", color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyLarge)
        }
        OwnWingGroup(footer = if (p.owner) t("android.people.owner_note", "The owner has every app and can't be paused, changed or removed.") else null) {
            OwnWingRow(t("android.settings.profile.account", "Account"), value = kindName(p.kind), onClick = if (p.owner) null else ({ kindPick = true }))
        }
        OwnWingGroup(
            header = t("android.people.apps", "Apps"),
            footer = t("android.people.apps_footer", "What they can do in each app. A group can give more."),
        ) {
            val apps = data.catalog.apps.filter { it.ready || p.apps.containsKey(it.id) }
            apps.forEachIndexed { i, a ->
                val role = p.apps[a.id]
                OwnWingRow(a.name, value = role?.let { data.catalog.roleName(it) } ?: t("android.access.off", "Off"), onClick = if (p.owner) null else ({ choosing = a.id }))
            }
        }
        if (data.groups.isNotEmpty()) OwnWingGroup(header = t("android.settings.groups", "Groups")) {
            data.groups.forEachIndexed { i, g ->
                Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(g.name, color = MaterialTheme.colorScheme.onSurface)
                    OwnWingSwitch(p.sub in g.members, { on ->
                        val now = data.groups.filter { (it.id != g.id && p.sub in it.members) || (it.id == g.id && on) }.map { it.id }
                        change { tok -> app.ownwingID.editPerson(p.sub, null, null, null, false, tok, groups = now) }
                    })
                }
            }
        }
        OwnWingGroup(header = t("android.people.signin", "Sign-in")) {
            OwnWingRow(t("android.people.passcode", "Passcode"), value = if (p.hasPasscode) t("android.settings.on", "On") else t("android.settings.off", "Off"))
            OwnWingRow(t("android.people.passkeys", "Passkeys"), value = p.passkeys.toString())
            OwnWingRow(t("android.settings.devices", "Devices"), value = p.devices.toString())
            OwnWingRow(t("android.settings.two_step", "Two-Step Codes"), value = if (p.mfa) t("android.settings.on", "On") else t("android.settings.off", "Off"))
            p.setup?.let { OwnWingRow(t("android.people.waiting", "Waiting for them to choose a passcode")) }
        }
        OwnWingGroup {
            OwnWingRow(t("android.people.new_link", "New Sign-In Link…"), titleColor = MaterialTheme.colorScheme.primary, onClick = { resetting = true })
            if (!p.owner) OwnWingRow(if (p.status == "suspended") t("android.people.resume", "Resume") else t("android.people.pause", "Pause"), titleColor = MaterialTheme.colorScheme.primary, onClick = {
                val pause = p.status != "suspended"
                change { tok -> app.ownwingID.setPersonPaused(p.sub, pause, tok) }
            })
            OwnWingRow(t("android.people.activity", "Activity"), onClick = { nav.push(Screen.Settings(SettingsPage.Audit(p.sub))) })
            if (!p.owner && !me) OwnWingRow(t("android.people.remove", "Remove for Good…"), titleColor = MaterialTheme.colorScheme.error, onClick = { removing = true })
        }
        if (kindPick) ChoiceDialog(t("android.settings.profile.account", "Account"), kindOptions(), p.kind, { k -> if (k != p.kind) change { tok -> app.ownwingID.editPerson(p.sub, null, k, null, false, tok) } }, { kindPick = false })
        choosing?.let { appId ->
            val roles = data.catalog.roles(appId)
            val options = listOf<Pair<String?, String>>(null to t("android.access.off", "Off")) + roles.map { it.id to OwnWingText.core(it.name) }
            ChoiceDialog(data.catalog.appName(appId), options, p.apps[appId], { r ->
                val next = p.apps.toMutableMap().apply { if (r == null) remove(appId) else put(appId, r) }
                change { tok -> app.ownwingID.editPerson(p.sub, null, null, null, false, tok, apps = next) }
            }, { choosing = null })
        }
        if (resetting) {
            var out by remember { mutableStateOf(true) }
            var totp by remember { mutableStateOf(false) }
            AlertDialog(
                onDismissRequest = { resetting = false },
                title = { Text(t("android.people.new_link_title", "New sign-in link for {name}", mapOf("name" to p.name))) },
                text = {
                    Column {
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                            Text(t("android.people.sign_out_everywhere", "Sign them out everywhere")); OwnWingSwitch(out, { out = it })
                        }
                        if (p.mfa) Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                            Text(t("android.people.forget_totp", "Turn off their two-step codes")); OwnWingSwitch(totp, { totp = it })
                        }
                    }
                },
                confirmButton = {
                    TextButton(onClick = {
                        resetting = false
                        app.attempt(scope, { error = it }) {
                            val c = app.confirmed(reason) { tok -> app.ownwingID.newSignInLink(p.sub, out, totp, tok) }
                            link = c.setupLink
                            reload()
                        }
                    }) { Text(t("android.people.make_link", "Make Link")) }
                },
                dismissButton = { TextButton(onClick = { resetting = false }) { Text(t("android.settings.cancel", "Cancel")) } },
            )
        }
        link?.let { LinkDialog(p.name, it) { link = null } }
        if (removing) EraseDialog(app, p, onClose = { removing = false }, onDone = { removing = false; nav.pop() })
    }
}

/** Remove for good: type their username, then every app exports into an archive folder, then erases (the job is polled). */
@Composable
private fun EraseDialog(app: AppModel, p: AdminPerson, onClose: () -> Unit, onDone: () -> Unit) {
    val scope = rememberCoroutineScope()
    var typed by remember { mutableStateOf("") }
    var job by remember { mutableStateOf<EraseJob?>(null) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(busy) {
        while (busy) {
            delay(1500)
            val j = runCatching { app.ownwingID.eraseStatus(p.sub) }.getOrNull()
            // once OwnWing ID has removed them there is no job to ask about any more
            if (j != null) job = j
            if (j == null || j.finished) { busy = false; if (j == null || j.state == "done") onDone() }
        }
    }
    AlertDialog(
        onDismissRequest = { if (!busy) onClose() },
        title = { Text(t("android.people.erase_title", "Remove {name} for good?", mapOf("name" to p.name))) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                Text(t("android.people.erase_text", "Every app saves what {name} has into an archive folder on your server, then deletes it. Then their account goes. This can't be undone.", mapOf("name" to p.name)))
                job?.let { j ->
                    j.apps.forEach { a ->
                        Text(a.name + " · " + when { a.error != null -> a.error; a.erased -> t("android.people.erase_done", "Erased"); a.exported -> t("android.people.erase_saved", "Saved") else -> "…" }, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp))
                    }
                    if (j.archive.isNotEmpty()) Text(t("android.people.erase_archive", "Archive: {folder}", mapOf("folder" to j.archive)), color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 8.dp))
                    j.error?.let { ErrorBanner(it, Modifier.padding(top = 8.dp)) }
                }
                if (job == null) OutlinedTextField(typed, { typed = it }, singleLine = true, label = { Text(t("android.people.erase_type", "Type {username} to confirm", mapOf("username" to p.username))) })
                error?.let { ErrorBanner(it, Modifier.padding(top = 8.dp)) }
            }
        },
        confirmButton = {
            if (job == null) TextButton(enabled = typed.trim() == p.username && !busy, onClick = {
                busy = true
                app.attempt(scope, { error = it; busy = false }) {
                    job = app.confirmed(t("android.people.erase_reason", "Remove {name} for good", mapOf("name" to p.name))) { tok -> app.ownwingID.eraseStart(p.sub, p.username, tok) }
                }
            }) { Text(t("android.people.erase", "Remove for Good"), color = MaterialTheme.colorScheme.error) }
            else if (job?.finished == true) TextButton(onClick = onClose) { Text(t("android.apppw.done", "Done")) }
        },
        dismissButton = { if (!busy && job == null) TextButton(onClick = onClose) { Text(t("android.settings.cancel", "Cancel")) } },
    )
}

// --- Groups ---

@Composable
fun GroupsPage(app: AppModel) {
    Loaded({ app.loadPeople() }) { data, reload ->
        val scope = rememberCoroutineScope()
        var error by remember { mutableStateOf<String?>(null) }
        var editing by remember { mutableStateOf<AdminGroup?>(null) }
        var creating by remember { mutableStateOf(false) }
        error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
        OwnWingGroup(footer = t("android.groups.footer2", "A group gives its members the same apps. Everyone whose access changes is signed in again.")) {
            data.groups.forEach { g ->
                OwnWingRow(g.name, value = t("android.groups.members", "{n, plural, one {# member} other {# members}}", mapOf("n" to g.members.size)), onClick = { editing = g })
            }
            OwnWingRow(t("android.groups.new", "New Group"), titleColor = MaterialTheme.colorScheme.primary, onClick = { creating = true })
        }
        if (creating || editing != null) {
            val g = editing
            var name by remember { mutableStateOf(g?.name ?: "") }
            val members = remember { mutableStateListOf<String>().apply { addAll(g?.members ?: emptyList()) } }
            val roles = remember { mutableStateOf(g?.apps ?: emptyMap()) }
            var choosing by remember { mutableStateOf<String?>(null) }
            val close = { creating = false; editing = null }
            AlertDialog(
                onDismissRequest = close,
                title = { Text(g?.name ?: t("android.groups.new", "New Group")) },
                text = {
                    Column(Modifier.verticalScroll(rememberScrollState())) {
                        OutlinedTextField(name, { name = it }, singleLine = true, label = { Text(t("android.people.name", "Name")) })
                        Text(t("android.groups.gives", "Gives"), color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 12.dp))
                        data.catalog.apps.filter { it.ready }.forEach { a ->
                            OwnWingRow(a.name, value = roles.value[a.id]?.let { data.catalog.roleName(it) } ?: t("android.access.off", "Off"), onClick = { choosing = a.id })
                        }
                        Text(t("android.groups.who", "Who is in it"), color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 12.dp))
                        data.people.forEach { p ->
                            Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                                Text(p.name)
                                OwnWingSwitch(p.sub in members, { on -> if (on) members.add(p.sub) else members.remove(p.sub) })
                            }
                        }
                    }
                },
                confirmButton = {
                    TextButton(enabled = name.isNotBlank(), onClick = {
                        close()
                        app.attempt(scope, { error = it }) {
                            app.confirmed(t("android.groups.reason", "Change a group")) { tok -> app.ownwingID.saveGroup(g?.id, name.trim(), roles.value, members.toList(), tok) }
                            reload()
                        }
                    }) { Text(t("android.agents.save", "Save")) }
                },
                dismissButton = {
                    if (g != null) TextButton(onClick = {
                        close()
                        app.attempt(scope, { error = it }) {
                            app.confirmed(t("android.groups.reason", "Change a group")) { tok -> app.ownwingID.deleteGroup(g.id, tok) }
                            reload()
                        }
                    }) { Text(t("android.groups.delete", "Delete"), color = MaterialTheme.colorScheme.error) }
                    else TextButton(onClick = close) { Text(t("android.settings.cancel", "Cancel")) }
                },
            )
            choosing?.let { appId ->
                val options = listOf<Pair<String?, String>>(null to t("android.access.off", "Off")) + data.catalog.roles(appId).map { it.id to OwnWingText.core(it.name) }
                ChoiceDialog(data.catalog.appName(appId), options, roles.value[appId], { r -> roles.value = roles.value.toMutableMap().apply { if (r == null) remove(appId) else put(appId, r) } }, { choosing = null })
            }
        }
    }
}

// --- The audit log ---

private fun stamp(ms: Long) = DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(Date(ms))

/** Everything that happened at OwnWing ID (for one person with [sub]), newest first, in words. */
@Composable
fun AuditPage(app: AppModel, sub: String?) {
    Loaded({ app.ownwingID.audit(sub) to app.ownwingID.adminPeople() }) { (first, people), _ ->
        val me = app.person?.sub
        val names = remember(people) { people.associate { it.sub to it.name } + (me?.let { mapOf(it to OwnWingText.you()) } ?: emptyMap()) }
        val events = remember { mutableStateListOf<AuditEvent>().apply { addAll(first) } }
        var more by remember { mutableStateOf(first.size >= 60) }
        val scope = rememberCoroutineScope()
        var error by remember { mutableStateOf<String?>(null) }
        error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
        OwnWingGroup {
            if (events.isEmpty()) OwnWingRow(t("android.audit.none", "Nothing yet."))
            events.forEachIndexed { i, e ->
                val (text, tone) = OwnWingText.describe(e, names)
                OwnWingRow(text, supporting = stamp(e.at), titleColor = if (tone == Tone.OFF) MaterialTheme.colorScheme.error else null)
            }
            if (more) OwnWingRow(t("android.audit.older", "Older"), titleColor = MaterialTheme.colorScheme.primary, onClick = {
                app.attempt(scope, { error = it }) {
                    val older = app.ownwingID.audit(sub, before = events.lastOrNull()?.at)
                    events.addAll(older)
                    more = older.size >= 60
                }
            })
        }
    }
}
