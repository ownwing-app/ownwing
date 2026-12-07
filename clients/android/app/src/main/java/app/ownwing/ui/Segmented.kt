package app.ownwing.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.ToggleButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp

/**
 * The segmented control in Material 3 Expressive's idiom: a connected button group of toggle buttons, the chosen one
 * filled. The same measures as the web's and the iPhone's (ownwing-design tokens.md § The segmented control): 40 dp
 * tall, equal widths whatever the labels, labels centred on one line with 12 dp each side, the connected 2 dp gaps
 * in place of the iPhone's inset. [padding] is narrower only where four or more choices share a phone's header.
 */
@Composable
fun <T> OwnWingSegmented(
    options: List<Pair<T, String>>,
    selected: (T) -> Boolean,
    onPick: (T) -> Unit,
    modifier: Modifier = Modifier.fillMaxWidth(),
    padding: Dp = Space.md,
    style: TextStyle = MaterialTheme.typography.labelLarge,
    tag: ((T) -> String)? = null,
) {
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween)) {
        options.forEachIndexed { i, (value, label) ->
            ToggleButton(
                checked = selected(value), onCheckedChange = { onPick(value) },
                modifier = Modifier.weight(1f).heightIn(min = Metrics.segmentHeight)
                    .let { m -> tag?.let { m.testTag(it(value)) } ?: m }
                    .semantics { role = Role.RadioButton },
                shapes = when (i) {
                    0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                    options.lastIndex -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                    else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
                },
                contentPadding = PaddingValues(horizontal = padding),
            ) { Text(label, maxLines = 1, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center, style = style) }
        }
    }
}
