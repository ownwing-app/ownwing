package app.ownwing.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.ToggleButton
import androidx.compose.material3.ToggleButtonShapes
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
import androidx.compose.ui.unit.dp

/** A cell that isn't chosen. */
private val Cell = RoundedCornerShape(10.dp)

/**
 * The segmented control: separate cells 4 dp apart on the well, the chosen one a pill of the paint. 44 dp tall, equal
 * widths whatever the labels, labels centred on one line with 12 dp each side. [padding] is narrower only where four or
 * more choices share a phone's header.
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
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        options.forEach { (value, label) ->
            ToggleButton(
                checked = selected(value), onCheckedChange = { onPick(value) },
                modifier = Modifier.weight(1f).heightIn(min = Metrics.segmentHeight)
                    .let { m -> tag?.let { m.testTag(it(value)) } ?: m }
                    .semantics { role = Role.RadioButton },
                shapes = ToggleButtonShapes(Cell, Cell, CircleShape), colors = roomToggleColors(),
                contentPadding = PaddingValues(horizontal = padding),
            ) { Text(label, maxLines = 1, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center, style = style) }
        }
    }
}
