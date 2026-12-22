@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

package app.ownwing.adaptive.ui

import androidx.activity.compose.LocalActivityResultRegistryOwner
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.ui.layout.onSizeChanged
import app.ownwing.adaptive.LayoutMath
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.border
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AssistChip
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.ExposedDropdownMenuAnchorType
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.TimePickerDialog
import androidx.compose.material3.ToggleButton
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.ListItemDefaults
import app.ownwing.ui.EmptyState
import app.ownwing.ui.OwnWingSwitch
import app.ownwing.ui.symbols.Sym
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingNavigationBar
import app.ownwing.ui.OwnWingTile
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.adaptive.FieldRules
import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.expr.CldrHolder
import app.ownwing.adaptive.expr.Dates
import app.ownwing.adaptive.expr.Values
import app.ownwing.adaptive.model.StateStore
import app.ownwing.core.t
import kotlinx.coroutines.launch

/** A form's values (`form.<name>`) and how each field checks itself (README § 4.3, Validation). */
class FormState(val id: String? = null) {
    val values = StateStore()
    val validators = HashMap<String, () -> String?>()
    val edited = HashSet<String>()
    var showErrors by mutableStateOf(false)

    /** Runs every check; true when the form may be submitted. */
    fun validate(): Boolean {
        showErrors = true
        return validators.values.all { it() == null }
    }
}

private fun optionsOf(ctx: Ctx, b: Block): List<Triple<Any?, String, String?>> =
    (ctx.p(b, "options") as? List<*>)?.mapNotNull { o ->
        val m = o as? Map<*, *> ?: return@mapNotNull null
        Triple(m["value"], Values.str(m["label"]), m["icon"] as? String)
    } ?: emptyList()

/** A path of state (`draft.start`) read. */
fun readPath(state: Map<String, Any?>, path: String): Any? {
    var cur: Any? = state
    for (k in path.split('.')) cur = (cur as? Map<*, *>)?.get(k) ?: return null
    return cur
}

@Composable
fun FormBlock(b: Block, ctx: Ctx) {
    val form = remember { FormState(b["id"] as? String) }
    val c = ctx.inForm(form)
    val submit = b["submit"] as? Map<*, *>
    val scope = rememberCoroutineScope()
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for (s in expand(b.blocks("children"), c)) androidx.compose.runtime.key(s.key) { SectionOrField(s.block, s.ctx) }
        if (submit != null) {
            val label = c.v(submit["label"]) as? String ?: t("android.adaptive.save", "Save")
            val role = c.v(submit["role"]) as? String
            Button(
                onClick = { if (form.validate()) c.run(submit["action"]) },
                modifier = Modifier.fillMaxWidth().heightIn(min = ButtonDefaults.MediumContainerHeight),
                shapes = ButtonDefaults.shapes(),
                contentPadding = ButtonDefaults.contentPaddingFor(ButtonDefaults.MediumContainerHeight),
                colors = if (role == "destructive") ButtonDefaults.buttonColors(containerColor = palette().error) else (c.host.accent ?: palette().primary).let { a -> ButtonDefaults.buttonColors(containerColor = a, contentColor = inkOnAccent(a)) },
            ) { Text(label, style = MaterialTheme.typography.titleMedium) }
        }
    }
}

/** A `section` outside a list: its header, a segmented group (an [OwnWingTile] per child), its footer. */
@Composable
fun SectionOrField(b: Block, ctx: Ctx) {
    if (b.type != "section") { RenderBlock(b, ctx); return }
    val header = ctx.str(b, "header")
    val footer = ctx.str(b, "footer")
    val inner = RowSegment(androidx.compose.foundation.shape.RoundedCornerShape(4.dp), null)
    OwnWingGroup(header = header, footer = footer) {
        for (s in expand(b.blocks("children"), ctx)) androidx.compose.runtime.key(s.key) {
            androidx.compose.runtime.CompositionLocalProvider(LocalRowSegment provides inner) {
                val bare = s.block.type == "button" && (s.ctx.str(s.block, "style") ?: "secondary").let { it != "plain" && it != "link" } && !s.block.has("background")
                if (s.block.type == "row") RenderBlock(s.block, s.ctx)
                // a filled or tonal button is not a row: it stands on the page, full width
                else if (bare) androidx.compose.runtime.CompositionLocalProvider(LocalFullWidthButton provides true) { RenderBlock(s.block, s.ctx) }
                else OwnWingTile { RenderBlock(s.block, s.ctx) }
            }
        }
    }
}

internal fun Modifier.semantics_heading(): Modifier = this.semantics { heading() }

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FieldBlock(b: Block, ctx: Ctx) {
    val p = palette()
    val kind = ctx.str(b, "kind") ?: "text"
    val label = ctx.str(b, "label") ?: ""
    val name = ctx.str(b, "name")
    val bind = ctx.str(b, "bind")
    val form = ctx.inForm
    val accent = ctx.host.accent ?: p.primary
    val state = ctx.model.state
    val hasValue = b.has("value")
    val initial = if (hasValue) ctx.p(b, "value") else null

    fun current(): Any? = when {
        bind != null -> readPath(state, bind)
        name != null && form != null -> form.values[name]
        else -> null
    }
    var local by remember { mutableStateOf<Any?>(null) }
    val value = if (bind != null || (name != null && form != null)) current() else local

    fun write(v: Any?, userEdit: Boolean) {
        when {
            bind != null -> state.set(bind, v)
            name != null && form != null -> { form.values.set(name, v); if (userEdit) form.edited.add(name) }
            else -> local = v
        }
        if (userEdit) b["onChange"]?.let { ctx.run(it, mapOf("event" to mapOf("value" to v))) }
    }

    // a field's first value, and again when its `value` expression changes while it hasn't been edited
    val initKey = Values.json(initial)
    LaunchedEffect(initKey) {
        if (name != null && form != null) { if (name !in form.edited && (hasValue || form.values[name] == null)) write(if (hasValue) normalize(kind, initial) else defaultFor(kind), false) }
        else if (bind != null) { if (hasValue && readPath(state, bind) == null) write(normalize(kind, initial), false) }
        else if (hasValue) local = normalize(kind, initial)
    }

    var touched by remember { mutableStateOf(false) }
    fun error(): String? {
        val v = value
        val empty = v == null || v == "" || (v is List<*> && v.isEmpty())
        if (ctx.bool(b, "required") && empty) return t("android.adaptive.required", "Required")
        if (v is String) {
            ctx.num(b, "minLength")?.let { if (v.codePointCount(0, v.length) < it) return t("android.adaptive.too_short", "At least {n} characters", mapOf("n" to it.toInt())) }
            ctx.num(b, "maxLength")?.let { if (v.codePointCount(0, v.length) > it) return t("android.adaptive.too_long", "At most {n} characters", mapOf("n" to it.toInt())) }
        }
        if (v is Double) {
            ctx.num(b, "min")?.let { if (v < it) return t("android.adaptive.too_small", "At least {n}", mapOf("n" to Values.str(it))) }
            ctx.num(b, "max")?.let { if (v > it) return t("android.adaptive.too_big", "At most {n}", mapOf("n" to Values.str(it))) }
        }
        if (v is String && (kind == "date" || kind == "time" || kind == "datetime")) {
            // dates compare as dates
        }
        if (kind == "tokens" && v is List<*> && FieldRules.invalid(ctx.str(b, "tokenKind") ?: "text", v)) return t("android.ui.tokens.invalid", "Some entries aren't valid")
        b["validate"]?.let { ex -> (ctx.child("value" to v).v(ex) as? String)?.let { return it } }
        return null
    }
    if (form != null && name != null) DisposableEffect(name) { form.validators[name] = { error() }; onDispose { form.validators.remove(name) } }
    val err = if (touched || form?.showErrors == true) error() else null
    val placeholder = ctx.str(b, "placeholder")
    val help = ctx.str(b, "help")
    val disabled = ctx.bool(b, "disabled")

    @Composable fun Wrap(content: @Composable () -> Unit) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp)) {
            content()
            if (err != null) Text(err, color = p.error, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(start = 4.dp, top = 4.dp))
            else if (help != null) Text(help, color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(start = 4.dp, top = 4.dp))
        }
    }
    @Composable fun RowField(trailing: @Composable () -> Unit) {
        Wrap { Row(Modifier.fillMaxWidth().heightIn48(), verticalAlignment = Alignment.CenterVertically) {
            Text(label, color = p.onSurface, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f)); trailing()
        } }
    }

    when (kind) {
        "text", "multiline", "email", "url", "phone", "number" -> Wrap {
            val text = when (value) { is Double -> Values.str(value); is String -> value; else -> "" }
            OutlinedTextField(
                value = text,
                onValueChange = { s ->
                    if (kind == "number") write(Values.let { s.toDoubleOrNull() }, true) else write(s, true)
                    touched = true
                },
                label = { Text(label) },
                placeholder = placeholder?.let { { Text(it) } },
                isError = err != null,
                singleLine = kind != "multiline",
                minLines = if (kind == "multiline") 3 else 1,
                enabled = !disabled,
                keyboardOptions = KeyboardOptions(keyboardType = when (kind) { "email" -> KeyboardType.Email; "url" -> KeyboardType.Uri; "phone" -> KeyboardType.Phone; "number" -> KeyboardType.Decimal; else -> KeyboardType.Text }),
                modifier = Modifier.fillMaxWidth().trackTextFocus(ctx.host),
                shape = MaterialTheme.shapes.large,
            )
        }
        "secret" -> Wrap { SecretField(label, (value as? String) ?: "", placeholder, err, !disabled, ctx.str(b, "autocomplete") ?: "new-password", ctx.host, { write(it, true); touched = true }) { write("", false) } }
        "tokens" -> Wrap { TokensField(b, ctx, label, value, err, !disabled) { write(it, true); touched = true } }
        "toggle" -> RowField {
            OwnWingSwitch(value == true, { write(it, true) }, enabled = !disabled)
        }
        "stepper" -> {
            val step = ctx.num(b, "step") ?: 1.0
            val v = (value as? Double) ?: (ctx.num(b, "min") ?: 0.0)
            val lo = ctx.num(b, "min") ?: Double.NEGATIVE_INFINITY
            val hi = ctx.num(b, "max") ?: Double.POSITIVE_INFINITY
            RowField {
                FilledTonalIconButton(onClick = { write(Math.max(lo, v - step), true) }, enabled = v - step >= lo, shapes = IconButtonDefaults.shapes()) { Icon(AdaptiveIcons.of("remove"), t("android.adaptive.decrease", "Decrease")) }
                Text(Values.str(v), color = p.onSurface, style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"), modifier = Modifier.width(56.dp), textAlign = TextAlign.Center)
                FilledTonalIconButton(onClick = { write(Math.min(hi, v + step), true) }, enabled = v + step <= hi, shapes = IconButtonDefaults.shapes()) { Icon(AdaptiveIcons.of("add"), t("android.adaptive.increase", "Increase")) }
            }
        }
        "slider" -> Wrap {
            val lo = (ctx.num(b, "min") ?: 0.0).toFloat(); val hi = (ctx.num(b, "max") ?: 1.0).toFloat()
            Text(label, color = p.onSurface, style = MaterialTheme.typography.bodyLarge)
            Slider(value = ((value as? Double) ?: lo.toDouble()).toFloat().coerceIn(lo, hi), onValueChange = { write(it.toDouble(), true) }, valueRange = lo..hi, steps = ctx.num(b, "step")?.let { s -> ((hi - lo) / s).toInt() - 1 }?.coerceAtLeast(0) ?: 0)
        }
        "picker" -> PickerField(b, ctx, label, value, err, help) { write(it, true); touched = true }
        "date", "time", "datetime" -> DateField(kind, label, value as? String, err, help) { write(it, true); touched = true }
        "color" -> ColorField(label, value as? String, ctx) { write(it, true) }
        "photo" -> PhotoField(b, ctx, label, value, err) { write(it, true) }
        "file" -> FileField(b, ctx, kind, label, value, err) { write(it, true) }
        else -> Wrap { Text(label, color = p.onSurface, style = MaterialTheme.typography.bodyLarge) }
    }
}

private fun Modifier.heightIn48(): Modifier = this.then(Modifier.heightIn(min = 48.dp))

private fun defaultFor(kind: String): Any? = when (kind) {
    "text", "multiline", "email", "url", "phone", "secret" -> ""
    "toggle" -> false
    "file", "photo", "tokens" -> emptyList<Any?>()
    else -> null
}

private fun normalize(kind: String, v: Any?): Any? = when (kind) {
    "text", "multiline", "email", "url", "phone", "secret" -> (v as? String) ?: if (v == null) "" else Values.str(v)
    "tokens" -> (v as? List<*>)?.filterIsInstance<String>() ?: emptyList<String>()
    else -> v
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PickerField(b: Block, ctx: Ctx, label: String, value: Any?, err: String?, help: String?, onPick: (Any?) -> Unit) {
    val p = palette()
    val opts = pickerOptions(ctx, b, "options").map { Triple(it.value, it.label, it.icon) }
    val style = ctx.str(b, "pickerStyle") ?: "menu"
    val searchable = if (b.has("searchable")) ctx.bool(b, "searchable") else (opts.size > 12 || b.has("search") || b.has("optionsFrom"))
    if (style == "menu" && searchable) { SearchablePicker(b, ctx, label, value, err, help, onPick); return }
    val accent = ctx.host.accent ?: p.primary
    val current = opts.firstOrNull { Values.equal(it.first, value) }
    when (style) {
        "segmented" -> Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp)) {
            Text(label, color = p.onSurface, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.padding(bottom = 8.dp))
            SegmentedRow(opts.map { it.first to it.second }, value, accent, onPick)
        }
        "inline", "wheel" -> Column(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
            Text(label, color = p.onSurfaceVariant, style = MaterialTheme.typography.titleSmall, modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp))
            for (o in opts) Row(Modifier.fillMaxWidth().clickable { onPick(o.first) }.padding(horizontal = 16.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(o.second, color = p.onSurface, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
                if (Values.equal(o.first, value)) Icon(AdaptiveIcons.of("check"), null, tint = p.primary)
            }
        }
        else -> {
            var open by remember { mutableStateOf(false) }
            Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp)) {
                ExposedDropdownMenuBox(expanded = open, onExpandedChange = { open = it }) {
                    OutlinedTextField(
                        value = current?.second ?: "", onValueChange = {}, readOnly = true, singleLine = true,
                        label = { Text(label) }, isError = err != null, shape = MaterialTheme.shapes.large,
                        trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(expanded = open) },
                        modifier = Modifier.fillMaxWidth().menuAnchor(ExposedDropdownMenuAnchorType.PrimaryNotEditable),
                    )
                    DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
                        for (o in opts) DropdownMenuItem(text = { Text(o.second) }, onClick = { onPick(o.first); open = false },
                            leadingIcon = o.third?.let { ic -> { Icon(AdaptiveIcons.of(ic), null) } },
                            trailingIcon = if (Values.equal(o.first, value)) ({ Icon(AdaptiveIcons.of("check"), null, tint = p.primary) }) else null)
                    }
                }
                if (err != null) Text(err, color = p.error, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(start = 4.dp, top = 4.dp))
                else if (help != null) Text(help, color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(start = 4.dp, top = 4.dp))
            }
        }
    }
}

/** A connected button group of toggle buttons (M3 Expressive's answer to the iOS segmented control); the chosen one is filled. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SegmentedRow(options: List<Pair<Any?, String>>, value: Any?, accent: Color, onPick: (Any?) -> Unit, modifier: Modifier = Modifier.fillMaxWidth()) {
    val p = palette()
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween)) {
        options.forEachIndexed { i, o ->
            val on = Values.equal(o.first, value)
            ToggleButton(
                checked = on, onCheckedChange = { onPick(o.first) },
                modifier = Modifier.weight(1f).semantics { role = androidx.compose.ui.semantics.Role.RadioButton },
                shapes = when (i) {
                    0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                    options.lastIndex -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                    else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
                },
                contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 4.dp),
            ) { Text(o.second, maxLines = 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis, style = MaterialTheme.typography.labelLarge) }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DateField(kind: String, label: String, value: String?, err: String?, help: String?, onChange: (String) -> Unit) {
    val p = palette()
    var pickDate by remember { mutableStateOf(false) }
    var pickTime by remember { mutableStateOf(false) }
    val datePart = value?.take(10)?.takeIf { Regex("\\d{4}-\\d{2}-\\d{2}").matches(it) }
    val timePart = when (kind) { "time" -> value?.takeIf { Regex("\\d{2}:\\d{2}").matches(it) }; "datetime" -> value?.drop(11)?.take(5)?.takeIf { it.length == 5 }; else -> null }
    val locale = androidx.compose.ui.platform.LocalConfiguration.current.locales[0].toLanguageTag()
    fun show(skeleton: String, f: Dates.Fields) = CldrHolder.cldr?.formatDate(f, skeleton, locale, null) ?: ""
    val dateText = datePart?.let { d -> Dates.parse(d).let { (it as? Dates.Parsed.Date)?.f?.let { f -> show("yMMMd", f) } } }
    val timeText = timePart?.let { tm -> show("jmm", Dates.Fields(2000, 1, 1, tm.take(2).toInt(), tm.drop(3).take(2).toInt())) }
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp)) {
        Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(label, color = p.onSurface, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
            if (kind != "time") Chip("calendar", dateText ?: t("android.adaptive.choose_date", "Date")) { pickDate = true }
            if (kind != "date") { Spacer(Modifier.width(8.dp)); Chip("clock", timeText ?: t("android.adaptive.choose_time", "Time")) { pickTime = true } }
        }
        if (err != null) Text(err, color = p.error, style = MaterialTheme.typography.bodySmall)
        else if (help != null) Text(help, color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
    }
    fun join(d: String?, tm: String?): String = when (kind) { "date" -> d ?: ""; "time" -> tm ?: "00:00"; else -> (d ?: java.time.LocalDate.now().toString()) + "T" + (tm ?: "09:00") + ":00" }
    if (pickDate) {
        val ms = datePart?.let { java.time.LocalDate.parse(it).atStartOfDay(java.time.ZoneOffset.UTC).toInstant().toEpochMilli() }
        val st = rememberDatePickerState(initialSelectedDateMillis = ms)
        DatePickerDialog(onDismissRequest = { pickDate = false }, confirmButton = {
            TextButton(onClick = { st.selectedDateMillis?.let { onChange(join(java.time.Instant.ofEpochMilli(it).atZone(java.time.ZoneOffset.UTC).toLocalDate().toString(), timePart)) }; pickDate = false }) { Text(t("android.adaptive.ok", "OK")) }
        }, dismissButton = { TextButton(onClick = { pickDate = false }) { Text(t("android.adaptive.cancel", "Cancel")) } }) { DatePicker(st) }
    }
    if (pickTime) {
        val h = timePart?.take(2)?.toIntOrNull() ?: 9
        val m = timePart?.drop(3)?.take(2)?.toIntOrNull() ?: 0
        val st = rememberTimePickerState(h, m, android.text.format.DateFormat.is24HourFormat(LocalContext.current))
        TimePickerDialog(onDismissRequest = { pickTime = false }, title = { Text(label) }, confirmButton = {
            TextButton(onClick = { onChange(join(datePart, "%02d:%02d".format(st.hour, st.minute))); pickTime = false }) { Text(t("android.adaptive.ok", "OK")) }
        }, dismissButton = { TextButton(onClick = { pickTime = false }) { Text(t("android.adaptive.cancel", "Cancel")) } }) { TimePicker(st) }
    }
}

@Composable
private fun Chip(icon: String, text: String, onClick: () -> Unit) {
    AssistChip(onClick = onClick, label = { Text(text, maxLines = 1) }, leadingIcon = { Icon(AdaptiveIcons.of(icon), null, Modifier.size(18.dp)) }, shape = androidx.compose.foundation.shape.CircleShape)
}

private val SWATCHES = listOf("#FF3B30", "#FF9500", "#FFCC00", "#34C759", "#00C7BE", "#32ADE6", "#007AFF", "#5856D6", "#AF52DE", "#FF2D55", "#A2845E", "#8E8E93")

@Composable
private fun ColorField(label: String, value: String?, ctx: Ctx, onPick: (String) -> Unit) {
    val p = palette()
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(label, color = p.onSurface, style = MaterialTheme.typography.bodyLarge)
        androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            for (s in SWATCHES) {
                val c = Tokens.color(s, p, null)!!
                val on = value.equals(s, true)
                Box(Modifier.size(40.dp).background(c, CircleShape).let { if (on) it.then(Modifier.border2(p.onSurface)) else it }.clickable { onPick(s) }, contentAlignment = Alignment.Center) {
                    if (on) Icon(AdaptiveIcons.of("check"), null, Modifier.size(20.dp), tint = inkOnAccent(c))
                }
            }
        }
    }
}

private fun Modifier.border2(c: Color) = this.border(2.dp, c, CircleShape)

@Composable
private fun FileField(b: Block, ctx: Ctx, kind: String, label: String, value: Any?, err: String?, onPick: (List<Any?>) -> Unit) {
    val p = palette()
    val multiple = ctx.bool(b, "multiple")
    val context = LocalContext.current
    val picked = (value as? List<*>) ?: emptyList<Any?>()
    fun describe(uris: List<android.net.Uri>) = uris.map { u ->
        var name = u.lastPathSegment ?: "file"; var size = 0.0
        context.contentResolver.query(u, null, null, null, null)?.use { c ->
            if (c.moveToFirst()) {
                c.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME).takeIf { it >= 0 }?.let { name = c.getString(it) }
                c.getColumnIndex(android.provider.OpenableColumns.SIZE).takeIf { it >= 0 }?.let { size = c.getLong(it).toDouble() }
            }
        }
        linkedMapOf<String, Any?>("name" to name, "size" to size, "type" to (context.contentResolver.getType(u) ?: "application/octet-stream"), "uri" to u.toString())
    }
    val hasRegistry = LocalActivityResultRegistryOwner.current != null
    var launch: (() -> Unit)? = null
    if (hasRegistry) {
        val docs = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { if (it.isNotEmpty()) onPick(if (multiple) picked + describe(it) else describe(it.take(1))) }
        val photos = rememberLauncherForActivityResult(ActivityResultContracts.PickMultipleVisualMedia()) { if (it.isNotEmpty()) onPick(if (multiple) picked + describe(it) else describe(it.take(1))) }
        launch = { if (kind == "photo") photos.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) else docs.launch(((ctx.p(b, "accept") as? List<*>)?.filterIsInstance<String>()?.toTypedArray()) ?: arrayOf("*/*")) }
    }
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(label, color = p.onSurface, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
            TextButton(onClick = { launch?.invoke() }, enabled = launch != null) { Icon(if (kind == "photo") AdaptiveIcons.of("photo") else Sym.AttachFile, null, Modifier.size(20.dp)); Spacer(Modifier.width(6.dp)); Text(if (kind == "photo") t("android.adaptive.choose_photo", "Choose photos") else t("android.adaptive.choose_file", "Choose files")) }
        }
        for (f in picked) Text((f as? Map<*, *>)?.get("name")?.toString() ?: "", color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
        if (err != null) Text(err, color = p.error, style = MaterialTheme.typography.bodySmall)
    }
}

// --- buttons and menus ---------------------------------------------------------------------------

internal val LocalFullWidthButton = androidx.compose.runtime.compositionLocalOf { false }

@Composable
fun ButtonBlock(b: Block, ctx: Ctx) {
    val p = palette()
    val label = ctx.str(b, "label") ?: ""
    val style = ctx.str(b, "style") ?: "secondary"
    val icon = ctx.str(b, "icon")
    val iconOnly = ctx.bool(b, "iconOnly")
    val small = ctx.str(b, "size") == "small"
    val accent = ctx.host.accent ?: p.primary
    val disabled = ctx.bool(b, "disabled")
    var running by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val click: () -> Unit = {
        if (!running) { running = true; scope.launch { try { ctx.runner().run(b["action"]) } finally { running = false } } }
    }
    val shortcutId = remember { Any() }
    (b["shortcut"] as? String)?.let { keys -> RegisterShortcut(ctx.host, shortcutId, keys, { !disabled }) { click() } }
    // the web's and the iPhone's sizes (README § 4.4 `size`): 32, 44 or 52 tall, the label on one line, as wide as it is
    val size = LayoutMath.buttonSize(ctx.str(b, "size"))
    val height = size.height.dp
    val iconSize = size.icon.dp
    val content: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {
        if (running) LoadingIndicator(Modifier.size(iconSize + 4.dp), color = LocalContentColor.current)
        else if (icon != null) Icon(AdaptiveIcons.of(icon), null, Modifier.size(iconSize))
        if (!iconOnly) { if (icon != null || running) Spacer(Modifier.width(size.gap.dp)); Text(label, style = if (small) MaterialTheme.typography.labelLarge else MaterialTheme.typography.titleMedium, maxLines = 1, softWrap = false) }
    }
    if (iconOnly) {
        val tint = if (style == "destructive") p.error else p.primary
        when (style) {
            // one 20 dp glyph in a 48 dp target (the web's and the iPhone's 20 in 44)
            "primary" -> FilledIconButton(onClick = click, enabled = !disabled, shapes = IconButtonDefaults.shapes(), colors = IconButtonDefaults.filledIconButtonColors(containerColor = accent, contentColor = inkOnAccent(accent)), modifier = Modifier.semanticsLabel(label)) { Icon(AdaptiveIcons.of(icon), null, Modifier.size(20.dp)) }
            "secondary" -> FilledTonalIconButton(onClick = click, enabled = !disabled, shapes = IconButtonDefaults.shapes(), modifier = Modifier.semanticsLabel(label)) { Icon(AdaptiveIcons.of(icon), null, Modifier.size(20.dp)) }
            else -> IconButton(onClick = click, enabled = !disabled, modifier = Modifier.semanticsLabel(label)) { Icon(AdaptiveIcons.of(icon), null, Modifier.size(20.dp), tint = tint) }
        }
        return
    }
    val pad = androidx.compose.foundation.layout.PaddingValues(horizontal = size.padding.dp)
    val mod = Modifier.heightIn(min = height).widthIn(min = height).let { if (LocalFullWidthButton.current) it.fillMaxWidth() else it }
    // a `background` replaces the style's fill (Frame draws it); on a gradient the label takes the ink rule's ink
    if (b.has("background")) {
        val ink = LocalInk.current
        val tint = if (ink != null) p.onSurface else if (style == "primary") inkOnAccent(accent) else p.primary
        TextButton(click, modifier = mod, enabled = !disabled, shapes = ButtonDefaults.shapes(), contentPadding = pad, colors = ButtonDefaults.textButtonColors(contentColor = tint), content = content)
        return
    }
    when (style) {
        "primary" -> Button(click, modifier = mod, enabled = !disabled, shapes = ButtonDefaults.shapes(), contentPadding = pad, colors = ButtonDefaults.buttonColors(containerColor = accent, contentColor = inkOnAccent(accent)), content = content)
        "destructive" -> FilledTonalButton(click, modifier = mod, enabled = !disabled, shapes = ButtonDefaults.shapes(), contentPadding = pad, colors = ButtonDefaults.filledTonalButtonColors(containerColor = p.errorContainer, contentColor = p.onErrorContainer), content = content)
        "plain", "link" -> TextButton(click, modifier = mod, enabled = !disabled, shapes = ButtonDefaults.shapes(), contentPadding = pad, colors = ButtonDefaults.textButtonColors(contentColor = p.primary), content = content)
        else -> FilledTonalButton(click, modifier = mod, enabled = !disabled, shapes = ButtonDefaults.shapes(), contentPadding = pad, content = content)
    }
}

private fun Modifier.heightMin(h: androidx.compose.ui.unit.Dp) = this.heightIn(min = h)
private fun Modifier.semanticsLabel(l: String) = this.semantics { contentDescription = l }

@Composable
fun MenuButtonBlock(b: Block, ctx: Ctx) {
    val p = palette()
    var open by remember { mutableStateOf(false) }
    val label = ctx.str(b, "label") ?: ""
    val icon = ctx.str(b, "icon")
    val iconOnly = ctx.bool(b, "iconOnly")
    val accent = ctx.host.accent ?: p.primary
    Box {
        if (iconOnly) IconButton(onClick = { open = true }) { Icon(AdaptiveIcons.of(icon ?: "more"), label, tint = p.primary) }
        else FilledTonalButton(onClick = { open = true }, shapes = ButtonDefaults.shapes(), contentPadding = ButtonDefaults.contentPaddingFor(ButtonDefaults.MediumContainerHeight), modifier = Modifier.heightIn(min = ButtonDefaults.MediumContainerHeight)) {
            if (icon != null) { Icon(AdaptiveIcons.of(icon), null, Modifier.size(ButtonDefaults.iconSizeFor(ButtonDefaults.MediumContainerHeight))); Spacer(Modifier.width(8.dp)) }
            Text(label, style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.width(4.dp)); Icon(AdaptiveIcons.of("chevronDown"), null, Modifier.size(20.dp))
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) { MenuItems(b["items"] as? List<*> ?: emptyList<Any?>(), ctx) { open = false } }
    }
}

/** A menu's items (README § 4.4): `{label, icon, role, action, if, disabled}`, `{divider}`, `{label, items}` one level down. */
@Composable
fun MenuItems(items: List<*>, ctx: Ctx, close: () -> Unit) {
    val p = palette()
    var sub by remember { mutableStateOf<List<*>?>(null) }
    for (i in items) {
        val m = i as? Map<*, *> ?: continue
        if (m.containsKey("if") && !Values.truthy(ctx.v(m["if"]))) continue
        if (m["divider"] == true) { HorizontalDivider(); continue }
        val label = ctx.v(m["label"]) as? String ?: continue
        val icon = ctx.v(m["icon"]) as? String
        val destructive = m["role"] == "destructive"
        val color = if (destructive) p.error else p.onSurface
        val subItems = m["items"] as? List<*>
        DropdownMenuItem(
            text = { Text(label, color = color) },
            leadingIcon = icon?.let { { Icon(AdaptiveIcons.of(it), null, tint = color) } },
            trailingIcon = if (subItems != null) ({ Icon(AdaptiveIcons.of("chevronEnd"), null) }) else null,
            enabled = ctx.v(m["disabled"]) != true,
            onClick = { if (subItems != null) sub = subItems else { close(); ctx.run(m["action"]) } },
        )
    }
    sub?.let { s -> HorizontalDivider(); MenuItems(s, ctx, close) }
}

@Composable
fun SegmentedBlock(b: Block, ctx: Ctx) {
    val p = palette()
    val bind = ctx.str(b, "bind") ?: return
    val opts = optionsOf(ctx, b)
    val v = readPath(ctx.model.state, bind) ?: opts.firstOrNull()?.first
    SegmentedRow(opts.map { it.first to it.second }, v, ctx.host.accent ?: p.primary, { x -> ctx.model.state.set(bind, x); b["onChange"]?.let { ctx.run(it, mapOf("event" to mapOf("value" to x))) } })
}

@Composable
fun ProgressBlock(b: Block, ctx: Ctx) {
    val p = palette()
    val value = ctx.num(b, "value")
    val label = ctx.str(b, "label")
    val bar = ctx.str(b, "style") == "bar"
    val accent = ctx.host.accent ?: p.primary
    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (bar) {
            if (value != null) LinearWavyProgressIndicator(progress = { value.toFloat().coerceIn(0f, 1f) }, modifier = Modifier.fillMaxWidth(), color = accent)
            else LinearWavyProgressIndicator(modifier = Modifier.fillMaxWidth(), color = accent)
        } else {
            if (value != null) LoadingIndicator(progress = { value.toFloat().coerceIn(0f, 1f) }, color = accent) else LoadingIndicator(color = accent)
        }
        if (label != null) Text(label, color = p.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
    }
}

@Composable
fun EmptyBlock(b: Block, ctx: Ctx) {
    val btn = ctx.p(b, "button") as? Map<*, *>
    val raw = b["button"] as? Map<*, *>
    EmptyState(
        icon = AdaptiveIcons.of(ctx.str(b, "icon") ?: "circle"), title = ctx.str(b, "title") ?: "", text = ctx.str(b, "message"),
        action = btn?.let { Values.str(it["label"]) to { ctx.run(raw?.get("action")) } },
    )
}

@Composable
fun TabsBlock(b: Block, ctx: Ctx) {
    val p = palette()
    val tabs = (b["tabs"] as? List<*>)?.mapNotNull { it as? Map<*, *> } ?: emptyList()
    if (tabs.isEmpty()) return
    val bind = ctx.str(b, "bind")
    var local by remember { mutableStateOf<String?>(null) }
    val ids = tabs.map { ctx.v(it["id"]) as? String ?: "" }
    val selected = (if (bind != null) readPath(ctx.model.state, bind) as? String else local)?.takeIf { it in ids } ?: ids.first()
    val accent = ctx.host.accent ?: p.primary
    // up to 5 tabs fill the bar; from 6 to 12 the first four and a "More" item listing the rest in a bottom sheet (revision 3)
    val shown = if (tabs.size <= 5) tabs.indices.toList() else (0 until 4).toList()
    val rest = if (tabs.size <= 5) emptyList() else (4 until tabs.size).toList()
    var more by remember { mutableStateOf(false) }
    fun pick(id: String) { if (bind != null) ctx.model.state.set(bind, id) else local = id }
    val config = androidx.compose.ui.platform.LocalConfiguration.current
    // a phone on its side: a navigation rail on the start side, so the page keeps the height (Material 3 adaptive)
    val rail = app.ownwing.adaptive.LayoutMath.tabsRail(config.screenWidthDp.toDouble(), config.screenHeightDp.toDouble())
    val moreLabel = t("android.adaptive.more", "More")
    val moreBadge = rest.map { badgeText(ctx.v(tabs[it]["badge"])) }.let { bs -> if (bs.any { it != null }) "" else null }
    @Composable fun TabIcon(i: Int) {
        val tb = tabs[i]; val id = ids[i]
        WithBadge(badgeText(ctx.v(tb["badge"])), ctx.v(tb["label"]) as? String ?: "") { Icon(if (id == selected) AdaptiveIcons.filled(tb["icon"] as? String) else AdaptiveIcons.of(tb["icon"] as? String), null) }
    }
    // env.width/height: the page's own space, without the bar or the rail (README § 5.6)
    val density = androidx.compose.ui.platform.LocalDensity.current
    DisposableEffect(ctx.model) { onDispose { ctx.model.env.setTabPage(null) } }
    // the extension's accessory sits above the navigation bar (or at the foot of the page beside the rail), as on the iPhone
    val accessory = LocalAccessory.current
    val page: @Composable (Modifier) -> Unit = { m ->
        Box(m.onSizeChanged { with(density) { ctx.model.env.setTabPage(it.width.toDp().value.toDouble() to it.height.toDp().value.toDouble()) } }) {
            val i = ids.indexOf(selected)
            // the pill is drawn once, here: a tabs block inside the page doesn't draw it again
            androidx.compose.runtime.CompositionLocalProvider(LocalAccessory provides null) {
                (Block.asBlock(tabs[i]["body"]))?.let { body -> androidx.compose.runtime.key(selected) { RenderBlock(body, ctx, Modifier.fillMaxSize()) } }
            }
        }
    }
    if (rail) Row(Modifier.fillMaxSize()) {
        val colors = androidx.compose.material3.NavigationRailItemDefaults.colors()
        androidx.compose.material3.NavigationRail(Modifier.fillMaxHeight()) {
            Spacer(Modifier.weight(1f))
            for (i in shown) {
                val id = ids[i]
                androidx.compose.material3.NavigationRailItem(selected = id == selected, onClick = { pick(id) }, icon = { TabIcon(i) }, label = { Text(ctx.v(tabs[i]["label"]) as? String ?: "", maxLines = 1) }, colors = colors)
            }
            if (rest.isNotEmpty()) androidx.compose.material3.NavigationRailItem(
                selected = rest.any { ids[it] == selected }, onClick = { more = true },
                icon = { WithBadge(moreBadge, moreLabel) { Icon(AdaptiveIcons.of("more"), null) } }, label = { Text(moreLabel, maxLines = 1) }, colors = colors,
            )
            Spacer(Modifier.weight(1f))
        }
        Column(Modifier.weight(1f).fillMaxHeight()) {
            page(Modifier.weight(1f))
            if (accessory != null) AccessoryPill(accessory)
        }
    } else Column(Modifier.fillMaxSize()) {
        page(Modifier.weight(1f))
        if (accessory != null) AccessoryPill(accessory)
        val colors = androidx.compose.material3.NavigationBarItemDefaults.colors()
        OwnWingNavigationBar {
            for (i in shown) {
                val id = ids[i]
                NavigationBarItem(selected = id == selected, onClick = { pick(id) }, icon = { TabIcon(i) }, label = { Text(ctx.v(tabs[i]["label"]) as? String ?: "", maxLines = 1) }, colors = colors)
            }
            if (rest.isNotEmpty()) NavigationBarItem(
                selected = rest.any { ids[it] == selected }, onClick = { more = true },
                icon = { WithBadge(moreBadge, moreLabel) { Icon(AdaptiveIcons.of("more"), null) } }, label = { Text(moreLabel, maxLines = 1) }, colors = colors,
            )
        }
    }
    if (more) MoreTabsSheet(rest.map { tabs[it] }, ctx, selected, accent, { more = false }) { id -> pick(id); more = false }
}

/** The tabs past the fourth, in a bottom sheet (revision 3; iOS's own More list). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun MoreTabsSheet(tabs: List<Map<*, *>>, ctx: Ctx, selected: String, accent: Color, onDismiss: () -> Unit, onPick: (String) -> Unit) {
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.padding(bottom = 16.dp)) {
            for (t in tabs) {
                val id = ctx.v(t["id"]) as? String ?: ""
                val label = ctx.v(t["label"]) as? String ?: ""
                val badge = badgeText(ctx.v(t["badge"]))
                androidx.compose.material3.ListItem(
                    headlineContent = { Text(label) },
                    leadingContent = { Icon(if (id == selected) AdaptiveIcons.filled(t["icon"] as? String) else AdaptiveIcons.of(t["icon"] as? String), null) },
                    trailingContent = { if (badge != null) androidx.compose.material3.Badge { Text(badge) } else if (id == selected) Icon(AdaptiveIcons.of("check"), null, tint = MaterialTheme.colorScheme.primary) },
                    colors = ListItemDefaults.colors(containerColor = if (id == selected) MaterialTheme.colorScheme.secondaryContainer else Color.Transparent),
                    modifier = Modifier.padding(horizontal = 12.dp).clip(MaterialTheme.shapes.large).clickable { onPick(id) },
                )
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SheetBlock(b: Block, ctx: Ctx) {
    val p = palette()
    if (!Values.truthy(ctx.p(b, "presented"))) return
    val detents = (ctx.p(b, "detents") as? List<*>)?.filterIsInstance<String>() ?: listOf("large")
    val state = rememberModalBottomSheetState(skipPartiallyExpanded = "medium" !in detents)
    val title = ctx.str(b, "title")
    ModalBottomSheet(onDismissRequest = { ctx.run(b["onDismiss"]) }, sheetState = state, containerColor = p.surfaceContainerLow) {
        if (title != null) Text(title, color = p.onSurface, style = MaterialTheme.typography.titleLarge, modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp))
        b.block("body")?.let { RenderBlock(it, ctx, Modifier.fillMaxWidth()) }
    }
}

@Composable
fun AlertBlock(b: Block, ctx: Ctx) {
    val p = palette()
    if (!Values.truthy(ctx.p(b, "presented"))) return
    val buttons = (b["buttons"] as? List<*>)?.mapNotNull { it as? Map<*, *> }?.takeIf { it.isNotEmpty() } ?: listOf(mapOf("label" to "OK"))
    val cancel = buttons.firstOrNull { it["role"] == "cancel" }
    val others = buttons.filter { it !== cancel }
    val destructive = buttons.any { it["role"] == "destructive" }
    @Composable fun Btn(bt: Map<*, *>) {
        val role = bt["role"] as? String
        TextButton(onClick = { ctx.run(bt["action"]); if (bt["action"] == null) ctx.run(b["onDismiss"]) }) {
            Text(ctx.v(bt["label"])?.toString() ?: "OK", color = if (role == "destructive") p.error else p.primary)
        }
    }
    AlertDialog(
        onDismissRequest = { ctx.run(b["onDismiss"]) },
        icon = if (destructive) ({ Icon(AdaptiveIcons.of("warning"), null, tint = p.error) }) else null,
        title = { Text(ctx.str(b, "title") ?: "") },
        text = ctx.str(b, "message")?.let { { Text(it) } },
        confirmButton = { Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) { for (bt in others) Btn(bt) } },
        dismissButton = cancel?.let { { Btn(it) } },
    )
}
