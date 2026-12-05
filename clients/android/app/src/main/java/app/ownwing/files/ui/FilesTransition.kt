package app.ownwing.files.ui

import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.animation.ExperimentalSharedTransitionApi
import androidx.compose.animation.SharedTransitionScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.Modifier
import app.ownwing.files.FilesKind
import app.ownwing.files.FilesNode

/**
 * The picture that grows from its list row or grid cell into the viewer and back (a shared element transition).
 * [FilesApp] provides it around the screens and the viewer overlay; without it (the screenshot tests, the wide
 * pane) the modifiers do nothing.
 */
@OptIn(ExperimentalSharedTransitionApi::class)
@Immutable
class FilesTransition(val scope: SharedTransitionScope, val openId: Int?)

@OptIn(ExperimentalSharedTransitionApi::class)
val LocalFilesTransition = compositionLocalOf<FilesTransition?> { null }

/** The viewer overlay's own visibility scope, the target side of the transition. */
val LocalViewerVisibility = compositionLocalOf<AnimatedVisibilityScope?> { null }

private fun key(id: Int) = "files.thumb.$id"

/** A list row's or cell's picture: the source side. It is hidden while the viewer shows the same file. */
@OptIn(ExperimentalSharedTransitionApi::class)
@Composable
fun Modifier.fileThumbTransition(n: FilesNode): Modifier {
    val t = LocalFilesTransition.current ?: return this
    if (n.kind != FilesKind.IMAGE) return this
    return with(t.scope) { sharedElementWithCallerManagedVisibility(rememberSharedContentState(key(n.id)), visible = t.openId != n.id) }
}

/** The viewer page's picture: the target side. */
@OptIn(ExperimentalSharedTransitionApi::class)
@Composable
fun Modifier.viewerThumbTransition(n: FilesNode): Modifier {
    val t = LocalFilesTransition.current ?: return this
    val visibility = LocalViewerVisibility.current ?: return this
    if (n.kind != FilesKind.IMAGE) return this
    return with(t.scope) { sharedElement(rememberSharedContentState(key(n.id)), animatedVisibilityScope = visibility) }
}
