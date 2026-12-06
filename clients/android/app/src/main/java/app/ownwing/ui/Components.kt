package app.ownwing.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.R
import app.ownwing.core.ModuleID
import app.ownwing.ui.symbols.Sym

/** A tonal card: `surfaceContainer`, the `large` shape, 16 dp inside. */
@Composable
fun Card(modifier: Modifier = Modifier, onClick: (() -> Unit)? = null, content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier.fillMaxWidth().clip(MaterialTheme.shapes.large).background(MaterialTheme.colorScheme.surfaceContainer)
            .let { if (onClick != null) it.clickable(onClick = onClick) else it }.padding(16.dp),
        content = content,
    )
}

/**
 * An app mark drawn as an Android adaptive icon: a full-bleed [Brush] clipped to a circle (Pixel's default
 * launcher mask) with the glyph inside the safe zone ([glyphScale] of the tile, 0.82: it never touches the edge).
 */
@Composable
private fun AdaptiveMark(size: Dp, brush: Brush, modifier: Modifier = Modifier, shape: Shape = CircleShape, glyph: @Composable BoxScope.() -> Unit) {
    Box(modifier.size(size).clip(shape).background(brush), contentAlignment = Alignment.Center, content = glyph)
}

/** The share of a mark's tile its glyph spans: the adaptive icon's safe zone (the 120-unit marks leave 10 % around their glyph already). */
private const val GlyphScale = 0.82f

/** OwnWing's own mark: the blue adaptive-icon circle with the cloud and the wing (docs/brand/ownwing-icon.svg). */
@Composable
fun OwnWingMark(size: Dp = 34.dp) {
    AdaptiveMark(size, Brush.verticalGradient(listOf(Color(0xFF4A94FF), Color(0xFF1060F0)))) {
        Image(painterResource(R.drawable.ownwing_glyph), null, modifier = Modifier.fillMaxSize(GlyphScale))
    }
}

/**
 * A core module's mark in the OwnWing family (docs/brand/<app>-mark.svg): its own gradient, lighter at the top,
 * clipped to a circle like an Android launcher icon ([squircle]: the family's rounded square, on Home), and its glyph (drawable/mark_<app>.xml from
 * docs/brand/tools/marks.py, clients/android/scripts/icons.py).
 */
@Composable
fun ModuleMark(m: ModuleID, size: Dp = 40.dp, squircle: Boolean = false) {
    val (top, bottom, glyph) = when (m) {
        ModuleID.PHOTOS -> Triple(0xFFFFD54A, 0xFFFF9F0A, R.drawable.mark_photos)
        ModuleID.FILES -> Triple(0xFF8A93FF, 0xFF4B57F0, R.drawable.mark_files)
        ModuleID.NOTES -> Triple(0xFFFFA05C, 0xFFF2711C, R.drawable.mark_notes)
        ModuleID.CALENDAR -> Triple(0xFFFF7A6B, 0xFFE5383B, R.drawable.mark_calendar)
        ModuleID.REMINDERS -> Triple(0xFF4FD8C4, 0xFF0FA394, R.drawable.mark_reminders)
        ModuleID.CONTACTS -> Triple(0xFFA6B4CA, 0xFF5A6A84, R.drawable.mark_contacts)
    }
    // Home draws the family's own squircle (the web's and the iPhone's), whose 120-unit glyph already leaves its margin
    AdaptiveMark(size, Brush.verticalGradient(listOf(Color(top), Color(bottom))), shape = if (squircle) Squircle else CircleShape) {
        Image(painterResource(glyph), null, modifier = Modifier.fillMaxSize(if (squircle) 1f else GlyphScale))
    }
}

/** An app's mark in the OwnWing family (a web app or an extension): its gradient in a circle, a white glyph or its first letter. */
@Composable
fun AppMark(look: ModuleLook, icon: ImageVector?, letter: String = "", size: Dp = 40.dp) {
    AdaptiveMark(size, Brush.verticalGradient(listOf(look.accent, look.accent2))) {
        if (icon != null) Icon(icon, null, tint = look.accentInk, modifier = Modifier.size(size * 0.46f))
        else Text(letter.take(1).uppercase(), color = look.accentInk, fontWeight = FontWeight.Bold, fontSize = (size.value * 0.4f).sp)
    }
}

/**
 * A person: initials on a circle in one of the scheme's container colours (primary, secondary or tertiary,
 * picked by [seed], the id, as on the web and the iPhone), `titleMedium`-weight letters.
 */
@Composable
fun Avatar(name: String, seed: String, size: Dp = 40.dp, shape: Shape = CircleShape, own: Boolean = false) {
    val c = MaterialTheme.colorScheme
    // [own]: the person's own avatar on Home, in the accent with white initials (the web's `.avatar.me`, the iPhone's); in dark
    // the scheme's primary is a pale tone, so the brand blue there is primaryContainer (Fidelity keeps the seed in it)
    val (bg, fg) = if (own) (if (c.isDark) c.primaryContainer to c.onPrimaryContainer else c.primary to c.onPrimary) else when ((seed.hashCode() and 0x7fffffff) % 3) {
        0 -> c.primaryContainer to c.onPrimaryContainer
        1 -> c.tertiaryContainer to c.onTertiaryContainer
        else -> c.secondaryContainer to c.onSecondaryContainer
    }
    val initials = name.split(' ', '-').filter { it.isNotBlank() }.take(2).joinToString("") { it.take(1).uppercase() }.ifEmpty { "?" }
    Box(Modifier.size(size).clip(shape).background(bg), contentAlignment = Alignment.Center) {
        // sized by the circle, not by the font scale: the letters must stay inside it
        Text(initials, color = fg, style = MaterialTheme.typography.titleMedium, fontSize = with(LocalDensity.current) { (size * 0.4f).toSp() })
    }
}

/**
 * A leading icon tile for a content row (a file, a list): a 40 dp circle in `primaryContainer` with an
 * `onPrimaryContainer` glyph (24 dp); [container] and [content] pick another tonal pair, [shape] the M3 `large` shape for a bigger tile.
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

/** The plain leading glyph of a Settings sub-page row, as in Android 16: 24 dp in `onSurfaceVariant`, no container. */
@Composable
fun PlainIcon(icon: ImageVector, tint: Color = MaterialTheme.colorScheme.onSurfaceVariant) {
    Box(Modifier.size(40.dp), contentAlignment = Alignment.Center) { Icon(icon, null, tint = tint, modifier = Modifier.size(24.dp)) }
}

/** A Settings row's icon, as in Android 16 Settings: a 40 dp circle tinted by [hue] with a 24 dp outline glyph in its on-colour. */
@Composable
fun SettingsIcon(symbol: ImageVector, hue: SettingsHue) {
    val (container, content) = hue.colors()
    SettingsIcon(symbol, container, content)
}

/** [SettingsIcon] in a colour of the caller's own (a calendar's, an adaptive document's `iconColor`): pass an on-colour that reads on [container]. */
@Composable
fun SettingsIcon(symbol: ImageVector, container: Color, content: Color) {
    Box(Modifier.size(40.dp).clip(CircleShape).background(container), contentAlignment = Alignment.Center) {
        Icon(symbol, null, tint = content, modifier = Modifier.size(24.dp))
    }
}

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

/**
 * Nothing here yet: a 112 dp [MaterialShapes] shape (`Cookie9Sided` unless [shape] says otherwise) on
 * `secondaryContainer` with the [icon], a `headlineSmall` [title], a `bodyMedium` [text] and an optional tonal action.
 */
@Composable
fun EmptyState(
    icon: ImageVector, title: String, text: String? = null, modifier: Modifier = Modifier,
    shape: Shape? = null,
    action: Pair<String, () -> Unit>? = null,
) {
    val c = MaterialTheme.colorScheme
    Column(modifier.fillMaxWidth().padding(32.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically)) {
        Box(Modifier.size(112.dp).clip(shape ?: MaterialShapes.Cookie9Sided.toShape()).background(c.secondaryContainer), contentAlignment = Alignment.Center) {
            Icon(icon, null, tint = c.onSecondaryContainer, modifier = Modifier.size(48.dp))
        }
        Text(title, style = MaterialTheme.typography.headlineSmall, color = c.onSurface, textAlign = TextAlign.Center)
        if (text != null) Text(text, style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant, textAlign = TextAlign.Center)
        if (action != null) FilledTonalButton(action.second) { Text(action.first) }
    }
}

/** A screen or section that is loading: the expressive `LoadingIndicator` (the morphing shape), centred. */
@Composable
fun LoadingState(modifier: Modifier = Modifier) {
    Box(modifier.fillMaxWidth().padding(24.dp), contentAlignment = Alignment.Center) { LoadingIndicator() }
}

/** A full-width `Button` of the sign-in and lock screens (`ButtonDefaults.MediumContainerHeight`). */
@Composable
fun WideButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true) {
    Button(onClick, modifier.fillMaxWidth(), enabled = enabled) { Text(text) }
}
