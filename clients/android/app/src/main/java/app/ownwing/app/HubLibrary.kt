package app.ownwing.app

import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.ripple
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.core.NotificationsRules
import app.ownwing.core.t
import app.ownwing.ui.room
import app.ownwing.ui.symbols.Sym

/** An app in the library: its [mark] (drawn at the size asked), its [unread] notifications, [dimmed] while it can't be used yet (it still opens). */
class HubApp(val key: String, val name: String, val mark: @Composable (Dp) -> Unit, val unread: Int = 0, val dimmed: Boolean = false, val open: () -> Unit)

/**
 * The app library: every app as its logo with its name under it, the logos of a row standing from edge to edge, in line with
 * the heading; `Add an app` at the heading's end. [arrive] moves a logo as it lands.
 */
@Composable
fun HubLibrary(apps: List<HubApp>, onAdd: () -> Unit, emptyText: String?, wide: Boolean, modifier: Modifier = Modifier, arrive: (Int) -> Modifier = { Modifier }) {
    Column(modifier.testTag("hub.library")) {
        HubHeading(t("android.hub.apps", "Your apps")) {
            FilledTonalButton(onAdd, shapes = ButtonDefaults.shapes(), contentPadding = ButtonDefaults.ButtonWithIconContentPadding, modifier = Modifier.testTag("hub.add")) {
                Icon(Sym.Add, null, Modifier.size(ButtonDefaults.IconSize))
                Spacer(Modifier.width(ButtonDefaults.IconSpacing))
                Text(t("android.hub.add_app", "Add an app"))
            }
        }
        if (emptyText != null) Text(emptyText, style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp, bottom = 12.dp))
        val scale = LocalDensity.current.fontScale
        BoxWithConstraints(Modifier.fillMaxWidth().padding(top = 8.dp)) {
            val logo = if (wide) 88.dp else 64.dp
            // a name may be wider than its logo by this much on each side
            val spare = if (wide) 18.dp else 8.dp
            val phone = !wide && maxWidth < 560.dp
            // large text gives the names more room: three a row, then two
            val cols = when {
                !phone -> ((maxWidth + spare * 2) / (logo + spare * 2 * scale.coerceAtLeast(1f))).toInt().coerceAtLeast(2)
                scale >= 1.8f -> 2
                scale >= 1.3f -> 3
                else -> 4
            }
            // the first and the last logo in line with the heading; with large text each in the middle of its share
            val shares = phone && cols < 4
            val gap = if (shares) 0.dp else (maxWidth - logo * cols) / (cols - 1)
            val cell = if (shares) maxWidth / cols else logo
            val name = if (shares) cell - 8.dp else logo + minOf(gap - 4.dp, spare * 2)
            Column(verticalArrangement = Arrangement.spacedBy(if (wide) 28.dp else 18.dp)) {
                apps.chunked(cols).forEachIndexed { r, row ->
                    Row(horizontalArrangement = Arrangement.spacedBy(gap)) {
                        row.forEachIndexed { i, app -> LibraryApp(app, logo, name, wide, Modifier.width(cell).then(arrive(r * cols + i))) }
                    }
                }
            }
        }
    }
}

@Composable
private fun LibraryApp(app: HubApp, logo: Dp, name: Dp, wide: Boolean, modifier: Modifier) {
    val source = remember { MutableInteractionSource() }
    val down by source.collectIsPressedAsState()
    val scale by animateFloatAsState(if (down) 0.92f else 1f, MaterialTheme.motionScheme.fastSpatialSpec(), label = "logo-press")
    val c = MaterialTheme.colorScheme
    val spoken = if (app.unread > 0) t("android.hub.app_unread", "{app}, {count} unread", mapOf("app" to app.name, "count" to app.unread)) else app.name
    Column(
        modifier.clickable(source, ripple(bounded = false, radius = logo * 0.75f), role = Role.Button, onClick = app.open).semantics(mergeDescendants = true) { contentDescription = spoken }.testTag("hub.tile.${app.key}"),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(if (wide) 12.dp else 7.dp),
    ) {
        Box(Modifier.size(logo).graphicsLayer { scaleX = scale; scaleY = scale }) {
            Box(Modifier.alpha(if (app.dimmed) 0.4f else 1f)) { app.mark(logo) }
            NotificationsRules.badge(app.unread)?.let { n ->
                val room = MaterialTheme.room
                // an ink disc with the sheet's colour around it, over the logo's top corner
                Box(
                    Modifier.align(Alignment.TopEnd).offset(x = 7.dp, y = (-7).dp).clip(CircleShape).background(c.surface).padding(2.dp).clip(CircleShape).background(room.ink)
                        .heightIn(min = 22.dp).widthIn(min = 22.dp).padding(horizontal = 5.dp).clearAndSetSemantics {},
                    contentAlignment = Alignment.Center,
                ) {
                    // a count on a picture keeps its size, as the picture does; it is read aloud with the name
                    val size = with(LocalDensity.current) { 12.dp.toSp() }
                    Text(n, style = MaterialTheme.typography.labelMedium.copy(fontSize = size, lineHeight = size * 1.3f), color = room.onInk, maxLines = 1)
                }
            }
        }
        Text(
            app.name, style = MaterialTheme.typography.titleSmall.copy(fontSize = if (wide) 16.sp else 13.sp, lineHeight = if (wide) 20.sp else 16.sp),
            color = c.onSurface, textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.requiredWidth(name).clearAndSetSemantics {},
        )
    }
}
