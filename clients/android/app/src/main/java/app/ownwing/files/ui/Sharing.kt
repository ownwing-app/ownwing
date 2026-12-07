package app.ownwing.files.ui

import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.InputChipDefaults

import androidx.compose.material3.AssistChip
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.InputChip
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.SelectableDates
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.toShape
import androidx.compose.material3.FilledTonalButton
import app.ownwing.ui.EmptyState
import app.ownwing.ui.IconTile
import app.ownwing.ui.LoadingState
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingSwitch
import app.ownwing.ui.OwnWingTile

import app.ownwing.ui.extended
import androidx.compose.material3.MaterialTheme
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.app.sentence
import app.ownwing.core.ModuleID
import app.ownwing.core.t
import app.ownwing.files.FilesGrant
import app.ownwing.files.FilesGrantee
import app.ownwing.files.FilesLink
import app.ownwing.files.FilesNode
import app.ownwing.files.FilesRules
import app.ownwing.files.FilesSharedItem
import app.ownwing.files.FilesSpace
import app.ownwing.ui.Avatar
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.ModuleLook
import app.ownwing.ui.symbols.Sym

private fun roleName(role: String) = if (role == "editor") t("android.files.role.editor", "Can edit") else t("android.files.role.viewer", "Can view")

/** Share a file or folder with people or the family (viewer or editor), and make links to it. */
@Composable
fun ShareSheet(ctl: FilesController, node: FilesNode, close: () -> Unit) {
    var again by remember { mutableIntStateOf(0) }
    val state = rememberLoad(ctl, "sharing:${node.id}:$again") { Triple(ctl.api.sharing(node.id), ctl.api.people(), Unit) }
    var newLink by remember { mutableStateOf(false) }
    var made by remember { mutableStateOf<FilesLink?>(null) }
    ModalBottomSheet(onDismissRequest = close, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true), containerColor = MaterialTheme.colorScheme.surfaceContainerLow) {
        ShareBody(
            node, state.value?.first, state.value?.second, state.error,
            onRole = { g, role -> g.id?.let { id -> ctl.launch { ctl.api.setRole(id, role); again++ } } },
            onStop = { g -> g.id?.let { id -> ctl.launch { ctl.api.ungrant(id); again++; ctl.changed++ } } },
            onGrant = { c, role -> ctl.launch { ctl.api.grant(node.id, c, role); again++; ctl.changed++ } },
            onRemoveLink = { l -> ctl.launch { ctl.api.removeLink(l.id); again++ } },
            onNewLink = { newLink = true },
        )
    }
    if (newLink) NewLinkDialog(ctl, node, { newLink = false }) { made = it; again++ }
    made?.let { LinkMadeDialog(it) { made = null } }
}

/** The Share sheet's content: the people it is shared with (a role menu each), input chips to add people and the family, and the links. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ShareBody(
    node: FilesNode, sharing: app.ownwing.files.FilesSharing?, people: app.ownwing.files.FilesPeople?, error: String?,
    onRole: (FilesGrant, String) -> Unit, onStop: (FilesGrant) -> Unit, onGrant: (app.ownwing.files.FilesGrantee, String) -> Unit,
    onRemoveLink: (FilesLink) -> Unit, onNewLink: () -> Unit,
) {
    val p = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).navigationBarsPadding()) {
        Text(t("android.files.share.title", "Share “{name}”", mapOf("name" to node.name)), color = p.onSurface, style = MaterialTheme.typography.headlineSmall, modifier = Modifier.padding(horizontal = 4.dp, vertical = 8.dp))
        error?.let { ErrorBanner(it) }
        if (sharing == null) { if (error == null) LoadingState(); return@Column }
        OwnWingGroup(t("android.files.share.people", "People")) {
            if (sharing.grants.isEmpty()) OwnWingRow(t("android.files.share.nobody", "Not shared with anyone."))
            for (g in sharing.grants) GrantRow(g, sharing.canShare, { onRole(g, it) }) { onStop(g) }
        }
        if (sharing.canShare && people != null) {
            val choices = FilesRules.shareChoices(people, sharing.grants)
            if (choices.isNotEmpty()) Section(t("android.files.share.add", "Add people")) {
                var role by remember { mutableStateOf("viewer") }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterChip(role == "viewer", { role = "viewer" }, { Text(roleName("viewer")) }, leadingIcon = if (role == "viewer") ({ Icon(Sym.Check, null, Modifier.size(FilterChipDefaults.IconSize)) }) else null)
                    FilterChip(role == "editor", { role = "editor" }, { Text(roleName("editor")) }, leadingIcon = if (role == "editor") ({ Icon(Sym.Check, null, Modifier.size(FilterChipDefaults.IconSize)) }) else null)
                }
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    for (c in choices) InputChip(
                        selected = false, onClick = { onGrant(c, role) },
                        label = { Text(if (c.kind == "family") t("android.files.share.family", "Family") else c.name ?: c.sub) },
                        avatar = { if (c.kind == "family") Icon(Sym.Groups, null, Modifier.size(InputChipDefaults.AvatarSize)) else Avatar(c.name ?: "?", c.sub, InputChipDefaults.AvatarSize) },
                    )
                }
            }
        }
        if (sharing.canLink) OwnWingGroup(t("android.files.share.links", "Links"), t("android.files.share.links_note", "Links work on your home network and tailnet only. The address is shown once.")) {
            for (l in sharing.links.filter { it.node?.id == node.id }) LinkRow(l) { onRemoveLink(l) }
            OwnWingRow(t("android.files.share.new_link", "Make a link"), titleColor = p.primary, icon = { IconTile(Sym.Link) }, onClick = onNewLink)
        }
        Box(Modifier.size(16.dp))
    }
}

@Composable
private fun GrantRow(g: FilesGrant, canShare: Boolean, onRole: (String) -> Unit, onStop: () -> Unit) {
    var menu by remember { mutableStateOf(false) }
    OwnWingRow(
        if (g.grantee.kind == "family") t("android.files.share.family", "Family") else g.grantee.name ?: g.grantee.sub,
        icon = { if (g.grantee.kind == "family") IconTile(Sym.Groups) else Avatar(g.grantee.name ?: "?", g.grantee.sub, 40.dp) },
        trailing = {
            Box {
                TextButton(onClick = { menu = true }, enabled = canShare) { Text(roleName(g.role)) }
                DropdownMenu(menu, { menu = false }) {
                    MenuItem(roleName("viewer"), Sym.Share) { menu = false; onRole("viewer") }
                    MenuItem(roleName("editor"), Sym.Share) { menu = false; onRole("editor") }
                    MenuItem(t("android.files.share.stop", "Stop sharing"), Sym.Delete, true) { menu = false; onStop() }
                }
            }
        },
    )
}

@Composable
private fun LinkRow(l: FilesLink, onRemove: () -> Unit) {
    val p = MaterialTheme.colorScheme
    OwnWingRow(
        if (l.isRequest) t("android.files.link.request", "File request") else t("android.files.link.view", "Link to view"),
        supporting = FilesRules.linkSummary(l), icon = { IconTile(Sym.Link) },
        trailing = { IconButton(onClick = onRemove) { Icon(Sym.Delete, t("android.files.link.remove", "Remove link"), tint = p.error) } },
    )
}

@Composable
private fun NewLinkDialog(ctl: FilesController, node: FilesNode, close: () -> Unit, made: (FilesLink) -> Unit) {
    var request by remember { mutableStateOf(false) }
    var expires by remember { mutableStateOf(true) }
    var expiry by remember { mutableStateOf(System.currentTimeMillis() + 7 * 86_400_000L) }
    var picking by remember { mutableStateOf(false) }
    var password by remember { mutableStateOf("") }
    var downloads by remember { mutableStateOf(true) }
    androidx.compose.material3.AlertDialog(
        onDismissRequest = close,
        title = { Text(t("android.files.share.new_link", "Make a link")) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                if (node.folder) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterChip(!request, { request = false }, { Text(t("android.files.link.view", "Link to view")) })
                    FilterChip(request, { request = true }, { Text(t("android.files.link.request", "File request")) })
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(t("android.files.link.expiry", "Expires"), Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
                    if (expires) AssistChip({ picking = true }, { Text(dateOf(expiry)) })
                    OwnWingSwitch(expires, { expires = it }, Modifier.padding(start = 8.dp))
                }
                OutlinedTextField(password, { password = it }, singleLine = true, label = { Text(t("android.files.link.password", "Password")) })
                if (!request) Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(t("android.files.link.allow_downloads", "Allow downloads"), Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
                    OwnWingSwitch(downloads, { downloads = it })
                }
            }
        },
        confirmButton = {
            TextButton(onClick = {
                close()
                ctl.launch { made(ctl.api.makeLink(node.id, request = request, expiresAt = if (expires) expiry else null, password = password.ifEmpty { null }, downloads = downloads)) }
            }) { Text(t("android.files.sheet.create", "Create")) }
        },
        dismissButton = { TextButton(onClick = close) { Text(t("android.files.cancel", "Cancel")) } },
    )
    if (picking) {
        val state = rememberDatePickerState(initialSelectedDateMillis = expiry, selectableDates = object : SelectableDates {
            override fun isSelectableDate(utcTimeMillis: Long) = utcTimeMillis >= System.currentTimeMillis() - 86_400_000L
        })
        DatePickerDialog(
            onDismissRequest = { picking = false },
            confirmButton = { TextButton({ state.selectedDateMillis?.let { expiry = it }; picking = false }) { Text(t("android.files.done", "Done")) } },
            dismissButton = { TextButton({ picking = false }) { Text(t("android.files.cancel", "Cancel")) } },
        ) { DatePicker(state) }
    }
}

@Composable
private fun LinkMadeDialog(l: FilesLink, close: () -> Unit) {
    val context = LocalContext.current
    val url = l.url ?: ""
    androidx.compose.material3.AlertDialog(
        onDismissRequest = close,
        title = { Text(t("android.files.link.made", "Your link")) },
        text = { Column(verticalArrangement = Arrangement.spacedBy(8.dp)) { Text(url, fontSize = 14.sp); Text(t("android.files.link.once", "This address is shown only once. Copy it now."), fontSize = 12.sp) } },
        confirmButton = {
            Row {
                TextButton(onClick = { (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("link", url)) }) { Text(t("android.files.link.copy", "Copy")) }
                TextButton(onClick = { context.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, url), null)) }) { Text(t("android.files.link.send", "Send…")) }
            }
        },
        dismissButton = { TextButton(onClick = close) { Text(t("android.files.done", "Done")) } },
    )
}

/** Every link you made, with its settings; remove one. */
@Composable
fun LinksScreen(ctl: FilesController, nav: FilesNav) {
    var again by remember { mutableIntStateOf(0) }
    val state = rememberLoad(ctl, "links:$again") { ctl.api.links() }
    Column(Modifier.fillMaxSize()) {
        TopBar(t("android.files.links", "Links"), nav.pop)
        state.error?.let { ErrorBanner(it, Modifier.padding(horizontal = 16.dp)) }
        val links = state.value
        if (links == null && state.error == null) LoadingState(Modifier.fillMaxSize())
        if (links != null && links.isEmpty()) EmptyState(Sym.Link, t("android.files.links.none", "No links yet. Make one from an item's Share sheet."), modifier = Modifier.weight(1f))
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
            links?.groupBy { it.node?.id }?.values?.forEach { group ->
                OwnWingGroup(group.first().node?.name ?: "") { group.forEach { l -> LinkRow(l) { ctl.launch { ctl.api.removeLink(l.id); again++ } } } }
            }
        }
    }
}

/** Shared with me: the family space and what people shared with you; star one to pin it. */
@Composable
fun SharedScreen(ctl: FilesController, nav: FilesNav) {
    val state = rememberLoad(ctl, "shared") { ctl.api.shared() }
    val scroll = app.ownwing.ui.rememberRootScrollBehavior()
    Column(Modifier.fillMaxSize().nestedScroll(scroll.nestedScrollConnection)) {
        app.ownwing.ui.RootTopBar(t("android.files.tab.shared", "Shared"), scrollBehavior = scroll, actions = {
            TextButton(onClick = { nav.push(FilesRoute.Links) }) { Text(t("android.files.links", "Links")) }
            app.ownwing.app.NotificationsBell(app.ownwing.core.ModuleID.FILES.id)
            app.ownwing.ui.ModuleAccountMenu(settings = { nav.push(FilesRoute.Settings) })
        })
        state.error?.let { ErrorBanner(it, Modifier.padding(horizontal = 16.dp)) }
        val shared = state.value
        if (shared == null) { if (state.error == null) LoadingState(Modifier.fillMaxSize()); return@Column }
        if (!shared.family && shared.items.isEmpty()) { EmptyState(Sym.Group, t("android.files.shared.none", "Nothing has been shared with you yet."), modifier = Modifier.weight(1f)); return@Column }
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 8.dp)) {
            if (shared.family) OwnWingGroup {
                OwnWingRow(
                    t("android.files.family", "Family"), supporting = t("android.files.family.note", "Everyone in the family sees this space and adds to it."),
                    icon = { IconTile(Sym.Groups, container = MaterialTheme.colorScheme.tertiaryContainer, content = MaterialTheme.colorScheme.onTertiaryContainer) },
                    onClick = { nav.push(FilesRoute.Folder(null, t("android.files.family", "Family"), FilesSpace(FilesSpace.FAMILY_KEY), "editor")) },
                )
            }
            if (shared.items.isNotEmpty()) OwnWingGroup {
                for (i in shared.items.sortedByDescending { it.shortcut }) SharedRow(ctl, i, nav)
            }
        }
    }
}

@Composable
private fun SharedRow(ctl: FilesController, i: FilesSharedItem, nav: FilesNav) {
    val p = MaterialTheme.colorScheme
    val space = FilesSpace(i.id)
    OwnWingRow(
        i.node.name,
        supporting = t("android.files.shared.by", "{owner} · {role}", mapOf("owner" to i.owner.name, "role" to roleName(i.role))),
        icon = { NodeGlyph(ctl, i.node, space) },
        onClick = { if (i.node.folder) nav.push(FilesRoute.Folder(null, i.node.name, space, i.role)) else nav.view(listOf(i.node), 0, space, i.role) },
        trailing = { IconButton(onClick = { ctl.launch { ctl.api.shortcut(i.id, !i.shortcut); ctl.changed++ } }) { Icon(if (i.shortcut) Sym.StarFill else Sym.Star, t("android.files.shared.pin", "Pin"), tint = if (i.shortcut) p.tertiary else p.outline) } },
    )
}

/** The Vault: a folder that opens only after a fresh fingerprint or face check, for 10 minutes. A lock, not encryption. */
@Composable
fun VaultScreen(ctl: FilesController, nav: FilesNav) {
    val p = MaterialTheme.colorScheme
    var again by remember { mutableIntStateOf(0) }
    val state = rememberLoad(ctl, "vault:$again") { ctl.api.vault() }
    var busy by remember { mutableStateOf(false) }
    val vault = state.value
    val node = vault?.node
    if (vault != null && node != null && vault.open) {
        Column(Modifier.fillMaxSize()) {
            Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp).clip(MaterialTheme.shapes.largeIncreased).background(p.tertiaryContainer).padding(start = 16.dp, end = 4.dp, top = 4.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(Sym.LockOpen, null, tint = p.onTertiaryContainer)
                Text(t("android.files.vault.open", "Open for {minutes} minutes", mapOf("minutes" to vault.openMinutes)), color = p.onTertiaryContainer, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f).padding(start = 12.dp))
                TextButton(onClick = { ctl.launch { ctl.api.lockVault(); again++; nav.pop() } }) { Text(t("android.files.vault.lock", "Lock now")) }
            }
            Box(Modifier.weight(1f)) { FolderScreen(ctl, FilesRoute.Folder(node.id, node.name), nav, root = false) }
        }
        return
    }
    Column(Modifier.fillMaxSize()) {
        TopBar(t("android.files.vault", "Vault"), nav.pop)
        VaultLocked(
            exists = if (vault == null) null else node != null, busy = busy, errors = listOfNotNull(state.error, ctl.vaultError), modifier = Modifier.weight(1f),
            onMake = { busy = true; ctl.launch { try { ctl.api.makeVault(); again++ } finally { busy = false } } },
            onUnlock = {
                busy = true
                ctl.launch { try { ctl.vaultError = null; ctl.api.unlockVault(ctl.app.stepUpToken("files", t("android.files.vault.reason", "Open your Vault"))); again++ } catch (e: app.ownwing.security.BiometricCancelled) { } catch (e: Exception) { ctl.vaultError = e.sentence } finally { busy = false } }
            },
        )
    }
}

/** The locked Vault: a [MaterialShapes] lock, what it is, and the fingerprint button ([exists] null while it loads, false before it is made). */
@Composable
fun VaultLocked(exists: Boolean?, busy: Boolean, errors: List<String>, onMake: () -> Unit, onUnlock: () -> Unit, modifier: Modifier = Modifier) {
    val p = MaterialTheme.colorScheme
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 16.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically)) {
        errors.forEach { ErrorBanner(it) }
        Box(Modifier.size(160.dp).clip(MaterialShapes.Cookie12Sided.toShape()).background(p.primaryContainer), contentAlignment = Alignment.Center) {
            Icon(Sym.Lock, null, tint = p.onPrimaryContainer, modifier = Modifier.size(72.dp))
        }
        Text(t("android.files.vault", "Vault"), style = MaterialTheme.typography.headlineMedium, color = p.onSurface)
        Text(t("android.files.vault.note", "The Vault opens only after you confirm it's you. It's a lock, not encryption: its files are plain files on your server. It never appears in Recent, Starred or search, and is never shared."), color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
        if (exists == false) Button(onClick = onMake, enabled = !busy, modifier = Modifier.fillMaxWidth()) { Text(t("android.files.vault.make", "Make a Vault")) }
        if (exists == true) Button(onClick = onUnlock, enabled = !busy, modifier = Modifier.fillMaxWidth()) { ButtonGlyph(Sym.Fingerprint); Text(t("android.files.vault.unlock", "Unlock with fingerprint or face unlock")) }
    }
}
