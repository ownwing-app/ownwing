package app.ownwing.ui

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.ownwing.R
import app.ownwing.ui.symbols.Sym

/*
 * Pieces of the hub, Settings, sign-in and the account sheet that no module needs (this file is theirs alone).
 */

/** The OwnWing mark in a `Cookie9Sided` on the brand's `primary` (its glyph is white): sign-in, lock and step-up. */
@Composable
fun BrandCookie(size: Dp = 96.dp, modifier: Modifier = Modifier) {
    Box(modifier.size(size).clip(MaterialShapes.Cookie9Sided.toShape()).background(MaterialTheme.colorScheme.primary), contentAlignment = Alignment.Center) {
        Image(painterResource(R.drawable.ownwing_glyph), null, modifier = Modifier.fillMaxSize().padding(size * 0.06f))
    }
}

/** A corner radius that springs from [rest] to [pressed] while [source] is pressed: the expressive shape morph on press. */
@Composable
fun rememberPressShape(source: MutableInteractionSource, rest: Dp, pressed: Dp = rest / 2): Shape {
    val down by source.collectIsPressedAsState()
    val r by animateDpAsState(if (down) pressed else rest, MaterialTheme.motionScheme.fastSpatialSpec(), label = "press-shape")
    return RoundedCornerShape(r.coerceAtLeast(0.dp))
}

/**
 * An app on the hub, like a launcher's: its circular [mark] (64 dp) over its [name] (`labelLarge`) and an optional
 * one-line [status], no tile behind it; a ripple in a rounded shape that morphs when pressed.
 */
@Composable
fun AppTile(name: String, status: String?, onClick: () -> Unit, modifier: Modifier = Modifier, mark: @Composable () -> Unit) {
    val c = MaterialTheme.colorScheme
    val source = remember { MutableInteractionSource() }
    val shape = rememberPressShape(source, 20.dp, 8.dp)
    Column(
        modifier.fillMaxWidth().heightIn(min = 112.dp).clip(shape).clickable(source, androidx.compose.material3.ripple(), onClick = onClick).padding(horizontal = 4.dp, vertical = 12.dp),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp, Alignment.Top),
    ) {
        mark()
        Text(name, style = MaterialTheme.typography.labelLarge, color = c.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center)
        if (status != null) Text(status, style = MaterialTheme.typography.labelSmall, color = c.onSurfaceVariant, maxLines = 2, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center)
    }
}

/** [RootTopBar] with the title emphasized (the hub's greeting, Settings): the same large flexible bar, a heavier weight. */
@Composable
fun EmphasizedRootTopBar(
    title: String, subtitle: String? = null, scrollBehavior: androidx.compose.material3.TopAppBarScrollBehavior? = null,
    navigationIcon: @Composable () -> Unit = {}, actions: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {},
) {
    androidx.compose.material3.LargeFlexibleTopAppBar(
        title = { Text(title, fontWeight = androidx.compose.ui.text.font.FontWeight.Bold) }, subtitle = subtitle?.let { sub -> { Text(sub) } },
        navigationIcon = navigationIcon, actions = actions, scrollBehavior = scrollBehavior,
    )
}

/** [PushedTopBar] on a container of your choosing (Settings' detail pane sits on `surfaceContainerLow`). */
@Composable
fun TonalPushedTopBar(title: String, onBack: (() -> Unit)?, scrollBehavior: androidx.compose.material3.TopAppBarScrollBehavior?, container: Color) {
    androidx.compose.material3.TopAppBar(
        title = { Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        navigationIcon = { if (onBack != null) androidx.compose.material3.IconButton(onBack) { Icon(Sym.ArrowBack, app.ownwing.core.t("android.bars.back", "Back")) } },
        colors = androidx.compose.material3.TopAppBarDefaults.topAppBarColors(containerColor = container, scrolledContainerColor = container),
        scrollBehavior = scrollBehavior,
    )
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

/** The circle of a person's photo or initials in a `Cookie9Sided`, big: the Settings profile card and the account sheet. */
@Composable
fun CookieAvatar(name: String, seed: String, size: Dp) {
    Avatar(name, seed, size, MaterialShapes.Cookie9Sided.toShape())
}
