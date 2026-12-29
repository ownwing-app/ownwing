package app.ownwing.core

import kotlinx.serialization.Serializable
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

// Home across the apps (packages/contracts/workspace/README.md § Search, the design's references/home.md): each
// app answers its own search in one shape (SearchHits); OwnWing gathers them (`GET /api/search`) and the
// day's events and reminders (`GET /api/hub`) for the phone. Times are ms since 1970.

/** One hit: in an app's own answer `url` and `thumb` are paths on its address; in OwnWing's, `url` is absolute and `thumb` a path on OwnWing. */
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

/** One app's hits in OwnWing's search (`packages/contracts/auth/search.json`): `url` is the app's public origin. */
@Serializable
data class SearchGroup(val app: String = "", val name: String = "", val url: String = "", val items: List<SearchHit> = emptyList())

/** OwnWing's `GET /api/search`: a group per app that found something, in the apps' order; `unavailable` the app ids that didn't answer. */
@Serializable
data class WorkspaceResults(val groups: List<SearchGroup> = emptyList(), val unavailable: List<String> = emptyList())

/** A line of Today in OwnWing's `GET /api/hub` (`packages/contracts/auth/hub.json`): an event (`start`, `end`) or a reminder (`due`). */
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
    /** A day without a time is late only once it is over. */
    fun overdue(now: Long, zone: java.time.ZoneId): Boolean = isReminder && due != null && due < if (allDay) java.time.Instant.ofEpochMilli(now).atZone(zone).toLocalDate().atStartOfDay(zone).toInstant().toEpochMilli() else now
}

/** OwnWing's `GET /api/hub`: Today, sorted by time. */
@Serializable
data class HubData(val today: List<HubTodayItem> = emptyList())

/** The item a hit or a Today line names, for its module to open ([WorkspaceSearch.target]; the iPhone's `FoundTarget`). */
sealed interface FoundTarget {
    /** Photos: the search for [query], with photo [photo] in the viewer when the search shows it. */
    data class Photo(val query: String, val photo: Long?) : FoundTarget
    /** Files: folder [folder] in My Drive (titled [folderName] until its listing names it), with file [file] in the viewer over it. */
    data class Drive(val folder: Int, val file: Int?, val folderName: String) : FoundTarget
    /** Notes: the note, open. */
    data class Note(val id: String) : FoundTarget
    /** Calendar: the event's day, with the event open. */
    data class Event(val id: String) : FoundTarget
    /** Reminders: the reminder's list, with its details open. */
    data class Reminder(val id: String) : FoundTarget
    /** Contacts: the contact's card. */
    data class Contact(val id: String) : FoundTarget
}

object WorkspaceSearch {
    /** Hits asked per app. */
    const val LIMIT = 5
    /** How long after the typing stops the search goes out. */
    const val DEBOUNCE_MS = 250L

    /** What is worth asking: a trimmed query of at least two characters (the iPhone's and the web's rule). */
    fun query(text: String): String? = text.trim().takeIf { it.length >= 2 }

    /**
     * The path a module reads from an absolute address on its app (`https://files.example.com/drive/3?open=42` →
     * `/drive/3?open=42`): the app's own address ([origin], which may hold a path) taken off first; a path stays as it is
     * (the iPhone's `WorkspaceSearch.path`).
     */
    fun path(url: String, origin: String? = null): String {
        if (!origin.isNullOrEmpty()) {
            val o = origin.trimEnd('/')
            if (url.startsWith(o)) {
                val rest = url.substring(o.length)
                if (rest.isEmpty()) return "/"
                if (rest.startsWith("/")) return rest
                if (rest.startsWith("?") || rest.startsWith("#")) return "/$rest"
            }
        }
        val u = url.toHttpUrlOrNull() ?: return url
        return u.encodedPath + (u.encodedQuery?.let { "?$it" } ?: "") + (u.encodedFragment?.let { "#$it" } ?: "")
    }

    /** The parts of a hit's path a module reads: `/drive/3?open=14` → (["drive", "3"], {open: 14}), each decoded. */
    fun route(path: String): Pair<List<String>, Map<String, String>> {
        val noFragment = path.substringBefore('#')
        val p = noFragment.substringBefore('?')
        val q = noFragment.substringAfter('?', "")
        val segments = p.split('/').filter { it.isNotEmpty() }.map(::decode)
        val query = q.split('&').filter { it.isNotEmpty() }.associate { kv ->
            kv.split('=', limit = 2).let { decode(it[0]) to decode(it.getOrElse(1) { "" }) }
        }
        return segments to query
    }

    /** Percent-decoding only, as the iPhone's `URLComponents` does (`+` stays a plus: the apps write a space `%20`). */
    private fun decode(s: String): String = runCatching { java.net.URLDecoder.decode(s.replace("+", "%2B"), "UTF-8") }.getOrDefault(s)

    /**
     * Where [module] opens for a hit or a Today line, from the path of its `url` on the app ([path]); null when the
     * module has nothing to open there (it opens at its start). [kind], [title] and [subtitle] are the hit's: Files
     * titles the folder with them (a folder's own title, else a file's subtitle, its folder's name). The same rules
     * as the iPhone's `WorkspaceSearch.target` and each web app's own route.
     */
    fun target(module: ModuleID, path: String, kind: String = "", title: String = "", subtitle: String? = null): FoundTarget? {
        val (segments, query) = route(path)
        val first = segments.firstOrNull() ?: return null
        // an event's, reminder's or contact's id is `<owner>/<collection>/<name>`: the rest of the path
        val rest = segments.drop(1).joinToString("/").takeIf { it.isNotEmpty() }
        return when {
            module == ModuleID.PHOTOS && first == "search" -> {
                val q = query["q"].orEmpty()
                val photo = query["photo"]?.toLongOrNull()
                if (q.isEmpty() && photo == null) null else FoundTarget.Photo(q, photo)
            }
            module == ModuleID.FILES && first == "drive" -> {
                val folder = segments.takeIf { it.size == 2 }?.get(1)?.toIntOrNull() ?: return null
                FoundTarget.Drive(folder, query["open"]?.toIntOrNull(), if (kind == "folder") title else subtitle.orEmpty())
            }
            module == ModuleID.NOTES && first == "note" -> rest?.let { FoundTarget.Note(it) }
            module == ModuleID.CALENDAR && first == "event" -> rest?.let { FoundTarget.Event(it) }
            module == ModuleID.REMINDERS && first == "reminder" -> rest?.let { FoundTarget.Reminder(it) }
            module == ModuleID.CONTACTS && first == "contact" -> rest?.let { FoundTarget.Contact(it) }
            else -> null
        }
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

/** Every app this person may use, searched by OwnWing at once. */
suspend fun OwnWingID.search(q: String, limit: Int = WorkspaceSearch.LIMIT): WorkspaceResults =
    data(call("GET", "/api/search?q=${enc(q)}&limit=$limit"))

/** Home's Today, from OwnWing. */
suspend fun OwnWingID.hub(): HubData = data(call("GET", "/api/hub?tz=${java.time.ZoneId.systemDefault().id}"))

/** A hit's picture: its `thumb`, a path on OwnWing (`/api/hub/thumb?app=&path=`). */
suspend fun OwnWingID.thumb(path: String): ByteArray = bytes(path)

/**
 * An item Home opened inside a module (a search hit, a Today line): going back from it goes to Home, not to the
 * module's own screens (the iPhone's `HomeReturn`, the same rules). The module counts how deep it is (its pushed
 * screens, plus one for a viewer over them) and reports every change with [moved]; opened from its tile, nothing is armed.
 */
class HomeReturn {
    /** How deep the item sits (null: nothing Home opened, the module's own navigation). */
    var item: Int? = null
        private set
    /** The module has shown the item (a screen may come after the hand-off, once it has loaded). */
    private var reached = false

    /** Home opened an item [depth] deep (0: the module's first screen, nothing to come back from). */
    fun open(depth: Int) {
        item = depth.takeIf { it > 0 }
        reached = false
    }

    /**
     * The module is now [depth] deep: true once that has left the item Home opened, and then the module goes Home
     * (once: it is cleared). Deeper than the item (a screen opened from it) is still it.
     */
    fun moved(depth: Int): Boolean {
        val i = item ?: return false
        if (depth >= i) { reached = true; return false }
        if (!reached) return false
        clear()
        return true
    }

    /** The person went on in the module (another tab), or left it: back is the module's own again. */
    fun clear() {
        item = null
        reached = false
    }
}
