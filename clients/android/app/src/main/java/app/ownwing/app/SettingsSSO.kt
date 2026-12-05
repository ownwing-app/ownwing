package app.ownwing.app

import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import app.ownwing.core.AdminGroup
import app.ownwing.core.AdminPerson
import app.ownwing.core.AppAllow
import app.ownwing.core.Application
import app.ownwing.core.ApplicationDraft
import app.ownwing.core.OwnWingText
import app.ownwing.core.adminGroups
import app.ownwing.core.adminPeople
import app.ownwing.core.applications
import app.ownwing.core.clientSecret
import app.ownwing.core.editApplication
import app.ownwing.core.kindWords
import app.ownwing.core.protectSite
import app.ownwing.core.removeSite
import app.ownwing.core.siteChanges
import app.ownwing.core.siteId
import app.ownwing.core.t
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingSwitch

// Settings › Single sign-on › Applications & Sites (admins): the iPhone's SingleSignOnView. Every
// change asks for a fingerprint.

@Composable
fun ApplicationsPage(app: AppModel, nav: Nav) {
    Loaded({ app.ownwingID.applications() }) { apps, _ ->
        val scope = rememberCoroutineScope()
        var protecting by remember { mutableStateOf(false) }
        var error by remember { mutableStateOf<String?>(null) }
        val (sites, others) = apps.partition { it.kind == "proxy" }
        error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
        OwnWingGroup(
            header = t("android.sso.applications", "Applications"),
            footer = t("android.sso.footer", "Each signs people in through OwnWing ID with OpenID Connect: a one-time code and PKCE, never a password. Turning an app off signs out everyone it shuts out at once."),
        ) {
            others.forEachIndexed { i, a ->
                OwnWingRow(a.name, value = if (a.enabled) a.kindWords() else t("android.settings.off", "Off"), onClick = { nav.push(Screen.Settings(SettingsPage.ApplicationDetail(a.id))) })
            }
        }
        OwnWingGroup(
            header = t("android.sso.sites", "Protected sites"),
            footer = t("android.sso.sites_footer", "Sites with no sign-in of their own (a status page, an admin panel…): your proxy asks OwnWing ID about every request, so only the people you choose get in."),
        ) {
            if (sites.isEmpty()) OwnWingRow(t("android.sso.no_sites", "No protected sites yet."))
            sites.forEach { a ->
                OwnWingRow(a.name, value = if (a.enabled) a.host else t("android.settings.off", "Off"), onClick = { nav.push(Screen.Settings(SettingsPage.ApplicationDetail(a.id))) })
            }
            OwnWingRow(t("android.sso.protect", "Protect a Site…"), titleColor = MaterialTheme.colorScheme.primary, onClick = { protecting = true })
        }
        if (protecting) {
            var name by remember { mutableStateOf("") }
            var host by remember { mutableStateOf("") }
            AlertDialog(
                onDismissRequest = { protecting = false },
                title = { Text(t("android.sso.protect_title", "Protect a Site")) },
                text = {
                    Column {
                        OutlinedTextField(name, { name = it }, singleLine = true, label = { Text(t("android.people.name", "Name")) })
                        OutlinedTextField(host, { host = it.trim().lowercase() }, singleLine = true, label = { Text(t("android.sso.address", "Address")) }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri))
                        Text(t("android.sso.protect_note", "A host your proxy serves; never OwnWing ID's own host, or the proxy's admin page. Admins may open it to start with; choose others next, then paste its snippet into your proxy."), color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 8.dp))
                    }
                },
                confirmButton = {
                    TextButton(enabled = name.isNotBlank() && host.contains('.'), onClick = {
                        protecting = false
                        app.attempt(scope, { error = it }) {
                            val a = app.confirmed(t("android.sso.protect_reason", "Protect {host}", mapOf("host" to host))) { tok -> app.ownwingID.protectSite(siteId(name), name.trim(), host, tok) }
                            nav.push(Screen.Settings(SettingsPage.ApplicationDetail(a.id)))
                        }
                    }) { Text(t("android.sso.add", "Add")) }
                },
                dismissButton = { TextButton(onClick = { protecting = false }) { Text(t("android.settings.cancel", "Cancel")) } },
            )
        }
    }
}

@Composable
fun ApplicationDetailPage(app: AppModel, nav: Nav, id: String) {
    Loaded({ Triple(app.ownwingID.applications(), app.ownwingID.adminPeople(), app.ownwingID.adminGroups()) }) { (apps, people, groups), reload ->
        val a = apps.firstOrNull { it.id == id }
        if (a == null) {
            Text(t("android.sso.gone", "No such application."), color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(16.dp))
            return@Loaded
        }
        if (a.kind == "proxy") SitePage(app, nav, a, people, groups, reload) else AppPage(app, a, reload)
    }
}

@Composable
private fun SwitchRow(title: String, on: Boolean, onChange: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
        Text(title, color = MaterialTheme.colorScheme.onSurface, modifier = Modifier.weight(1f)); OwnWingSwitch(on, onChange)
    }
}

@Composable
private fun NumberRow(label: String, unit: String, value: Int, onChange: (Int) -> Unit) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(label, color = MaterialTheme.colorScheme.onSurface, modifier = Modifier.weight(1f))
        OutlinedTextField(value.toString(), { v -> onChange(v.filter { it.isDigit() }.take(6).toIntOrNull() ?: 0) }, singleLine = true, modifier = Modifier.weight(0.6f), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number))
        Text(unit, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
private fun AppPage(app: AppModel, a: Application, reload: () -> Unit) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var draft by remember(a.updatedAt, a.hasSecret) { mutableStateOf(ApplicationDraft.from(a)) }
    var error by remember { mutableStateOf<String?>(null) }
    var saved by remember { mutableStateOf(false) }
    var secret by remember { mutableStateOf<String?>(null) }
    var askSecret by remember { mutableStateOf(false) }
    val changes = draft.changes(a)
    error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
    OwnWingGroup(footer = "${a.kindWords()} · " + if (a.clientAuth == "secret") t("android.sso.confidential", "confidential (secret + PKCE)") else t("android.sso.public", "public (PKCE)")) {
        OwnWingRow(t("android.sso.client_id", "Client id"), value = a.id)
        SwitchRow(t("android.settings.on", "On"), draft.enabled) { draft = draft.copy(enabled = it) }
        OwnWingRow(t("android.sso.consent", "Ask before opening"), value = if (draft.consent == "explicit") t("android.sso.ask", "Ask first") else t("android.sso.dont_ask", "Don't ask"),
            onClick = { draft = draft.copy(consent = if (draft.consent == "explicit") "implicit" else "explicit") })
    }
    if (a.kind != "native") {
        OwnWingGroup(header = t("android.sso.redirects", "Redirect addresses"), footer = t("android.sso.redirects_footer", "One per line, matched exactly: where a sign-in sends people back with their code.")) {
            OutlinedTextField(draft.redirects, { draft = draft.copy(redirects = it) }, modifier = Modifier.fillMaxWidth().padding(8.dp), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri))
        }
        OwnWingGroup(header = t("android.sso.logouts", "Sign-out addresses")) {
            OutlinedTextField(draft.logouts, { draft = draft.copy(logouts = it) }, modifier = Modifier.fillMaxWidth().padding(8.dp), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri))
        }
        OwnWingGroup(header = t("android.sso.events", "Events"), footer = t("android.sso.events_footer", "On the server's own network: where OwnWing ID tells it to drop someone (POST …/auth/events).")) {
            OutlinedTextField(draft.events, { draft = draft.copy(events = it) }, singleLine = true, modifier = Modifier.fillMaxWidth().padding(8.dp), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri))
        }
    }
    OwnWingGroup(header = t("android.sso.tokens", "Tokens"), footer = t("android.sso.tokens_footer", "Refresh tokens change at every use; one used twice signs that device out everywhere. 0 and 0: none.")) {
        NumberRow(t("android.sso.id_token", "ID token"), t("android.sso.unit_s", "s"), draft.idSeconds) { draft = draft.copy(idSeconds = it) }
        NumberRow(t("android.sso.access_token", "Access token"), t("android.sso.unit_min", "min"), draft.accessMinutes) { draft = draft.copy(accessMinutes = it) }
        NumberRow(t("android.sso.refresh_idle", "Refresh, idle"), t("android.sso.unit_days", "days"), draft.idle) { draft = draft.copy(idle = it) }
        NumberRow(t("android.sso.refresh_max", "Refresh, at most"), t("android.sso.unit_days", "days"), draft.max) { draft = draft.copy(max = it) }
    }
    if (a.kind == "web") OwnWingGroup(
        header = t("android.sso.secret", "Client secret"),
        footer = if (a.hasSecret) null else t("android.sso.secret_none", "None: the app proves itself with PKCE alone, which is enough for an app on your own server."),
    ) {
        OwnWingRow(if (a.hasSecret) t("android.sso.secret_replace", "Replace") else t("android.sso.secret_give", "Give It a Secret"), titleColor = MaterialTheme.colorScheme.primary, onClick = { if (a.hasSecret) askSecret = true else app.attempt(scope, { error = it }) {
            secret = app.confirmed(t("android.sso.secret_reason", "A new client secret for {app}", mapOf("app" to a.name))) { tok -> app.ownwingID.clientSecret(a.id, false, tok) }.secret
            reload()
        } })
        if (a.hasSecret) OwnWingRow(t("android.sso.secret_remove", "Remove the Secret"), titleColor = MaterialTheme.colorScheme.error, onClick = {
            app.attempt(scope, { error = it }) {
                app.confirmed(t("android.sso.secret_reason", "A new client secret for {app}", mapOf("app" to a.name))) { tok -> app.ownwingID.clientSecret(a.id, true, tok) }
                reload()
            }
        })
    }
    OwnWingGroup(footer = if (saved) t("android.sso.saved", "Saved.") else null) {
        OwnWingRow(t("android.agents.save", "Save"), titleColor = if (changes.isEmpty()) MaterialTheme.colorScheme.outline else MaterialTheme.colorScheme.primary, onClick = if (changes.isEmpty()) null else ({
            saved = false
            app.attempt(scope, { error = it }) {
                app.confirmed(t("android.sso.change_reason", "Change {app}", mapOf("app" to a.name))) { tok -> app.ownwingID.editApplication(a.id, changes, tok) }
                saved = true
                reload()
            }
        }))
    }
    if (askSecret) AlertDialog(
        onDismissRequest = { askSecret = false },
        title = { Text(t("android.sso.secret_replace_title", "Replace the client secret?")) },
        text = { Text(t("android.sso.secret_replace_text", "The old one stops working at once: {app} can't sign anyone in until its .env has the new one.", mapOf("app" to a.name))) },
        confirmButton = {
            TextButton(onClick = {
                askSecret = false
                app.attempt(scope, { error = it }) {
                    secret = app.confirmed(t("android.sso.secret_reason", "A new client secret for {app}", mapOf("app" to a.name))) { tok -> app.ownwingID.clientSecret(a.id, false, tok) }.secret
                    reload()
                }
            }) { Text(t("android.sso.secret_replace", "Replace"), color = MaterialTheme.colorScheme.error) }
        },
        dismissButton = { TextButton(onClick = { askSecret = false }) { Text(t("android.settings.cancel", "Cancel")) } },
    )
    secret?.let { s ->
        AlertDialog(
            onDismissRequest = { secret = null },
            title = { Text(t("android.sso.secret_new", "A new client secret for {app}", mapOf("app" to a.name))) },
            text = { Column { Text(t("android.sso.secret_once", "It is shown once. Put it in the app's .env.")); Text(s, color = MaterialTheme.colorScheme.onSurface, modifier = Modifier.padding(top = 12.dp)) } },
            confirmButton = { TextButton(onClick = { copyText(context, "OwnWing", s); secret = null }) { Text(t("android.people.copy", "Copy")) } },
            dismissButton = { TextButton(onClick = { secret = null }) { Text(t("android.apppw.done", "Done")) } },
        )
    }
}

@Composable
private fun SitePage(app: AppModel, nav: Nav, a: Application, people: List<AdminPerson>, groups: List<AdminGroup>, reload: () -> Unit) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val saved = a.allow ?: AppAllow()
    var allow by remember(a.updatedAt) { mutableStateOf(saved) }
    var enabled by remember(a.updatedAt) { mutableStateOf(a.enabled) }
    var error by remember { mutableStateOf<String?>(null) }
    var askRemove by remember { mutableStateOf(false) }
    val dirty = allow != saved || enabled != a.enabled
    error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
    OwnWingGroup(footer = if (enabled) null else t("android.sso.site_off", "Off: nobody gets in, even signed in.")) {
        OwnWingRow(t("android.sso.address", "Address"), value = a.host)
        SwitchRow(t("android.settings.on", "On"), enabled) { enabled = it }
    }
    OwnWingGroup(header = t("android.sso.who", "Who may open it"), footer = t("android.sso.who_footer", "Taking someone off shuts the site for them within seconds.")) {
        SwitchRow(t("android.sso.admins", "Admins"), allow.admins) { allow = allow.copy(admins = it) }
        groups.forEach { g -> SwitchRow(g.name, g.id in allow.groups) { on -> allow = allow.copy(groups = if (on) allow.groups + g.id else allow.groups - g.id) } }
        people.forEach { p -> SwitchRow("${p.name} (@${p.username})", p.sub in allow.people) { on -> allow = allow.copy(people = if (on) allow.people + p.sub else allow.people - p.sub) } }
    }
    a.npmSnippet?.let { snippet ->
        OwnWingGroup(header = t("android.sso.proxy", "In your proxy"), footer = t("android.sso.proxy_footer", "Add this to the server block of {host} (in Nginx Proxy Manager: Hosts › Proxy Hosts › Edit › Advanced). If the site's own port is published on the server, it still answers there directly; OwnWing ID only guards its address.", mapOf("host" to (a.host ?: "")))) {
            OwnWingRow(t("android.sso.snippet_copy", "Copy the Snippet"), titleColor = MaterialTheme.colorScheme.primary, onClick = { copyText(context, "OwnWing", snippet) })
        }
    }
    OwnWingGroup {
        OwnWingRow(t("android.agents.save", "Save"), titleColor = if (dirty) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline, onClick = if (!dirty) null else ({
            app.attempt(scope, { error = it }) {
                app.confirmed(t("android.sso.site_reason", "Change who may open {app}", mapOf("app" to a.name))) { tok -> app.ownwingID.editApplication(a.id, siteChanges(allow, enabled), tok) }
                reload()
            }
        }))
        if (a.builtin != true) OwnWingRow(t("android.sso.remove_site", "Remove Site"), titleColor = MaterialTheme.colorScheme.error, onClick = { askRemove = true })
    }
    if (askRemove) AlertDialog(
        onDismissRequest = { askRemove = false },
        title = { Text(t("android.sso.remove_title", "Remove {app}?", mapOf("app" to a.name))) },
        text = { Text(t("android.sso.remove_text", "OwnWing ID stops guarding it. Take its snippet out of your proxy too, or nobody gets in.")) },
        confirmButton = {
            TextButton(onClick = {
                askRemove = false
                app.attempt(scope, { error = it }) {
                    app.confirmed(t("android.sso.remove_reason", "Remove the protected site {app}", mapOf("app" to a.name))) { tok -> app.ownwingID.removeSite(a.id, tok) }
                    nav.pop()
                }
            }) { Text(t("android.sso.remove", "Remove"), color = MaterialTheme.colorScheme.error) }
        },
        dismissButton = { TextButton(onClick = { askRemove = false }) { Text(t("android.settings.cancel", "Cancel")) } },
    )
}
