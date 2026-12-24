package app.ownwing.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.FloatingActionButtonMenu
import androidx.compose.material3.FloatingActionButtonMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LargeFlexibleTopAppBar
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.NavigationRailItemDefaults
import androidx.compose.material3.ProvideTextStyle
import androidx.compose.material3.SearchBar
import androidx.compose.material3.SearchBarDefaults
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.ToggleFloatingActionButton
import androidx.compose.material3.ToggleFloatingActionButtonDefaults
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarColors
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.TopAppBarScrollBehavior
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.layout
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.ownwing.core.t
import app.ownwing.ui.symbols.Sym
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** The collapsing behaviour of a root screen's [RootTopBar] (large title, small bar once the list scrolls). */
@Composable
fun rememberRootScrollBehavior(): TopAppBarScrollBehavior = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()

/** A bar has no colour of its own: it lies on the frame's paint, or on the sheet it is in. */
@Composable
internal fun roomBarColors(): TopAppBarColors {
    val on = onBarGround
    return TopAppBarDefaults.topAppBarColors(
        containerColor = Color.Transparent, scrolledContainerColor = Color.Transparent,
        navigationIconContentColor = on, titleContentColor = on, actionIconContentColor = on, subtitleContentColor = on,
    )
}

/**
 * A root screen's bar: the room's logo and the tools in the top row, the large [title] on the paint (40 sp) with an optional
 * [subtitle] ("Friday, December 4"), collapsing beside the logo on scroll. [navigationIcon] stands before the logo.
 * [below] is a line of the paint under the title that goes away with it. Put the avatar ([ModuleAccountMenu]) last in [actions].
 */
@Composable
fun RootTopBar(
    title: String, subtitle: String? = null, scrollBehavior: TopAppBarScrollBehavior? = null,
    navigationIcon: (@Composable () -> Unit)? = null, below: (@Composable () -> Unit)? = null, actions: @Composable RowScope.() -> Unit = {},
) {
    val mark = LocalRoomMark.current
    Column {
        LargeFlexibleTopAppBar(
            title = { Text(title, maxLines = 2, overflow = TextOverflow.Ellipsis) }, subtitle = subtitle?.let { s -> { Text(s, style = MaterialTheme.typography.bodyMedium) } },
            navigationIcon = {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    navigationIcon?.invoke()
                    Box(Modifier.padding(start = if (navigationIcon == null) 12.dp else 0.dp, end = 12.dp)) { mark(38.dp) }
                }
            },
            actions = actions, scrollBehavior = scrollBehavior, colors = roomBarColors(),
        )
        if (below != null) Box(
            Modifier.fillMaxWidth().clipToBounds().layout { m, c ->
                val p = m.measure(c)
                val shown = 1f - (scrollBehavior?.state?.collapsedFraction ?: 0f)
                val h = (p.height * shown).roundToInt()
                layout(p.width, h) { p.placeWithLayer(0, h - p.height) { alpha = shown } }
            },
        ) { CompositionLocalProvider(LocalContentColor provides onBarGround) { below() } }
    }
}

/** A word among a bar's tools ("Select all"), in what the bar writes with; [strong] is the page's one main action ("Save"), filled. */
@Composable
fun BarButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, strong: Boolean = false) {
    val on = onBarGround
    val room = MaterialTheme.room
    val (fill, inFill) = if (LocalOnPaint.current) room.ink to room.onInk else room.paint to room.onPaint
    if (strong) Button(
        onClick, modifier.padding(end = 8.dp), enabled,
        colors = ButtonDefaults.buttonColors(fill, inFill, fill.copy(alpha = 0.4f), inFill),
    ) { Text(text) }
    else TextButton(onClick, modifier, enabled, colors = ButtonDefaults.textButtonColors(contentColor = on, disabledContentColor = on.copy(alpha = 0.5f))) { Text(text) }
}

/** What is picked, over a list: a close button, the count and [actions]. */
@Composable
fun PickedTopBar(text: String, close: String, onClose: () -> Unit, actions: @Composable RowScope.() -> Unit = {}) =
    TitledTopBar(text, null, null, { IconButton(onClose) { Icon(Sym.Close, close) } }, actions)

/** A pushed screen's bar on the paint: the back arrow (none when [onBack] is null) and a start-aligned [title]. */
@Composable
fun PushedTopBar(title: String, onBack: (() -> Unit)?, scrollBehavior: TopAppBarScrollBehavior? = null, actions: @Composable RowScope.() -> Unit = {}) {
    TitledTopBar(title, null, scrollBehavior, { if (onBack != null) IconButton(onBack) { Icon(Sym.ArrowBack, t("android.bars.back", "Back")) } }, actions)
}

/** A [PushedTopBar] with a one-line [subtitle] under the title and any [navigationIcon] (a close button on a sheet): the adaptive renderer's screens. */
@Composable
fun TitledTopBar(
    title: String, subtitle: String?, scrollBehavior: TopAppBarScrollBehavior? = null,
    navigationIcon: @Composable () -> Unit = {}, actions: @Composable RowScope.() -> Unit = {},
) {
    TopAppBar(
        title = {
            Column {
                Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis)
                if (!subtitle.isNullOrEmpty()) Text(subtitle, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        },
        navigationIcon = navigationIcon, actions = actions, scrollBehavior = scrollBehavior, colors = roomBarColors(),
    )
}

/**
 * The search bar: a 56 dp pill in the well with a search icon, typing in place (results are
 * the screen's own list below). [trailing] is the avatar or a filter button; a clear button shows while there is text.
 */
@Composable
fun OwnWingSearchBar(query: String, onQueryChange: (String) -> Unit, placeholder: String, modifier: Modifier = Modifier, onSearch: (String) -> Unit = {}, trailing: (@Composable () -> Unit)? = null) {
    SearchBar(
        inputField = {
            SearchBarDefaults.InputField(
                query = query, onQueryChange = onQueryChange, onSearch = onSearch, expanded = false, onExpandedChange = {},
                placeholder = { Text(placeholder) },
                leadingIcon = { Icon(Sym.Search, null) },
                trailingIcon = when {
                    query.isNotEmpty() -> ({ IconButton({ onQueryChange("") }) { Icon(Sym.Close, t("android.bars.clear", "Clear")) } })
                    else -> trailing
                },
            )
        },
        expanded = false, onExpandedChange = {}, modifier = modifier.fillMaxWidth(),
        colors = SearchBarDefaults.colors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
        windowInsets = WindowInsets(0), content = {},
    )
}

/** True while the list scrolls up or sits at the top: the [OwnWingFab] shows its label then and shrinks to the icon otherwise. */
@Composable
fun rememberFabExpanded(state: LazyListState): Boolean {
    var previousIndex by remember(state) { mutableIntStateOf(state.firstVisibleItemIndex) }
    var previousOffset by remember(state) { mutableIntStateOf(state.firstVisibleItemScrollOffset) }
    val expanded by remember(state) {
        derivedStateOf {
            val up = if (previousIndex != state.firstVisibleItemIndex) previousIndex > state.firstVisibleItemIndex
            else previousOffset >= state.firstVisibleItemScrollOffset
            previousIndex = state.firstVisibleItemIndex
            previousOffset = state.firstVisibleItemScrollOffset
            up
        }
    }
    return expanded
}

/** The floating button's corners. */
private val FabShape = RoundedCornerShape(20.dp)

/** True at the head of a rail, where a create button stands on the paint itself. */
private val LocalInRail = compositionLocalOf { false }

/** The create button's two colours: the room's bright one, or ink where that would be paint on paint (a rail, a moment's floor). */
@Composable
private fun fabColors(): Pair<Color, Color> {
    val room = MaterialTheme.room
    return if (LocalInRail.current || LocalRoomFrame.current?.quiet == true) room.ink to room.onInk else room.piece to room.onPiece
}

/** The module's main action: a rounded square in the room's bright colour, with icon and [text] ("New note") that collapses to the icon when [expanded] is false. */
@Composable
fun OwnWingFab(text: String, icon: ImageVector, onClick: () -> Unit, expanded: Boolean = true, modifier: Modifier = Modifier) {
    val (fill, on) = fabColors()
    ExtendedFloatingActionButton(
        text = { Text(text) }, icon = { Icon(icon, null) }, onClick = onClick, modifier = modifier, expanded = expanded,
        shape = FabShape, containerColor = fill, contentColor = on,
    )
}

/** One entry of an [OwnWingFabMenu]. */
class FabAction(val text: String, val icon: ImageVector, val onClick: () -> Unit)

/** Several create actions behind one FAB (Files: Upload, New folder, Scan): a `FloatingActionButtonMenu` that opens upward. */
@Composable
fun OwnWingFabMenu(expanded: Boolean, onExpandedChange: (Boolean) -> Unit, actions: List<FabAction>, buttonIcon: ImageVector, closeIcon: ImageVector = Sym.Close, modifier: Modifier = Modifier) {
    val (fill, on) = fabColors()
    FloatingActionButtonMenu(
        expanded, modifier = modifier,
        button = {
            ToggleFloatingActionButton(
                checked = expanded, onCheckedChange = onExpandedChange, containerColor = { fill },
                containerCornerRadius = ToggleFloatingActionButtonDefaults.containerCornerRadius(20.dp, 28.dp),
            ) {
                Icon(if (checkedProgress > 0.5f) closeIcon else buttonIcon, null, tint = on)
            }
        },
    ) {
        actions.forEach { a ->
            FloatingActionButtonMenuItem(
                onClick = { onExpandedChange(false); a.onClick() }, text = { Text(a.text) }, icon = { Icon(a.icon, null) },
                containerColor = fill, contentColor = on,
            )
        }
    }
}

/** The bottom navigation of a module: the sheet's own colour under a hairline, an [OwnWingNavigationItem] per place. */
@Composable
fun OwnWingNavigationBar(modifier: Modifier = Modifier, content: @Composable RowScope.() -> Unit) {
    val c = MaterialTheme.colorScheme
    Column(modifier) {
        HorizontalDivider(color = c.outlineVariant)
        NavigationBar(containerColor = c.surface, tonalElevation = 0.dp, content = content)
    }
}

/** A place in the bottom bar: the open one in a pill of the paint, its name in ink. */
@Composable
fun RowScope.OwnWingNavigationItem(selected: Boolean, onClick: () -> Unit, icon: @Composable () -> Unit, modifier: Modifier = Modifier, label: @Composable (() -> Unit)? = null) {
    val c = MaterialTheme.colorScheme
    val room = MaterialTheme.room
    NavigationBarItem(
        selected, onClick, icon, modifier, label = label?.let { l -> { PlaceName(selected, l) } },
        colors = NavigationBarItemDefaults.colors(
            selectedIconColor = room.onPaint, indicatorColor = room.paint, selectedTextColor = c.onSurface,
            unselectedIconColor = c.onSurfaceVariant, unselectedTextColor = c.onSurfaceVariant,
        ),
    )
}

/** The places from 600 dp: the rail stands on the paint. */
@Composable
fun OwnWingNavigationRail(modifier: Modifier = Modifier, header: @Composable (ColumnScope.() -> Unit)? = null, content: @Composable ColumnScope.() -> Unit) {
    NavigationRail(modifier, containerColor = Color.Transparent, contentColor = onBarGround, header = header?.let { h -> { CompositionLocalProvider(LocalInRail provides true) { h() } } }, content = content)
}

/** A place in the rail: the open one an ink capsule on the paint. */
@Composable
fun OwnWingRailItem(selected: Boolean, onClick: () -> Unit, icon: @Composable () -> Unit, modifier: Modifier = Modifier, label: @Composable (() -> Unit)? = null) {
    val room = MaterialTheme.room
    val on = onBarGround
    // inside a sheet the open place is the paint, as in the bottom bar
    val (pill, inPill) = if (LocalOnPaint.current) room.ink to room.onInk else room.paint to room.onPaint
    NavigationRailItem(
        selected, onClick, icon, modifier, label = label?.let { l -> { PlaceName(selected, l) } },
        colors = NavigationRailItemDefaults.colors(
            selectedIconColor = inPill, indicatorColor = pill, selectedTextColor = on, unselectedIconColor = on, unselectedTextColor = on,
        ),
    )
}

@Composable
private fun PlaceName(selected: Boolean, label: @Composable () -> Unit) {
    val type = MaterialTheme.typography
    ProvideTextStyle(if (selected) type.labelMediumEmphasized else type.labelMedium, label)
}

/** Pull to refresh with the expressive indicator (the morphing `LoadingIndicator`) over [content]. */
@Composable
fun OwnWingRefresh(refreshing: Boolean, onRefresh: () -> Unit, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val state = rememberPullToRefreshState()
    PullToRefreshBox(
        isRefreshing = refreshing, onRefresh = onRefresh, modifier = modifier, state = state,
        indicator = { PullToRefreshDefaults.LoadingIndicator(state = state, isRefreshing = refreshing, modifier = Modifier.align(Alignment.TopCenter)) },
        content = { content() },
    )
}

/** A screen's snackbars: [show] a message, with **Undo** after a delete, move or archive. Host: [OwnWingSnackbarHost]. */
class OwnWingSnackbar(val state: SnackbarHostState, private val scope: CoroutineScope, private val undoLabel: String) {
    /** Shows [message]; with [onUndo] the snackbar offers Undo and calls it when tapped. */
    fun show(message: String, onUndo: (() -> Unit)? = null) {
        scope.launch {
            state.currentSnackbarData?.dismiss()
            val r = state.showSnackbar(message, if (onUndo != null) undoLabel else null, duration = if (onUndo != null) SnackbarDuration.Long else SnackbarDuration.Short)
            if (r == SnackbarResult.ActionPerformed) onUndo?.invoke()
        }
    }
}

@Composable
fun rememberOwnWingSnackbar(): OwnWingSnackbar {
    val scope = rememberCoroutineScope()
    val undo = t("android.bars.undo", "Undo")
    return remember(scope, undo) { OwnWingSnackbar(SnackbarHostState(), scope, undo) }
}

/** Where a screen's snackbars show: put it in `Scaffold(snackbarHost = …)`. */
@Composable
fun OwnWingSnackbarHost(snackbar: OwnWingSnackbar, modifier: Modifier = Modifier) {
    val room = MaterialTheme.room
    SnackbarHost(snackbar.state, modifier) { data ->
        val action = data.visuals.actionLabel
        Snackbar(
            Modifier.padding(horizontal = 12.dp, vertical = 8.dp), shape = RoundedCornerShape(26.dp), containerColor = room.bar, contentColor = room.onBar,
            action = action?.let { { TextButton({ data.performAction() }, colors = ButtonDefaults.textButtonColors(room.onBar, room.onPiece)) { Text(it) } } },
        ) { Text(data.visuals.message) }
    }
}
