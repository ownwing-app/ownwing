package app.ownwing.files.ui

import app.ownwing.files.FilesNode
import app.ownwing.files.FilesRules
import app.ownwing.files.FilesSpace
import kotlinx.coroutines.Job
import androidx.compose.ui.unit.dp

/**
 * What a list of files needs from the app: the person's browsing choices, the open sheet, a thumbnail,
 * the few changes a selection makes. [FilesController] is the real one; the screenshot tests bring a
 * plain one, so the lists draw without a server.
 */
interface FilesHost {
    val viewGrid: Boolean
    fun chooseView(grid: Boolean)
    val sortKey: FilesRules.SortKey
    val sortReversed: Boolean
    fun sortBy(key: FilesRules.SortKey)
    var sheet: FilesSheet?
    /** Bumped to reload what the screen shows (pull to refresh). */
    var changed: Int
    suspend fun thumbnail(n: FilesNode, size: String, space: FilesSpace): ByteArray
    var createDoc: (nodes: List<FilesNode>, space: FilesSpace) -> Unit
    fun trash(nodes: List<FilesNode>, space: FilesSpace = FilesSpace.Own): Job
    fun restore(nodes: List<FilesNode>): Job
    fun star(nodes: List<FilesNode>, on: Boolean): Job
    fun shareFile(n: FilesNode, space: FilesSpace = FilesSpace.Own): Job
    /**
     * The room a list keeps free under its last item for what floats over it (the FAB, the selection toolbar, the
     * upload pill while it shows): ownwing-design tokens.md § Floating bars and pills.
     */
    val listBottom: androidx.compose.ui.unit.Dp get() = 112.dp
}
