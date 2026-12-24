package app.ownwing.reminders

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.ownwing.calendar.CalCalendar
import app.ownwing.calendar.CalCounts
import app.ownwing.calendar.CalGrant
import app.ownwing.calendar.CalGroups
import app.ownwing.calendar.CalKind
import app.ownwing.calendar.CalPerson
import app.ownwing.calendar.CalendarAPI
import java.time.ZoneId
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope

/**
 * What Reminders' screens hold (the iPhone's `RemindersModel`): the lists, the smart lists' counts,
 * the household's people (to assign to) and whether completed ones show. Kept in `AppModel`.
 */
class RemindersModel(val api: RemindersAPI, val cal: CalendarAPI) {
    var lists by mutableStateOf<List<CalCalendar>>(emptyList())
    var counts by mutableStateOf(CalCounts())
    var people by mutableStateOf<List<CalPerson>>(emptyList())
    var showCompleted by mutableStateOf(false)
    var loaded by mutableStateOf(false)
    /** Bumped by every change: the open list reads itself again. */
    var version by mutableStateOf(0)
        private set

    val zone: ZoneId get() = ZoneId.systemDefault()
    fun list(id: String): CalCalendar? = lists.firstOrNull { it.id == id }
    fun defaultList(): CalCalendar? = CalGroups.defaultTarget(lists, CalKind.REMINDERS)

    suspend fun loadAll() {
        coroutineScope {
            val l = async { cal.calendars().filter { it.kind == CalKind.REMINDERS } }
            val c = async { runCatching { api.counts(zone) }.getOrNull() }
            val p = async { runCatching { cal.people() }.getOrDefault(emptyList()) }
            lists = l.await()
            c.await()?.let { counts = it }
            people = p.await()
        }
        loaded = true
    }

    /** After a change anywhere: the lists, the counts, and every open list. */
    suspend fun reload() {
        loadAll()
        version++
    }

    suspend fun items(smart: SmartList?, list: CalCalendar?): List<Reminder> = when {
        // the progress is a nicety: without the completed ones Today still shows what is left
        smart == SmartList.TODAY -> ReminderRules.today(api.reminders(smart, zone), runCatching { api.reminders(SmartList.COMPLETED, zone) }.getOrDefault(emptyList()), zone)
        smart != null -> api.reminders(smart, zone)
        list != null -> api.reminders(list.id)
        else -> emptyList()
    }

    suspend fun complete(r: Reminder, done: Boolean) { api.update(r, ReminderPatch().completed(done)); reload() }
    suspend fun flag(r: Reminder, on: Boolean) { api.update(r, ReminderPatch().flagged(on)); reload() }
    suspend fun add(list: String, title: String, more: ReminderPatch = ReminderPatch()) { api.create(list, title, more); reload() }
    suspend fun save(r: Reminder, p: ReminderPatch) { api.update(r, p); reload() }
    suspend fun delete(r: Reminder) { api.delete(r); reload() }

    /** The rows of a list in the order dragged into: saved on the server (the web and the iPhone show it too), then every list reads itself again. */
    suspend fun reorder(rows: List<Pair<Reminder, Int>>) {
        try { api.reorder(ReminderRules.reorderIds(rows)) } finally { reload() }
    }

    suspend fun createList(name: String, color: String, family: Boolean) { cal.createCalendar(name, color, CalKind.REMINDERS, family = family); reload() }
    suspend fun updateList(l: CalCalendar, name: String, color: String) { cal.updateCalendar(l.id, name = name, color = color); reload() }
    suspend fun deleteList(l: CalCalendar) { cal.deleteCalendar(l.id); reload() }
    suspend fun share(l: CalCalendar, grants: List<CalGrant>) { cal.setGrants(l.id, grants); reload() }

    fun reset() {
        lists = emptyList(); counts = CalCounts(); people = emptyList(); showCompleted = false; loaded = false
    }
}
