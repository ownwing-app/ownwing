import XCTest
import OwnWingCore
@testable import CalendarCore
@testable import RemindersCore

/// Every packages/contracts/calendar fixture decodes into its Swift model (the server's tests print them),
/// and the rules the phone shares with the web hold: dates, repeat rules, a day's layout, smart
/// lists and subtasks.
final class CalendarContractTests: XCTestCase {
    func fixture<T: Decodable>(_ name: String, as: T.Type = T.self) throws -> T {
        try JSONDecoder().decode(T.self, from: Fixtures.data("calendar", name))
    }

    /// Toronto, weeks from Monday: a zone with daylight saving, as the fixtures' events were written.
    var toronto: Calendar {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = TimeZone(identifier: "America/Toronto")!
        c.firstWeekday = 2
        return c
    }

    var events: [CalEvent] { get throws { try fixture("events.json", as: CalEvents.self).events } }
    func event(_ title: String) throws -> CalEvent { try XCTUnwrap(try events.first { $0.title == title }, title) }
    func reminder(_ title: String, in list: [Reminder]) throws -> Reminder { try XCTUnwrap(list.first { $0.title == title }, title) }

    func testEveryFixtureDecodes() throws {
        let all: [(String, any Decodable.Type)] = [
            ("calendars.json", CalCalendars.self), ("counts.json", CalCounts.self), ("events.json", CalEvents.self),
            ("freebusy.json", CalFreeBusy.self), ("holidays.json", CalHolidays.self), ("invitations.json", CalInvitations.self),
            ("me.json", CalMe.self), ("people.json", CalPeople.self), ("reminders.json", RemindersAnswer.self),
            ("search.json", CalSearch.self), ("settings.json", CalSettings.self),
            ("today.json", TodayFeed.self), ("today-reminders.json", TodayFeed.self), ("usage.json", AppUsage.self),
        ]
        for (name, type) in all {
            XCTAssertNoThrow(try JSONDecoder().decode(type, from: Fixtures.data("calendar", name)), name)
        }
        // every fixture in the folder is one of these (a new one gets its decoder here)
        let names = try FileManager.default.contentsOfDirectory(atPath: Fixtures.root.appendingPathComponent("calendar").path).filter { $0.hasSuffix(".json") }
        XCTAssertEqual(Set(names), Set(all.map(\.0) + ["error.json"]))
        XCTAssertEqual(APIClient.message(in: try Fixtures.data("calendar", "error.json"))?.isEmpty, false)
    }

    func testCalendars() throws {
        let cals = try fixture("calendars.json", as: CalCalendars.self).calendars
        let mine = try XCTUnwrap(cals.first { $0.id == "alex/calendar" })
        XCTAssertEqual(mine.kind, .events)
        XCTAssertEqual(mine.role, .owner)
        XCTAssertTrue(mine.writable && mine.shareable)
        XCTAssertEqual(mine.grants.map(\.role), [.editor])
        XCTAssertEqual(mine.grants.first?.grantee.kind, "person")
        let school = try XCTUnwrap(cals.first { $0.id == "sam/school" })
        XCTAssertFalse(school.writable)
        XCTAssertEqual(school.owner.username, "sam")
        let familyList = try XCTUnwrap(cals.first { $0.id == "_family/family-list" })
        XCTAssertEqual(familyList.kind, .reminders)
        XCTAssertTrue(familyList.family && familyList.writable && !familyList.shareable)
        XCTAssertEqual(cals.first { $0.id == "_holidays" }?.source, .holidays)
        XCTAssertFalse(cals.first { $0.id == "_birthdays" }?.writable ?? true)

        let groups = CalGroups.of(cals, kind: .events)
        func ids(_ g: CalGroups.Group) -> Set<String> { Set(groups.first { $0.group == g }?.calendars.map(\.id) ?? []) }
        XCTAssertEqual(ids(.mine), ["alex/calendar", "alex/work"])
        XCTAssertEqual(ids(.family), ["_family/family"])
        XCTAssertEqual(ids(.shared), ["sam/school"])
        XCTAssertEqual(ids(.subscriptions), [])
        XCTAssertEqual(ids(.other), ["_holidays", "_birthdays"])
        let lists = CalGroups.of(cals, kind: .reminders)
        XCTAssertEqual(lists.map(\.group), [.mine, .family, .shared])
        XCTAssertEqual(lists[0].calendars.map(\.id), ["alex/reminders"])
        XCTAssertEqual(lists[1].calendars.map(\.id), ["_family/family-list"])
        XCTAssertEqual(CalGroups.defaultTarget(cals, kind: .events)?.id, cals.first { $0.kind == .events && $0.role == .owner && !$0.family && $0.writable }?.id)
        XCTAssertEqual(CalGroups.defaultTarget(cals, kind: .reminders)?.id, "alex/reminders")
    }

    func testLenientDecoding() throws {
        let json = #"{"calendars":[{"id":"a/b","kind":"journal","source":"caldav","role":"admin"}]}"#
        let c = try JSONDecoder().decode(CalCalendars.self, from: Data(json.utf8)).calendars[0]
        XCTAssertEqual(c.kind, .other)
        XCTAssertEqual(c.source, .other)
        XCTAssertEqual(c.slug, "b")
        XCTAssertFalse(c.writable)
        let e = try JSONDecoder().decode(CalEvent.self, from: Data(#"{"id":"a/b/c","start":"2026-12-04","myStatus":"delegated"}"#.utf8))
        XCTAssertTrue(e.allDay)
        XCTAssertEqual(e.calendar, "a/b")
        XCTAssertEqual(e.myStatus, .other)
        XCTAssertEqual(e.end, "2026-12-04")
    }

    func testEvents() throws {
        let list = try fixture("events.json", as: CalEvents.self)
        XCTAssertEqual(list.from, "2026-11-30T05:00:00Z")
        let dentist = try event("Dentist")
        XCTAssertEqual(dentist.alerts, [CalAlert(before: 900)])
        XCTAssertEqual(dentist.location, "12 Main Street")
        XCTAssertEqual(dentist.startDate(toronto), CalDates.moment("2026-12-04T15:00:00Z"))
        XCTAssertFalse(dentist.repeats)
        // a repeating event: one item per occurrence, sharing its id
        let standups = list.events.filter { $0.title == "Stand-up" }
        XCTAssertGreaterThan(standups.count, 1)
        XCTAssertEqual(Set(standups.map(\.id)).count, 1)
        XCTAssertEqual(Set(standups.map(\.key)).count, standups.count)
        let standup = try XCTUnwrap(standups.first)
        XCTAssertEqual(standup.repeat, CalRepeat(freq: .weekly, byDay: ["MO", "WE", "FR"]))
        XCTAssertEqual(standup.occurrence, standup.start)
        XCTAssertTrue(standup.repeats)
        let dinner = try event("Dinner at Grandma's")
        XCTAssertEqual(dinner.myStatus, .needsAction)
        XCTAssertEqual(dinner.organizer?.name, "Sam")
        XCTAssertTrue(dinner.attendees.contains { $0.status == .needsAction })
        let trip = try event("Ski trip")
        XCTAssertTrue(trip.allDay)
        XCTAssertNil(trip.timeZone)
        XCTAssertTrue(try event("Christmas Day").readonly)
        XCTAssertEqual(try event("Concert").calendar, "sam/school")
        XCTAssertTrue(try event("Concert").readonly)

        let inv = try fixture("invitations.json", as: CalInvitations.self).invitations
        XCTAssertEqual(inv.map(\.id), [dinner.id])
        XCTAssertEqual(inv.first?.myStatus, .needsAction)
    }

    func testMeSettingsAndTheRest() throws {
        let me = try fixture("me.json", as: CalMe.self)
        XCTAssertEqual(me.person.username, "alex")
        XCTAssertEqual(me.app, "calendar")
        XCTAssertEqual(me.settings, CalSettings(holidays: "CA", birthdays: true, weekStart: 1))
        XCTAssertEqual(me.dav?.username, "alex")
        XCTAssertEqual(try fixture("settings.json", as: CalSettings.self).weekStart, 1)
        XCTAssertEqual(try fixture("people.json", as: CalPeople.self).people.map(\.display), ["Alex", "Sam"])
        let fb = try fixture("freebusy.json", as: CalFreeBusy.self)
        XCTAssertEqual(fb.people.first?.busy.count, 1)
        let h = try fixture("holidays.json", as: CalHolidays.self)
        XCTAssertEqual(h.year, 2026)
        XCTAssertEqual(h.holidays.first { $0.date == "2026-12-25" }?.name, "Christmas Day")
        let s = try fixture("search.json", as: CalSearch.self)
        XCTAssertEqual(s.items.first?.kind, "event")
        let counts = try fixture("counts.json", as: CalCounts.self)
        XCTAssertEqual(counts.lists["alex/reminders"], 2)
        XCTAssertEqual(counts.lists["_family/family-list"], 1)
        XCTAssertEqual(SmartList.today.count(in: counts), counts.today)
        XCTAssertEqual(SmartList.all.count(in: counts), 3)
    }

    // MARK: dates

    func testDates() throws {
        XCTAssertEqual(CalDates.moment("2026-12-04T15:00:00Z")?.timeIntervalSince1970, 1796396400)
        XCTAssertEqual(CalDates.moment("2026-12-04T10:00:00-05:00"), CalDates.moment("2026-12-04T15:00:00Z"))
        XCTAssertEqual(CalDates.moment("2026-12-04T15:00:00.500Z")?.timeIntervalSince1970, 1796396400.5)
        XCTAssertNil(CalDates.moment("2026-12-04"))
        XCTAssertEqual(CalDates.moment(Date(timeIntervalSince1970: 1796396400)), "2026-12-04T15:00:00Z")
        XCTAssertEqual(CalDates.moment(Date(timeIntervalSince1970: 0)), "1970-01-01T00:00:00Z")
        XCTAssertEqual(CalDates.moment(Date(timeIntervalSince1970: 951782400)), "2000-02-29T00:00:00Z")
        let d = try XCTUnwrap(CalDates.day("2026-12-26", calendar: toronto))
        XCTAssertEqual(CalDates.day(d, calendar: toronto), "2026-12-26")
        XCTAssertEqual(toronto.component(.hour, from: d), 0)
        XCTAssertTrue(CalDates.isDay("2026-12-26"))
        XCTAssertFalse(CalDates.isDay("2026-12-26T00:00:00Z"))
    }

    // MARK: repeat rules

    func testRepeatRoundTrip() throws {
        let monday = try XCTUnwrap(CalDates.day("2026-12-07", calendar: toronto))
        let cases: [(String, CalRepeatState.Kind)] = [
            ("FREQ=DAILY", .daily),
            ("FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR", .weekdays),
            ("FREQ=WEEKLY;BYDAY=MO,WE,FR", .weekly),
            ("FREQ=MONTHLY", .monthly),
            ("FREQ=YEARLY", .yearly),
            ("FREQ=WEEKLY;INTERVAL=2;BYDAY=TU", .custom),
            ("FREQ=DAILY;COUNT=5", .daily),
            ("FREQ=MONTHLY;UNTIL=20270131T235959Z", .monthly),
        ]
        for (rule, kind) in cases {
            let r = try XCTUnwrap(CalRepeat(rrule: rule), rule)
            let s = CalRepeatState(r, start: monday, calendar: toronto)
            XCTAssertEqual(s.kind, kind, rule)
            XCTAssertEqual(s.rrule, rule, rule)
        }
        // what the server's `repeat` says reads the same as its rule
        let standup = try event("Stand-up")
        XCTAssertEqual(CalRepeat(rrule: try XCTUnwrap(standup.rrule)), standup.repeat)

        // a new weekly repeat takes the start's weekday; never: no rule
        var s = CalRepeatState(nil, start: monday, calendar: toronto)
        XCTAssertNil(s.rrule)
        XCTAssertEqual(s.byDay, ["MO"])
        s.kind = .weekly
        s.toggle(day: "FR")
        s.toggle(day: "WE")
        XCTAssertEqual(s.rrule, "FREQ=WEEKLY;BYDAY=MO,WE,FR")
        s.toggle(day: "MO"); s.toggle(day: "WE"); s.toggle(day: "FR")
        XCTAssertEqual(s.byDay, ["FR"], "the last day stays")
        s.kind = .custom; s.freq = .monthly; s.interval = 3; s.end = .after; s.count = 4
        XCTAssertEqual(s.rrule, "FREQ=MONTHLY;INTERVAL=3;COUNT=4")
        XCTAssertNil(CalRepeat(rrule: "BYDAY=MO"))
        XCTAssertEqual(CalRepeat(rrule: "FREQ=HOURLY")?.freq, .other)
        XCTAssertEqual(CalRepeatState(CalRepeat(rrule: "FREQ=HOURLY"), start: monday, calendar: toronto).kind, .custom)
    }

    func testDraftKeepsARuleItCantShow() throws {
        var e = try event("Stand-up")
        e.rrule = "FREQ=WEEKLY;BYDAY=MO,WE,FR;BYSETPOS=1;WKST=SU"
        var d = CalEventDraft(e, cal: toronto)
        XCTAssertEqual(d.rrule, e.rrule)
        d.repeatState.kind = .daily
        XCTAssertEqual(d.rrule, "FREQ=DAILY")
        XCTAssertNil(d.body(series: false)["rrule"])
        XCTAssertEqual(d.body(series: true)["rrule"] as? String, "FREQ=DAILY")
    }

    func testDraftWire() throws {
        let trip = try event("Ski trip")
        let d = CalEventDraft(trip, cal: toronto)
        // the editor shows the last day (the 28th); the server gets the day after
        XCTAssertEqual(CalDates.day(d.end, calendar: toronto), "2026-12-28")
        XCTAssertEqual(d.wire.start, "2026-12-26")
        XCTAssertEqual(d.wire.end, "2026-12-29")
        XCTAssertTrue(d.body(series: true)["timeZone"] is NSNull)
        let dentist = try event("Dentist")
        let t = CalEventDraft(dentist, cal: toronto)
        XCTAssertEqual(t.wire.start, "2026-12-04T15:00:00Z")
        XCTAssertEqual(t.wire.end, "2026-12-04T16:00:00Z")
        XCTAssertEqual(t.body(series: true)["timeZone"] as? String, "America/Toronto")
        let n = CalEventDraft.new(calendar: "alex/calendar", start: try XCTUnwrap(CalDates.moment("2026-12-04T15:00:00Z")), cal: toronto)
        XCTAssertEqual(n.wire.end, "2026-12-04T16:00:00Z")
        XCTAssertFalse(n.valid, "a title first")
    }

    func testShiftSeries() throws {
        let standup = try event("Stand-up")
        let series = try JSONDecoder().decode(CalEvent.self, from: Data(#"{"id":"alex/work/standup","start":"2026-11-02T14:30:00Z","end":"2026-11-02T14:45:00Z","etag":"\"9\""}"#.utf8))
        // this occurrence moved half an hour later and five minutes longer: so does the series
        let s = CalShift.series(series, occurrence: standup, newStart: "2026-12-07T15:00:00Z", newEnd: "2026-12-07T15:20:00Z", calendar: toronto)
        XCTAssertEqual(s.start, "2026-11-02T15:00:00Z")
        XCTAssertEqual(s.end, "2026-11-02T15:20:00Z")
    }

    func testIDs() {
        XCTAssertEqual(CalIDs.path("alex/calendar/1b6c8f0e-dentist"), "alex/calendar/1b6c8f0e-dentist")
        XCTAssertEqual(CalIDs.path("_family/family/a b"), "_family/family/a%20b")
        XCTAssertEqual(CalIDs.path("a/b/x@y+z=1"), "a/b/x@y+z=1")
        XCTAssertEqual(CalIDs.parent(of: "alex/calendar/x"), "alex/calendar")
        XCTAssertEqual(CalIDs.parent(of: "_holidays/2026-12-25"), "_holidays")
    }

    // MARK: layout

    func testDayAndMonthLayout() throws {
        let events = try self.events
        let c = toronto
        func day(_ s: String) throws -> Date { try XCTUnwrap(CalDates.day(s, calendar: c)) }
        func titles(_ d: String) throws -> [String] { CalLayout.events(on: try day(d), in: events, calendar: c).map(\.title) }
        // Sam's concert at 8:00 and the dentist at 10:00 in Toronto, in order
        XCTAssertEqual(try titles("2026-12-04"), ["Concert", "Dentist"])
        // dinner, 18:00 to 20:00 in Toronto, is on the 5th only
        XCTAssertEqual(try titles("2026-12-05"), ["Dinner at Grandma's"])
        XCTAssertEqual(try titles("2026-12-06"), [])
        XCTAssertEqual(try titles("2026-12-07"), ["Stand-up"])
        XCTAssertEqual(try titles("2026-12-08"), [])
        // all-day first: Christmas, then that Friday's stand-up
        XCTAssertEqual(try titles("2026-12-25"), ["Christmas Day", "Stand-up"])
        // the trip covers the 26th to the 28th (end exclusive), the longer all-day one first
        XCTAssertEqual(try titles("2026-12-26"), ["Ski trip", "Boxing Day"])
        XCTAssertEqual(try titles("2026-12-27"), ["Ski trip"])
        XCTAssertEqual(try titles("2026-12-28"), ["Ski trip", "Stand-up"])
        XCTAssertEqual(try titles("2026-12-29"), [])

        // December 2026 from Monday: Nov 30 … Jan 3, five weeks
        let weeks = CalLayout.month(try day("2026-12-15"), calendar: c)
        XCTAssertEqual(weeks.count, 5)
        XCTAssertTrue(weeks.allSatisfy { $0.count == 7 })
        XCTAssertEqual(CalDates.day(weeks[0][0], calendar: c), "2026-11-30")
        XCTAssertEqual(CalDates.day(weeks[4][6], calendar: c), "2027-01-03")
        let r = CalLayout.range(ofMonth: try day("2026-12-15"), calendar: c)
        XCTAssertEqual(CalDates.moment(r.lowerBound), "2026-11-30T05:00:00Z", "the fixture's own range")
        XCTAssertEqual(CalDates.moment(r.upperBound), "2027-01-04T05:00:00Z")
        // from Sunday
        let sunday = CalLayout.calendar(weekStart: 0, base: c)
        XCTAssertEqual(CalDates.day(CalLayout.week(try day("2026-12-03"), calendar: sunday)[0], calendar: c), "2026-11-29")
        XCTAssertEqual(CalLayout.month(try day("2026-08-01"), calendar: sunday).count, 6)

        // December's days with something on: the 4th, 5th, eight stand-up days, the 25th to the 28th, the 30th
        let agenda = CalLayout.agenda(events, from: try day("2026-12-01"), days: 31, calendar: c)
        XCTAssertEqual(agenda.count, 15)
        XCTAssertEqual(agenda.first.map { CalDates.day($0.day, calendar: c) }, "2026-12-04")
    }

    func testLanes() throws {
        func ev(_ id: String, _ s: String, _ e: String) throws -> CalEvent {
            try JSONDecoder().decode(CalEvent.self, from: Data(#"{"id":"a/b/\#(id)","start":"\#(s)","end":"\#(e)"}"#.utf8))
        }
        let a = try ev("a", "2026-12-04T14:00:00Z", "2026-12-04T15:00:00Z")
        let b = try ev("b", "2026-12-04T14:30:00Z", "2026-12-04T15:30:00Z")
        let c = try ev("c", "2026-12-04T15:00:00Z", "2026-12-04T16:00:00Z")
        let d = try ev("d", "2026-12-04T17:00:00Z", "2026-12-04T17:00:00Z")
        let placed = CalLayout.lanes([c, d, b, a], calendar: toronto)
        let by = Dictionary(uniqueKeysWithValues: placed.map { ($0.event.uid.isEmpty ? $0.event.id : $0.event.uid, $0) })
        XCTAssertEqual(by["a/b/a"]?.lane, 0)
        XCTAssertEqual(by["a/b/b"]?.lane, 1)
        XCTAssertEqual(by["a/b/c"]?.lane, 0, "a ended: c takes its lane")
        XCTAssertEqual(by["a/b/a"]?.lanes, 2)
        XCTAssertEqual(by["a/b/c"]?.lanes, 2)
        XCTAssertEqual(by["a/b/d"]?.lanes, 1, "alone, full width")
        let day = try XCTUnwrap(CalDates.day("2026-12-04", calendar: toronto))
        let m = CalLayout.minutes(a, on: day, calendar: toronto)
        XCTAssertEqual(m.start, 9 * 60)
        XCTAssertEqual(m.end, 10 * 60)
        XCTAssertEqual(CalLayout.minutes(d, on: day, calendar: toronto).end, 12 * 60 + 15, "at least 15 minutes")
    }

    // MARK: reminders

    func testReminders() throws {
        let list = try fixture("reminders.json", as: RemindersAnswer.self).reminders
        let taxes = try reminder("File the taxes", in: list)
        XCTAssertEqual(taxes.priority, 1)
        XCTAssertEqual(ReminderRules.priorityMarks(taxes.priority), "!!!")
        XCTAssertTrue(taxes.flagged)
        XCTAssertFalse(taxes.dueIsDay)
        let milk = try reminder("Milk", in: list)
        XCTAssertTrue(milk.dueIsDay)
        XCTAssertEqual(milk.assignee?.name, "Sam")
        XCTAssertEqual(milk.list, "_family/family-list")
        XCTAssertTrue(milk.repeats)
        XCTAssertEqual(milk.repeat?.freq, .weekly)
        let forms = try reminder("Print the forms", in: list)
        XCTAssertEqual(forms.parent, taxes.uid)
        XCTAssertNil(forms.due)

        // subtasks right under their parent
        let ordered = ReminderRules.ordered(list)
        XCTAssertEqual(ordered.count, list.count)
        let i = try XCTUnwrap(ordered.firstIndex { $0.reminder.id == taxes.id })
        XCTAssertEqual(ordered[i + 1].reminder.id, forms.id)
        XCTAssertEqual(ordered[i + 1].depth, 1)
        XCTAssertEqual(ordered.filter { $0.depth == 0 }.map(\.reminder.id).sorted(), [taxes.id, milk.id].sorted())
        XCTAssertEqual(ReminderRules.subtasks(of: taxes, in: list).map(\.id), [forms.id])
        // an orphan stands on its own
        XCTAssertEqual(ReminderRules.ordered([forms]).map(\.depth), [0])

        // drag to reorder: a reminder moves with its subtasks; a drop inside a block goes after it
        XCTAssertEqual(milk.order, 1)
        XCTAssertEqual(taxes.order, 2)
        XCTAssertNil(forms.order)
        let rows = ordered.map(\.reminder.id)
        let mIdx = try XCTUnwrap(rows.firstIndex(of: milk.id)), tIdx = try XCTUnwrap(rows.firstIndex(of: taxes.id))
        // Milk to the end: Taxes and its subtask first
        XCTAssertEqual(ReminderRules.moved(list, from: mIdx, to: rows.count), rows.filter { $0 != milk.id } + [milk.id])
        // Taxes to the top, its subtask with it
        XCTAssertEqual(ReminderRules.moved(list, from: tIdx, to: mIdx), [taxes.id, forms.id, milk.id])
        XCTAssertNil(ReminderRules.moved(list, from: mIdx, to: mIdx), "dropped where it was")
        XCTAssertNil(ReminderRules.moved(list, from: tIdx + 1, to: 0), "a subtask isn't dragged by itself")
    }

    /// Today's progress: what was completed since midnight, once.
    func testDoneToday() throws {
        func r(_ id: String, _ at: String?) throws -> Reminder {
            let ms = try at.map { try XCTUnwrap(CalDates.moment($0)).timeIntervalSince1970 * 1000 }
            return try JSONDecoder().decode(Reminder.self, from: Data(#"{"id":"\#(id)","uid":"\#(id)","title":"\#(id)","completed":\#(at != nil),"completedAt":\#(ms.map { String(Int64($0)) } ?? "null")}"#.utf8))
        }
        let now = try XCTUnwrap(CalDates.moment("2026-12-03T17:00:00Z"))
        let completed = try [r("late yesterday", "2026-12-03T04:59:00Z"), r("this morning", "2026-12-03T13:00:00Z"), r("still listed", "2026-12-03T14:00:00Z")]
        let today = try [r("open", nil), r("still listed", "2026-12-03T14:00:00Z")]
        XCTAssertEqual(ReminderRules.doneToday(completed: completed, today: today, now: now, calendar: toronto).map(\.id), ["this morning"])
    }

    func testSmartLists() throws {
        var list = try fixture("reminders.json", as: RemindersAnswer.self).reminders
        // and one done, as the Completed list answers it
        let done = try JSONDecoder().decode(Reminder.self, from: Data(#"{"id":"alex/reminders/done","uid":"done","title":"Call the bank","completed":true,"completedAt":1764700000000}"#.utf8))
        list.append(done)
        let c = toronto
        // the fixtures' "today": 3 December 2026, noon in Toronto
        let now = try XCTUnwrap(CalDates.moment("2026-12-03T17:00:00Z"))
        func titles(_ s: SmartList, at: Date) -> Set<String> { Set(list.filter { s.contains($0, now: at, calendar: c) }.map(\.title)) }
        XCTAssertEqual(titles(.today, at: now), ["Milk"])
        XCTAssertEqual(titles(.scheduled, at: now), ["File the taxes", "Milk"])
        XCTAssertEqual(titles(.flagged, at: now), ["File the taxes"])
        XCTAssertEqual(titles(.completed, at: now), ["Call the bank"])
        XCTAssertEqual(titles(.all, at: now), ["File the taxes", "Milk", "Print the forms"])
        // the counts the server printed for that day agree
        let counts = try fixture("counts.json", as: CalCounts.self)
        for s in SmartList.allCases {
            XCTAssertEqual(titles(s, at: now).count, s.count(in: counts), s.rawValue)
        }
        // a day later the taxes are due today too, and the milk overdue
        let tomorrow = now.addingTimeInterval(86400)
        XCTAssertEqual(titles(.today, at: tomorrow), ["File the taxes", "Milk"])
        let milk = try reminder("Milk", in: list)
        XCTAssertTrue(ReminderRules.overdue(milk, now: tomorrow, calendar: c))
        XCTAssertFalse(ReminderRules.overdue(milk, now: now, calendar: c))
        XCTAssertFalse(ReminderRules.overdue(done, now: tomorrow, calendar: c), "completed")
        XCTAssertEqual(ReminderRules.visible(list, showCompleted: false).count, 3)
        XCTAssertEqual(ReminderRules.visible(list, showCompleted: true).last?.id, done.id)
    }

    func testReminderPatch() throws {
        let b = ReminderPatch(title: "Milk", due: .some(nil), flagged: true, parent: .some("a1"), rrule: .some(nil)).body
        XCTAssertEqual(b["title"] as? String, "Milk")
        XCTAssertTrue(b["due"] is NSNull)
        XCTAssertTrue(b["rrule"] is NSNull)
        XCTAssertEqual(b["parent"] as? String, "a1")
        XCTAssertNil(b["notes"])
        let c = toronto
        let d = try XCTUnwrap(CalDates.moment("2026-12-04T22:00:00Z"))
        XCTAssertEqual(ReminderRules.dueValue(d, withTime: true, calendar: c), "2026-12-04T22:00:00Z")
        XCTAssertEqual(ReminderRules.dueValue(d, withTime: false, calendar: c), "2026-12-04")
    }
    /// The drag arithmetic (web `views.tsx` SNAP = 15) and the free/busy row (web `FreeBusy.tsx`).
    func testDragSnapsToQuartersAndFreeBusyRowsClash() throws {
        let c = toronto
        let day = try XCTUnwrap(CalDates.moment("2026-12-04T15:00:00Z")) // 10:00 in Toronto
        let d0 = c.startOfDay(for: day)
        let s = d0.addingTimeInterval(10 * 3600), e = d0.addingTimeInterval(11 * 3600)
        XCTAssertEqual(CalDrag.snap(7), 0)
        XCTAssertEqual(CalDrag.snap(8), 15)
        let m = CalDrag.moved(start: s, end: e, byMinutes: 38, days: 1, calendar: c)
        XCTAssertEqual(m.start, c.date(byAdding: .day, value: 1, to: s)!.addingTimeInterval(45 * 60))
        XCTAssertEqual(m.end.timeIntervalSince(m.start), 3600)
        // resize: snapped, never under a quarter of an hour
        XCTAssertEqual(CalDrag.resized(start: s, end: e, byMinutes: 30).end, e.addingTimeInterval(1800))
        XCTAssertEqual(CalDrag.resized(start: s, end: e, byMinutes: -300).end, s.addingTimeInterval(900))
        // create: a press alone is an hour; dragged, it ends where the finger is
        let alone = CalDrag.created(day: day, anchor: 9 * 60 + 20, to: nil, calendar: c)
        XCTAssertEqual(alone.start, d0.addingTimeInterval((9 * 60 + 15) * 60))
        XCTAssertEqual(alone.end.timeIntervalSince(alone.start), 3600)
        let dragged = CalDrag.created(day: day, anchor: 9 * 60, to: 10 * 60 + 50, calendar: c)
        XCTAssertEqual(dragged.end, d0.addingTimeInterval((10 * 60 + 45) * 60))
        XCTAssertEqual(CalDrag.created(day: day, anchor: 9 * 60, to: 8 * 60, calendar: c).end.timeIntervalSince(d0), (9 * 60 + 15) * 60)
        // the row spans 07:00 to 22:00
        XCTAssertEqual(CalFreeBusyRow.position(d0.addingTimeInterval(7 * 3600), day: day, calendar: c), 0)
        XCTAssertEqual(CalFreeBusyRow.position(d0.addingTimeInterval(22 * 3600), day: day, calendar: c), 1)
        XCTAssertEqual(CalFreeBusyRow.bar(start: s, end: s, day: day, calendar: c).width, 0.015)
        let busy = try fixture("freebusy.json", as: CalFreeBusy.self).people[0].busy // 13:00-14:00Z
        let at = try XCTUnwrap(CalDates.moment("2026-12-04T13:30:00Z"))
        XCTAssertTrue(CalFreeBusyRow.clashes(busy, start: at, end: at.addingTimeInterval(1800)))
        XCTAssertFalse(CalFreeBusyRow.clashes(busy, start: at.addingTimeInterval(3600), end: at.addingTimeInterval(5400)))
    }
}
