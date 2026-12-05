package app.ownwing.ui

import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.FloatingActionButtonMenu
import androidx.compose.material3.FloatingActionButtonMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LargeFlexibleTopAppBar
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.SearchBar
import androidx.compose.material3.SearchBarDefaults
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Text
import androidx.compose.material3.ToggleFloatingActionButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.TopAppBarScrollBehavior
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat
import app.ownwing.core.t
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** The collapsing behaviour of a root screen's [RootTopBar] (large title, small bar once the list scrolls). */
@Composable
fun rememberRootScrollBehavior(): TopAppBarScrollBehavior = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()

/**
 * A root screen's title: `LargeFlexibleTopAppBar` with the [title], an optional [subtitle] ("Friday, December 4"),
 * collapsing to a small bar on scroll. Put the account avatar ([ModuleAccountMenu]) last in [actions].
 */
@Composable
fun RootTopBar(
    title: String, subtitle: String? = null, scrollBehavior: TopAppBarScrollBehavior? = null,
    navigationIcon: @Composable () -> Unit = {}, actions: @Composable RowScope.() -> Unit = {},
) {
    LargeFlexibleTopAppBar(
        title = { Text(title) }, subtitle = subtitle?.let { s -> { Text(s) } },
        navigationIcon = navigationIcon, actions = actions, scrollBehavior = scrollBehavior,
    )
}

/** A pushed screen's bar: `TopAppBar` with a start-aligned [title] and the back arrow (none when [onBack] is null). */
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
            androidx.compose.foundation.layout.Column {
                Text(title, maxLines = 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
                if (!subtitle.isNullOrEmpty()) Text(subtitle, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
            }
        },
        navigationIcon = navigationIcon, actions = actions, scrollBehavior = scrollBehavior,
    )
}

/**
 * The search bar: a 56 dp pill on `surfaceContainerHigh` with a search icon, typing in place (results are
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

/** The module's main action: an extended FAB with icon and [text] ("New note") that collapses to the icon when [expanded] is false. */
@Composable
fun OwnWingFab(text: String, icon: ImageVector, onClick: () -> Unit, expanded: Boolean = true, modifier: Modifier = Modifier) {
    ExtendedFloatingActionButton(text = { Text(text) }, icon = { Icon(icon, null) }, onClick = onClick, modifier = modifier, expanded = expanded)
}

/** One entry of an [OwnWingFabMenu]. */
class FabAction(val text: String, val icon: ImageVector, val onClick: () -> Unit)

/** Several create actions behind one FAB (Files: Upload, New folder, Scan): a `FloatingActionButtonMenu` that opens upward. */
@Composable
fun OwnWingFabMenu(expanded: Boolean, onExpandedChange: (Boolean) -> Unit, actions: List<FabAction>, buttonIcon: ImageVector, closeIcon: ImageVector = Sym.Close, modifier: Modifier = Modifier) {
    FloatingActionButtonMenu(
        expanded, modifier = modifier,
        button = {
            ToggleFloatingActionButton(checked = expanded, onCheckedChange = onExpandedChange) {
                Icon(if (checkedProgress > 0.5f) closeIcon else buttonIcon, null)
            }
        },
    ) {
        actions.forEach { a -> FloatingActionButtonMenuItem(onClick = { onExpandedChange(false); a.onClick() }, text = { Text(a.text) }, icon = { Icon(a.icon, null) }) }
    }
}

/** The bottom navigation of a module: `NavigationBar` with icon and label per place, the selected one in a pill. Items: [NavigationBarItem]. */
@Composable
fun OwnWingNavigationBar(modifier: Modifier = Modifier, content: @Composable RowScope.() -> Unit) {
    NavigationBar(modifier, content = content)
}

/** Pull to refresh with the expressive indicator (the morphing `LoadingIndicator`) over [content]. */
@Composable
fun OwnWingRefresh(refreshing: Boolean, onRefresh: () -> Unit, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val state = rememberPullToRefreshState()
    PullToRefreshBox(
        isRefreshing = refreshing, onRefresh = onRefresh, modifier = modifier, state = state,
        indicator = { PullToRefreshDefaults.LoadingIndicator(state = state, isRefreshing = refreshing, modifier = Modifier.align(androidx.compose.ui.Alignment.TopCenter)) },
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
    SnackbarHost(snackbar.state, modifier) { data -> Snackbar(data) }
}

/**
 * Colour of the status and navigation bar icons while this is composed: [darkIcons] true for a light
 * surface under the bars, false over black (the Files and Photos viewers). Restores the theme's on leaving.
 */
@Composable
fun SystemBarIcons(darkIcons: Boolean) {
    val view = LocalView.current
    val activity = LocalActivity.current
    val themeDark = MaterialTheme.colorScheme.isDark
    DisposableEffect(darkIcons, themeDark) {
        val window = activity?.window
        if (window != null) {
            val c = WindowCompat.getInsetsController(window, view)
            c.isAppearanceLightStatusBars = darkIcons
            c.isAppearanceLightNavigationBars = darkIcons
        }
        onDispose {
            if (window != null) {
                val c = WindowCompat.getInsetsController(window, view)
                c.isAppearanceLightStatusBars = !themeDark
                c.isAppearanceLightNavigationBars = !themeDark
            }
        }
    }
}
