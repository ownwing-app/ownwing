package app.ownwing.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.material3.ButtonColors
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ButtonShapes
import androidx.compose.material3.ChipColors
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.FloatingToolbarColors
import androidx.compose.material3.FloatingToolbarDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.InputChipDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.ToggleButtonColors
import androidx.compose.material3.ToggleButtonDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.DialogProperties

/*
 * Material's own controls in the room's colours. Material fills them from `primary`, which here is the room's colour as
 * text; a filled control is the paint itself. Import these instead of the `material3` ones of the same name.
 */

/** A filled button: the paint, with what stands on it. */
@Composable
fun Button(
    onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, shapes: ButtonShapes = ButtonDefaults.shapes(),
    colors: ButtonColors = paintButtonColors(), contentPadding: PaddingValues = ButtonDefaults.ContentPadding, content: @Composable RowScope.() -> Unit,
) = androidx.compose.material3.Button(onClick, shapes, modifier, enabled, colors, contentPadding = contentPadding, content = content)

@Composable
fun paintButtonColors(): ButtonColors {
    val room = MaterialTheme.room
    val c = MaterialTheme.colorScheme
    return ButtonDefaults.buttonColors(room.paint, room.onPaint, c.surfaceContainerHigh, c.onSurfaceVariant)
}

/** The one button of a moment that stands on the paint: ink, 52 dp tall, at least 200 dp wide. */
@Composable
fun InkButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, icon: ImageVector? = null, enabled: Boolean = true) {
    val room = MaterialTheme.room
    Button(
        onClick, modifier.widthIn(min = 200.dp).heightIn(min = 52.dp), enabled,
        colors = ButtonDefaults.buttonColors(room.ink, room.onInk, room.ink.copy(alpha = 0.4f), room.onInk),
    ) {
        if (icon != null) { Icon(icon, null, Modifier.size(20.dp)); Spacer(Modifier.width(8.dp)) }
        Text(text)
    }
}

/** A choice among chips: the well, or the paint once chosen. */
@Composable
fun FilterChip(
    selected: Boolean, onClick: () -> Unit, label: @Composable () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true,
    leadingIcon: @Composable (() -> Unit)? = null, trailingIcon: @Composable (() -> Unit)? = null,
) {
    val room = MaterialTheme.room
    val c = MaterialTheme.colorScheme
    androidx.compose.material3.FilterChip(
        selected, onClick, label, modifier, enabled, leadingIcon, trailingIcon, shape = CircleShape, border = null,
        colors = FilterChipDefaults.filterChipColors(
            containerColor = c.surfaceContainerHigh, labelColor = c.onSurfaceVariant, iconColor = c.onSurfaceVariant,
            selectedContainerColor = room.paint, selectedLabelColor = room.onPaint, selectedLeadingIconColor = room.onPaint, selectedTrailingIconColor = room.onPaint,
        ),
    )
}

/** Something picked or typed (a tag, a person, a date): a pill on the well, soft once chosen. */
@Composable
fun InputChip(
    selected: Boolean, onClick: () -> Unit, label: @Composable () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true,
    leadingIcon: @Composable (() -> Unit)? = null, avatar: @Composable (() -> Unit)? = null, trailingIcon: @Composable (() -> Unit)? = null,
) {
    val c = MaterialTheme.colorScheme
    androidx.compose.material3.InputChip(
        selected, onClick, label, modifier, enabled, leadingIcon, avatar, trailingIcon, shape = CircleShape, border = null,
        colors = InputChipDefaults.inputChipColors(
            containerColor = c.surfaceContainerHigh, labelColor = c.onSurfaceVariant, leadingIconColor = c.onSurfaceVariant, trailingIconColor = c.onSurfaceVariant,
            selectedContainerColor = c.primaryContainer, selectedLabelColor = c.onPrimaryContainer, selectedLeadingIconColor = c.onPrimaryContainer, selectedTrailingIconColor = c.onPrimaryContainer,
        ),
    )
}

/** A small action or a tag among the words: the room's soft colour. */
@Composable
fun AssistChip(
    onClick: () -> Unit, label: @Composable () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true,
    leadingIcon: @Composable (() -> Unit)? = null, trailingIcon: @Composable (() -> Unit)? = null, colors: ChipColors = softChipColors(),
) = androidx.compose.material3.AssistChip(onClick, label, modifier, enabled, leadingIcon, trailingIcon, shape = CircleShape, colors = colors, border = null)

@Composable
fun softChipColors(): ChipColors {
    val c = MaterialTheme.colorScheme
    return AssistChipDefaults.assistChipColors(c.primaryContainer, c.onPrimaryContainer, c.onPrimaryContainer, c.onPrimaryContainer)
}

/** The connected toggle buttons (`OwnWingSegmented`, a toolbar's modes): the well, the chosen one the paint. */
@Composable
fun roomToggleColors(): ToggleButtonColors {
    val room = MaterialTheme.room
    val c = MaterialTheme.colorScheme
    return ToggleButtonDefaults.colors(
        containerColor = c.surfaceContainerHigh, contentColor = c.onSurfaceVariant, checkedContainerColor = room.paint, checkedContentColor = room.onPaint,
    )
}

/** Toggle buttons on a floating bar: clear, the chosen one the paint. */
@Composable
fun inkToggleColors(): ToggleButtonColors {
    val room = MaterialTheme.room
    return ToggleButtonDefaults.colors(containerColor = Color.Transparent, contentColor = room.onBar, checkedContainerColor = room.paint, checkedContentColor = room.onPaint)
}

/** The floating bar (a selection's actions, the note's tools): the bar's own dark colour, its button the room's bright one. */
@Composable
fun roomToolbarColors(): FloatingToolbarColors {
    val room = MaterialTheme.room
    return FloatingToolbarDefaults.standardFloatingToolbarColors(room.bar, room.onBar, room.piece, room.onPiece)
}

private val MenuShape = RoundedCornerShape(20.dp)

/** A menu on the sheet's colour, set off by its line and its shadow. */
@Composable
fun DropdownMenu(expanded: Boolean, onDismissRequest: () -> Unit, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    val c = MaterialTheme.colorScheme
    androidx.compose.material3.DropdownMenu(
        expanded, onDismissRequest, modifier, shape = MenuShape, containerColor = c.surface, border = BorderStroke(1.dp, c.outlineVariant), content = content,
    )
}

/** A dialog on the sheet's colour. */
@Composable
fun AlertDialog(
    onDismissRequest: () -> Unit, confirmButton: @Composable () -> Unit, modifier: Modifier = Modifier, dismissButton: @Composable (() -> Unit)? = null,
    icon: @Composable (() -> Unit)? = null, title: @Composable (() -> Unit)? = null, text: @Composable (() -> Unit)? = null, iconContentColor: Color = MaterialTheme.colorScheme.primary, properties: DialogProperties = DialogProperties(),
) {
    val c = MaterialTheme.colorScheme
    androidx.compose.material3.AlertDialog(
        onDismissRequest, confirmButton, modifier, dismissButton, icon, title, text, containerColor = c.surface, titleContentColor = c.onSurface, iconContentColor = iconContentColor, properties = properties,
    )
}

/** An amount that can't be counted (storage, an upload): a plain bar, [progress] from 0 to 1; null while nobody knows how far it is. */
@Composable
fun Meter(progress: Float?, modifier: Modifier = Modifier, track: Color = MaterialTheme.colorScheme.outlineVariant, color: Color = MaterialTheme.room.paint) {
    val bar = modifier.fillMaxWidth().height(12.dp).clip(CircleShape)
    if (progress == null) { LinearProgressIndicator(bar, color, track, StrokeCap.Round); return }
    val p = progress.coerceIn(0f, 1f)
    Box(bar.background(track).semantics { progressBarRangeInfo = ProgressBarRangeInfo(p, 0f..1f) }) {
        Box(Modifier.fillMaxHeight().fillMaxWidth(p).clip(CircleShape).background(color))
    }
}
