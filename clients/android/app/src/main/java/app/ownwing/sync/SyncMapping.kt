package app.ownwing.sync

import app.ownwing.calendar.CalDates
import app.ownwing.calendar.CalEvent
import app.ownwing.calendar.CalEventDraft
import app.ownwing.calendar.CalRepeat
import app.ownwing.calendar.CalRepeatState
import app.ownwing.contacts.ConAddress
import app.ownwing.contacts.ConContact
import app.ownwing.contacts.ConDate
import app.ownwing.contacts.ConDraft
import app.ownwing.contacts.ConLabeled
import app.ownwing.contacts.ConName
import app.ownwing.reminders.Reminder
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.ZoneOffset

/*
 * The two-way sync's pure part: how an OwnWing event, contact or reminder reads as a row of
 * Android's own calendar, contacts or tasks, and back. No Android classes here: the numbers are
 * the platform's constants (CalendarContract, ContactsContract, OpenTasks' TaskContract), so the JVM
 * tests cover it. The rows themselves are read and written in `CalendarSync`, `ContactsSync` and `TasksSync`.
 */

/** An event as Android's CalendarContract.Events holds it. */
data class PlatformEvent(
    val title: String,
    val location: String,
    val description: String,
    val dtStart: Long,
    /** null for a repeating event (it has a [duration] instead). */
    val dtEnd: Long?,
    val duration: String?,
    val allDay: Boolean,
    val timeZone: String,
    val rrule: String?,
    /** Minutes before the start. */
    val alertMinutes: List<Int>,
    /** Who is invited (CalendarContract.Attendees), and the organizer's name; empty for an event without guests. */
    val attendees: List<PlatformAttendee> = emptyList(),
    val organizer: String? = null,
    /** Your own answer as Android keeps it (`Events.SELF_ATTENDEE_STATUS`: 0 none, 1 accepted, 2 declined, 3 invited, 4 tentative), null when you aren't a guest. */
    val selfStatus: Int? = null,
)

/** A guest as an Attendees row: [relationship] 1 attendee, 2 organizer (CalendarContract.Attendees.RELATIONSHIP_*). */
data class PlatformAttendee(val name: String, val email: String, val status: Int, val relationship: Int = 1)

/** One changed occurrence of a repeating event: Android keeps it as its own row that points at the series by the original start. */
data class PlatformException(val originalInstanceMs: Long, val originalAllDay: Boolean, val event: PlatformEvent?) {
    /** An occurrence taken out of the series (an EXDATE): Android's cancelled exception row, which has no event of its own. */
    val canceled: Boolean get() = event == null
}

/** Invitations: the answer's two spellings (OwnWing's, Android's `ATTENDEE_STATUS_*`). */
object InviteMap {
    const val NONE = 0
    const val ACCEPTED = 1
    const val DECLINED = 2
    const val INVITED = 3
    const val TENTATIVE = 4

    fun toPlatform(status: String?): Int = when (status) {
        app.ownwing.calendar.CalStatus.ACCEPTED -> ACCEPTED
        app.ownwing.calendar.CalStatus.DECLINED -> DECLINED
        app.ownwing.calendar.CalStatus.TENTATIVE -> TENTATIVE
        else -> INVITED
    }

    /** OwnWing's answer for an Android status; null for those that aren't an answer (none, invited). */
    fun fromPlatform(status: Int?): String? = when (status) {
        ACCEPTED -> app.ownwing.calendar.CalStatus.ACCEPTED
        DECLINED -> app.ownwing.calendar.CalStatus.DECLINED
        TENTATIVE -> app.ownwing.calendar.CalStatus.TENTATIVE
        else -> null
    }

    /** What to answer on the server after Android's Calendar changed [selfStatus]; null when nothing changed or it isn't an answer. */
    fun answerFor(selfStatus: Int?, current: String?): String? =
        fromPlatform(selfStatus)?.takeIf { it != (current ?: app.ownwing.calendar.CalStatus.NEEDS_ACTION) }

    /** A guest without an address of their own: a stable one for Android's calendar to show (the reserved `.invalid` domain). */
    fun email(sub: String): String = "$sub@ownwing.invalid"
}

object EventMap {
    /** An OwnWing event (a series itself, or a single event) as Android's calendar writes it. */
    fun toPlatform(e: CalEvent, zone: ZoneId, me: String? = null, selfEmail: String = ""): PlatformEvent =
        base(e, zone).let { p ->
            val guests = e.attendees.map { PlatformAttendee(it.name, if (me != null && it.sub == me) selfEmail else InviteMap.email(it.sub), InviteMap.toPlatform(it.status)) }
            val org = e.organizer?.let { o -> PlatformAttendee(o.display, if (me != null && o.sub == me) selfEmail else InviteMap.email(o.sub), InviteMap.ACCEPTED, 2) }
            val mine = e.attendees.firstOrNull { me != null && it.sub == me }
            p.copy(
                attendees = if (guests.isEmpty()) emptyList() else listOfNotNull(org) + guests, organizer = e.organizer?.display,
                selfStatus = mine?.let { InviteMap.toPlatform(e.myStatus ?: it.status) },
            )
        }

    /**
     * The occurrences of a repeating event that differ from the series (moved, retitled, longer...):
     * Android keeps each as an exception row. [occurrences] are what the server answered for a range.
     */
    fun exceptions(series: CalEvent, occurrences: List<CalEvent>, zone: ZoneId, me: String? = null, selfEmail: String = ""): List<PlatformException> {
        val length = series.endAt(zone).epochSecond - series.startAt(zone).epochSecond
        return occurrences.filter { it.occurrence != null }.mapNotNull { o ->
            val orig = CalDates.instant(o.occurrence!!, zone) ?: return@mapNotNull null
            val moved = o.startAt(zone) != orig
            val longer = o.endAt(zone).epochSecond - o.startAt(zone).epochSecond != length
            val edited = o.title != series.title || o.location != series.location || o.notes != series.notes || o.alerts != series.alerts
            if (!moved && !longer && !edited) return@mapNotNull null
            val allDay = CalDates.isDay(o.occurrence)
            val ms = if (allDay) LocalDate.parse(o.occurrence.take(10)).atStartOfDay().toInstant(ZoneOffset.UTC).toEpochMilli() else orig.toEpochMilli()
            PlatformException(ms, allDay, toPlatform(o.copy(rrule = null, repeat = null), zone, me, selfEmail))
        }
    }

    /** The series' deleted occurrences (EXDATE) as cancelled exception rows; an occurrence that was also changed is not listed twice. */
    fun deletedOccurrences(series: CalEvent, zone: ZoneId): List<PlatformException> = series.exdates.distinct().mapNotNull { x ->
        val allDay = CalDates.isDay(x)
        val ms = if (allDay) runCatching { LocalDate.parse(x.take(10)).atStartOfDay().toInstant(ZoneOffset.UTC).toEpochMilli() }.getOrNull()
        else CalDates.instant(x, zone)?.toEpochMilli()
        ms?.let { PlatformException(it, allDay, null) }
    }

    /** The occurrence an exception row stands for, as the server writes it (a date, or a moment). */
    fun occurrenceOf(originalInstanceMs: Long, allDay: Boolean): String =
        if (allDay) Instant.ofEpochMilli(originalInstanceMs).atZone(ZoneOffset.UTC).toLocalDate().toString() else CalDates.moment(Instant.ofEpochMilli(originalInstanceMs))

    private fun base(e: CalEvent, zone: ZoneId): PlatformEvent {
        val repeating = e.rrule != null
        if (e.isAllDay) {
            // an all-day event is UTC midnights in Android's calendar, whatever the phone's zone
            val s = LocalDate.parse(e.start.take(10))
            val en = runCatching { LocalDate.parse(e.end.take(10)) }.getOrDefault(s.plusDays(1)).let { if (it <= s) s.plusDays(1) else it }
            val days = java.time.temporal.ChronoUnit.DAYS.between(s, en)
            return PlatformEvent(
                e.title, e.location, e.notes, s.atStartOfDay().toInstant(ZoneOffset.UTC).toEpochMilli(),
                if (repeating) null else en.atStartOfDay().toInstant(ZoneOffset.UTC).toEpochMilli(), if (repeating) "P${days}D" else null,
                true, "UTC", e.rrule, e.alerts.map { it.before / 60 },
            )
        }
        val s = e.startAt(zone)
        val en = e.endAt(zone)
        return PlatformEvent(
            e.title, e.location, e.notes, s.toEpochMilli(), if (repeating) null else en.toEpochMilli(),
            if (repeating) "P${maxOf(0L, en.epochSecond - s.epochSecond)}S" else null,
            false, e.timeZone ?: "UTC", e.rrule, e.alerts.map { it.before / 60 },
        )
    }

    /** What an Android calendar row says, as the draft the server takes; the fields Android doesn't hold come from [base]. */
    fun toDraft(p: PlatformEvent, calendar: String, base: CalEvent?, zone: ZoneId): CalEventDraft {
        val seconds = p.duration?.let(::durationSeconds)
        val start: LocalDateTime
        val end: LocalDateTime
        if (p.allDay) {
            val s = Instant.ofEpochMilli(p.dtStart).atZone(ZoneOffset.UTC).toLocalDate()
            val endMs = p.dtEnd ?: (p.dtStart + (seconds ?: 86400) * 1000)
            val last = Instant.ofEpochMilli(endMs).atZone(ZoneOffset.UTC).toLocalDate().minusDays(1)
            start = s.atStartOfDay()
            end = maxOf(s, last).atStartOfDay()
        } else {
            start = LocalDateTime.ofInstant(Instant.ofEpochMilli(p.dtStart), zone)
            end = LocalDateTime.ofInstant(Instant.ofEpochMilli(p.dtEnd ?: (p.dtStart + (seconds ?: 3600) * 1000)), zone)
        }
        val rule = p.rrule?.takeIf { it.isNotBlank() }?.removePrefix("RRULE:")
        val state = CalRepeatState.of(rule?.let { CalRepeat.ofRule(it) }, start.toLocalDate())
        return CalEventDraft(
            calendar = calendar, title = p.title, allDay = p.allDay, start = start, end = maxOf(end, start),
            timeZone = if (p.allDay) null else (base?.timeZone ?: p.timeZone.takeIf { it != "UTC" } ?: zone.id), location = p.location, notes = p.description,
            url = base?.url ?: "", repeatState = state, keptRule = rule, originalRepeat = state, alerts = p.alertMinutes.map { it * 60 }.sorted(),
            attendees = base?.attendees?.map { it.sub } ?: emptyList(), busy = base?.busy ?: true, zone = zone,
        )
    }

    /** `P3600S`, `PT1H30M`, `P2D`, `P1W` → seconds. */
    fun durationSeconds(d: String): Long? {
        val m = Regex("^P(?:(\\d+)W)?(?:(\\d+)D)?(?:T?(?:(\\d+)H)?(?:(\\d+)M)?(?:(\\d+)S)?)?$").matchEntire(d.trim()) ?: return null
        fun g(i: Int) = m.groupValues[i].toLongOrNull() ?: 0L
        return g(1) * 604800 + g(2) * 86400 + g(3) * 3600 + g(4) * 60 + g(5)
    }
}

/** A contact field with the platform's type number and, for a custom type, its label. */
data class PlatformField(val type: Int, val label: String, val value: String)

data class PlatformAddress(val type: Int, val label: String, val street: String, val city: String, val region: String, val postalCode: String, val country: String)

/** A contact as Android's ContactsContract data rows hold it. */
data class PlatformContact(
    val name: ConName,
    val displayName: String,
    val company: String,
    val department: String,
    val title: String,
    val phones: List<PlatformField>,
    val emails: List<PlatformField>,
    val addresses: List<PlatformAddress>,
    val urls: List<PlatformField>,
    val notes: String,
    /** `YYYY-MM-DD` or `--MM-DD`. */
    val birthday: String?,
    /** The groups (titles) the card is in, and its relations; null when the platform side didn't say (kept as the card had them). */
    val groups: List<String>? = null,
    val relations: List<PlatformRelation>? = null,
)

/** A relation row (`CommonDataKinds.Relation`): [type] is the platform's number, [label] the custom one. */
data class PlatformRelation(val type: Int, val label: String, val name: String)

object ContactMap {
    /** ContactsContract.CommonDataKinds.*.TYPE_CUSTOM */
    const val CUSTOM = 0

    private val phoneTypes = mapOf("home" to 1, "mobile" to 2, "iphone" to 2, "work" to 3, "work-fax" to 4, "home-fax" to 5, "pager" to 6, "other" to 7, "main" to 12)
    private val emailTypes = mapOf("home" to 1, "work" to 2, "other" to 3)
    private val addressTypes = mapOf("home" to 1, "work" to 2, "other" to 3)
    private val urlTypes = mapOf("homepage" to 1, "home" to 4, "work" to 5, "other" to 7)

    private fun type(label: String, table: Map<String, Int>): Pair<Int, String> =
        table[label.lowercase()]?.let { it to "" } ?: (if (label.isBlank()) table.getValue("other") to "" else CUSTOM to label)

    private fun label(type: Int, custom: String, table: Map<String, Int>, preferred: List<String>): String =
        if (type == CUSTOM) custom.ifBlank { "other" } else preferred.firstOrNull { table[it] == type } ?: "other"

    /** ContactsContract.CommonDataKinds.Relation.TYPE_*; OwnWing's other labels (sibling, other...) go as custom ones. */
    private val relationTypes = mapOf("assistant" to 1, "brother" to 2, "child" to 3, "partner" to 10, "father" to 5, "friend" to 6, "manager" to 7, "mother" to 8, "parent" to 9, "sister" to 13, "spouse" to 14)

    fun relationToPlatform(r: app.ownwing.contacts.ConRelation): PlatformRelation =
        relationTypes[r.label.lowercase()]?.let { PlatformRelation(it, "", r.name) } ?: PlatformRelation(CUSTOM, r.label.ifBlank { "other" }, r.name)

    fun relationFromPlatform(r: PlatformRelation): app.ownwing.contacts.ConRelation = app.ownwing.contacts.ConRelation(
        if (r.type == CUSTOM) r.label.ifBlank { "other" }
        else when (r.type) { 4 -> "partner"; 11, 12 -> "other"; else -> relationTypes.entries.firstOrNull { it.value == r.type }?.key ?: "other" },
        r.name,
    )

    private val phoneOrder = listOf("home", "mobile", "work", "work-fax", "home-fax", "pager", "other", "main")
    private val emailOrder = listOf("home", "work", "other")
    private val urlOrder = listOf("homepage", "home", "work", "other")

    fun toPlatform(c: ConContact): PlatformContact = PlatformContact(
        c.name, c.displayName, c.company, c.department, c.title,
        c.phones.map { f -> type(f.label, phoneTypes).let { PlatformField(it.first, it.second, f.value) } },
        c.emails.map { f -> type(f.label, emailTypes).let { PlatformField(it.first, it.second, f.value) } },
        c.addresses.map { a -> type(a.label, addressTypes).let { PlatformAddress(it.first, it.second, a.street, a.city, a.region, a.postalCode, a.country) } },
        c.urls.map { f -> type(f.label, urlTypes).let { PlatformField(it.first, it.second, f.value) } },
        c.notes, c.birthday, c.groups, c.relations.map(::relationToPlatform),
    )

    /**
     * What an Android contact says, as the draft the server takes. What Android's rows don't carry (social
     * profiles, dates, relations, groups, the favourite star, the phonetic names) stays as [base] had it.
     */
    fun toDraft(p: PlatformContact, book: String, base: ConContact?): ConDraft {
        val seed = base?.let { ConDraft.of(it) } ?: ConDraft(book = book)
        val company = p.name.given.isEmpty() && p.name.family.isEmpty() && p.company.isNotEmpty() && p.displayName == p.company
        return seed.copy(
            kind = if (company) "company" else "person",
            name = p.name.copy(phoneticGiven = seed.name.phoneticGiven, phoneticFamily = seed.name.phoneticFamily),
            company = p.company, department = p.department, title = p.title,
            phones = p.phones.filter { it.value.isNotBlank() }.map { ConLabeled(label(it.type, it.label, phoneTypes, phoneOrder), it.value) },
            emails = p.emails.filter { it.value.isNotBlank() }.map { ConLabeled(label(it.type, it.label, emailTypes, emailOrder), it.value) },
            addresses = p.addresses.map { ConAddress(label(it.type, it.label, addressTypes, emailOrder), it.street, it.city, it.region, it.postalCode, it.country) }.filter { !it.isEmpty },
            urls = p.urls.filter { it.value.isNotBlank() }.map { ConLabeled(label(it.type, it.label, urlTypes, urlOrder), it.value) },
            notes = p.notes, birthday = p.birthday?.let { ConDate.parse(it) },
            groups = p.groups?.filter { it.isNotBlank() }?.distinct() ?: seed.groups,
            relations = p.relations?.filter { it.name.isNotBlank() }?.map(::relationFromPlatform) ?: seed.relations,
        )
    }
}

/** A reminder as OpenTasks' TaskContract.Tasks holds it. */
data class PlatformTask(
    val title: String,
    val description: String,
    /** ms since 1970, null when there is no due date. */
    val due: Long?,
    val allDay: Boolean,
    val timeZone: String?,
    /** 1 highest … 9 lowest, 0 none (iCalendar's, as OpenTasks keeps it). */
    val priority: Int,
    /** 0 needs action, 2 completed (TaskContract.Tasks.STATUS_*). */
    val status: Int,
    val completed: Long?,
    val rrule: String?,
)

object TaskMap {
    const val STATUS_NEEDS_ACTION = 0
    const val STATUS_COMPLETED = 2

    fun toPlatform(r: Reminder, zone: ZoneId): PlatformTask {
        val due = r.due
        val allDay = r.dueIsDay
        val dueMs = when {
            due == null -> null
            allDay -> LocalDate.parse(due.take(10)).atStartOfDay().toInstant(ZoneOffset.UTC).toEpochMilli()
            else -> app.ownwing.calendar.CalDates.instant(due, zone)?.toEpochMilli()
        }
        return PlatformTask(
            r.title, r.notes, dueMs, allDay, if (allDay) "UTC" else zone.id, r.priority,
            if (r.completed) STATUS_COMPLETED else STATUS_NEEDS_ACTION, r.completedAt, r.rrule,
        )
    }

    /** The due as the server takes it: a date for an all-day task, a moment otherwise. */
    fun dueWire(t: PlatformTask): String? = t.due?.let { ms ->
        if (t.allDay) Instant.ofEpochMilli(ms).atZone(ZoneOffset.UTC).toLocalDate().toString() else app.ownwing.calendar.CalDates.moment(Instant.ofEpochMilli(ms))
    }
}

/** The sync's account names and sessions, apart from Android so the JVM tests them. */
object SyncRules {
    /** The Android account for a person on a server: `<username>@<host>`. */
    fun accountName(username: String, host: String) = "$username@$host"

    /** Whose account that is (a username has no `@` of its own, a host never does). */
    fun username(accountName: String) = accountName.substringBeforeLast('@')
}

/**
 * A person's session put away while someone else is active (`acct.<username>.<key>`, what
 * `Accounts.park` wrote), seen as an ordinary store: a sync for that account refreshes and saves
 * its tokens there, never touching the active person's.
 */
class ParkedStore(private val inner: app.ownwing.core.CredentialStore, private val username: String) : app.ownwing.core.CredentialStore {
    private fun key(k: String) = app.ownwing.app.Accounts.parkKey(username, k)
    override fun load(key: String): String? = inner.load(key(key))
    override fun save(key: String, value: String?) = inner.save(key(key), value)
}
