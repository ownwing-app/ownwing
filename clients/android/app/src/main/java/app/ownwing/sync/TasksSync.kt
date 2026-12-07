package app.ownwing.sync

import android.accounts.Account
import android.content.ContentProviderClient
import android.content.ContentUris
import android.content.ContentValues
import android.graphics.Color
import android.net.Uri
import app.ownwing.calendar.CalKind
import app.ownwing.core.ApiError
import app.ownwing.reminders.Reminder
import app.ownwing.reminders.ReminderPatch
import app.ownwing.reminders.RemindersAPI
import java.time.ZoneId

/**
 * Reminders ↔ Android's tasks, through OpenTasks' provider (`org.dmfs.tasks`, free software on F-Droid
 * and GitHub), the only tasks store Android has: without OpenTasks installed there is nothing to sync
 * into and Reminders stay in the app. Each list is an OpenTasks task list of the account, each
 * reminder a task (`_sync_id` = its id, `sync1` = its etag); completing, retitling, and the due date
 * go both ways. Subtasks, flags and assignees stay in the app. The column names are TaskContract's.
 */
class TasksSync(private val account: Account, private val provider: ContentProviderClient, private val api: RemindersAPI) {
    private val zone: ZoneId = ZoneId.systemDefault()
    private val authority = SyncAccount.TASKS_AUTHORITY
    private val lists: Uri = Uri.parse("content://$authority/tasklists")
    private val tasks: Uri = Uri.parse("content://$authority/tasks")

    private fun Uri.sync(): Uri = buildUpon()
        .appendQueryParameter("caller_is_syncadapter", "true")
        .appendQueryParameter("account_name", account.name)
        .appendQueryParameter("account_type", account.type).build()

    suspend fun run() {
        val server = api.calendar.calendars().filter { it.kind == CalKind.REMINDERS }
        val local = HashMap<String, Long>()
        provider.query(lists.sync(), arrayOf("_id", "_sync_id"), "account_name=? AND account_type=?", arrayOf(account.name, account.type), null)?.use { c ->
            while (c.moveToNext()) c.getString(1)?.let { local[it] = c.getLong(0) }
        }
        for (l in server) {
            val values = ContentValues().apply {
                put("account_name", account.name); put("account_type", account.type); put("_sync_id", l.id)
                put("list_name", l.name); put("list_color", runCatching { Color.parseColor(l.color) }.getOrDefault(Color.GRAY))
                put("list_access_level", if (l.writable) 0 else 1); put("list_owner", account.name); put("visible", 1); put("sync_enabled", 1)
            }
            val id = local[l.id]
            if (id == null) provider.insert(lists.sync(), values)?.let { local[l.id] = ContentUris.parseId(it) }
            else provider.update(ContentUris.withAppendedId(lists, id).sync(), values, null, null)
        }
        val ids = server.map { it.id }.toSet()
        for ((syncId, id) in local) if (syncId !in ids) provider.delete(ContentUris.withAppendedId(lists, id).sync(), null, null)
        for (l in server) local[l.id]?.let { sync(it, l.id, l.writable) }
    }

    private suspend fun sync(listRow: Long, listId: String, writable: Boolean) {
        if (writable) push(listRow, listId)
        pull(listRow, listId)
    }

    private suspend fun push(listRow: Long, listId: String) {
        class Row(val id: Long, val syncId: String?, val deleted: Boolean, val title: String, val description: String, val status: Int, val priority: Int, val due: Long?, val allDay: Boolean)
        val rows = ArrayList<Row>()
        provider.query(tasks.sync(), arrayOf("_id", "_sync_id", "_deleted", "title", "description", "status", "priority", "due", "is_allday"), "list_id=? AND (_dirty=1 OR _deleted=1)", arrayOf(listRow.toString()), null)?.use { c ->
            while (c.moveToNext()) rows += Row(c.getLong(0), c.getString(1), c.getInt(2) == 1, c.getString(3) ?: "", c.getString(4) ?: "", c.getInt(5), c.getInt(6), if (c.isNull(7)) null else c.getLong(7), c.getInt(8) == 1)
        }
        for (r in rows) {
            val uri = ContentUris.withAppendedId(tasks, r.id).sync()
            try {
                if (r.deleted) {
                    r.syncId?.let { id -> runCatching { api.delete(Reminder(id = id)) }.onFailure { if (it !is ApiError.Server || it.status != 404) throw it } }
                    provider.delete(uri, null, null)
                    continue
                }
                val t = PlatformTask(r.title, r.description, r.due, r.allDay, null, r.priority, r.status, null, null)
                val patch = ReminderPatch().title(r.title).notes(r.description).priority(r.priority).completed(r.status == TaskMap.STATUS_COMPLETED)
                    .due(TaskMap.dueWire(t)).allDay(r.allDay && r.due != null)
                val saved = if (r.syncId == null) api.create(listId, r.title, patch) else api.update(Reminder(id = r.syncId), patch)
                provider.update(uri, ContentValues().apply { put("_sync_id", saved.id); put("sync1", saved.etag); put("_dirty", 0) }, null, null)
            } catch (e: ApiError.Server) {
                provider.update(uri, ContentValues().apply { put("sync1", ""); put("_dirty", 0) }, null, null)
            }
        }
    }

    private suspend fun pull(listRow: Long, listId: String) {
        val server = api.reminders(listId)
        val local = HashMap<String, Pair<Long, String?>>()
        provider.query(tasks.sync(), arrayOf("_id", "_sync_id", "sync1"), "list_id=? AND _deleted=0 AND _dirty=0", arrayOf(listRow.toString()), null)?.use { c ->
            while (c.moveToNext()) c.getString(1)?.let { local[it] = c.getLong(0) to c.getString(2) }
        }
        for (r in server) {
            val have = local.remove(r.id)
            if (have != null && have.second == r.etag) continue
            val p = TaskMap.toPlatform(r, zone)
            val values = ContentValues().apply {
                put("list_id", listRow); put("title", p.title); put("description", p.description); put("status", p.status); put("priority", p.priority)
                put("due", p.due); put("is_allday", if (p.allDay) 1 else 0); put("tz", p.timeZone); put("rrule", p.rrule)
                put("completed", if (p.status == TaskMap.STATUS_COMPLETED) (p.completed ?: System.currentTimeMillis()) else null as Long?)
                put("_sync_id", r.id); put("sync1", r.etag)
            }
            if (have == null) provider.insert(tasks.sync(), values) else provider.update(ContentUris.withAppendedId(tasks, have.first).sync(), values, null, null)
        }
        for ((_, v) in local) provider.delete(ContentUris.withAppendedId(tasks, v.first).sync(), null, null)
    }

}
