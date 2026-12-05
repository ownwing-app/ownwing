package app.ownwing.sync

import android.accounts.Account
import android.content.ContentProviderClient
import android.content.ContentUris
import android.content.ContentValues
import android.graphics.Color
import android.net.Uri
import android.provider.CalendarContract
import android.provider.CalendarContract.Calendars
import android.provider.CalendarContract.Events
import android.provider.CalendarContract.Reminders
import app.ownwing.calendar.CalAlert
import app.ownwing.calendar.CalCalendar
import app.ownwing.calendar.CalEvent
import app.ownwing.calendar.CalKind
import app.ownwing.calendar.CalScope
import app.ownwing.calendar.CalendarAPI
import app.ownwing.core.ApiError
import java.time.Instant
import java.time.ZoneId
import java.time.temporal.ChronoUnit

/**
 * Android's Calendar ↔ OwnWing's Calendar: each calendar of kind events is a calendar of the
 * account, each event a row of `CalendarContract.Events` (`_sync_id` = its id, `sync_data1` = its
 * etag). Changes made in Android's Calendar (dirty or deleted rows) go to the server first, then what
 * changed on the server comes down. A repeating event is one row with its RRULE, and each occurrence
 * changed on one side is an exception row (`original_sync_id`, `original_instance_time`) the other side
 * gets as "this event only". Guests come down as Attendees rows (the organizer's too), and an answer
 * given in Android's Calendar goes to the server. The window is a month back and a year ahead.
 */
class CalendarSync(private val account: Account, private val provider: ContentProviderClient, private val api: CalendarAPI) {
    private val zone: ZoneId = ZoneId.systemDefault()

    private fun Uri.sync(): Uri = buildUpon()
        .appendQueryParameter(CalendarContract.CALLER_IS_SYNCADAPTER, "true")
        .appendQueryParameter(Calendars.ACCOUNT_NAME, account.name)
        .appendQueryParameter(Calendars.ACCOUNT_TYPE, account.type).build()

    /** Who this phone's account is, to tell your own answer among the guests. */
    private var me: String? = null

    suspend fun run() {
        me = runCatching { api.me().person.sub }.getOrNull()
        val server = api.calendars().filter { it.kind == CalKind.EVENTS }
        val local = localCalendars()
        for (c in server) {
            val values = ContentValues().apply {
                put(Calendars.ACCOUNT_NAME, account.name); put(Calendars.ACCOUNT_TYPE, account.type)
                put(Calendars._SYNC_ID, c.id); put(Calendars.NAME, c.id); put(Calendars.CALENDAR_DISPLAY_NAME, c.name)
                put(Calendars.CALENDAR_COLOR, parseColor(c.color)); put(Calendars.OWNER_ACCOUNT, account.name)
                put(Calendars.CALENDAR_ACCESS_LEVEL, if (c.writable) Calendars.CAL_ACCESS_OWNER else Calendars.CAL_ACCESS_READ)
                put(Calendars.VISIBLE, if (c.hidden) 0 else 1); put(Calendars.SYNC_EVENTS, 1); put(Calendars.CALENDAR_TIME_ZONE, zone.id)
            }
            val id = local[c.id]
            if (id == null) provider.insert(Calendars.CONTENT_URI.sync(), values)?.let { local[c.id] = ContentUris.parseId(it) }
            else provider.update(ContentUris.withAppendedId(Calendars.CONTENT_URI, id).sync(), values, null, null)
        }
        val serverIds = server.map { it.id }.toSet()
        for ((syncId, id) in local) if (syncId !in serverIds) provider.delete(ContentUris.withAppendedId(Calendars.CONTENT_URI, id).sync(), null, null)
        for (c in server) local[c.id]?.let { syncEvents(it, c) }
    }

    private fun localCalendars(): MutableMap<String, Long> {
        val out = HashMap<String, Long>()
        provider.query(Calendars.CONTENT_URI.sync(), arrayOf(Calendars._ID, Calendars._SYNC_ID), "${Calendars.ACCOUNT_NAME}=? AND ${Calendars.ACCOUNT_TYPE}=?", arrayOf(account.name, account.type), null)?.use { c ->
            while (c.moveToNext()) c.getString(1)?.let { out[it] = c.getLong(0) }
        }
        return out
    }

    private fun parseColor(hex: String): Int = runCatching { Color.parseColor(hex) }.getOrDefault(Color.GRAY)

    private suspend fun syncEvents(calId: Long, cal: CalCalendar) {
        if (cal.writable) push(calId, cal)
        pull(calId, cal)
    }

    // --- Android → OwnWing ---

    /** [origSyncId], [origMs], [origAllDay] are set for a changed occurrence of a repeating event; [canceled] when it was deleted alone. */
    private class LocalRow(val id: Long, val syncId: String?, val etag: String?, val deleted: Boolean, val platform: PlatformEvent, val origSyncId: String? = null, val origMs: Long = 0, val origAllDay: Boolean = false, val canceled: Boolean = false)

    private fun dirtyRows(calId: Long): List<LocalRow> {
        val out = ArrayList<LocalRow>()
        provider.query(
            Events.CONTENT_URI.sync(),
            arrayOf(Events._ID, Events._SYNC_ID, Events.SYNC_DATA1, Events.DELETED, Events.TITLE, Events.EVENT_LOCATION, Events.DESCRIPTION, Events.DTSTART, Events.DTEND, Events.DURATION, Events.ALL_DAY, Events.EVENT_TIMEZONE, Events.RRULE, Events.ORIGINAL_SYNC_ID, Events.ORIGINAL_INSTANCE_TIME, Events.ORIGINAL_ALL_DAY, Events.STATUS, Events.SELF_ATTENDEE_STATUS),
            "${Events.CALENDAR_ID}=? AND (${Events.DIRTY}=1 OR ${Events.DELETED}=1)", arrayOf(calId.toString()), null,
        )?.use { c ->
            while (c.moveToNext()) {
                val id = c.getLong(0)
                val alerts = ArrayList<Int>()
                provider.query(Reminders.CONTENT_URI.sync(), arrayOf(Reminders.MINUTES), "${Reminders.EVENT_ID}=? AND ${Reminders.METHOD}=?", arrayOf(id.toString(), Reminders.METHOD_ALERT.toString()), null)?.use { r ->
                    while (r.moveToNext()) alerts += maxOf(0, r.getInt(0))
                }
                out += LocalRow(
                    id, c.getString(1), c.getString(2), c.getInt(3) == 1,
                    PlatformEvent(
                        c.getString(4) ?: "", c.getString(5) ?: "", c.getString(6) ?: "", c.getLong(7), if (c.isNull(8)) null else c.getLong(8), c.getString(9),
                        c.getInt(10) == 1, c.getString(11) ?: "UTC", c.getString(12), alerts,
                        selfStatus = if (c.isNull(17)) null else c.getInt(17),
                    ),
                    origSyncId = c.getString(13), origMs = if (c.isNull(14)) 0 else c.getLong(14), origAllDay = !c.isNull(15) && c.getInt(15) == 1,
                    canceled = !c.isNull(16) && c.getInt(16) == Events.STATUS_CANCELED,
                )
            }
        }
        return out
    }

    private suspend fun push(calId: Long, cal: CalCalendar) {
        for (row in dirtyRows(calId)) {
            val uri = ContentUris.withAppendedId(Events.CONTENT_URI, row.id).sync()
            try {
                if (row.origSyncId != null) { pushOccurrence(row, cal); provider.update(uri, ContentValues().apply { put(Events.SYNC_DATA1, ""); put(Events.DIRTY, 0) }, null, null); continue }
                if (row.deleted) {
                    if (row.syncId != null) runCatching { api.deleteEvent(CalEvent(id = row.syncId), CalScope.ALL) }.onFailure { if (it !is ApiError.Server || it.status != 404) throw it }
                    provider.delete(uri, null, null)
                    continue
                }
                val base = row.syncId?.let { runCatching { api.event(it) }.getOrNull() }
                val draft = EventMap.toDraft(row.platform, cal.id, base, zone)
                val saved = if (row.syncId == null || base == null) api.createEvent(draft) else api.updateEvent(base, draft, if (base.repeats) CalScope.ALL else null)
                // the answer given in Android's own Calendar goes to the organizer's invitation
                if (base != null && base.attendees.isNotEmpty()) {
                    val mine = base.attendees.firstOrNull { it.sub == me }
                    InviteMap.answerFor(row.platform.selfStatus, base.myStatus ?: mine?.status)?.let { if (mine != null) runCatching { api.answer(base, it) } }
                }
                if (row.syncId != null && base == null) provider.delete(uri, null, null)
                provider.update(uri, ContentValues().apply { put(Events._SYNC_ID, saved.id); put(Events.SYNC_DATA1, saved.etag); put(Events.DIRTY, 0) }, null, null)
            } catch (e: ApiError.Server) {
                // refused or changed meanwhile: the server's version comes down in the pull
                provider.update(uri, ContentValues().apply { put(Events.SYNC_DATA1, ""); put(Events.DIRTY, 0) }, null, null)
            }
        }
    }

    /** A changed (or deleted) occurrence made in Android's Calendar, as that occurrence only. */
    private suspend fun pushOccurrence(row: LocalRow, cal: CalCalendar) {
        val series = api.event(row.origSyncId!!)
        val occ = series.copy(occurrence = EventMap.occurrenceOf(row.origMs, row.origAllDay))
        if (row.deleted || row.canceled) {
            runCatching { api.deleteEvent(occ, CalScope.THIS) }.onFailure { if (it !is ApiError.Server || it.status != 404) throw it }
            return
        }
        api.updateEvent(occ, EventMap.toDraft(row.platform, cal.id, occ, zone), CalScope.THIS)
    }

    // --- OwnWing → Android ---

    private suspend fun pull(calId: Long, cal: CalCalendar) {
        val now = Instant.now()
        val found = api.events(now.minus(30, ChronoUnit.DAYS), now.plus(365, ChronoUnit.DAYS), listOf(cal.id))
        val byId = found.groupBy { it.id }
        val server = byId.map { (id, list) ->
            val first = list.first()
            if (first.rrule != null || first.repeats) runCatching { api.event(id) }.getOrDefault(first) else first
        }
        val local = HashMap<String, Pair<Long, String?>>()
        provider.query(Events.CONTENT_URI.sync(), arrayOf(Events._ID, Events._SYNC_ID, Events.SYNC_DATA1), "${Events.CALENDAR_ID}=? AND ${Events.DELETED}=0 AND ${Events.DIRTY}=0 AND ${Events.ORIGINAL_SYNC_ID} IS NULL", arrayOf(calId.toString()), null)?.use { c ->
            while (c.moveToNext()) c.getString(1)?.let { local[it] = c.getLong(0) to c.getString(2) }
        }
        for (e in server) {
            val have = local.remove(e.id)
            if (have != null && have.second == e.etag) continue
            val p = EventMap.toPlatform(e, zone, me, account.name)
            val values = ContentValues().apply {
                put(Events.CALENDAR_ID, calId); put(Events.TITLE, p.title); put(Events.EVENT_LOCATION, p.location); put(Events.DESCRIPTION, p.description)
                put(Events.DTSTART, p.dtStart); put(Events.DTEND, p.dtEnd); put(Events.DURATION, p.duration)
                put(Events.ALL_DAY, if (p.allDay) 1 else 0); put(Events.EVENT_TIMEZONE, p.timeZone); put(Events.RRULE, p.rrule)
                put(Events._SYNC_ID, e.id); put(Events.SYNC_DATA1, e.etag); put(Events.UID_2445, e.uid); put(Events.HAS_ALARM, if (p.alertMinutes.isEmpty()) 0 else 1)
                put(Events.AVAILABILITY, if (e.busy) Events.AVAILABILITY_BUSY else Events.AVAILABILITY_FREE)
                put(Events.ORGANIZER, e.organizer?.let { o -> if (o.sub == me) account.name else InviteMap.email(o.sub) })
                put(Events.SELF_ATTENDEE_STATUS, p.selfStatus ?: InviteMap.NONE)
                put(Events.GUESTS_CAN_MODIFY, 0); put(Events.GUESTS_CAN_INVITE_OTHERS, 0)
            }
            val eventId = if (have == null) provider.insert(Events.CONTENT_URI.sync(), values)?.let { ContentUris.parseId(it) }
            else { provider.update(ContentUris.withAppendedId(Events.CONTENT_URI, have.first).sync(), values, null, null); have.first }
            if (eventId != null) {
                setAlerts(eventId, e.alerts)
                setAttendees(eventId, p.attendees)
                if (e.rrule != null) setExceptions(calId, e, EventMap.exceptions(e, byId[e.id] ?: emptyList(), zone, me, account.name) + EventMap.deletedOccurrences(e, zone))
            }
        }
        // gone from the server (and not changed here): gone from the phone, with its changed occurrences
        for ((syncId, v) in local) {
            provider.delete(Events.CONTENT_URI.sync(), "${Events.CALENDAR_ID}=? AND ${Events.ORIGINAL_SYNC_ID}=?", arrayOf(calId.toString(), syncId))
            provider.delete(ContentUris.withAppendedId(Events.CONTENT_URI, v.first).sync(), null, null)
        }
    }

    /** The guests as Attendees rows, so Android's Calendar shows who is invited and who answered what. */
    private fun setAttendees(eventId: Long, guests: List<PlatformAttendee>) {
        provider.delete(CalendarContract.Attendees.CONTENT_URI.sync(), "${CalendarContract.Attendees.EVENT_ID}=?", arrayOf(eventId.toString()))
        for (g in guests) provider.insert(CalendarContract.Attendees.CONTENT_URI.sync(), ContentValues().apply {
            put(CalendarContract.Attendees.EVENT_ID, eventId); put(CalendarContract.Attendees.ATTENDEE_NAME, g.name); put(CalendarContract.Attendees.ATTENDEE_EMAIL, g.email)
            put(CalendarContract.Attendees.ATTENDEE_RELATIONSHIP, if (g.relationship == 2) CalendarContract.Attendees.RELATIONSHIP_ORGANIZER else CalendarContract.Attendees.RELATIONSHIP_ATTENDEE)
            put(CalendarContract.Attendees.ATTENDEE_TYPE, CalendarContract.Attendees.TYPE_REQUIRED)
            put(CalendarContract.Attendees.ATTENDEE_STATUS, if (g.relationship == 2) CalendarContract.Attendees.ATTENDEE_STATUS_ACCEPTED else g.status)
        })
    }

    /** A repeating event's changed occurrences, as exception rows that point at the series. */
    private fun setExceptions(calId: Long, series: CalEvent, list: List<PlatformException>) {
        provider.delete(Events.CONTENT_URI.sync(), "${Events.CALENDAR_ID}=? AND ${Events.ORIGINAL_SYNC_ID}=?", arrayOf(calId.toString(), series.id))
        for (x in list) {
            val p = x.event
            if (p == null) {
                provider.insert(Events.CONTENT_URI.sync(), ContentValues().apply {
                    put(Events.CALENDAR_ID, calId); put(Events.ORIGINAL_SYNC_ID, series.id); put(Events.ORIGINAL_INSTANCE_TIME, x.originalInstanceMs); put(Events.ORIGINAL_ALL_DAY, if (x.originalAllDay) 1 else 0)
                    put(Events.STATUS, Events.STATUS_CANCELED); put(Events.DTSTART, x.originalInstanceMs); put(Events.EVENT_TIMEZONE, "UTC")
                })
                continue
            }
            val id = provider.insert(Events.CONTENT_URI.sync(), ContentValues().apply {
                put(Events.CALENDAR_ID, calId); put(Events.ORIGINAL_SYNC_ID, series.id); put(Events.ORIGINAL_INSTANCE_TIME, x.originalInstanceMs); put(Events.ORIGINAL_ALL_DAY, if (x.originalAllDay) 1 else 0)
                put(Events.TITLE, p.title); put(Events.EVENT_LOCATION, p.location); put(Events.DESCRIPTION, p.description)
                put(Events.DTSTART, p.dtStart); put(Events.DTEND, p.dtEnd); put(Events.ALL_DAY, if (p.allDay) 1 else 0); put(Events.EVENT_TIMEZONE, p.timeZone)
                put(Events.HAS_ALARM, if (p.alertMinutes.isEmpty()) 0 else 1)
            })?.let { ContentUris.parseId(it) } ?: continue
            setAlerts(id, p.alertMinutes.map { CalAlert(it * 60) })
        }
    }

    private fun setAlerts(eventId: Long, alerts: List<CalAlert>) {
        provider.delete(Reminders.CONTENT_URI.sync(), "${Reminders.EVENT_ID}=?", arrayOf(eventId.toString()))
        for (a in alerts) provider.insert(Reminders.CONTENT_URI.sync(), ContentValues().apply {
            put(Reminders.EVENT_ID, eventId); put(Reminders.METHOD, Reminders.METHOD_ALERT); put(Reminders.MINUTES, a.before / 60)
        })
    }
}

