package app.ownwing.app

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.ownwing.core.ModuleID
import app.ownwing.core.SearchHit
import app.ownwing.core.search
import app.ownwing.core.t
import app.ownwing.ui.IconTile
import app.ownwing.ui.ModuleMark
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay

/**
 * Cards other modules add to the hub, above the apps (the Photos memory, the iPhone's last card): a
 * module appends a composable here when it is built. Each draws its own card or nothing at all.
 */
object HubHooks {
    val extraCards = mutableStateListOf<@Composable (AppModel, Nav) -> Unit>()
}

/** One app's hits for the hub's search. */
class HubHitGroup(val module: ModuleID, val hits: List<SearchHit>)

/** What the hub's search found (or is still looking for). */
class HubSearchResult(val groups: List<HubHitGroup>, val failed: List<String>, val searching: Boolean)

/**
 * The hub across the apps (packages/contracts/workspace/README.md; the iPhone's `HubWorkspace`): the search field asks
 * every connected module with its own session. An app that answers 404 has no search and is left out; one
 * that fails is named under the results.
 */
@Composable
fun rememberHubSearch(app: AppModel, query: String?): HubSearchResult {
    var groups by remember { mutableStateOf<List<HubHitGroup>>(emptyList()) }
    var failed by remember { mutableStateOf<List<String>>(emptyList()) }
    var searching by remember { mutableStateOf(false) }
    val connected = app.modules.filter { app.connected[it] == true }
    LaunchedEffect(query, connected.size) {
        if (query == null) { groups = emptyList(); failed = emptyList(); searching = false; return@LaunchedEffect }
        searching = true
        delay(280)
        val bad = mutableListOf<String>()
        val found = coroutineScope {
            connected.map { m ->
                async {
                    try {
                        HubHitGroup(m, app.client(m).search(query).items)
                    } catch (e: CancellationException) {
                        throw e
                    } catch (e: app.ownwing.core.ApiError.Server) {
                        if (e.status != 404) bad += m.title
                        null
                    } catch (e: Exception) {
                        bad += m.title
                        null
                    }
                }
            }.awaitAll().filterNotNull().filter { it.hits.isNotEmpty() }
        }
        groups = found
        failed = bad
        searching = false
    }
    return HubSearchResult(groups, failed, searching)
}

/** The results under the search bar: a segmented group per app, its hits as two-line rows. */
@Composable
fun HubSearchResults(query: String, result: HubSearchResult, open: (ModuleID) -> Unit) {
    val c = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        if (result.searching) Box(Modifier.fillMaxWidth().padding(24.dp), contentAlignment = Alignment.Center) { LoadingIndicator(Modifier.size(48.dp)) }
        else if (result.groups.isEmpty()) NoResults(query)
        result.groups.forEach { g ->
            OwnWingGroup(header = g.module.title) {
                g.hits.forEach { h -> OwnWingRow(h.title, supporting = h.subtitle, icon = { ModuleMark(g.module, 40.dp) }, onClick = { open(g.module) }) }
            }
        }
        if (result.failed.isNotEmpty()) Text(
            t("android.hub.search_failed", "Couldn't search {apps} just now.", mapOf("apps" to result.failed.joinToString(", "))),
            style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant, modifier = Modifier.padding(horizontal = 16.dp),
        )
    }
}

@Composable
private fun NoResults(query: String) {
    val c = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().padding(vertical = 24.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        IconTile(Sym.Search, size = 56.dp, container = c.secondaryContainer, content = c.onSecondaryContainer)
        Text(t("android.hub.no_results", "Nothing found for “{q}”.", mapOf("q" to query)), style = MaterialTheme.typography.bodyLarge, color = c.onSurfaceVariant)
    }
}
