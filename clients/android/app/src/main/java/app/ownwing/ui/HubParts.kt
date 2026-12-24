package app.ownwing.ui

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.ownwing.ui.symbols.Sym

/*
 * Pieces of Home, Settings and the account sheet.
 */

/** A corner radius that springs from [rest] to [pressed] while [source] is pressed: the expressive shape morph on press. */
@Composable
fun rememberPressShape(source: MutableInteractionSource, rest: Dp, pressed: Dp = rest / 2): Shape {
    val down by source.collectIsPressedAsState()
    val r by animateDpAsState(if (down) pressed else rest, MaterialTheme.motionScheme.fastSpatialSpec(), label = "press-shape")
    return RoundedCornerShape(r.coerceAtLeast(0.dp))
}

/** A dialog confirming something that can't be undone: its icon, the [confirm] label in `error` when [destructive]. */
@Composable
fun ConfirmDialog(title: String, text: String, confirm: String, cancel: String, onConfirm: () -> Unit, onDismiss: () -> Unit, icon: ImageVector = Sym.Warning, destructive: Boolean = true) {
    val c = MaterialTheme.colorScheme
    AlertDialog(
        onDismissRequest = onDismiss,
        icon = { Icon(icon, null, tint = if (destructive) c.error else c.primary) },
        title = { Text(title, textAlign = TextAlign.Center) },
        text = { Text(text) },
        confirmButton = { TextButton(onClick = onConfirm) { Text(confirm, color = if (destructive) c.error else c.primary) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text(cancel) } },
    )
}
