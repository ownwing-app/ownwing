package app.ownwing.calendar

import app.ownwing.core.ApiClient
import app.ownwing.core.OwnWingJson
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.RequestBody.Companion.toRequestBody
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.time.Instant
import java.time.ZoneId

/**
 * Calendar's and Reminders' API, the same one the web and the iPhone use (packages/contracts/calendar/README.md),
 * the iPhone's `CalendarAPI`. One server on two hosts: Calendar's module points this at
 * `calendar.<domain>`, Reminders' at `reminders.<domain>` (its endpoints: `RemindersAPI.kt`). Sign-in is
 * OwnWing ID: the app's token (aud "calendar" or "reminders") becomes a session, sent as
 * `Authorization: Bearer`. Every change sends `X-Calendar: 1` (the server's CSRF guard).
 */
class CalendarAPI(val client: ApiClient) {
    init {
        client.writeHeaders = mapOf("X-Calendar" to "1")
    }

    // --- sign-in ---

    /** A five-minute OwnWing token → the server's own session, kept as the Bearer. */
    suspend fun signIn(ownwingToken: String): CalSession = io {
        val s: CalSession = client.send("POST", "/api/auth/phone", buildJsonObject { put("token", ownwingToken) })
        client.bearer = s.token
        s
    }

    suspend fun signOut() = io {
        runCatching { client.call("POST", "/api/logout") }
        client.bearer = null
    }

    // --- who, settings ---

    suspend fun me(): CalMe = io { client.get("/api/me") }
    suspend fun people(): List<CalPerson> = io { client.get<CalPeople>("/api/people").people }
    suspend fun settings(): CalSettings = io { client.get("/api/settings") }

    /** Changes only what is given (a JSON null turns the holidays off). */
    suspend fun saveSettings(fields: Map<String, JsonElement>): CalSettings = io { client.send("PUT", "/api/settings", JsonObject(fields)) }
    suspend fun countries(): List<CalCountry> = io { client.get<CalCountries>("/api/countries").countries }
    suspend fun holidays(country: String, year: Int): CalHolidays = io { client.get("/api/holidays", mapOf("country" to country, "year" to year.toString())) }

    // --- calendars and lists ---

    /** Yours, the family's, those shared with you, holidays and birthdays; reminders lists too. */
    suspend fun calendars(): List<CalCalendar> = io { client.get<CalCalendars>("/api/calendars").calendars }

    suspend fun createCalendar(name: String, color: String, kind: String, icon: String? = null, family: Boolean = false): CalCalendar = io {
        client.send("POST", "/api/calendars", buildJsonObject {
            put("name", name); put("color", color); put("kind", kind); put("family", family)
            if (icon != null) put("icon", icon)
        })
    }

    /** Rename, recolour, change a list's symbol, show or hide (hidden is per person, any role). */
    suspend fun updateCalendar(id: String, name: String? = null, color: String? = null, hidden: Boolean? = null): CalCalendar = io {
        client.send("PATCH", "/api/calendars/${CalIDs.path(id)}", buildJsonObject {
            if (name != null) put("name", name)
            if (color != null) put("color", color)
            if (hidden != null) put("hidden", hidden)
        })
    }

    /** Deletes it (the owner), or leaves one shared with you. */
    suspend fun deleteCalendar(id: String) { io { client.call("DELETE", "/api/calendars/${CalIDs.path(id)}") } }

    /** Who it is shared with (the owner only): the whole list. */
    suspend fun setGrants(id: String, grants: List<CalGrant>): CalCalendar = io {
        client.send("PUT", "/api/calendars/${CalIDs.path(id)}/grants", buildJsonObject {
            put("grants", kotlinx.serialization.json.JsonArray(grants.map { g ->
                buildJsonObject {
                    put("grantee", buildJsonObject { put("kind", g.grantee.kind); put("sub", g.grantee.sub) })
                    put("role", g.role)
                }
            }))
        })
    }

    /** One VCALENDAR (`text/calendar`). */
    suspend fun export(id: String): ByteArray = io { client.bytes("/api/calendars/${CalIDs.path(id)}/export", headers = mapOf("Accept" to "text/calendar")) }

    /** Reads a VCALENDAR into a calendar of yours: `{imported, skipped}`. */
    suspend fun importIcs(id: String, bytes: ByteArray): CalImported = io {
        val raw = client.raw("POST", "/api/calendars/${CalIDs.path(id)}/import", body = bytes.toRequestBody("text/calendar".toMediaType()))
        OwnWingJson.decodeFromString(String(raw.body))
    }

    /** Subscribes to a calendar on the web (`webcal://` is read as `https://`). */
    suspend fun subscribe(url: String, name: String? = null, color: String? = null): CalCalendar = io {
        client.send("POST", "/api/subscriptions", buildJsonObject {
            put("url", url)
            if (!name.isNullOrEmpty()) put("name", name)
            if (color != null) put("color", color)
        })
    }

    suspend fun refresh(id: String): CalCalendar = io { client.send("POST", "/api/calendars/${CalIDs.path(id)}/refresh") }

    // --- events ---

    /** The occurrences overlapping [from, to); [calendars]: only these. */
    suspend fun events(from: Instant, to: Instant, calendars: List<String>? = null): List<CalEvent> = io {
        val q = linkedMapOf("from" to CalDates.moment(from), "to" to CalDates.moment(to))
        if (!calendars.isNullOrEmpty()) q["calendars"] = calendars.joinToString(",")
        client.get<CalEvents>("/api/events", q).events
    }

    /** The series itself (occurrence null). */
    suspend fun event(id: String): CalEvent = io { client.get("/api/events/${CalIDs.path(id)}") }

    suspend fun createEvent(d: CalEventDraft): CalEvent = io {
        val body = d.body(series = true)
        body["calendar"] = JsonPrimitive(d.calendar)
        client.send("POST", "/api/events", JsonObject(body))
    }

    /**
     * Saves a change. [scope] THIS with an occurrence: only that occurrence (an exception); a new
     * calendar moves it. ALL from one occurrence: the series' own times move by as much as this one.
     */
    suspend fun updateEvent(e: CalEvent, d: CalEventDraft, scope: CalScope? = null): CalEvent = io {
        val body = d.body(series = scope != CalScope.THIS)
        if (e.etag.isNotEmpty()) body["etag"] = JsonPrimitive(e.etag)
        if (scope != null) body["scope"] = JsonPrimitive(scope.wire)
        if (scope == CalScope.THIS && e.occurrence != null) body["occurrence"] = JsonPrimitive(e.occurrence)
        if (scope == CalScope.ALL && e.occurrence != null) {
            val series: CalEvent = client.get("/api/events/${CalIDs.path(e.id)}")
            val (s, en) = d.wire
            val shifted = CalShift.series(series, e, s, en, d.zone)
            body["start"] = JsonPrimitive(shifted.first)
            body["end"] = JsonPrimitive(shifted.second)
            body["etag"] = JsonPrimitive(series.etag)
        }
        if (d.calendar != e.calendarId) body["calendar"] = JsonPrimitive(d.calendar)
        client.send("PATCH", "/api/events/${CalIDs.path(e.id)}", JsonObject(body))
    }

    /** Deletes an event; THIS of a repeating one: only that occurrence (an EXDATE). */
    suspend fun deleteEvent(e: CalEvent, scope: CalScope? = null) { io {
        val q = linkedMapOf<String, String>()
        if (scope != null) {
            q["scope"] = scope.wire
            e.occurrence?.let { q["occurrence"] = it }
        }
        client.call("DELETE", "/api/events/${CalIDs.path(e.id)}", null, q)
    } }

    /** Events you're invited to and haven't answered. */
    suspend fun invitations(): List<CalEvent> = io { client.get<CalInvitations>("/api/invitations").invitations }

    suspend fun answer(e: CalEvent, status: String): CalEvent = io {
        client.send("POST", "/api/invitations/${CalIDs.path(e.id)}", buildJsonObject { put("status", status) })
    }

    suspend fun freeBusy(from: Instant, to: Instant, people: List<String>): List<CalFreeBusyPerson> = io {
        client.get<CalFreeBusy>("/api/freebusy", mapOf("from" to CalDates.moment(from), "to" to CalDates.moment(to), "people" to people.joinToString(","))).people
    }

    suspend fun search(q: String, limit: Int = 30): CalSearch = io { client.get("/api/search", mapOf("q" to q, "limit" to limit.toString())) }

    /** The hub's Today card: what's left of today. */
    suspend fun today(days: Int = 1, zone: ZoneId = ZoneId.systemDefault()): TodayFeed = io { client.get("/api/today", mapOf("days" to days.toString(), "tz" to zone.id)) }

    private suspend fun <T> io(block: suspend () -> T): T = withContext(Dispatchers.IO) { block() }

    companion object {
        fun body(vararg pairs: Pair<String, JsonElement>) = JsonObject(mapOf(*pairs))
        val NULL: JsonElement = JsonNull
    }
}
