package app.ownwing.reminders

import app.ownwing.calendar.CalCounts
import app.ownwing.calendar.CalDates
import app.ownwing.calendar.CalIDs
import app.ownwing.calendar.CalPerson
import app.ownwing.calendar.CalRepeat
import app.ownwing.calendar.CalendarAPI
import app.ownwing.core.t
import java.time.Instant
import java.time.ZoneId
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject

/**
 * A reminder (`reminders.json` items, packages/contracts/calendar/README.md § Reminder), the iPhone's
 * RemindersCore. Reminders lists are `CalCalendar`s of kind `reminders`; the server and its API are
 * Calendar's ([CalendarAPI] pointed at `reminders.<domain>`, with the endpoints below).
 */
@Serializable
data class Reminder(
    val id: String,
    val uid: String = "",
    val list: String = "",
    val title: String = "",
    val notes: String = "",
    /** null, a date (`YYYY-MM-DD`) or a moment. */
    val due: String? = null,
    val allDay: Boolean = false,
    /** 0 none, 1 high, 5 medium, 9 low. */
    val priority: Int = 0,
    val flagged: Boolean = false,
    val completed: Boolean = false,
    val completedAt: Long? = null,
    /** The `uid` of the reminder it is a subtask of (same list). */
    val parent: String? = null,
    val assignee: CalPerson? = null,
    val `repeat`: CalRepeat? = null,
    val rrule: String? = null,
    val url: String = "",
    /** Its place in its list (1, 2, 3…, `X-APPLE-SORT-ORDER`), set by dragging; null: not placed. */
    val order: Int? = null,
    val etag: String = "",
    val created: Long = 0,
    val updated: Long = 0,
) {
    val listId: String get() = list.ifEmpty { CalIDs.parent(id) }
    /** Due on a day without a time (an all-day date). */
    val dueIsDay: Boolean get() = due?.let { allDay || CalDates.isDay(it) } ?: false
    fun dueAt(zone: ZoneId): Instant? = due?.let { CalDates.instant(it, zone) }
    val repeats: Boolean get() = rrule != null || `repeat` != null
}

@Serializable data class RemindersAnswer(val reminders: List<Reminder> = emptyList())

/** The smart lists (README § Smart lists). */
enum class SmartList(val id: String) {
    TODAY("today"), SCHEDULED("scheduled"), FLAGGED("flagged"), COMPLETED("completed"), ALL("all");

    val title: String
        get() = when (this) {
            TODAY -> t("android.reminders.smart.today", "Today")
            SCHEDULED -> t("android.reminders.smart.scheduled", "Scheduled")
            FLAGGED -> t("android.reminders.smart.flagged", "Flagged")
            COMPLETED -> t("android.reminders.smart.completed", "Completed")
            ALL -> t("android.reminders.smart.all", "All")
        }

    /** Today: open and due today or before; Scheduled: open with a due date; Flagged: open and flagged; Completed; All: every open one. */
    fun contains(r: Reminder, zone: ZoneId, now: Instant = Instant.now()): Boolean = when (this) {
        TODAY -> {
            val d = r.dueAt(zone)
            !r.completed && d != null && d < CalDates.startOfDay(CalDates.day(now, zone).plusDays(1), zone)
        }
        SCHEDULED -> !r.completed && r.due != null
        FLAGGED -> !r.completed && r.flagged
        COMPLETED -> r.completed
        ALL -> !r.completed
    }

    fun count(c: CalCounts): Int = when (this) {
        TODAY -> c.today; SCHEDULED -> c.scheduled; FLAGGED -> c.flagged; COMPLETED -> c.completed; ALL -> c.all
    }
}

/** What the phone decides the way the web does (apps/calendar/web/src/reminders/data.ts). */
object ReminderRules {
    /** Subtasks right under their parent (depth 1); the rest in the server's order. A subtask whose parent isn't in the list stands on its own. */
    fun ordered(list: List<Reminder>): List<Pair<Reminder, Int>> {
        val uids = list.map { it.uid }.toSet()
        val kids = HashMap<String, MutableList<Reminder>>()
        for (r in list) r.parent?.let { p -> if (p in uids) kids.getOrPut(p) { ArrayList() } += r }
        val out = ArrayList<Pair<Reminder, Int>>()
        for (r in list) {
            if (r.parent != null && r.parent in uids) continue
            out += r to 0
            kids[r.uid]?.forEach { out += it to 1 }
        }
        return out
    }

    /**
     * A list as it looks while a row is being dragged ([order] = reminder uids, before the server has
     * answered); ones not in it stand after, in the server's order.
     */
    fun withOrder(list: List<Reminder>, order: List<String>): List<Reminder> {
        if (order.isEmpty()) return list
        val at = HashMap<String, Int>()
        order.forEachIndexed { i, u -> at.putIfAbsent(u, i) }
        return list.withIndex().sortedWith(compareBy({ at[it.value.uid] ?: Int.MAX_VALUE }, { it.index })).map { it.value }
    }

    /** [uids] with [id] moved to where [over] is (the dragged row passing over another); unchanged when either is missing. */
    fun moved(uids: List<String>, id: String, over: String): List<String> {
        val from = uids.indexOf(id)
        val to = uids.indexOf(over)
        if (from < 0 || to < 0 || from == to) return uids
        return uids.toMutableList().also { it.removeAt(from); it.add(to, id) }
    }

    /** What `POST /api/reminders/reorder` takes: the ids of the rows shown, each subtask right after its parent. */
    fun reorderIds(rows: List<Pair<Reminder, Int>>): List<String> = rows.map { it.first.id }

    fun subtasks(r: Reminder, list: List<Reminder>): List<Reminder> = list.filter { it.parent == r.uid && it.list == r.list }

    /** Past its due day (a date) or moment (a time). */
    fun overdue(r: Reminder, zone: ZoneId, now: Instant = Instant.now()): Boolean {
        val d = r.dueAt(zone) ?: return false
        if (r.completed) return false
        return if (r.dueIsDay) CalDates.day(d, zone) < CalDates.day(now, zone) else d < now
    }

    /** "!!!" high, "!!" medium, "!" low. */
    fun priorityMarks(p: Int): String = when (p) { 1 -> "!!!"; 5 -> "!!"; 9 -> "!"; else -> "" }

    val priorities = listOf(0, 9, 5, 1)

    fun priorityLabel(p: Int): String = when (p) {
        1 -> t("android.reminders.priority.high", "High")
        5 -> t("android.reminders.priority.medium", "Medium")
        9 -> t("android.reminders.priority.low", "Low")
        else -> t("android.reminders.priority.none", "None")
    }

    /** Today and its progress: the [open] ones, then what was [completed] since midnight, each once. */
    fun today(open: List<Reminder>, completed: List<Reminder>, zone: ZoneId, now: Instant = Instant.now()): List<Reminder> {
        val midnight = CalDates.startOfDay(CalDates.day(now, zone), zone).toEpochMilli()
        val ids = open.map { it.id }.toSet()
        return open + completed.filter { (it.completedAt ?: 0) >= midnight && it.id !in ids }
    }

    /** A due as the server takes it: a date, or a moment when it has a time. */
    fun dueValue(at: Instant, withTime: Boolean, zone: ZoneId): String = if (withTime) CalDates.moment(at) else CalDates.day(CalDates.day(at, zone))

    /** The reminders of a list or smart list, completed ones last (shown only when asked). */
    fun visible(list: List<Reminder>, showCompleted: Boolean): List<Reminder> {
        val open = list.filter { !it.completed }
        return if (showCompleted) open + list.filter { it.completed } else open
    }
}

/** A new reminder or a change: only the fields given are sent (a JSON null clears one). */
class ReminderPatch(private val fields: MutableMap<String, JsonElement> = linkedMapOf()) {
    fun list(v: String) = apply { fields["list"] = JsonPrimitive(v) }
    fun title(v: String) = apply { fields["title"] = JsonPrimitive(v) }
    fun notes(v: String) = apply { fields["notes"] = JsonPrimitive(v) }
    fun due(v: String?) = apply { fields["due"] = v?.let { JsonPrimitive(it) } ?: JsonNull }
    fun allDay(v: Boolean) = apply { fields["allDay"] = JsonPrimitive(v) }
    fun priority(v: Int) = apply { fields["priority"] = JsonPrimitive(v) }
    fun flagged(v: Boolean) = apply { fields["flagged"] = JsonPrimitive(v) }
    fun completed(v: Boolean) = apply { fields["completed"] = JsonPrimitive(v) }
    fun parent(v: String?) = apply { fields["parent"] = v?.let { JsonPrimitive(it) } ?: JsonNull }
    fun assignee(sub: String?) = apply { fields["assignee"] = sub?.let { JsonPrimitive(it) } ?: JsonNull }
    fun rrule(v: String?) = apply { fields["rrule"] = v?.let { JsonPrimitive(it) } ?: JsonNull }
    fun url(v: String) = apply { fields["url"] = JsonPrimitive(v) }
    val body: JsonObject get() = JsonObject(fields.toMap())
}

/** Reminders' endpoints (the same server as Calendar's). */
class RemindersAPI(val calendar: CalendarAPI) {
    private val client get() = calendar.client

    suspend fun reminders(list: String): List<Reminder> = io { client.get<RemindersAnswer>("/api/reminders", mapOf("list" to list)).reminders }

    /** A smart list; "today" in this phone's zone. */
    suspend fun reminders(smart: SmartList, zone: ZoneId = ZoneId.systemDefault()): List<Reminder> =
        io { client.get<RemindersAnswer>("/api/reminders", mapOf("smart" to smart.id, "tz" to zone.id)).reminders }

    suspend fun counts(zone: ZoneId = ZoneId.systemDefault()): CalCounts = io { client.get("/api/reminders/counts", mapOf("tz" to zone.id)) }

    suspend fun create(list: String, title: String, more: ReminderPatch = ReminderPatch()): Reminder = io {
        val b = more.list(list).title(title).body
        client.send("POST", "/api/reminders", b)
    }

    /** Completing a repeating one moves its due on. (Like the web, no etag: the last change wins.) */
    suspend fun update(r: Reminder, p: ReminderPatch): Reminder = io { client.send("PATCH", "/api/reminders/${CalIDs.path(r.id)}", p.body) }

    /** Every reminder of one list in the new order: each gets its place, only the ones that changed are written. */
    suspend fun reorder(ids: List<String>) {
        io { client.call("POST", "/api/reminders/reorder", buildJsonObject { put("ids", kotlinx.serialization.json.JsonArray(ids.map { kotlinx.serialization.json.JsonPrimitive(it) })) }) }
    }

    /** Its subtasks too. */
    suspend fun delete(r: Reminder) { io { client.call("DELETE", "/api/reminders/${CalIDs.path(r.id)}") } }

    private suspend fun <T> io(block: suspend () -> T): T = withContext(Dispatchers.IO) { block() }
}
