package app.ownwing.ui

import android.view.Window
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.ScaffoldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import java.util.WeakHashMap

/*
 * The frame every screen has: the room painted edge to edge behind the status bar and the top row, the content on a plain
 * sheet that runs to the bottom. A quiet moment inside it (nothing here, locked) puts the whole frame on the ground.
 */

/** The sheet's corners on the paint. */
val SheetShape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)

/** One frame's state: [quiet] while an [EmptyState] fills it, and then the paint is only the floor its bird stands on. */
@Stable
class RoomFrame {
    internal var moments by mutableIntStateOf(0)
    val quiet: Boolean get() = moments > 0
}

/** The frame around this, null outside one (a pane, a bottom sheet). */
val LocalRoomFrame = compositionLocalOf<RoomFrame?> { null }

/** True on the paint of a frame (its top row, its rail), false on the sheet, in a pane and in a bottom sheet. */
internal val LocalOnPaint = compositionLocalOf { false }

/** True inside a [RoomPane]: a screen shown there lies on the pane's sheet and paints no frame of its own. */
private val LocalInPane = compositionLocalOf { false }

/** What a bar here lies on and what is written on it: the paint, the ground of a quiet moment, or the sheet. */
internal val barGround: Color
    @Composable get() = if (!LocalOnPaint.current) MaterialTheme.colorScheme.surface else if (LocalRoomFrame.current?.quiet == true) MaterialTheme.room.ground else MaterialTheme.room.paint
internal val onBarGround: Color
    @Composable get() = if (!LocalOnPaint.current) MaterialTheme.colorScheme.onSurface else if (LocalRoomFrame.current?.quiet == true) MaterialTheme.room.ink else MaterialTheme.room.onPaint

/** [barGround] behind a frame, read while drawing: a moment that fills the page takes the paint away in the same frame. */
@Composable
private fun Modifier.frameGround(): Modifier {
    val frame = LocalRoomFrame.current
    val room = MaterialTheme.room
    if (!LocalOnPaint.current || frame == null) return background(barGround)
    return drawBehind { drawRect(if (frame.quiet) room.ground else room.paint) }
}

/** A `Scaffold` whose top bar lies on the paint and whose content is the sheet; [content] gets the padding of what is left (the bottom bar, the sides). */
@Composable
fun RoomScaffold(
    modifier: Modifier = Modifier,
    topBar: @Composable () -> Unit = {},
    bottomBar: @Composable () -> Unit = {},
    snackbarHost: @Composable () -> Unit = {},
    floatingActionButton: @Composable () -> Unit = {},
    contentWindowInsets: WindowInsets = ScaffoldDefaults.contentWindowInsets,
    rail: (@Composable () -> Unit)? = null,
    content: @Composable (PaddingValues) -> Unit,
) {
    Framed {
        Scaffold(
            modifier.frameGround(), topBar, bottomBar, snackbarHost, floatingActionButton, containerColor = Color.Transparent,
            contentColor = MaterialTheme.colorScheme.onSurface, contentWindowInsets = contentWindowInsets,
        ) { pad ->
            val dir = LocalLayoutDirection.current
            Row(Modifier.fillMaxSize().padding(top = pad.calculateTopPadding())) {
                rail?.invoke()
                RoomSheet(Modifier.weight(1f)) {
                    content(PaddingValues(start = if (rail != null) 0.dp else pad.calculateStartPadding(dir), end = pad.calculateEndPadding(dir), bottom = pad.calculateBottomPadding()))
                }
            }
        }
    }
}

/** The same frame as a column, for a screen inside a module that has its own `Scaffold`: [topBar] on the paint, then the sheet. */
@Composable
fun RoomPage(topBar: @Composable () -> Unit, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Framed {
        Column(modifier.fillMaxSize().frameGround()) {
            topBar()
            RoomSheet(Modifier.weight(1f)) { Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal)), content = content) }
        }
    }
}

/** From 600 dp a rail or two panes side by side stand on one painted ground; the screens in it share its frame. */
@Composable
fun RoomRow(modifier: Modifier = Modifier, content: @Composable RowScope.() -> Unit) {
    Framed { Row(modifier.fillMaxSize().frameGround(), content = content) }
}

@Composable
private fun Framed(content: @Composable () -> Unit) {
    if (LocalInPane.current) return content()
    val frame = LocalRoomFrame.current ?: remember { RoomFrame() }
    CompositionLocalProvider(LocalRoomFrame provides frame, LocalOnPaint provides true) {
        SystemBarIcons(darkStatus = onBarGround.luminance() < 0.5f, darkNavigation = !MaterialTheme.colorScheme.isDark)
        content()
    }
}

/** The sheet the content lies on. */
@Composable
fun RoomSheet(modifier: Modifier = Modifier, content: @Composable BoxScope.() -> Unit) {
    val frame = LocalRoomFrame.current
    val sheet = MaterialTheme.colorScheme.surface
    CompositionLocalProvider(LocalOnPaint provides false) {
        Box(modifier.fillMaxHeight().clip(SheetShape).drawBehind { if (frame?.quiet != true) drawRect(sheet) }, content = content)
    }
}

/** The second pane of a [RoomRow]: a sheet of its own under the status bar, with no frame around what it shows. */
@Composable
fun RoomPane(modifier: Modifier = Modifier, content: @Composable BoxScope.() -> Unit) {
    CompositionLocalProvider(LocalRoomFrame provides null, LocalOnPaint provides false, LocalInPane provides true) {
        Box(modifier.fillMaxHeight().windowInsetsPadding(WindowInsets.statusBars).padding(top = 12.dp).clip(SheetShape).background(MaterialTheme.colorScheme.surface), content = content)
    }
}

/** What each open screen asked of the system bars, the newest last: it wins, and leaving it gives the one below its turn back. */
private class BarIcons(var status: Boolean, var navigation: Boolean)

private val barIcons = WeakHashMap<Window, MutableList<BarIcons>>()

private fun applyBarIcons(window: Window, view: android.view.View) {
    val top = barIcons[window]?.lastOrNull() ?: return
    val c = WindowCompat.getInsetsController(window, view)
    c.isAppearanceLightStatusBars = top.status
    c.isAppearanceLightNavigationBars = top.navigation
}

/** The status and navigation bars' icons while this is composed: dark ones over a light colour, light ones over a dark one. */
@Composable
fun SystemBarIcons(darkStatus: Boolean, darkNavigation: Boolean = darkStatus) {
    val view = LocalView.current
    val window = LocalActivity.current?.window ?: return
    val mine = remember(window) { BarIcons(darkStatus, darkNavigation) }
    DisposableEffect(window, mine) {
        barIcons.getOrPut(window) { mutableListOf() }.add(mine)
        applyBarIcons(window, view)
        onDispose { barIcons[window]?.remove(mine); applyBarIcons(window, view) }
    }
    DisposableEffect(mine, darkStatus, darkNavigation) {
        mine.status = darkStatus
        mine.navigation = darkNavigation
        applyBarIcons(window, view)
        onDispose {}
    }
}
