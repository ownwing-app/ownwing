package app.ownwing.core

import kotlinx.serialization.Serializable
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

// Home across the apps (packages/contracts/workspace/README.md § Search, the design's references/home.md): each
// app answers its own search in one shape (SearchHits); OwnWing ID gathers them (`GET /api/search`) and the
// day's events and reminders (`GET /api/hub`) for the phone. Times are ms since 1970.

/** One hit: in an app's own answer `url` and `thumb` are paths on its address; in OwnWing ID's, `url` is absolute and `thumb` a path on OwnWing ID. */
@Serializable
data class SearchHit(
    val id: String = "",
    val title: String = "",
    val subtitle: String? = null,
    val kind: String = "other",
    val url: String = "/",
    val date: Long? = null,
    val thumb: String? = null,
)

/** What every app answers to `GET /api/search?q=&limit=` (the fixtures `<app>/search-hits.json`, `<app>/search.json`). */
@Serializable
data class SearchHits(val app: String = "", val items: List<SearchHit> = emptyList())

/** One app's hits in OwnWing ID's search (`packages/contracts/auth/search.json`): `url` is the app's public origin. */
@Serializable
data class SearchGroup(val app: String = "", val name: String = "", val url: String = "", val items: List<SearchHit> = emptyList())

/** OwnWing ID's `GET /api/search`: a group per app that found something, in the apps' order; `unavailable` the app ids that didn't answer. */
@Serializable
data class WorkspaceResults(val groups: List<SearchGroup> = emptyList(), val unavailable: List<String> = emptyList())

/** A line of Today in OwnWing ID's `GET /api/hub` (`packages/contracts/auth/hub.json`): an event (`start`, `end`) or a reminder (`due`). */
@Serializable
data class HubTodayItem(
    val app: String = "",
    val id: String = "",
    val title: String = "",
    val kind: String = "event",
    val url: String = "",
    val subtitle: String? = null,
    val start: Long? = null,
    val end: Long? = null,
    val allDay: Boolean = false,
    val due: Long? = null,
    val color: String? = null,
) {
    val isReminder: Boolean get() = kind == "reminder"
    /** When it starts (an event) or is due (a reminder). */
    val time: Long? get() = if (isReminder) due else start
    fun overdue(now: Long): Boolean = isReminder && due != null && due < now
}

/** OwnWing ID's `GET /api/hub`: Today, sorted by time. */
@Serializable
data class HubData(val today: List<HubTodayItem> = emptyList())

/** Where Files opens for a path its server names: a folder, and the file to show over it. */
data class FilesTarget(val folder: Int, val file: Int?)

object WorkspaceSearch {
    /** Hits asked per app. */
    const val LIMIT = 5
    /** How long after the typing stops the search goes out. */
    const val DEBOUNCE_MS = 250L

    /** What is worth asking: a trimmed query of at least two characters (the iPhone's and the web's rule). */
    fun query(text: String): String? = text.trim().takeIf { it.length >= 2 }

    /** The path and query of an address on an app's origin: `https://files.example.com/drive/3?open=42` → `/drive/3?open=42`. */
    fun path(url: String): String = url.toHttpUrlOrNull()?.let { u -> u.encodedPath + (u.encodedQuery?.let { "?$it" } ?: "") } ?: url

    /** `/drive/<folder>` that folder in My Drive, `/drive/<folder>?open=<file>` the file over it; anything else null (the iPhone's `FilesModel.openLink`). */
    fun filesTarget(path: String): FilesTarget? {
        val (p, q) = path.split('?', limit = 2).let { it[0] to it.getOrNull(1) }
        val parts = p.split('/').filter { it.isNotEmpty() }
        if (parts.firstOrNull() != "drive") return null
        val folder = parts.getOrNull(1)?.toIntOrNull() ?: return null
        val file = q?.split('&')?.firstNotNullOfOrNull { kv -> kv.split('=', limit = 2).takeIf { it[0] == "open" }?.getOrNull(1)?.toIntOrNull() }
        return FilesTarget(folder, file)
    }
}

object HomeText {
    /** The first word of a person's name: what the greeting says. */
    fun firstName(name: String?): String = name?.trim()?.split(Regex("\\s+"))?.firstOrNull().orEmpty()

    /** Home's first greeting line, the hour's alone: night before 5, morning before 12, afternoon before 18, evening after. */
    fun hello(hour: Int): String = when {
        hour < 5 -> t("android.hub.good_night", "Good night")
        hour < 12 -> t("android.hub.good_morning", "Good morning")
        hour < 18 -> t("android.hub.good_afternoon", "Good afternoon")
        else -> t("android.hub.good_evening", "Good evening")
    }

    /** `Good morning, {name}` as one sentence (what TalkBack reads for the two lines): the same hours. */
    fun greeting(hour: Int, name: String): String {
        val v = mapOf("name" to name)
        return when {
            hour < 5 -> t("android.hub.greeting.night", "Good night, {name}", v)
            hour < 12 -> t("android.hub.greeting.morning", "Good morning, {name}", v)
            hour < 18 -> t("android.hub.greeting.afternoon", "Good afternoon, {name}", v)
            else -> t("android.hub.greeting.evening", "Good evening, {name}", v)
        }
    }
}

private fun enc(s: String) = java.net.URLEncoder.encode(s, "UTF-8").replace("+", "%20")

/** Every app this person may use, searched by OwnWing ID at once. */
suspend fun OwnWingID.search(q: String, limit: Int = WorkspaceSearch.LIMIT): WorkspaceResults =
    data(call("GET", "/api/search?q=${enc(q)}&limit=$limit"))

/** Home's Today, from OwnWing ID. */
suspend fun OwnWingID.hub(): HubData = data(call("GET", "/api/hub"))

/** A hit's picture: its `thumb`, a path on OwnWing ID (`/api/hub/thumb?app=&path=`). */
suspend fun OwnWingID.thumb(path: String): ByteArray = bytes(path)
