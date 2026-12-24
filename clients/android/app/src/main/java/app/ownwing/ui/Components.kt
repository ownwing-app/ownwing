package app.ownwing.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.ownwing.ui.symbols.Sym

/** A card on the sheet: the ground's colour (`surfaceContainer`), 20 dp corners, 16 dp inside. */
@Composable
fun Card(modifier: Modifier = Modifier, onClick: (() -> Unit)? = null, content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier.fillMaxWidth().clip(MaterialTheme.shapes.largeIncreased).background(MaterialTheme.colorScheme.surfaceContainer)
            .let { if (onClick != null) it.clickable(onClick = onClick) else it }.padding(16.dp),
        content = content,
    )
}

/** A person: their initials on a circle in the room's soft colour; their [own] on the page's ink. */
@Composable
fun Avatar(name: String, size: Dp = 40.dp, own: Boolean = false) {
    val c = MaterialTheme.colorScheme
    val room = MaterialTheme.room
    val initials = name.split(' ', '-').filter { it.isNotBlank() }.take(2).joinToString("") { it.take(1).uppercase() }.ifEmpty { "?" }
    Box(Modifier.size(size).clip(CircleShape).background(if (own) room.ink else c.primaryContainer), contentAlignment = Alignment.Center) {
        // sized by the circle, not by the font scale: the letters must stay inside it
        Text(initials, color = if (own) room.onInk else c.onPrimaryContainer, style = MaterialTheme.typography.titleMedium, fontSize = with(LocalDensity.current) { (size * 0.38f).toSp() })
    }
}

/**
 * A leading icon tile for a content row (a file, a list): a 40 dp circle in `primaryContainer` with an
 * `onPrimaryContainer` glyph (24 dp); [container] and [content] pick another pair, [shape] a rounded square for a bigger tile.
 */
@Composable
fun IconTile(
    icon: ImageVector, size: Dp = 40.dp, container: Color = MaterialTheme.colorScheme.primaryContainer,
    content: Color = MaterialTheme.colorScheme.onPrimaryContainer, shape: Shape = CircleShape,
) {
    Box(Modifier.size(size).clip(shape).background(container), contentAlignment = Alignment.Center) {
        Icon(icon, null, tint = content, modifier = Modifier.size(if (size >= 40.dp) 24.dp else size * 0.6f))
    }
}

/** The plain leading glyph of a Settings sub-page row, 24 dp in `onSurfaceVariant`, no container. */
@Composable
fun PlainIcon(icon: ImageVector, tint: Color = MaterialTheme.colorScheme.onSurfaceVariant) {
    Box(Modifier.size(40.dp), contentAlignment = Alignment.Center) { Icon(icon, null, tint = tint, modifier = Modifier.size(24.dp)) }
}

/** A Settings row's icon: a 40 dp circle in the soft colour with a 24 dp glyph, or in a colour of the caller's own (a calendar's, an adaptive document's `iconColor`), whose [content] reads on [container]. */
@Composable
fun SettingsIcon(symbol: ImageVector, container: Color = MaterialTheme.colorScheme.primaryContainer, content: Color = MaterialTheme.colorScheme.onPrimaryContainer) =
    IconTile(symbol, container = container, content = content)

/** A Material 3 `Switch` with the check in its thumb when on, like Pixel's. */
@Composable
fun OwnWingSwitch(checked: Boolean, onCheckedChange: ((Boolean) -> Unit)?, modifier: Modifier = Modifier, enabled: Boolean = true) {
    Switch(
        checked, onCheckedChange, modifier, enabled = enabled,
        thumbContent = if (checked) ({ Icon(Sym.Check, null, Modifier.size(SwitchDefaults.IconSize)) }) else null,
    )
}

@Composable
fun VSpace(h: Dp) = Spacer(Modifier.height(h))

@Composable
fun HSpace(w: Dp) = Spacer(Modifier.width(w))

/** A sentence about what went wrong, on `errorContainer`. */
@Composable
fun ErrorBanner(text: String, modifier: Modifier = Modifier) {
    Text(
        text,
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onErrorContainer,
        modifier = modifier.fillMaxWidth().clip(MaterialTheme.shapes.medium).background(MaterialTheme.colorScheme.errorContainer).padding(14.dp),
    )
}

/** A screen or section that is loading: the expressive `LoadingIndicator` (the morphing shape), centred. */
@Composable
fun LoadingState(modifier: Modifier = Modifier) {
    Box(modifier.fillMaxWidth().padding(24.dp), contentAlignment = Alignment.Center) { LoadingIndicator() }
}

/** The main button of a form (sign-in): the paint, full width, 52 dp tall. */
@Composable
fun WideButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true) {
    Button(onClick, modifier.fillMaxWidth().heightIn(min = 52.dp), enabled = enabled) { Text(text) }
}
