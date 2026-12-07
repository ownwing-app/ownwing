package app.ownwing

import app.ownwing.calendar.CalEvent
import app.ownwing.calendar.CalEvents
import app.ownwing.contacts.ConContacts
import app.ownwing.core.OwnWingJson
import app.ownwing.reminders.RemindersAnswer
import app.ownwing.sync.ContactMap
import app.ownwing.sync.EventMap
import app.ownwing.sync.ParkedStore
import app.ownwing.sync.SyncRules
import app.ownwing.sync.TaskMap
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.time.LocalDate
import java.time.ZoneId

/** How an OwnWing event, card or reminder reads as a row of Android's own apps, and back (no Android classes: the JVM covers it). */
class SyncMapTest {
    private fun fixture(path: String) = File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", path).readText()
    private val toronto = ZoneId.of("America/Toronto")
    private val utc = ZoneId.of("UTC")

    @Test fun a_timed_event_round_trips_through_android() {
        val e = OwnWingJson.decodeFromString<CalEvents>(fixture("calendar/events.json")).events.first { it.title == "Dentist" }
        val p = EventMap.toPlatform(e, toronto)
        assertEquals(e.startAt(toronto).toEpochMilli(), p.dtStart)
        assertEquals(e.endAt(toronto).toEpochMilli(), p.dtEnd)
        assertEquals(listOf(15), p.alertMinutes)
        assertEquals("America/Toronto", p.timeZone)
        val d = EventMap.toDraft(p, e.calendarId, e, toronto)
        assertEquals(e.start, d.wire.first)
        assertEquals(e.end, d.wire.second)
        assertEquals(listOf(900), d.alerts)
        assertNull(d.rrule)
    }

    @Test fun an_all_day_event_is_utc_midnights_and_back() {
        val e = OwnWingJson.decodeFromString<CalEvents>(fixture("calendar/events.json")).events.first { it.title == "Ski trip" }
        val p = EventMap.toPlatform(e, toronto)
        assertTrue(p.allDay)
        assertEquals("UTC", p.timeZone)
        assertEquals(3 * 86400_000L, p.dtEnd!! - p.dtStart)
        val d = EventMap.toDraft(p, e.calendarId, e, toronto)
        assertEquals("2026-12-26" to "2026-12-29", d.wire)
        assertEquals(LocalDate.of(2026, 12, 28), d.end.toLocalDate())
    }

    @Test fun a_repeating_event_has_a_duration_and_keeps_its_rule() {
        val e = CalEvent(id = "a/b/c", title = "Stand-up", start = "2026-12-07T14:30:00Z", end = "2026-12-07T14:45:00Z", rrule = "FREQ=WEEKLY;BYDAY=MO,WE,FR", timeZone = "America/Toronto")
        val p = EventMap.toPlatform(e, utc)
        assertNull(p.dtEnd)
        assertEquals("P900S", p.duration)
        val d = EventMap.toDraft(p.copy(rrule = "RRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR;WKST=SU"), "a/b", e, utc)
        assertEquals("FREQ=WEEKLY;BYDAY=MO,WE,FR;WKST=SU", d.rrule)
        assertEquals("2026-12-07T14:45:00Z", d.wire.second)
        assertEquals(900L, EventMap.durationSeconds("P900S"))
        assertEquals(5400L, EventMap.durationSeconds("PT1H30M"))
        assertEquals(172800L, EventMap.durationSeconds("P2D"))
        assertEquals(604800L, EventMap.durationSeconds("P1W"))
        assertNull(EventMap.durationSeconds("later"))
    }

    @Test fun a_card_round_trips_and_keeps_what_android_lacks() {
        val c = OwnWingJson.decodeFromString<ConContacts>(fixture("contacts/contacts.json")).contacts.first { it.displayName == "Sam Rivera" }
        val p = ContactMap.toPlatform(c)
        assertEquals(listOf(2, 0), p.phones.map { it.type })
        assertEquals("Cabin", p.phones[1].label)
        assertEquals(listOf(1, 2), p.emails.map { it.type })
        assertEquals("Springfield", p.addresses.first().city)
        val d = ContactMap.toDraft(p, c.bookId, c)
        assertEquals(c.phones.map { it.value to it.label.lowercase() }, d.phones.map { it.value to it.label.lowercase() }.map { (v, l) -> v to if (l == "mobile") "mobile" else l })
        assertEquals("Cabin", d.phones[1].label)
        assertEquals(c.emails.map { it.label }, d.emails.map { it.label })
        // not in Android's rows: kept from the server's card
        assertEquals(c.groups, d.groups)
        assertEquals(c.relations, d.relations)
        assertEquals(c.social, d.social)
        assertTrue(d.favorite)
        assertEquals("1990-05-17", d.birthday?.wire)
        assertEquals("Example Co", d.company)
        assertTrue(d.valid)
    }

    @Test fun a_new_android_contact_becomes_a_new_draft() {
        val p = ContactMap.toPlatform(OwnWingJson.decodeFromString<ConContacts>(fixture("contacts/contacts.json")).contacts.first())
        val d = ContactMap.toDraft(p.copy(phones = emptyList(), emails = emptyList(), birthday = null, groups = null, relations = null), "alex/contacts", null)
        assertEquals("alex/contacts", d.book)
        assertFalse(d.favorite)
        assertEquals(emptyList<String>(), d.groups)
        assertNull(d.birthday)
    }

    @Test fun reminders_read_as_tasks() {
        val list = OwnWingJson.decodeFromString<RemindersAnswer>(fixture("calendar/reminders.json")).reminders
        val milk = TaskMap.toPlatform(list.first { it.title == "Milk" }, toronto)
        assertTrue(milk.allDay)
        assertEquals("UTC", milk.timeZone)
        assertEquals("2026-12-03", TaskMap.dueWire(milk))
        val taxes = TaskMap.toPlatform(list.first { it.title == "File the taxes" }, toronto)
        assertFalse(taxes.allDay)
        assertEquals("2026-12-04T22:00:00Z", TaskMap.dueWire(taxes))
        assertEquals(TaskMap.STATUS_NEEDS_ACTION, taxes.status)
        assertEquals(TaskMap.STATUS_COMPLETED, TaskMap.toPlatform(list.first().copy(completed = true), toronto).status)
    }

    // --- invitations, changed occurrences, groups, relations ---

    @Test fun guests_and_your_answer_ride_along() {
        val e = CalEvent(
            id = "a/b/c", title = "Dinner", start = "2026-12-07T23:00:00Z", end = "2026-12-08T01:00:00Z",
            organizer = app.ownwing.calendar.CalPerson("u_alex", "alex", "Alex"),
            attendees = listOf(app.ownwing.calendar.CalAttendee("u_sam", "Sam", "accepted"), app.ownwing.calendar.CalAttendee("u_me", "Me", "needs-action")),
        )
        val p = EventMap.toPlatform(e, utc, "u_me", "me@example.com")
        assertEquals(3, p.attendees.size)
        assertEquals(2, p.attendees.first().relationship)
        assertEquals("me@example.com", p.attendees.last().email)
        assertEquals("u_sam@ownwing.invalid", p.attendees[1].email)
        assertEquals(app.ownwing.sync.InviteMap.INVITED, p.selfStatus)
        assertNull(EventMap.toPlatform(e.copy(attendees = emptyList()), utc, "u_me").selfStatus)
        assertTrue(EventMap.toPlatform(e.copy(attendees = emptyList(), organizer = null), utc).attendees.isEmpty())
    }

    @Test fun an_answer_in_androids_calendar_goes_to_the_server_once() {
        val i = app.ownwing.sync.InviteMap
        assertEquals("accepted", i.answerFor(i.ACCEPTED, "needs-action"))
        assertEquals("declined", i.answerFor(i.DECLINED, "tentative"))
        assertNull(i.answerFor(i.ACCEPTED, "accepted"))
        assertNull(i.answerFor(i.INVITED, "accepted"))
        assertNull(i.answerFor(null, null))
        assertEquals(i.TENTATIVE, i.toPlatform("tentative"))
        assertEquals(i.INVITED, i.toPlatform("needs-action"))
    }

    @Test fun only_changed_occurrences_become_exceptions() {
        val series = CalEvent(id = "a/b/c", title = "Stand-up", start = "2026-12-07T14:30:00Z", end = "2026-12-07T14:45:00Z", rrule = "FREQ=WEEKLY")
        val same = series.copy(rrule = null, occurrence = "2026-12-14T14:30:00Z", start = "2026-12-14T14:30:00Z", end = "2026-12-14T14:45:00Z")
        val moved = series.copy(rrule = null, occurrence = "2026-12-21T14:30:00Z", start = "2026-12-21T16:00:00Z", end = "2026-12-21T16:15:00Z")
        val renamed = series.copy(rrule = null, occurrence = "2026-12-28T14:30:00Z", start = "2026-12-28T14:30:00Z", end = "2026-12-28T14:45:00Z", title = "Holiday stand-up")
        val x = EventMap.exceptions(series, listOf(same, moved, renamed), utc)
        assertEquals(2, x.size)
        assertEquals(java.time.Instant.parse("2026-12-21T14:30:00Z").toEpochMilli(), x[0].originalInstanceMs)
        assertEquals(java.time.Instant.parse("2026-12-21T16:00:00Z").toEpochMilli(), x[0].event!!.dtStart)
        assertNull(x[0].event!!.rrule)
        assertEquals("Holiday stand-up", x[1].event!!.title)
        assertEquals("2026-12-21T14:30:00Z", EventMap.occurrenceOf(x[0].originalInstanceMs, false))
    }

    @Test fun an_all_day_exception_is_found_by_its_date() {
        val series = CalEvent(id = "a/b/c", title = "Bins", start = "2026-12-07", end = "2026-12-08", allDay = true, rrule = "FREQ=WEEKLY")
        val moved = series.copy(rrule = null, occurrence = "2026-12-14", start = "2026-12-15", end = "2026-12-16")
        val x = EventMap.exceptions(series, listOf(moved), utc).single()
        assertTrue(x.originalAllDay)
        assertEquals("2026-12-14", EventMap.occurrenceOf(x.originalInstanceMs, true))
    }

    @Test fun deleted_occurrences_become_cancelled_rows() {
        val series = CalEvent(id = "a/b/c", title = "Stand-up", start = "2026-12-07T14:30:00Z", end = "2026-12-07T14:45:00Z", rrule = "FREQ=WEEKLY", exdates = listOf("2026-12-14T14:30:00Z", "2026-12-14T14:30:00Z", "2026-12-21T14:30:00Z"))
        val x = EventMap.deletedOccurrences(series, utc)
        assertEquals(2, x.size)
        assertTrue(x.all { it.canceled && !it.originalAllDay })
        assertEquals(java.time.Instant.parse("2026-12-14T14:30:00Z").toEpochMilli(), x[0].originalInstanceMs)
        val days = EventMap.deletedOccurrences(series.copy(allDay = true, exdates = listOf("2026-12-14")), utc).single()
        assertTrue(days.originalAllDay)
        assertEquals("2026-12-14", EventMap.occurrenceOf(days.originalInstanceMs, true))
        assertTrue(EventMap.deletedOccurrences(series.copy(exdates = listOf("garbage")), utc).isEmpty())
    }

    @Test fun each_account_syncs_with_its_own_parked_session() {
        assertEquals("alex@ownwing.example.com", SyncRules.accountName("alex", "ownwing.example.com"))
        assertEquals("alex", SyncRules.username("alex@ownwing.example.com"))
        val secrets = app.ownwing.core.MemoryStore()
        secrets.save("acct.sam.ownwingid", "hrt_sam")
        secrets.save("ownwingid", "hrt_alex")
        val sam = ParkedStore(secrets, "sam")
        assertEquals("hrt_sam", sam.load("ownwingid"))
        sam.save("ownwingid", "hrt_sam2") // a refresh rotates it
        assertEquals("hrt_sam2", secrets.load("acct.sam.ownwingid"))
        assertEquals("hrt_alex", secrets.load("ownwingid"))
        sam.save("ownwingid", null)
        assertNull(secrets.load("acct.sam.ownwingid"))
    }

    @Test fun relations_and_groups_ride_along_with_a_card() {
        val c = OwnWingJson.decodeFromString<ConContacts>(fixture("contacts/contacts.json")).contacts.first { it.relations.isNotEmpty() || it.groups.isNotEmpty() }
        val p = ContactMap.toPlatform(c)
        assertEquals(c.groups, p.groups)
        assertEquals(c.relations.size, p.relations!!.size)
        val d = ContactMap.toDraft(p, c.bookId, c)
        assertEquals(c.groups, d.groups)
        assertEquals(c.relations.map { it.label to it.name }, d.relations.map { it.label to it.name })
        // Android didn't say: the card's own stay
        val kept = ContactMap.toDraft(p.copy(groups = null, relations = null), c.bookId, c)
        assertEquals(c.groups, kept.groups)
    }

    @Test fun relation_labels_map_both_ways() {
        val spouse = ContactMap.relationToPlatform(app.ownwing.contacts.ConRelation("spouse", "Sam"))
        assertEquals(14, spouse.type)
        assertEquals("spouse", ContactMap.relationFromPlatform(spouse).label)
        val sibling = ContactMap.relationToPlatform(app.ownwing.contacts.ConRelation("sibling", "Kit"))
        assertEquals(ContactMap.CUSTOM, sibling.type)
        assertEquals("sibling", ContactMap.relationFromPlatform(sibling).label)
        assertEquals("other", ContactMap.relationFromPlatform(app.ownwing.sync.PlatformRelation(12, "", "Kin")).label)
    }
}
