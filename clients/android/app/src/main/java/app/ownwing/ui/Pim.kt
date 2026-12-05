package app.ownwing.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TimePickerDialog
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.app.AppModel
import app.ownwing.app.Nav
import app.ownwing.core.ModuleID
import app.ownwing.core.t
import app.ownwing.ui.symbols.Sym
import java.time.LocalDate
import java.time.LocalTime

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ButtonDefaults
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import kotlinx.coroutines.launch

/*
 * What Calendar, Reminders and Contacts share on screen: the top bar, the connection gate, form
 * rows, a colour picker, date and time pickers, and the sharing editor (the iPhone's Manage screens).
 */

val SWATCHES = listOf("#ff3b30", "#ff9500", "#ffcc00", "#34c759", "#00c7be", "#0a84ff", "#5e5ce6", "#af52de", "#ff2d55", "#8e8e93")

/** `#rrggbb` → a colour; grey when it isn't one. */
fun parseHex(hex: String?, fallback: Color = Color(0xFF8E8E93)): Color {
    val v = hex?.removePrefix("#")?.takeIf { it.length == 6 }?.toLongOrNull(16) ?: return fallback
    return Color(0xFF000000 or v)
}

/** A pushed screen's title row: back, the title, and actions on the right ([PushedTopBar]). */
@Composable
fun PimBar(title: String, onBack: (() -> Unit)?, actions: @Composable RowScope.() -> Unit = {}) = PushedTopBar(title, onBack, actions = actions)

/** A module's screens once it is connected; until then its connection (or why it isn't). */
@Composable
fun ModuleGate(app: AppModel, module: ModuleID, nav: Nav, content: @Composable () -> Unit) {
    if (app.connected[module] == true) {
        content()
        return
    }
    Column(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface).safeDrawingPadding(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        PimBar(module.title, nav.pop)
        val err = app.connectErrors[module]
        if (err != null) ErrorBanner(err, Modifier.padding(horizontal = 16.dp)) else LoadingState()
    }
}

/** A scrolling form. */
@Composable
fun FormColumn(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 8.dp)) { content() }
}

/** A text field in a tile of a segmented group: an M3 `OutlinedTextField`, 12 dp inside the tile, with an optional leading [icon] ([PlainIcon]) in the gutter. */
@Composable
fun PimField(
    value: String, onChange: (String) -> Unit, label: String, modifier: Modifier = Modifier,
    singleLine: Boolean = true, keyboard: KeyboardType = KeyboardType.Text, minLines: Int = 1, icon: ImageVector? = null,
) {
    OwnWingTile {
        Row(Modifier.padding(start = if (icon != null) 4.dp else 0.dp), verticalAlignment = Alignment.Top) {
            if (icon != null) Box(Modifier.padding(top = 16.dp)) { PlainIcon(icon) }
            OutlinedTextField(
                value, onChange, modifier = modifier.weight(1f, fill = true).padding(horizontal = 12.dp, vertical = 8.dp), label = { Text(label) },
                singleLine = singleLine, minLines = minLines, keyboardOptions = KeyboardOptions(keyboardType = keyboard),
                shape = MaterialTheme.shapes.large,
            )
        }
    }
}

/**
 * A flat form section, as in Google Contacts' editor: a [PlainIcon] glyph in the 40 dp gutter on the first row (an empty gutter
 * when [icon] is null, so fields line up), then the fields on the page's own `surface`.
 */
@Composable
fun FormSection(icon: ImageVector?, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Row(modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.Top) {
        Box(Modifier.padding(top = 8.dp, end = 12.dp).size(40.dp)) { if (icon != null) PlainIcon(icon) }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp), content = content)
    }
}

/** An outlined field on the page's surface ([FormSection]'s content). */
@Composable
fun FlatField(
    value: String, onChange: (String) -> Unit, label: String, modifier: Modifier = Modifier,
    singleLine: Boolean = true, keyboard: KeyboardType = KeyboardType.Text, minLines: Int = 1, trailing: (@Composable () -> Unit)? = null,
) {
    OutlinedTextField(
        value, onChange, modifier = modifier.fillMaxWidth(), label = { Text(label) }, singleLine = singleLine, minLines = minLines,
        keyboardOptions = KeyboardOptions(keyboardType = keyboard), shape = MaterialTheme.shapes.large, trailingIcon = trailing,
    )
}

/** "Add phone": a text button with a 20 dp plus. */
@Composable
fun AddTextButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    TextButton(onClick, modifier, contentPadding = ButtonDefaults.TextButtonWithIconContentPadding) {
        Icon(Sym.Add, null, Modifier.size(ButtonDefaults.IconSize))
        Spacer(Modifier.width(ButtonDefaults.IconSpacing))
        Text(text)
    }
}

/**
 * A fast-scroll thumb on a list's end edge, like Google Contacts': it fades in while the list scrolls, and dragging it
 * scrolls the whole list, with a bubble beside it showing what [label] says about the first visible item (a letter).
 */
@Composable
fun FastScrollThumb(state: LazyListState, label: (firstVisibleIndex: Int) -> String?, modifier: Modifier = Modifier, previewDragging: Boolean = false) {
    val p = MaterialTheme.colorScheme
    val scope = rememberCoroutineScope()
    var dragging by remember { mutableStateOf(previewDragging) }
    var trackPx by remember { mutableIntStateOf(0) }
    val total = state.layoutInfo.totalItemsCount
    val shown = state.layoutInfo.visibleItemsInfo.size
    val scrollable = total > shown && (previewDragging || state.canScrollForward || state.canScrollBackward)
    val fraction = if (total <= shown) 0f else (state.firstVisibleItemIndex.toFloat() / (total - shown).coerceAtLeast(1)).coerceIn(0f, 1f)
    val animated by animateFloatAsState(if (scrollable && (dragging || state.isScrollInProgress)) 1f else 0f, tween(if (dragging || state.isScrollInProgress) 100 else 600, delayMillis = if (dragging || state.isScrollInProgress) 0 else 800), label = "thumb")
    val alpha = if (previewDragging) 1f else animated
    val thumbH = 56.dp
    val density = LocalDensity.current
    val thumbPx = with(density) { thumbH.roundToPx() }
    fun jump(y: Float) {
        val f = ((y - thumbPx / 2f) / (trackPx - thumbPx).coerceAtLeast(1)).coerceIn(0f, 1f)
        scope.launch { state.scrollToItem((f * (total - 1)).toInt().coerceIn(0, (total - 1).coerceAtLeast(0))) }
    }
    Box(
        modifier.fillMaxHeight().width(32.dp).onSizeChanged { trackPx = it.height }
            .pointerInput(total) {
                detectVerticalDragGestures(onDragStart = { dragging = true; jump(it.y) }, onDragEnd = { dragging = false }, onDragCancel = { dragging = false }) { c, _ -> c.consume(); jump(c.position.y) }
            },
    ) {
        if (alpha > 0.01f) {
            val y = (fraction * (trackPx - thumbPx).coerceAtLeast(0)).toInt()
            Box(Modifier.offset { IntOffset(0, y) }.graphicsLayer { this.alpha = alpha }.align(Alignment.TopEnd).padding(end = 4.dp).width(if (dragging) 12.dp else 6.dp).height(thumbH).clip(CircleShape).background(if (dragging) p.primary else p.outline))
            if (dragging) label(state.firstVisibleItemIndex)?.let { letter ->
                Box(
                    Modifier.offset { IntOffset(-with(density) { 32.dp.roundToPx() }, y - (with(density) { 28.dp.roundToPx() } - thumbPx / 2)) }.align(Alignment.TopEnd).size(56.dp).clip(RoundedCornerShape(topStart = 28.dp, bottomStart = 28.dp, topEnd = 28.dp, bottomEnd = 4.dp)).background(p.primaryContainer),
                    contentAlignment = Alignment.Center,
                ) { Text(letter, color = p.onPrimaryContainer, style = MaterialTheme.typography.headlineSmall) }
            }
        }
    }
}

@Composable
fun SwitchRow(title: String, checked: Boolean, onChange: (Boolean) -> Unit, icon: (@Composable () -> Unit)? = null) {
    OwnWingRow(title, icon = icon, onClick = { onChange(!checked) }, trailing = { OwnWingSwitch(checked, onChange) })
}

/** A row that opens a drop-down of choices: (value, label) pairs. */
@Composable
fun ChoiceRow(title: String, current: String, options: List<Pair<String, String>>, onPick: (String) -> Unit, icon: (@Composable () -> Unit)? = null) {
    var open by remember { mutableStateOf(false) }
    Box {
        OwnWingRow(title, icon = icon, value = options.firstOrNull { it.first == current }?.second ?: current, onClick = { open = true })
        DropdownMenu(open, { open = false }) {
            options.forEach { (v, label) -> DropdownMenuItem({ Text(label) }, { onPick(v); open = false }, trailingIcon = { if (v == current) Icon(Sym.Check, null) }) }
        }
    }
}

@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
fun SwatchPicker(selected: String, onPick: (String) -> Unit) {
    val ring = MaterialTheme.colorScheme.onSurface
    OwnWingTile {
        androidx.compose.foundation.layout.FlowRow(Modifier.padding(16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            SWATCHES.forEach { hex ->
                val on = hex.equals(selected, ignoreCase = true)
                Box(
                    Modifier.size(44.dp).clip(CircleShape).background(parseHex(hex)).let { if (on) it.border(3.dp, ring, CircleShape) else it }.clickable { onPick(hex) },
                    contentAlignment = Alignment.Center,
                ) { if (on) Icon(Sym.Check, null, tint = Color.White, modifier = Modifier.size(22.dp)) }
            }
        }
    }
}

@Composable
fun ConfirmDialog(title: String, message: String? = null, confirm: String, danger: Boolean = false, onConfirm: () -> Unit, onDismiss: () -> Unit) {
    val p = MaterialTheme.colorScheme
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) }, text = message?.let { { Text(it) } },
        confirmButton = { TextButton({ onConfirm(); onDismiss() }) { Text(confirm, color = if (danger) p.error else p.primary) } },
        dismissButton = { TextButton(onDismiss) { Text(t("android.pim.cancel", "Cancel")) } },
    )
}

/** A choice between a few buttons (This event / All events). */
@Composable
fun ChooseDialog(title: String, choices: List<Pair<String, () -> Unit>>, onDismiss: () -> Unit) {
    val p = MaterialTheme.colorScheme
    AlertDialog(
        onDismissRequest = onDismiss, title = { Text(title) },
        text = { Column { choices.forEach { (label, go) -> TextButton({ go(); onDismiss() }, Modifier.fillMaxWidth()) { Text(label, color = p.primary) } } } },
        confirmButton = {}, dismissButton = { TextButton(onDismiss) { Text(t("android.pim.cancel", "Cancel")) } },
    )
}

/**
 * The M3 date and time pickers (`DatePickerDialog`, `TimePickerDialog` with the dial), opened from a click:
 * call [Pickers.date] or [Pickers.time]; the dialogs draw themselves wherever `rememberPickers()` was called.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun rememberPickers(): Pickers {
    val pickers = remember { Pickers() }
    pickers.date?.let { req ->
        val zone = java.time.ZoneOffset.UTC
        val state = rememberDatePickerState(initialSelectedDateMillis = req.initial.atStartOfDay(zone).toInstant().toEpochMilli())
        DatePickerDialog(
            onDismissRequest = { pickers.date = null },
            confirmButton = {
                TextButton({
                    state.selectedDateMillis?.let { req.onPick(java.time.Instant.ofEpochMilli(it).atZone(zone).toLocalDate()) }
                    pickers.date = null
                }) { Text(t("android.pim.ok", "OK")) }
            },
            dismissButton = { TextButton({ pickers.date = null }) { Text(t("android.pim.cancel", "Cancel")) } },
        ) { DatePicker(state) }
    }
    pickers.time?.let { req ->
        val state = rememberTimePickerState(req.initial.hour, req.initial.minute, android.text.format.DateFormat.is24HourFormat(LocalContext.current))
        TimePickerDialog(
            title = { Text(t("android.pim.select_time", "Select time")) },
            onDismissRequest = { pickers.time = null },
            confirmButton = { TextButton({ req.onPick(LocalTime.of(state.hour, state.minute)); pickers.time = null }) { Text(t("android.pim.ok", "OK")) } },
            dismissButton = { TextButton({ pickers.time = null }) { Text(t("android.pim.cancel", "Cancel")) } },
        ) { TimePicker(state) }
    }
    return pickers
}

class Pickers {
    internal class DateRequest(val initial: LocalDate, val onPick: (LocalDate) -> Unit)
    internal class TimeRequest(val initial: LocalTime, val onPick: (LocalTime) -> Unit)
    internal var date by mutableStateOf<DateRequest?>(null)
    internal var time by mutableStateOf<TimeRequest?>(null)

    fun date(initial: LocalDate, onPick: (LocalDate) -> Unit) { date = DateRequest(initial, onPick) }
    fun time(initial: LocalTime, onPick: (LocalTime) -> Unit) { time = TimeRequest(initial, onPick) }
}

/** A person someone may share with. */
data class ShareTarget(val sub: String, val name: String)

/** One share: "person" or "family", and `viewer` or `editor`. */
data class ShareEntry(val kind: String, val sub: String, val role: String)

/**
 * Who something (a calendar, a list, an address book) is shared with: the family, and each person,
 * as a viewer or an editor, or not at all. Calls [onSave] with the whole list.
 */
@Composable
fun SharingEditor(title: String, people: List<ShareTarget>, current: List<ShareEntry>, allowFamily: Boolean, onSave: (List<ShareEntry>) -> Unit, onBack: () -> Unit) {
    val p = MaterialTheme.colorScheme
    var entries by remember { mutableStateOf(current) }
    fun roleOf(kind: String, sub: String) = entries.firstOrNull { it.kind == kind && it.sub == sub }?.role ?: "none"
    fun set(kind: String, sub: String, role: String) {
        entries = entries.filterNot { it.kind == kind && it.sub == sub } + if (role == "none") emptyList() else listOf(ShareEntry(kind, sub, role))
    }
    val roles = listOf("none" to t("android.pim.share.not_shared", "Not shared"), "viewer" to t("android.pim.share.viewer", "Can view"), "editor" to t("android.pim.share.editor", "Can edit"))
    Column(Modifier.fillMaxSize().background(p.surface).safeDrawingPadding()) {
        PimBar(title, onBack) { TextButton({ onSave(entries) }) { Text(t("android.pim.save", "Save"), color = p.primary, fontWeight = FontWeight.SemiBold) } }
        FormColumn {
            if (allowFamily) OwnWingGroup(footer = t("android.pim.share.family_footer", "The whole family sees it.")) {
                ChoiceRow(t("android.pim.share.family", "Family"), roleOf("family", ""), roles, { set("family", "", it) })
            }
            OwnWingGroup(header = t("android.pim.share.people", "People")) {
                if (people.isEmpty()) Text(t("android.pim.share.nobody", "No one else is here yet."), color = p.onSurfaceVariant, modifier = Modifier.padding(16.dp))
                people.forEachIndexed { i, who ->
                    ChoiceRow(who.name, roleOf("person", who.sub), roles, { set("person", who.sub, it) })
                }
            }
        }
    }
}

@Composable
fun Divider() = HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)

/** A small heading above a block of controls ([SectionHeader]). */
@Composable
fun SectionLabel(text: String) = SectionHeader(text)

/** A coloured dot, as a calendar's or a list's. */
@Composable
fun Dot(color: Color, size: androidx.compose.ui.unit.Dp = 12.dp) {
    Box(Modifier.size(size).clip(CircleShape).background(color))
}

@Composable
fun RowScope.Grow() = Box(Modifier.weight(1f))


/** A pushed screen's page: `surface`, padded by the system bars and the keyboard (root screens use a `Scaffold` and its bars instead). */
@Composable
fun PimPage(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Box(modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface).safeDrawingPadding()) { content() }
}

/** The editor's one main action in its top bar: a filled `Button` ("Save"), 8 dp from the edge. */
@Composable
fun SaveAction(text: String, onClick: () -> Unit, enabled: Boolean = true) {
    Button(onClick, enabled = enabled, modifier = Modifier.padding(end = 8.dp)) { Text(text) }
}
