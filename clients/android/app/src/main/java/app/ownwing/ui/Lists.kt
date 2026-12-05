package app.ownwing.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

/** The corner of a segmented list's rows where they touch each other (the group's outer corners are 20 dp). */
private val InnerCorner = RoundedCornerShape(4.dp)
private val OuterCorner = RoundedCornerShape(20.dp)

/** The shape of one tile of a segmented list that is drawn on its own (a lazy list): 20 dp on the group's outer corners, 4 dp between tiles. */
fun segmentShape(first: Boolean, last: Boolean): Shape = RoundedCornerShape(
    topStart = if (first) 20.dp else 4.dp, topEnd = if (first) 20.dp else 4.dp,
    bottomStart = if (last) 20.dp else 4.dp, bottomEnd = if (last) 20.dp else 4.dp,
)

/**
 * A segmented list (Android 16 Settings): [header] in `titleSmall` `primary` above, rows as tiles 2 dp apart,
 * the group's outer corners 20 dp and the inner ones 4 dp, an optional [footer] note under it.
 * Put [OwnWingRow]s (or an [OwnWingTile] around anything else) in [content].
 */
@Composable
fun OwnWingGroup(header: String? = null, footer: String? = null, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(modifier.fillMaxWidth().padding(bottom = Metrics.groupGap)) {
        if (header != null) SectionHeader(header)
        Column(Modifier.fillMaxWidth().clip(OuterCorner), verticalArrangement = Arrangement.spacedBy(2.dp), content = content)
        if (footer != null) Text(footer, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(start = 16.dp, end = 16.dp, top = 8.dp))
    }
}

/** A section header: `titleSmall` in `primary`, above a group or a list. */
@Composable
fun SectionHeader(text: String, modifier: Modifier = Modifier) {
    Text(text, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary, modifier = modifier.padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 8.dp))
}

/**
 * One tile of a segmented list around any content (a text field, a colour picker): the shape and colour of an [OwnWingRow].
 * [shape] and [container] are for a list drawn tile by tile (see [segmentShape]); a plain list passes a transparent container.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun OwnWingTile(
    modifier: Modifier = Modifier, onClick: (() -> Unit)? = null,
    shape: Shape = InnerCorner, container: Color = MaterialTheme.colorScheme.surfaceContainer, onLongClick: (() -> Unit)? = null,
    content: @Composable () -> Unit,
) {
    Box(
        modifier.fillMaxWidth().clip(shape).background(container)
            .let { if (onClick != null || onLongClick != null) it.combinedClickable(onClick = onClick ?: {}, onLongClick = onLongClick) else it },
    ) { content() }
}

/**
 * A row of a segmented list: an optional leading icon tile ([icon]: [IconTile] or [SettingsIcon]), [title] in
 * `bodyLarge`, [supporting] text in `bodyMedium` `onSurfaceVariant`, a trailing [value] or [trailing] control
 * (a `Switch`, a badge, an `IconButton`). No chevron: the ripple says it opens. 56 dp tall, taller with supporting text.
 * [content] replaces the title and supporting text (the adaptive renderer's `row.content`); [shape] and [container] as in [OwnWingTile].
 */
@Composable
fun OwnWingRow(
    title: String,
    value: String? = null,
    supporting: String? = null,
    icon: (@Composable () -> Unit)? = null,
    titleColor: Color? = null,
    onClick: (() -> Unit)? = null,
    trailing: (@Composable () -> Unit)? = null,
    modifier: Modifier = Modifier,
    onLongClick: (() -> Unit)? = null,
    shape: Shape = InnerCorner,
    container: Color = MaterialTheme.colorScheme.surfaceContainer,
    content: (@Composable () -> Unit)? = null,
) {
    val c = MaterialTheme.colorScheme
    OwnWingTile(modifier, onClick, shape, container, onLongClick) {
        Row(
            Modifier.fillMaxWidth().heightIn(min = if (supporting != null) 72.dp else 56.dp).padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            if (icon != null) icon()
            if (content != null) Box(Modifier.weight(1f)) { content() }
            else Column(Modifier.weight(1f)) {
                Text(title, style = MaterialTheme.typography.bodyLarge, color = titleColor ?: c.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis)
                if (supporting != null) Text(supporting, style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant, maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
            // a long value gives way before the title does
            if (value != null) Text(value, style = MaterialTheme.typography.bodyLarge, color = c.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.widthIn(max = 180.dp))
            if (trailing != null) trailing()
        }
    }
}
