package app.ownwing.core

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable

// What every OwnWing app answers so the hub and OwnWing ID can work across them
// (packages/contracts/workspace/README.md): search hits. Times are ms since 1970. The Today feed's model is
// Calendar's (calendar/CalModels.kt `TodayFeed`), read by the hub's Today card (app/TodayCard.kt).

/** One hit of an app's `GET /api/search?q=&limit=`; `url` and `thumb` are paths on the app's own address. */
@Serializable
data class SearchHit(
    val id: String,
    val title: String,
    val subtitle: String? = null,
    val kind: String = "other",
    val url: String = "/",
    val date: Long? = null,
    val thumb: String? = null,
)

@Serializable
data class SearchHits(val app: String = "", val items: List<SearchHit> = emptyList())

object WorkspaceSearch {
    /** What is worth asking: a trimmed query of at least two characters (the iPhone's rule). */
    fun query(text: String): String? = text.trim().takeIf { it.length >= 2 }
}

suspend fun ApiClient.search(q: String, limit: Int = 8): SearchHits =
    withContext(Dispatchers.IO) { get("/api/search", mapOf("q" to q, "limit" to limit.toString())) }
