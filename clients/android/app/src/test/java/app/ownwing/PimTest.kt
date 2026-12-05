package app.ownwing

import app.ownwing.calendar.CalCalendars
import app.ownwing.calendar.CalCounts
import app.ownwing.calendar.CalDates
import app.ownwing.calendar.CalEvent
import app.ownwing.calendar.CalEventDraft
import app.ownwing.calendar.CalEvents
import app.ownwing.calendar.CalFreeBusy
import app.ownwing.calendar.CalGroups
import app.ownwing.calendar.CalIDs
import app.ownwing.calendar.CalInvitations
import app.ownwing.calendar.CalKind
import app.ownwing.calendar.CalLayout
import app.ownwing.calendar.CalMe
import app.ownwing.calendar.CalPeople
import app.ownwing.calendar.CalRepeat
import app.ownwing.calendar.CalRepeatState
import app.ownwing.calendar.CalSearch
import app.ownwing.calendar.CalSettings
import app.ownwing.calendar.CalStatus
import app.ownwing.calendar.Today
import app.ownwing.calendar.TodayFeed
import app.ownwing.contacts.ConBirthdays
import app.ownwing.contacts.ConBooks
import app.ownwing.contacts.ConContact
import app.ownwing.contacts.ConContacts
import app.ownwing.contacts.ConDate
import app.ownwing.contacts.ConDraft
import app.ownwing.contacts.ConDuplicates
import app.ownwing.contacts.ConGroups
import app.ownwing.contacts.ConImported
import app.ownwing.contacts.ConLayout
import app.ownwing.contacts.ConMe
import app.ownwing.contacts.ConPhotosPeople
import app.ownwing.contacts.ConSearch
import app.ownwing.contacts.ConSettings
import app.ownwing.core.OwnWingJson
import app.ownwing.reminders.ReminderPatch
import app.ownwing.reminders.ReminderRules
import app.ownwing.reminders.RemindersAnswer
import app.ownwing.reminders.SmartList
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId

/** The Calendar, Reminders and Contacts fixtures decode into the Android models, and the logic the web and the iPhone share behaves the same. */
class PimTest {
    private fun fixture(path: String): String = File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", path).readText()
    private inline fun <reified T> fx(path: String): T = OwnWingJson.decodeFromString<T>(fixture(path))
    private val utc = ZoneId.of("UTC")
    private val toronto = ZoneId.of("America/Toronto")

    // --- Calendar contract ---

    @Test fun calendars_decode_with_roles_and_grants() {
        val cals = fx<CalCalendars>("calendar/calendars.json").calendars
        assertTrue(cals.size >= 3)
        val mine = cals.first { it.id == "alex/calendar" }
        assertEquals("owner", mine.role)
        assertTrue(mine.shareable && mine.writable)
        assertEquals("editor", mine.grants.first().role)
        assertTrue(cals.any { it.kind == CalKind.REMINDERS })
        val groups = CalGroups.of(cals, CalKind.EVENTS).toMap()
        assertTrue(groups.getValue(CalGroups.Group.MINE).any { it.id == "alex/calendar" })
        assertEquals("alex/calendar", CalGroups.defaultTarget(cals, CalKind.EVENTS)?.id)
    }

    @Test fun events_decode_and_repeat() {
        val events = fx<CalEvents>("calendar/events.json").events
        val dentist = events.first { it.title == "Dentist" }
        assertEquals(listOf(900), dentist.alerts.map { it.before })
        assertEquals("America/Toronto", dentist.timeZone)
        assertFalse(dentist.repeats)
        val standup = events.first { it.title == "Stand-up" }
        assertTrue(standup.repeats)
        assertEquals("FREQ=WEEKLY;BYDAY=MO,WE,FR", standup.rrule)
        assertNotNull(standup.occurrence)
        val xmas = events.first { it.title == "Christmas Day" }
        assertTrue(xmas.isAllDay)
        assertEquals("sam/school", CalIDs.parent("sam/school/50CC5223"))
    }

    @Test fun invitations_me_settings_people_search_freebusy() {
        val inv = fx<CalInvitations>("calendar/invitations.json").invitations.first()
        assertEquals(CalStatus.NEEDS_ACTION, inv.myStatus)
        assertEquals("Sam", inv.organizer?.name)
        val me = fx<CalMe>("calendar/me.json")
        assertEquals("alex", me.person.username)
        assertEquals(1, me.settings.weekStart)
        assertEquals("CA", fx<CalSettings>("calendar/settings.json").holidays)
        assertEquals(2, fx<CalPeople>("calendar/people.json").people.size)
        assertEquals("event", fx<CalSearch>("calendar/search.json").items.first().kind)
        assertEquals(1, fx<CalFreeBusy>("calendar/freebusy.json").people.first().busy.size)
        val counts = fx<CalCounts>("calendar/counts.json")
        assertEquals(3, counts.all)
        assertEquals(2, counts.lists["alex/reminders"])
    }

    @Test fun today_feeds_become_the_hub_lines() {
        val cal = fx<TodayFeed>("calendar/today.json")
        val rem = fx<TodayFeed>("calendar/today-reminders.json")
        assertEquals("calendar", cal.app)
        val before = cal.items.first().start!! - 3_600_000
        val lines = Today.lines(listOf(cal, rem), nowMs = before)
        assertEquals(2, lines.size)
        assertTrue(lines.any { it.item.isReminder })
        // an event that has ended is gone, a reminder past its due is overdue
        val after = Today.lines(listOf(cal, rem), nowMs = cal.items.first().end!! + 1_000_000_000.0)
        assertEquals(listOf(true), after.map { it.item.isReminder }.distinct())
        assertTrue(after.single().overdue)
    }

    // --- dates and layout ---

    @Test fun dates_read_both_forms() {
        assertTrue(CalDates.isDay("2026-12-04"))
        assertEquals("2026-12-04T15:00:00Z", CalDates.moment(CalDates.instant("2026-12-04T15:00:00Z", utc)!!))
        assertEquals("2026-12-04T15:00:00Z", CalDates.moment(CalDates.instant("2026-12-04T10:00:00-05:00", utc)!!))
        assertEquals(CalDates.instant("2026-12-04", toronto)!!.atZone(toronto).toLocalDate(), LocalDate.of(2026, 12, 4))
    }

    private fun ev(id: String, s: String, e: String, allDay: Boolean = false) = CalEvent(id = id, title = id, start = s, end = e, allDay = allDay)

    @Test fun all_day_and_timed_events_touch_days() {
        val trip = ev("trip", "2026-12-26", "2026-12-29", true)
        assertTrue(CalLayout.touches(trip, LocalDate.of(2026, 12, 28), utc))
        assertFalse(CalLayout.touches(trip, LocalDate.of(2026, 12, 29), utc))
        val late = ev("late", "2026-12-04T23:00:00Z", "2026-12-05T01:00:00Z")
        assertTrue(CalLayout.touches(late, LocalDate.of(2026, 12, 4), utc))
        assertTrue(CalLayout.touches(late, LocalDate.of(2026, 12, 5), utc))
        assertFalse(CalLayout.touches(late, LocalDate.of(2026, 12, 6), utc))
        val list = CalLayout.eventsOn(LocalDate.of(2026, 12, 5), listOf(late, ev("x", "2026-12-05", "2026-12-06", true)), utc)
        assertEquals(listOf("x", "late"), list.map { it.id })
    }

    @Test fun overlapping_events_share_lanes() {
        val a = ev("a", "2026-12-04T10:00:00Z", "2026-12-04T11:00:00Z")
        val b = ev("b", "2026-12-04T10:30:00Z", "2026-12-04T11:30:00Z")
        val c = ev("c", "2026-12-04T13:00:00Z", "2026-12-04T14:00:00Z")
        val placed = CalLayout.lanes(listOf(a, b, c), utc).associateBy { it.event.id }
        assertEquals(0, placed.getValue("a").lane)
        assertEquals(1, placed.getValue("b").lane)
        assertEquals(2, placed.getValue("a").lanes)
        assertEquals(1, placed.getValue("c").lanes)
        val (s, e) = CalLayout.minutes(c, LocalDate.of(2026, 12, 4), utc)
        assertEquals(13 * 60.0, s, 0.01)
        assertEquals(14 * 60.0, e, 0.01)
    }

    @Test fun month_grid_and_week_start() {
        val weeks = CalLayout.month(LocalDate.of(2026, 12, 15), DayOfWeek.MONDAY)
        assertEquals(5, weeks.size)
        assertEquals(LocalDate.of(2026, 11, 30), weeks.first().first())
        assertEquals(DayOfWeek.SUNDAY, CalLayout.firstDay(0))
        assertEquals(DayOfWeek.SATURDAY, CalLayout.firstDay(6))
        assertEquals(DayOfWeek.MONDAY, CalLayout.firstDay(null))
        assertEquals(LocalDate.of(2026, 12, 6), CalLayout.startOfWeek(LocalDate.of(2026, 12, 9), DayOfWeek.SUNDAY))
    }

    // --- repeat ---

    @Test fun repeat_state_reads_and_writes_rules() {
        val start = LocalDate.of(2026, 12, 7)
        assertEquals(CalRepeatState.Kind.WEEKDAYS, CalRepeatState.of(CalRepeat.ofRule("FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR"), start).kind)
        val every2 = CalRepeatState.of(CalRepeat.ofRule("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE;UNTIL=20270101T235959Z"), start)
        assertEquals(CalRepeatState.Kind.CUSTOM, every2.kind)
        assertEquals("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE;UNTIL=20270101T235959Z", every2.rrule)
        assertEquals("2027-01-01", every2.until)
        assertEquals("FREQ=DAILY;COUNT=3", CalRepeatState(CalRepeatState.Kind.DAILY, end = CalRepeatState.End.AFTER, count = 3).rrule)
        assertNull(CalRepeatState().rrule)
        assertEquals("FREQ=WEEKLY;BYDAY=MO", CalRepeatState.of(null, start).copy(kind = CalRepeatState.Kind.WEEKLY).rrule)
        assertNull(CalRepeat.ofRule("COUNT=3"))
        val t = CalRepeatState.of(null, start).copy(kind = CalRepeatState.Kind.WEEKLY, byDay = listOf("MO")).toggled("MO")
        assertEquals(listOf("MO"), t.byDay) // never empty
    }

    @Test fun draft_keeps_a_rule_it_cannot_show_and_writes_the_wire() {
        val e = ev("a/b/c", "2026-12-04T15:00:00Z", "2026-12-04T16:00:00Z").copy(rrule = "FREQ=MONTHLY;BYDAY=2TU", `repeat` = CalRepeat.ofRule("FREQ=MONTHLY;BYDAY=2TU"))
        val d = CalEventDraft.of(e, toronto)
        assertEquals("FREQ=MONTHLY;BYDAY=2TU", d.rrule)
        assertEquals(LocalDateTime.of(2026, 12, 4, 10, 0), d.start)
        assertEquals("2026-12-04T15:00:00Z", d.wire.first)
        val day = CalEventDraft.new("a/b", LocalDateTime.of(2026, 12, 4, 10, 30), allDay = true, zone = toronto)
        assertEquals("2026-12-04" to "2026-12-05", day.wire)
        assertEquals("null", day.body(true)["timeZone"]!!.toString())
        assertEquals(CalEventDraft.of(ev("x/y/z", "2026-12-26", "2026-12-29", true), toronto).end.toLocalDate(), LocalDate.of(2026, 12, 28))
    }

    // --- Reminders ---

    @Test fun reminders_decode_and_order_subtasks() {
        val list = fx<RemindersAnswer>("calendar/reminders.json").reminders
        val taxes = list.first { it.title == "File the taxes" }
        assertTrue(taxes.due!!.endsWith("Z"))
        val ordered = ReminderRules.ordered(list.reversed() + list.filter { false })
        val i = ordered.indexOfFirst { it.first.title == "File the taxes" }
        assertEquals("Print the forms", ordered[i + 1].first.title)
        assertEquals(1, ordered[i + 1].second)
        val milk = list.first { it.title == "Milk" }
        assertTrue(milk.dueIsDay && milk.repeats)
        assertEquals("Sam", milk.assignee?.name)
    }

    @Test fun smart_lists_and_overdue() {
        val list = fx<RemindersAnswer>("calendar/reminders.json").reminders
        val now = CalDates.instant("2026-12-03T15:00:00Z", utc)!!
        assertEquals(listOf("Milk"), list.filter { SmartList.TODAY.contains(it, utc, now) }.map { it.title })
        assertEquals(2, list.count { SmartList.SCHEDULED.contains(it, utc, now) })
        assertEquals(0, list.count { SmartList.COMPLETED.contains(it, utc, now) })
        assertEquals(1, list.map { it.copy(completed = it.title == "Milk") }.count { SmartList.COMPLETED.contains(it, utc, now) })
        assertEquals(listOf("File the taxes"), list.filter { SmartList.FLAGGED.contains(it, utc, now) }.map { it.title })
        assertEquals(3, fx<CalCounts>("calendar/counts.json").let { SmartList.ALL.count(it) })
        val taxes = list.first { it.title == "File the taxes" }
        assertFalse(ReminderRules.overdue(taxes, utc, now))
        assertTrue(ReminderRules.overdue(taxes, utc, CalDates.instant("2026-12-05T00:00:00Z", utc)!!))
        assertEquals("!!!", ReminderRules.priorityMarks(1))
    }

    @Test fun reminder_patch_sends_only_what_it_is_given_and_nulls() {
        val b = ReminderPatch().title("Milk").due(null).flagged(true).parent("uid").body
        assertEquals(setOf("title", "due", "flagged", "parent"), b.keys)
        assertEquals("null", b["due"].toString())
        assertEquals("Milk", b["title"]!!.jsonPrimitive.content)
    }

    // --- Contacts ---

    @Test fun contacts_decode_every_field() {
        val c = fx<ConContacts>("contacts/contacts.json").contacts.first { it.displayName == "Sam Rivera" }
        assertEquals(2, c.phones.size)
        assertEquals("Cabin", c.phones[1].label)
        assertEquals("Springfield", c.addresses.first().city)
        assertEquals(listOf("12 Main Street", "Springfield, IL 62701", "USA"), c.addresses.first().lines)
        assertTrue(c.favorite && c.hasPhoto && c.writable)
        assertEquals(7, c.photosPerson?.id)
        assertEquals("1990-05-17", c.birthday)
        assertEquals("SR", c.initials)
        assertEquals("Designer · Example Co", c.subtitle)
        assertEquals("alex/contacts", c.bookId)
        assertEquals(c, OwnWingJson.decodeFromString<ConContact>(fixture("contacts/contact.json")))
    }

    @Test fun contacts_books_groups_duplicates_me_and_friends() {
        assertTrue(fx<ConBooks>("contacts/books.json").books.first().shareable)
        assertEquals(listOf("Family", "Work"), fx<ConGroups>("contacts/groups.json").groups.map { it.name })
        assertTrue(fx<ConDuplicates>("contacts/duplicates.json").groups.first().contacts.size >= 2)
        assertEquals("family", fx<ConMe>("contacts/me.json").settings.sortBy)
        assertEquals("family", fx<ConSettings>("contacts/settings.json").sortBy)
        assertEquals(3, fx<ConImported>("contacts/import.json").imported)
        assertEquals("contact", fx<ConSearch>("contacts/search.json").items.first().kind)
        assertNull(fx<ConPhotosPeople>("contacts/photos_people.json").people[1].name)
        assertEquals(2, fx<ConBirthdays>("contacts/birthdays.json").birthdays.size)
    }

    @Test fun contacts_sections_search_and_birthdays() {
        val list = fx<ConContacts>("contacts/contacts.json").contacts
        val sections = ConLayout.sections(list, "family")
        assertTrue(sections.map { it.letter }.zipWithNext().all { (a, b) -> a == "#" || b == "#" || a < b })
        assertTrue(ConLayout.matches(list.first { it.displayName == "Sam Rivera" }, "sam riv"))
        assertTrue(ConLayout.matches(list.first { it.displayName == "Sam Rivera" }, "5550100"))
        assertFalse(ConLayout.matches(list.first { it.displayName == "Sam Rivera" }, "zebra"))
        val b = ConLayout.upcomingBirthdays(list, LocalDate.of(2026, 5, 10), 30)
        assertEquals(7, b.first().days)
        assertEquals(36, b.first().turning)
        assertEquals(ConDate(9, 2), ConDate.parse("--09-02"))
        assertEquals("--09-02", ConDate(9, 2).wire)
        assertNull(ConDate.parse("1604-03-04")!!.year)
        assertEquals(35, ConDate.parse("1990-05-17")!!.age(LocalDate.of(2026, 1, 1)))
    }

    @Test fun contact_draft_round_trips() {
        val c = fx<ConContacts>("contacts/contacts.json").contacts.first { it.displayName == "Sam Rivera" }
        val d = ConDraft.of(c)
        assertTrue(d.valid)
        val body = d.body()
        assertEquals("alex/contacts", body["book"]!!.jsonPrimitive.content)
        assertEquals("1990-05-17", body["birthday"]!!.jsonPrimitive.content)
        assertEquals(2, (body["phones"] as kotlinx.serialization.json.JsonArray).size)
        assertFalse(ConDraft(book = "a/b").valid)
        assertEquals("Sam", body["name"]!!.jsonObject["given"]!!.jsonPrimitive.content)
    }

    // --- Android later: drag, year, free/busy, search, reorder, photo ---

    @Test fun dragging_snaps_to_a_quarter_hour_and_keeps_the_length() {
        assertEquals(45, app.ownwing.calendar.CalDrag.snap(41.0))
        assertEquals(30, app.ownwing.calendar.CalDrag.snap(37.0))
        assertEquals(10 * 60, app.ownwing.calendar.CalDrag.minuteAt(560f, 56f))
        val s = LocalDateTime.of(2026, 12, 4, 10, 0)
        val e = LocalDateTime.of(2026, 12, 4, 11, 30)
        val (ns, ne) = app.ownwing.calendar.CalDrag.moved(s, e, 45, 1)
        assertEquals(LocalDateTime.of(2026, 12, 5, 10, 45), ns)
        assertEquals(LocalDateTime.of(2026, 12, 5, 12, 15), ne)
    }

    @Test fun resizing_never_goes_under_a_quarter_hour() {
        val s = LocalDateTime.of(2026, 12, 4, 10, 0)
        assertEquals(LocalDateTime.of(2026, 12, 4, 10, 15), app.ownwing.calendar.CalDrag.resized(s, s.plusHours(1), -120))
        assertEquals(LocalDateTime.of(2026, 12, 4, 12, 0), app.ownwing.calendar.CalDrag.resized(s, s.plusHours(1), 60))
    }

    @Test fun drawing_an_event_takes_either_direction_and_stays_in_the_day() {
        val day = LocalDate.of(2026, 12, 4)
        val (s, e) = app.ownwing.calendar.CalDrag.created(day, 14 * 60, 13 * 60)
        assertEquals(LocalDateTime.of(2026, 12, 4, 13, 0), s)
        assertEquals(LocalDateTime.of(2026, 12, 4, 14, 0), e)
        val (s2, e2) = app.ownwing.calendar.CalDrag.created(day, 23 * 60 + 45, 24 * 60)
        assertEquals(LocalDateTime.of(2026, 12, 4, 23, 45), s2)
        assertEquals(day.plusDays(1).atStartOfDay(), e2)
        assertEquals(2, app.ownwing.calendar.CalDrag.daysFor(130f, 60f))
    }

    @Test fun the_year_view_marks_days_with_events() {
        val e = CalEvent(id = "a/b/c", title = "Ski trip", start = "2026-12-26", end = "2026-12-29", allDay = true)
        val timed = CalEvent(id = "a/b/d", title = "Late", start = "2026-12-31T22:00:00Z", end = "2027-01-01T02:00:00Z")
        val days = app.ownwing.calendar.CalYear.busyDays(listOf(e, timed), 2026, utc)
        assertEquals(setOf(LocalDate.of(2026, 12, 26), LocalDate.of(2026, 12, 27), LocalDate.of(2026, 12, 28), LocalDate.of(2026, 12, 31)), days)
        assertEquals(12, app.ownwing.calendar.CalYear.months(2026).size)
    }

    @Test fun free_busy_bars_are_fractions_of_the_day() {
        val fb = fx<CalFreeBusy>("calendar/freebusy.json")
        val day = LocalDate.of(2026, 12, 4)
        val d0 = CalDates.startOfDay(day, utc)
        val d1 = CalDates.startOfDay(day.plusDays(1), utc)
        val spans = listOf(app.ownwing.calendar.CalSpan("2026-12-04T06:00:00Z", "2026-12-04T12:00:00Z"), app.ownwing.calendar.CalSpan("2026-12-05T01:00:00Z", "2026-12-05T02:00:00Z"))
        val bars = app.ownwing.calendar.CalBusy.bars(spans, d0, d1, utc)
        assertEquals(1, bars.size)
        assertEquals(0.25, bars[0].from, 1e-9)
        assertEquals(0.5, bars[0].to, 1e-9)
        assertTrue(app.ownwing.calendar.CalBusy.busyThen(spans, java.time.Instant.parse("2026-12-04T11:00:00Z"), java.time.Instant.parse("2026-12-04T13:00:00Z"), utc))
        assertFalse(app.ownwing.calendar.CalBusy.busyThen(spans, java.time.Instant.parse("2026-12-04T12:00:00Z"), java.time.Instant.parse("2026-12-04T13:00:00Z"), utc))
        assertTrue(fb.people.isNotEmpty())
    }

    @Test fun a_search_hit_knows_its_day() {
        val hit = fx<CalSearch>("calendar/search.json").items.first()
        assertEquals(LocalDate.of(2026, 12, 4), app.ownwing.calendar.CalFind.day(hit, utc))
        assertEquals(LocalDate.of(2026, 12, 9), app.ownwing.calendar.CalFind.day(hit.copy(date = "2026-12-09"), utc))
        assertNull(app.ownwing.calendar.CalFind.day(hit.copy(date = null), utc))
    }

    @Test fun a_reminders_list_is_saved_in_the_order_dragged_into() {
        fun r(u: String) = app.ownwing.reminders.Reminder(id = "a/b/$u", uid = u, title = u)
        val list = listOf(r("a"), r("b"), r("c"), r("d"))
        assertEquals(listOf("a", "b", "c", "d"), ReminderRules.withOrder(list, emptyList()).map { it.uid })
        assertEquals(listOf("c", "a", "b", "d"), ReminderRules.withOrder(list, listOf("c", "a", "b")).map { it.uid })
        // one added since stands last; one gone from the order is ignored
        assertEquals(listOf("d", "b", "a", "c"), ReminderRules.withOrder(list, listOf("d", "x", "b")).map { it.uid })
        assertEquals(listOf("b", "c", "a"), ReminderRules.moved(listOf("a", "b", "c"), "a", "c"))
        assertEquals(listOf("a", "b", "c"), ReminderRules.moved(listOf("a", "b", "c"), "a", "zzz"))
        // what is saved: the rows' ids, a subtask right after its parent
        val kid = app.ownwing.reminders.Reminder(id = "a/b/k", uid = "k", parent = "a")
        val rows = ReminderRules.ordered(listOf(r("a"), kid, r("b")))
        assertEquals(listOf("a/b/a", "a/b/k", "a/b/b"), ReminderRules.reorderIds(rows))
        assertEquals(2, OwnWingJson.decodeFromString<app.ownwing.reminders.Reminder>("""{"id":"a/b/x","order":2}""").order)
    }

    @Test fun a_contact_photo_is_the_centred_square() {
        val c = app.ownwing.contacts.ConPhoto.crop(4000, 3000)
        assertEquals(500, c.left)
        assertEquals(0, c.top)
        assertEquals(3000, c.side)
        assertEquals(1024, app.ownwing.contacts.ConPhoto.edge(3000))
        assertEquals(300, app.ownwing.contacts.ConPhoto.edge(300))
        assertEquals(2, app.ownwing.contacts.ConPhoto.sampleSize(4000, 3000))
        assertEquals(1, app.ownwing.contacts.ConPhoto.sampleSize(1500, 1200))
    }
}
