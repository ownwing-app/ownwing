package app.ownwing.contacts.ui

import app.ownwing.ui.extended
import app.ownwing.ui.LoadingState
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.width
import app.ownwing.ui.AddTextButton
import app.ownwing.ui.Avatar
import app.ownwing.ui.FlatField
import app.ownwing.ui.FormSection
import app.ownwing.ui.OwnWingSwitch
import app.ownwing.ui.PlainIcon
import android.content.Intent
import android.graphics.BitmapFactory
import androidx.activity.result.PickVisualMediaRequest
import androidx.compose.foundation.Image
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import app.ownwing.app.Nav
import app.ownwing.app.Screen
import app.ownwing.contacts.ConPhoto
import app.ownwing.contacts.ConPhotosPersonRow
import app.ownwing.core.ModuleID
import app.ownwing.photos.Person as PhotosPerson
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.app.AppModel
import app.ownwing.app.sentence
import app.ownwing.contacts.ConAddress
import app.ownwing.contacts.ConBook
import app.ownwing.contacts.ConContact
import app.ownwing.contacts.ConDate
import app.ownwing.contacts.ConDated
import app.ownwing.contacts.ConDraft
import app.ownwing.contacts.ConGrant
import app.ownwing.contacts.ConGrantee
import app.ownwing.contacts.ConLabeled
import app.ownwing.contacts.ConLabels
import app.ownwing.contacts.ConLayout
import app.ownwing.contacts.ConRelation
import app.ownwing.contacts.ContactsModel
import app.ownwing.core.t
import app.ownwing.ui.Divider as UiDivider
import app.ownwing.ui.ChoiceRow
import app.ownwing.ui.ConfirmDialog
import app.ownwing.ui.Dot
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.FormColumn
import app.ownwing.ui.PimBar
import androidx.compose.material3.AssistChip
import app.ownwing.ui.IconTile
import app.ownwing.ui.OwnWingTile
import app.ownwing.ui.SaveAction
import app.ownwing.ui.extended
import app.ownwing.ui.PimField
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.ShareEntry
import app.ownwing.ui.ShareTarget
import app.ownwing.ui.SharingEditor
import app.ownwing.ui.SwatchPicker
import app.ownwing.ui.SwitchRow
import app.ownwing.ui.parseHex
import app.ownwing.ui.rememberPickers
import kotlinx.coroutines.launch

@Composable
private fun rememberRun(onError: (String?) -> Unit): (suspend () -> Unit, () -> Unit) -> Unit {
    val scope = rememberCoroutineScope()
    return { block, done -> scope.launch { try { block(); onError(null); done() } catch (e: Exception) { onError(e.sentence) } } }
}

private fun label(l: String, choices: List<String>): String =
    if (l in choices) l.replaceFirstChar { it.uppercase() }.replace("-", " ") else l

// --- a card ---

/** A contact: a large avatar, the name, tonal action buttons (Call, Text, Email, Map), then segmented groups. */
@Composable
internal fun DetailScreen(model: ContactsModel, id: String, go: ConGo, openPhotos: (app.ownwing.contacts.ConPhotosPerson) -> Unit) {
    val p = MaterialTheme.colorScheme
    val context = LocalContext.current
    val c = model.contacts.firstOrNull { it.id == id }
    var error by remember { mutableStateOf<String?>(null) }
    var askDelete by remember { mutableStateOf(false) }
    val run = rememberRun { error = it }
    val export = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/x-vcard")) { uri ->
        if (uri != null && c != null) run({ val bytes = model.api.export(c.id); context.contentResolver.openOutputStream(uri)?.use { it.write(bytes) } }) {}
    }
    if (c == null) {
        Column(Modifier.fillMaxSize()) { PimBar("", go.pop) }
        return
    }
    fun open(uri: String, action: String = Intent.ACTION_VIEW) { runCatching { context.startActivity(Intent(action, Uri.parse(uri)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } }
    /** The first icon of a group of rows: the others leave its place empty, as Google Contacts does. */
    fun lead(i: Int, icon: androidx.compose.ui.graphics.vector.ImageVector): (@Composable () -> Unit) = if (i == 0) ({ PlainIcon(icon) }) else ({ Box(Modifier.size(40.dp)) })
    Column(Modifier.fillMaxSize()) {
        PimBar("", go.pop) {
            if (c.writable) IconButton({ run({ model.setFavorite(c, !c.favorite) }) {} }) {
                Icon(if (c.favorite) Sym.StarFill else Sym.Star, t("android.contacts.favorite", "Favorite"), tint = if (c.favorite) MaterialTheme.extended.warning else p.onSurfaceVariant)
            }
            if (c.writable) IconButton({ go.push(ConPlace.Editor(ConDraft.of(c), c)) }) { Icon(Sym.Edit, t("android.contacts.edit", "Edit")) }
        }
        FormColumn {
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            Column(Modifier.fillMaxWidth().padding(bottom = 20.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                ContactAvatar(model, c, 120.dp)
                Text(c.shownName, color = p.onSurface, style = MaterialTheme.typography.headlineMedium, textAlign = TextAlign.Center, modifier = Modifier.padding(top = 12.dp))
                if (c.subtitle.isNotEmpty()) Text(c.subtitle, color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyLarge, textAlign = TextAlign.Center)
                Row(horizontalArrangement = Arrangement.SpaceEvenly, modifier = Modifier.padding(top = 16.dp).fillMaxWidth()) {
                    c.phones.firstOrNull()?.let { ph ->
                        ActionButton(Sym.Call, t("android.contacts.call", "Call"), Modifier.weight(1f)) { open("tel:${ph.value}", Intent.ACTION_DIAL) }
                        ActionButton(Sym.ChatBubble, t("android.contacts.message", "Message"), Modifier.weight(1f)) { open("smsto:${ph.value}", Intent.ACTION_SENDTO) }
                    }
                    c.emails.firstOrNull()?.let { em -> ActionButton(Sym.Mail, t("android.contacts.email", "Email"), Modifier.weight(1f)) { open("mailto:${em.value}", Intent.ACTION_SENDTO) } }
                    c.addresses.firstOrNull()?.let { a -> ActionButton(Sym.Map, t("android.contacts.map", "Map"), Modifier.weight(1f)) { open("geo:0,0?q=" + Uri.encode(a.lines.joinToString(", "))) } }
                }
            }
            if (c.phones.isNotEmpty()) OwnWingGroup { c.phones.forEachIndexed { i, ph -> OwnWingRow(ph.value, supporting = label(ph.label, ConLabels.phone), icon = lead(i, Sym.Call), onClick = { open("tel:${ph.value}", Intent.ACTION_DIAL) }) } }
            if (c.emails.isNotEmpty()) OwnWingGroup { c.emails.forEachIndexed { i, em -> OwnWingRow(em.value, supporting = label(em.label, ConLabels.email), icon = lead(i, Sym.Mail), onClick = { open("mailto:${em.value}", Intent.ACTION_SENDTO) }) } }
            if (c.addresses.isNotEmpty()) OwnWingGroup {
                c.addresses.forEachIndexed { i, a ->
                    OwnWingRow(a.lines.joinToString("\n"), supporting = label(a.label, ConLabels.address), icon = lead(i, Sym.LocationOn), onClick = { open("geo:0,0?q=" + Uri.encode(a.lines.joinToString(", "))) })
                }
            }
            val web = c.urls.map { label(it.label, ConLabels.url) to it.value } + c.social.map { label(it.label, ConLabels.social) to it.value }
            if (web.isNotEmpty()) OwnWingGroup { web.forEachIndexed { i, (k, v) -> OwnWingRow(v, supporting = k, icon = lead(i, Sym.Link)) } }
            val days = listOfNotNull(c.birthdayDate?.let { t("android.contacts.birthday", "Birthday") to dateText(it) }) + c.dates.mapNotNull { d -> d.date?.let { label(d.label, ConLabels.date) to dateText(it) } }
            if (days.isNotEmpty()) OwnWingGroup { days.forEachIndexed { i, (k, v) -> OwnWingRow(v, supporting = k, icon = lead(i, Sym.Cake)) } }
            if (c.relations.isNotEmpty()) OwnWingGroup { c.relations.forEachIndexed { i, r -> OwnWingRow(r.name, supporting = label(r.label, ConLabels.relation), icon = lead(i, Sym.Person)) } }
            if (c.groups.isNotEmpty()) OwnWingGroup(header = t("android.contacts.groups", "Groups")) {
                OwnWingTile {
                    androidx.compose.foundation.layout.FlowRow(Modifier.padding(16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        c.groups.forEach { g -> AssistChip({ model.filter = app.ownwing.contacts.ConFilter.Group(g); go.home() }, { Text(g) }) }
                    }
                }
            }
            if (c.notes.isNotEmpty()) OwnWingGroup { OwnWingRow(c.notes, supporting = t("android.contacts.notes", "Notes"), icon = { PlainIcon(Sym.Notes) }) }
            if (c.writable && model.photosAvailable || c.photosPerson != null) OwnWingGroup(header = t("android.contacts.photo", "Photo")) {
                if (c.writable && model.photosAvailable) OwnWingRow(
                    c.photosPerson?.let { t("android.contacts.photos_linked", "Linked to {name} in Photos", mapOf("name" to (it.name ?: t("android.contacts.photos_a_person", "a person")))) } ?: t("android.contacts.photos_link", "Link to a person in Photos"),
                    icon = { PlainIcon(Sym.PhotoLibrary) }, onClick = { go.push(ConPlace.PhotosLink(c)) },
                )
                c.photosPerson?.let { who -> OwnWingRow(t("android.contacts.photos_open", "Open Their Photos"), icon = { PlainIcon(Sym.Image) }, onClick = { openPhotos(who) }) }
            }
            OwnWingGroup {
                OwnWingRow(t("android.contacts.share_card", "Export Contact"), onClick = { export.launch((c.shownName.ifEmpty { "contact" }) + ".vcf") })
                if (c.writable) OwnWingRow(t("android.contacts.delete", "Delete Contact"), titleColor = p.error, onClick = { askDelete = true })
            }
            Box(Modifier.height(30.dp))
        }
    }
    if (askDelete) ConfirmDialog(t("android.contacts.delete_title", "Delete this contact?"), null, t("android.contacts.delete", "Delete Contact"), true, { run({ model.delete(c) }) { go.pop() } }, { askDelete = false })
}

private fun dateText(d: ConDate): String {
    val fmt = java.time.format.DateTimeFormatter.ofPattern(android.text.format.DateFormat.getBestDateTimePattern(java.util.Locale.getDefault(), if (d.year != null) "yMMMMd" else "MMMMd"), java.util.Locale.getDefault())
    return fmt.format(d.localDate())
}

/** A tonal action, as in Google Contacts: a 56 dp circle on `secondaryContainer` with a 24 dp glyph, its label under it. */
@Composable
private fun ActionButton(icon: androidx.compose.ui.graphics.vector.ImageVector, text: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val p = MaterialTheme.colorScheme
    Column(modifier.clip(MaterialTheme.shapes.large).clickable(onClick = onClick).padding(vertical = 4.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Box(Modifier.size(56.dp).clip(CircleShape).background(p.secondaryContainer), contentAlignment = Alignment.Center) { Icon(icon, null, tint = p.onSecondaryContainer, modifier = Modifier.size(24.dp)) }
        Text(text, color = p.onSurface, style = MaterialTheme.typography.labelMedium, maxLines = 1)
    }
}

// --- the editor ---

/** The card editor, as in Google Contacts: a big picture with "Add picture", then flat outlined fields, each section led by its glyph. Save is the top bar's filled button. */
@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
internal fun EditorScreen(model: ContactsModel, initial: ConDraft, original: ConContact?, go: ConGo) {
    val p = MaterialTheme.colorScheme
    val context = LocalContext.current
    val pickers = rememberPickers()
    var d by remember { mutableStateOf(initial) }
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var newGroup by remember { mutableStateOf("") }
    val run = rememberRun { error = it; busy = false }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri != null && original != null) run({ model.setPhoto(original, withContext(Dispatchers.Default) { jpegSquare(context, uri) }) }) {}
    }
    val live = original?.let { o -> model.contacts.firstOrNull { it.id == o.id } ?: o }
    Column(Modifier.fillMaxSize()) {
        PimBar(if (original == null) t("android.contacts.new_contact", "New Contact") else t("android.contacts.edit_contact", "Edit Contact"), go.pop) {
            SaveAction(t("android.contacts.save", "Save"), {
                busy = true
                run({ if (original == null) model.create(d) else model.save(original, d) }) { go.pop() }
            }, enabled = d.valid && !busy)
        }
        FormColumn {
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            Column(Modifier.fillMaxWidth().padding(bottom = 16.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
                val shown = listOf(d.name.given, d.name.family).filter { it.isNotBlank() }.joinToString(" ").ifEmpty { d.company }
                if (live != null && live.hasPhoto) ContactAvatar(model, live, 96.dp)
                else if (shown.isNotEmpty()) Avatar(shown, original?.id ?: shown, 96.dp)
                else Box(Modifier.size(96.dp).clip(CircleShape).background(p.primaryContainer), contentAlignment = Alignment.Center) { Icon(Sym.Person, null, tint = p.onPrimaryContainer, modifier = Modifier.size(48.dp)) }
                if (original != null && original.writable) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilledTonalButton({ pick.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) }, contentPadding = ButtonDefaults.ButtonWithIconContentPadding) {
                        Icon(Sym.AddAPhoto, null, Modifier.size(ButtonDefaults.IconSize))
                        Spacer(Modifier.width(ButtonDefaults.IconSpacing))
                        Text(if (live?.hasPhoto == true) t("android.contacts.photo_change", "Change picture") else t("android.contacts.photo_add", "Add picture"))
                    }
                    if (live?.hasPhoto == true) TextButton({ run({ model.removePhoto(original) }) {} }) { Text(t("android.contacts.photo_remove_short", "Remove"), color = p.error) }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterChip(d.kind == "person", { d = d.copy(kind = "person") }, { Text(t("android.contacts.person", "Person")) }, leadingIcon = { Icon(Sym.Person, null, Modifier.size(FilterChipDefaults.IconSize)) })
                    FilterChip(d.kind == "company", { d = d.copy(kind = "company") }, { Text(t("android.contacts.company", "Company")) }, leadingIcon = { Icon(Sym.Work, null, Modifier.size(FilterChipDefaults.IconSize)) })
                }
            }
            if (d.kind == "person") FormSection(Sym.Person) {
                FlatField(d.name.prefix, { d = d.copy(name = d.name.copy(prefix = it)) }, t("android.contacts.prefix", "Prefix"))
                FlatField(d.name.given, { d = d.copy(name = d.name.copy(given = it)) }, t("android.contacts.given", "First name"))
                FlatField(d.name.middle, { d = d.copy(name = d.name.copy(middle = it)) }, t("android.contacts.middle", "Middle name"))
                FlatField(d.name.family, { d = d.copy(name = d.name.copy(family = it)) }, t("android.contacts.family", "Last name"))
                FlatField(d.name.suffix, { d = d.copy(name = d.name.copy(suffix = it)) }, t("android.contacts.suffix", "Suffix"))
                FlatField(d.name.nickname, { d = d.copy(name = d.name.copy(nickname = it)) }, t("android.contacts.nickname", "Nickname"))
            }
            FormSection(Sym.Work) {
                FlatField(d.company, { d = d.copy(company = it) }, t("android.contacts.company_name", "Company"))
                FlatField(d.department, { d = d.copy(department = it) }, t("android.contacts.department", "Department"))
                if (d.kind == "person") FlatField(d.title, { d = d.copy(title = it) }, t("android.contacts.job_title", "Job title"))
            }
            LabeledEditor(Sym.Call, t("android.contacts.phone", "Phone"), t("android.contacts.add_phone", "Add phone"), d.phones, ConLabels.phone, KeyboardType.Phone) { d = d.copy(phones = it) }
            LabeledEditor(Sym.Mail, t("android.contacts.email", "Email"), t("android.contacts.add_email", "Add email"), d.emails, ConLabels.email, KeyboardType.Email) { d = d.copy(emails = it) }
            AddressEditor(d.addresses) { d = d.copy(addresses = it) }
            LabeledEditor(Sym.Link, t("android.contacts.url", "Website"), t("android.contacts.add_website", "Add website"), d.urls, ConLabels.url, KeyboardType.Uri) { d = d.copy(urls = it) }
            LabeledEditor(null, t("android.contacts.social", "Social profile"), t("android.contacts.add_social", "Add social profile"), d.social, ConLabels.social, KeyboardType.Text) { d = d.copy(social = it) }
            FormSection(Sym.Cake) {
                val b = d.birthday
                if (b == null) AddTextButton(t("android.contacts.add_birthday", "Add Birthday"), { pickers.date(java.time.LocalDate.now().minusYears(30)) { d = d.copy(birthday = ConDate(it.monthValue, it.dayOfMonth, it.year)) } }, Modifier.align(Alignment.Start))
                else Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    AssistChip({ pickers.date(b.localDate()) { d = d.copy(birthday = ConDate(it.monthValue, it.dayOfMonth, if (b.year != null) it.year else null)) } }, { Text(dateText(b)) }, leadingIcon = { Icon(Sym.Cake, null, Modifier.size(AssistChipDefaults.IconSize)) })
                    FilterChip(b.year != null, { d = d.copy(birthday = ConDate(b.month, b.day, if (b.year == null) 2000.coerceAtMost(java.time.LocalDate.now().year) else null)) }, { Text(t("android.contacts.with_year", "Include year")) }, leadingIcon = if (b.year != null) ({ Icon(Sym.Check, null, Modifier.size(FilterChipDefaults.IconSize)) }) else null)
                    Box(Modifier.weight(1f))
                    IconButton({ d = d.copy(birthday = null) }) { Icon(Sym.Close, t("android.contacts.remove", "Remove"), tint = p.onSurfaceVariant) }
                }
            }
            FormSection(null) {
                d.dates.forEachIndexed { i, dt ->
                    val date = dt.date
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        AssistChip({ pickers.date(date?.localDate() ?: java.time.LocalDate.now()) { n -> d = d.copy(dates = d.dates.toMutableList().also { it[i] = dt.copy(value = ConDate(n.monthValue, n.dayOfMonth, n.year).wire) }) } }, { Text((date?.let { dateText(it) } ?: dt.value) + " · " + label(dt.label, ConLabels.date)) })
                        Box(Modifier.weight(1f))
                        IconButton({ d = d.copy(dates = d.dates - dt) }) { Icon(Sym.Close, t("android.contacts.remove", "Remove"), tint = p.onSurfaceVariant) }
                    }
                }
                AddTextButton(t("android.contacts.add_date", "Add Date"), { pickers.date(java.time.LocalDate.now()) { n -> d = d.copy(dates = d.dates + ConDated("anniversary", ConDate(n.monthValue, n.dayOfMonth, n.year).wire)) } }, Modifier.align(Alignment.Start))
            }
            FormSection(Sym.Group) {
                d.relations.forEachIndexed { i, r ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            FlatField(r.name, { v -> d = d.copy(relations = d.relations.toMutableList().also { it[i] = r.copy(name = v) }) }, t("android.contacts.name", "Name"))
                            LabelChip(label(r.label, ConLabels.relation), ConLabels.relation, { v -> d = d.copy(relations = d.relations.toMutableList().also { it[i] = r.copy(label = v) }) })
                        }
                        IconButton({ d = d.copy(relations = d.relations - r) }) { Icon(Sym.Close, t("android.contacts.remove", "Remove"), tint = p.onSurfaceVariant) }
                    }
                }
                AddTextButton(t("android.contacts.add_relation", "Add Related Name"), { d = d.copy(relations = d.relations + ConRelation("friend", "")) }, Modifier.align(Alignment.Start))
            }
            FormSection(Sym.Label) {
                androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    (model.groups.map { it.name } + d.groups).distinct().forEach { g -> FilterChip(g in d.groups, { d = d.copy(groups = if (g in d.groups) d.groups - g else d.groups + g) }, { Text(g) }, leadingIcon = if (g in d.groups) ({ Icon(Sym.Check, null, Modifier.size(FilterChipDefaults.IconSize)) }) else null) }
                }
                FlatField(newGroup, { newGroup = it }, t("android.contacts.new_group", "New group"), trailing = {
                    TextButton({ val g = newGroup.trim(); if (g.isNotEmpty() && g !in d.groups) d = d.copy(groups = d.groups + g); newGroup = "" }, enabled = newGroup.isNotBlank()) { Text(t("android.contacts.add", "Add")) }
                })
            }
            FormSection(Sym.Notes) { FlatField(d.notes, { d = d.copy(notes = it) }, t("android.contacts.notes", "Notes"), singleLine = false, minLines = 3) }
            OwnWingGroup {
                OwnWingRow(t("android.contacts.favorite", "Favorite"), icon = { PlainIcon(if (d.favorite) Sym.StarFill else Sym.Star, if (d.favorite) MaterialTheme.extended.warning else p.onSurfaceVariant) }, onClick = { d = d.copy(favorite = !d.favorite) }, trailing = { OwnWingSwitch(d.favorite, { d = d.copy(favorite = it) }) })
                if (original == null) ChoiceRow(t("android.contacts.book", "Address book"), d.book, model.books.filter { it.writable }.map { it.id to it.name }, { d = d.copy(book = it) }, icon = { PlainIcon(Sym.Book) })
                else OwnWingRow(t("android.contacts.book", "Address book"), value = model.book(d.book)?.name ?: "", icon = { PlainIcon(Sym.Book) })
            }
            Box(Modifier.height(40.dp))
        }
    }
}

/** A drop-down of labels (Mobile, Work, …) as a small chip under its field. */
@Composable
private fun LabelChip(current: String, choices: List<String>, onPick: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        AssistChip({ open = true }, { Text(current) }, trailingIcon = { Icon(Sym.ArrowDropDown, null, Modifier.size(AssistChipDefaults.IconSize)) })
        DropdownMenu(open, { open = false }) {
            choices.forEach { l -> DropdownMenuItem({ Text(label(l, choices)) }, { onPick(l); open = false }) }
        }
    }
}

/** Phones, emails, websites: a field per entry with its label chip and a remove button, then an "Add …" text button. */
@Composable
private fun LabeledEditor(icon: androidx.compose.ui.graphics.vector.ImageVector?, title: String, add: String, items: List<ConLabeled>, labels: List<String>, keyboard: KeyboardType, onChange: (List<ConLabeled>) -> Unit) {
    val p = MaterialTheme.colorScheme
    FormSection(icon) {
        items.forEachIndexed { i, it ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    FlatField(it.value, { v -> onChange(items.toMutableList().also { m -> m[i] = it.copy(value = v) }) }, title, keyboard = keyboard)
                    LabelChip(label(it.label, labels), labels) { v -> onChange(items.toMutableList().also { m -> m[i] = it.copy(label = v) }) }
                }
                IconButton({ onChange(items - it) }) { Icon(Sym.Close, t("android.contacts.remove", "Remove"), tint = p.onSurfaceVariant) }
            }
        }
        AddTextButton(add, { onChange(items + ConLabeled(labels.first(), "")) }, Modifier.align(Alignment.Start))
    }
}

@Composable
private fun AddressEditor(items: List<ConAddress>, onChange: (List<ConAddress>) -> Unit) {
    val p = MaterialTheme.colorScheme
    FormSection(Sym.LocationOn) {
        items.forEachIndexed { i, a ->
            fun set(n: ConAddress) = onChange(items.toMutableList().also { it[i] = n })
            Row(verticalAlignment = Alignment.CenterVertically) {
                LabelChip(label(a.label, ConLabels.address), ConLabels.address) { set(a.copy(label = it)) }
                Box(Modifier.weight(1f))
                IconButton({ onChange(items - a) }) { Icon(Sym.Close, t("android.contacts.remove", "Remove"), tint = p.onSurfaceVariant) }
            }
            FlatField(a.street, { set(a.copy(street = it)) }, t("android.contacts.street", "Street"))
            FlatField(a.city, { set(a.copy(city = it)) }, t("android.contacts.city", "City"))
            FlatField(a.region, { set(a.copy(region = it)) }, t("android.contacts.region", "State or region"))
            FlatField(a.postalCode, { set(a.copy(postalCode = it)) }, t("android.contacts.postal_code", "Postal code"))
            FlatField(a.country, { set(a.copy(country = it)) }, t("android.contacts.country", "Country"))
        }
        AddTextButton(t("android.contacts.add_address", "Add Address"), { onChange(items + ConAddress(label = "home")) }, Modifier.align(Alignment.Start))
    }
}

// --- groups, duplicates ---

@Composable
internal fun GroupsScreen(model: ContactsModel, go: ConGo) {
    var error by remember { mutableStateOf<String?>(null) }
    var renaming by remember { mutableStateOf<String?>(null) }
    var deleting by remember { mutableStateOf<String?>(null) }
    var text by remember { mutableStateOf("") }
    val run = rememberRun { error = it }
    Column(Modifier.fillMaxSize()) {
        PimBar(t("android.contacts.groups", "Groups"), go.pop)
        FormColumn {
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            if (model.groups.isEmpty()) Text(t("android.contacts.no_groups", "No groups yet. Add one from a contact's card."), color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(16.dp))
            OwnWingGroup {
                model.groups.forEachIndexed { i, g ->
                    OwnWingRow(g.name, value = g.count.toString(), onClick = { model.filter = app.ownwing.contacts.ConFilter.Group(g.name); go.home() },
                        icon = { PlainIcon(Sym.Label) }, trailing = {
                            TextButton({ text = g.name; renaming = g.name }) { Text(t("android.contacts.rename", "Rename"), color = conAccentText) }
                            TextButton({ deleting = g.name }) { Text(t("android.contacts.delete_short", "Delete"), color = MaterialTheme.colorScheme.error) }
                        })
                }
            }
        }
    }
    renaming?.let { from ->
        androidx.compose.material3.AlertDialog(
            { renaming = null }, containerColor = MaterialTheme.colorScheme.surfaceContainer, title = { Text(t("android.contacts.rename_group", "Rename Group")) },
            text = { PimField(text, { text = it }, t("android.contacts.name", "Name")) },
            confirmButton = { TextButton({ val to = text.trim(); renaming = null; if (to.isNotEmpty() && to != from) run({ model.renameGroup(from, to) }) {} }) { Text(t("android.contacts.save", "Save")) } },
            dismissButton = { TextButton({ renaming = null }) { Text(t("android.pim.cancel", "Cancel")) } },
        )
    }
    deleting?.let { name -> ConfirmDialog(t("android.contacts.delete_group", "Delete group \"{name}\"?", mapOf("name" to name)), t("android.contacts.delete_group_message", "The contacts stay; only the group goes."), t("android.contacts.delete_short", "Delete"), true, { run({ model.deleteGroup(name) }) {} }, { deleting = null }) }
}

@Composable
internal fun DuplicatesScreen(model: ContactsModel, go: ConGo) {
    val p = MaterialTheme.colorScheme
    var groups by remember { mutableStateOf<List<app.ownwing.contacts.ConDupGroup>?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    val run = rememberRun { error = it }
    androidx.compose.runtime.LaunchedEffect(model.contacts) { try { groups = model.api.duplicates() } catch (e: Exception) { error = e.sentence } }
    Column(Modifier.fillMaxSize()) {
        PimBar(t("android.contacts.duplicates", "Duplicates"), go.pop)
        FormColumn {
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            val list = groups
            if (list == null && error == null) app.ownwing.ui.LoadingState()
            if (list != null && list.isEmpty()) Text(t("android.contacts.no_duplicates", "No duplicates found."), color = p.onSurfaceVariant, modifier = Modifier.padding(16.dp))
            list?.forEach { g ->
                OwnWingGroup(header = if (g.reason == "name") t("android.contacts.dup_name", "Same name") else t("android.contacts.dup_other", "Same {what}", mapOf("what" to g.reason))) {
                    g.contacts.forEachIndexed { i, c -> OwnWingRow(c.shownName, value = listOf(c.phones.firstOrNull()?.value, c.emails.firstOrNull()?.value).filterNotNull().firstOrNull()) }
                    OwnWingRow(t("android.contacts.merge", "Merge"), titleColor = conAccentText, onClick = { run({ model.merge(g.contacts.map { it.id }) }) {} })
                }
            }
        }
    }
}

// --- books ---

@Composable
internal fun BooksScreen(model: ContactsModel, go: ConGo) {
    Column(Modifier.fillMaxSize()) {
        PimBar(t("android.contacts.books", "Address Books"), go.pop) { TextButton({ go.push(ConPlace.BookEdit(null)) }) { Text(t("android.contacts.new_book", "New"), color = conAccentText, fontWeight = FontWeight.SemiBold) } }
        FormColumn {
            ConLayout.bookGroups(model.books).forEach { (kind, _, books) ->
                if (books.isEmpty()) return@forEach
                OwnWingGroup(header = when (kind) { "mine" -> t("android.contacts.books.mine", "My Address Books"); "family" -> t("android.contacts.books.family", "Family"); else -> t("android.contacts.books.shared", "Shared with me") }) {
                    books.forEachIndexed { i, b -> OwnWingRow(b.name, value = b.count.toString(), icon = { Box(Modifier.size(40.dp), contentAlignment = Alignment.Center) { Dot(parseHex(b.color), 20.dp) } }, onClick = { go.push(ConPlace.BookEdit(b)) }) }
                }
            }
        }
    }
}

@Composable
internal fun BookEditScreen(model: ContactsModel, book: ConBook?, go: ConGo) {
    val p = MaterialTheme.colorScheme
    var name by remember { mutableStateOf(book?.name ?: "") }
    var color by remember { mutableStateOf(book?.color ?: "#34c759") }
    var family by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var askDelete by remember { mutableStateOf(false) }
    val run = rememberRun { error = it }
    val editable = book == null || book.role == "owner"
    Column(Modifier.fillMaxSize()) {
        PimBar(book?.name ?: t("android.contacts.new_book_title", "New Address Book"), go.pop) {
            if (editable) TextButton({ run({ if (book == null) model.createBook(name.trim(), color, family) else model.updateBook(book, name.trim(), color) }) { go.pop() } }, enabled = name.isNotBlank()) { Text(t("android.contacts.save", "Save"), color = conAccentText, fontWeight = FontWeight.SemiBold) }
        }
        FormColumn {
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            OwnWingGroup { PimField(name, { name = it }, t("android.contacts.name", "Name")) }
            if (editable) OwnWingGroup(header = t("android.contacts.color", "Colour")) { SwatchPicker(color) { color = it } }
            if (book == null) OwnWingGroup(footer = t("android.contacts.family_footer", "A family book is seen by everyone in the household.")) { SwitchRow(t("android.contacts.family_book", "Family book"), family, { family = it }, icon = { PlainIcon(Sym.Groups) }) }
            if (book != null) {
                if (book.shareable) OwnWingGroup { OwnWingRow(t("android.contacts.sharing", "Sharing"), icon = { PlainIcon(Sym.Group) }, value = if (book.grants.isEmpty()) t("android.contacts.not_shared", "Not shared") else book.grants.size.toString(), onClick = { go.push(ConPlace.Share(book)) }) }
                TextButton({ askDelete = true }, Modifier.fillMaxWidth()) { Text(if (book.role == "owner") t("android.contacts.delete_book", "Delete Address Book") else t("android.contacts.leave_book", "Stop Sharing With Me"), color = p.error) }
            }
        }
    }
    if (askDelete && book != null) ConfirmDialog(t("android.contacts.delete_book_title", "Delete \"{name}\"?", mapOf("name" to book.name)), t("android.contacts.delete_book_message", "Its contacts are deleted too."), t("android.contacts.delete_short", "Delete"), true, { run({ model.deleteBook(book) }) { go.pop(); go.pop() } }, { askDelete = false })
}

@Composable
internal fun ShareScreen(app: AppModel, model: ContactsModel, book: ConBook, go: ConGo) {
    var error by remember { mutableStateOf<String?>(null) }
    val run = rememberRun { error = it }
    val me = app.person?.sub
    Box(Modifier.fillMaxSize()) {
        SharingEditor(
            book.name, model.people.filter { it.sub != me }.map { ShareTarget(it.sub, it.display) },
            book.grants.map { ShareEntry(it.grantee.kind, it.grantee.sub, it.role) }, allowFamily = true,
            onSave = { list -> run({ model.share(book, list.map { ConGrant(ConGrantee(it.kind, it.sub), it.role) }) }) { go.pop(); go.pop() } },
            onBack = go.pop,
        )
        error?.let { ErrorBanner(it, Modifier.padding(16.dp).align(Alignment.BottomCenter)) }
    }
}

// --- import, export, settings ---

@Composable
internal fun ImportExportScreen(model: ContactsModel, go: ConGo) {
    val context = LocalContext.current
    var message by remember { mutableStateOf<String?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    val run = rememberRun { error = it }
    fun save(csv: Boolean, uri: Uri?) {
        if (uri != null) run({ val bytes = model.api.exportAll(csv); context.contentResolver.openOutputStream(uri)?.use { it.write(bytes) }; message = t("android.contacts.exported", "Exported.") }) {}
    }
    val exportVcf = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/x-vcard")) { save(false, it) }
    val exportCsv = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/csv")) { save(true, it) }
    val import = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        val book = model.defaultBook()
        if (uri != null && book != null) run({
            val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: ByteArray(0)
            val name = uri.lastPathSegment?.lowercase() ?: ""
            val r = model.api.importFile(bytes, book.id, csv = name.endsWith(".csv") || context.contentResolver.getType(uri)?.contains("csv") == true)
            message = t("android.contacts.imported", "{imported, plural, one {# contact} other {# contacts}} imported, {merged} merged, {skipped} skipped.", mapOf("imported" to r.imported, "merged" to r.merged, "skipped" to r.skipped))
            model.loadAll()
        }) {}
    }
    Column(Modifier.fillMaxSize()) {
        PimBar(t("android.contacts.import_export", "Import & Export"), go.pop)
        FormColumn {
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            message?.let { Text(it, color = MaterialTheme.extended.success, modifier = Modifier.padding(bottom = 12.dp)) }
            OwnWingGroup(header = t("android.contacts.import", "Import"), footer = t("android.contacts.import_footer", "A .vcf file, or a Google or Outlook .csv, goes into your first address book.")) {
                OwnWingRow(t("android.contacts.import_file", "Import From File…"), icon = { PlainIcon(Sym.UploadFile) }, onClick = { import.launch(arrayOf("text/x-vcard", "text/vcard", "text/csv", "text/comma-separated-values", "application/octet-stream", "*/*")) })
            }
            OwnWingGroup(header = t("android.contacts.export", "Export")) {
                OwnWingRow(t("android.contacts.export_vcard", "All Contacts as vCard"), icon = { PlainIcon(Sym.Download) }, onClick = { exportVcf.launch("contacts.vcf") })
                OwnWingRow(t("android.contacts.export_csv", "All Contacts as CSV"), icon = { PlainIcon(Sym.TableChart) }, onClick = { exportCsv.launch("contacts.csv") })
            }
        }
    }
}

@Composable
internal fun ContactsSettingsScreen(model: ContactsModel, go: ConGo) {
    var error by remember { mutableStateOf<String?>(null) }
    val run = rememberRun { error = it }
    val s = model.settings
    val opts = listOf("given" to t("android.contacts.first_name", "First name"), "family" to t("android.contacts.last_name", "Last name"))
    Column(Modifier.fillMaxSize()) {
        PimBar(t("android.contacts.settings", "Settings"), go.pop)
        FormColumn {
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            OwnWingGroup {
                ChoiceRow(t("android.contacts.sort_by", "Sort by"), s.sortBy, opts, { run({ model.saveSettings(it, s.displayOrder) }) {} }, icon = { PlainIcon(Sym.Sort) })
                ChoiceRow(t("android.contacts.display_order", "Display order"), s.displayOrder, opts, { run({ model.saveSettings(s.sortBy, it) }) {} }, icon = { PlainIcon(Sym.Person) })
            }
        }
    }
}


/** The centred square of the chosen image as a JPEG of at most [ConPhoto.MAX] pixels. */
private fun jpegSquare(context: android.content.Context, uri: Uri): ByteArray {
    val resolver = context.contentResolver
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    resolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, bounds) }
    val opts = BitmapFactory.Options().apply { inSampleSize = ConPhoto.sampleSize(bounds.outWidth, bounds.outHeight) }
    val src = resolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, opts) } ?: throw java.io.IOException("unreadable image")
    val c = ConPhoto.crop(src.width, src.height)
    val square = android.graphics.Bitmap.createBitmap(src, c.left, c.top, c.side, c.side)
    val edge = ConPhoto.edge(c.side)
    val out = if (edge < c.side) android.graphics.Bitmap.createScaledBitmap(square, edge, edge, true) else square
    return java.io.ByteArrayOutputStream().also { out.compress(android.graphics.Bitmap.CompressFormat.JPEG, 88, it) }.toByteArray()
}

/** Link a contact to a person in Photos: their face becomes the contact's picture, and an unnamed person in Photos takes the contact's name. */
@Composable
internal fun PhotosLinkScreen(model: ContactsModel, id: String, go: ConGo) {
    val p = MaterialTheme.colorScheme
    val c = model.contacts.firstOrNull { it.id == id }
    var people by remember { mutableStateOf<List<ConPhotosPersonRow>?>(null) }
    var usePhoto by remember { mutableStateOf(true) }
    var error by remember { mutableStateOf<String?>(null) }
    val run = rememberRun { error = it }
    LaunchedEffect(Unit) { try { people = model.api.photosPeople().people } catch (e: Exception) { error = e.sentence; people = emptyList() } }
    Column(Modifier.fillMaxSize()) {
        PimBar(t("android.contacts.photos_title", "Person in Photos"), go.pop) {
            if (c?.photosPerson != null) TextButton({ run({ model.link(c, null, false) }) { go.pop() } }) { Text(t("android.contacts.photos_unlink", "Unlink"), color = p.error) }
        }
        FormColumn {
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            OwnWingGroup { SwitchRow(t("android.contacts.photos_use_photo", "Use their photo from Photos"), usePhoto, { usePhoto = it }, icon = { PlainIcon(Sym.Image) }) }
            val list = people
            if (list != null && list.isEmpty() && error == null) Text(t("android.contacts.photos_none", "No people in Photos yet"), color = p.onSurfaceVariant, modifier = Modifier.padding(16.dp))
            list?.chunked(3)?.forEach { row ->
                Row(Modifier.fillMaxWidth().padding(bottom = 14.dp), horizontalArrangement = Arrangement.SpaceEvenly) {
                    row.forEach { who ->
                        Column(Modifier.weight(1f).clickable { if (c != null) run({ model.link(c, who.id, usePhoto) }) { go.pop() } }, horizontalAlignment = Alignment.CenterHorizontally) {
                            var bytes by remember(who.face) { mutableStateOf<ByteArray?>(null) }
                            LaunchedEffect(who.face) { bytes = who.face?.let { f -> runCatching { model.api.photosFace(f) }.getOrNull() } }
                            val bmp = remember(bytes) { bytes?.let { runCatching { BitmapFactory.decodeByteArray(it, 0, it.size) }.getOrNull() } }
                            val ring = if (c?.photosPerson?.id == who.id) Modifier.border(3.dp, conAccent, CircleShape) else Modifier
                            Box(Modifier.size(84.dp).clip(CircleShape).background(p.surfaceContainer).then(ring)) {
                                if (bmp != null) Image(bmp.asImageBitmap(), null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
                            }
                            Text(who.name ?: t("android.contacts.photos_unnamed", "Unnamed"), color = p.onSurface, fontSize = 12.sp, maxLines = 1, modifier = Modifier.padding(top = 4.dp))
                        }
                    }
                    repeat(3 - row.size) { Box(Modifier.weight(1f)) }
                }
            }
        }
    }
}
