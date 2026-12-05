import XCTest
import OwnWingCore
@testable import ContactsCore

/// Every packages/contracts/contacts fixture decodes into its Swift model (the server's tests print them),
/// and the rules the phone shares with the web hold: dates without a year, the A–Z sections, the
/// search, the editor's JSON.
final class ContactsContractTests: XCTestCase {
    func fixture<T: Decodable>(_ name: String, as: T.Type = T.self) throws -> T {
        try JSONDecoder().decode(T.self, from: Fixtures.data("contacts", name))
    }

    var contacts: [ConContact] { get throws { try fixture("contacts.json", as: ConContacts.self).contacts } }
    func contact(_ name: String) throws -> ConContact { try XCTUnwrap(try contacts.first { $0.displayName == name }, name) }

    func testEveryFixtureDecodes() throws {
        let all: [(String, any Decodable.Type)] = [
            ("birthdays.json", ConBirthdays.self), ("books.json", ConBooks.self), ("contact.json", ConContact.self),
            ("contacts.json", ConContacts.self), ("duplicates.json", ConDuplicates.self), ("groups.json", ConGroups.self),
            ("import.json", ConImported.self), ("me.json", ConMe.self), ("people.json", ConPeople.self),
            ("photos_people.json", ConPhotosPeople.self), ("search.json", ConSearch.self), ("settings.json", ConSettings.self), ("usage.json", AppUsage.self),
        ]
        for (name, type) in all {
            XCTAssertNoThrow(try JSONDecoder().decode(type, from: Fixtures.data("contacts", name)), name)
        }
        // every fixture in the folder is one of these (a new one gets its decoder here)
        let names = try FileManager.default.contentsOfDirectory(atPath: Fixtures.root.appendingPathComponent("contacts").path).filter { $0.hasSuffix(".json") }
        XCTAssertEqual(Set(names), Set(all.map(\.0) + ["error.json"]))
        XCTAssertEqual(APIClient.message(in: try Fixtures.data("contacts", "error.json"))?.isEmpty, false)
    }

    func testMeAndSettings() throws {
        let me = try fixture("me.json", as: ConMe.self)
        XCTAssertEqual(me.app, "contacts")
        XCTAssertEqual(me.dav?.username, "alex")
        XCTAssertEqual(me.settings, ConSettings(sortBy: .family, displayOrder: .given))
        XCTAssertEqual(try fixture("settings.json", as: ConSettings.self), me.settings)
    }

    func testBooks() throws {
        let books = try fixture("books.json", as: ConBooks.self).books
        let mine = try XCTUnwrap(books.first { $0.id == "alex/contacts" })
        XCTAssertTrue(mine.writable && mine.shareable)
        XCTAssertEqual(mine.grants.first?.grantee.kind, "person")
        XCTAssertEqual(mine.grants.first?.role, .viewer)
        let family = try XCTUnwrap(books.first { $0.id == "_family/family" })
        XCTAssertTrue(family.family && family.writable && !family.shareable)
        let groups = ConLayout.bookGroups(books)
        XCTAssertEqual(groups.first { $0.group == .mine }?.books.map(\.id), ["alex/contacts"])
        XCTAssertEqual(groups.first { $0.group == .family }?.books.map(\.id), ["_family/family"])
        XCTAssertEqual(ConLayout.defaultBook(books)?.id, "alex/contacts")
    }

    func testAContactWithEveryField() throws {
        let sam = try contact("Sam Rivera")
        XCTAssertEqual(sam.id, "alex/contacts/6F1A2B3C-0000-4000-8000-000000000001")
        XCTAssertEqual(sam.book, "alex/contacts")
        XCTAssertEqual(sam.name.nickname, "Sammy")
        XCTAssertEqual(sam.phones.map(\.label), ["mobile", "Cabin"])
        XCTAssertEqual(sam.addresses.first?.lines, ["12 Main Street", "Springfield, IL 62701", "USA"])
        XCTAssertEqual(sam.relations.first?.name, "Alex")
        XCTAssertEqual(sam.social.first?.value, "@sam@example.org")
        XCTAssertEqual(sam.dates.first?.date, ConDate(month: 6, day: 20, year: 2015))
        XCTAssertEqual(sam.subtitle, "Designer · Example Co")
        XCTAssertEqual(sam.initials, "SR")
        XCTAssertTrue(sam.favorite && sam.hasPhoto && sam.writable)
        XCTAssertEqual(sam.photosPerson, ConPhotosPerson(id: 7, name: "Sam"))
        let jordan = try contact("Jordan Lee")
        XCTAssertEqual(jordan.role, .editor)
        XCTAssertNil(jordan.photosPerson)
        XCTAssertEqual(jordan.birthdayDate, ConDate(month: 9, day: 2, year: nil))
        // the single-contact fixture is the first of the list
        XCTAssertEqual(try fixture("contact.json", as: ConContact.self).id, sam.id)
    }

    func testDatesWithoutAYear() throws {
        XCTAssertEqual(ConDate(wire: "--09-02")?.wire, "--09-02")
        XCTAssertEqual(ConDate(wire: "1990-05-17")?.wire, "1990-05-17")
        // iOS's "no year" is 1604
        XCTAssertEqual(ConDate(wire: "1604-12-25"), ConDate(month: 12, day: 25, year: nil))
        XCTAssertNil(ConDate(wire: "nonsense"))
        XCTAssertNil(ConDate(wire: "--13-40"))
        // a picker's date, with and without the year
        let d = ConDate(month: 2, day: 29).date
        XCTAssertEqual(ConDate(date: d, withYear: false), ConDate(month: 2, day: 29))
        XCTAssertEqual(ConDate(date: ConDate(month: 5, day: 17, year: 1990).date, withYear: true).wire, "1990-05-17")
        var utc = Calendar(identifier: .gregorian)
        utc.timeZone = TimeZone(identifier: "UTC")!
        let now = utc.date(from: DateComponents(year: 2026, month: 12, day: 3))!
        XCTAssertEqual(ConDate(month: 12, day: 4, year: 1990).age(on: now, calendar: utc), 35)
        XCTAssertEqual(ConDate(month: 12, day: 3, year: 1990).age(on: now, calendar: utc), 36)
        XCTAssertNil(ConDate(month: 12, day: 3).age(on: now, calendar: utc))
    }

    func testSectionsAndSearch() throws {
        let list = try contacts
        let byFamily = ConLayout.sections(list, by: .family)
        XCTAssertEqual(byFamily.map(\.letter), ["L", "R"])
        let byGiven = ConLayout.sections(list, by: .given)
        XCTAssertEqual(byGiven.map(\.letter), ["J", "S"])
        // a card without a letter goes last, under "#"
        let data = try Fixtures.data("contacts", "contact.json")
        var raw = try XCTUnwrap(try JSONSerialization.jsonObject(with: data) as? [String: Any])
        raw["id"] = "alex/contacts/x"; raw["name"] = ["given": "", "family": ""]; raw["displayName"] = "+1 555"
        let odd = try JSONDecoder().decode(ConContact.self, from: JSONSerialization.data(withJSONObject: raw))
        XCTAssertEqual(ConLayout.sections(list + [odd], by: .family).last?.letter, "#")

        XCTAssertTrue(ConLayout.matches(list[0], "rivera"))
        XCTAssertTrue(ConLayout.matches(list[0], "sam example"))
        XCTAssertTrue(ConLayout.matches(list[0], "5550199"), "a number, without the spaces")
        XCTAssertFalse(ConLayout.matches(list[0], "lee"))
        XCTAssertTrue(ConLayout.matches(list[1], ""))
    }

    func testUpcomingBirthdays() throws {
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = TimeZone(identifier: "UTC")!
        let now = cal.date(from: DateComponents(year: 2026, month: 8, day: 28, hour: 10))!
        let list = try contacts
        // Jordan's is on 2 September (no year); Sam's, 17 May, is months away
        let soon = ConLayout.upcomingBirthdays(list, now: now, days: 30, calendar: cal)
        XCTAssertEqual(soon.map(\.contact.displayName), ["Jordan Lee"])
        XCTAssertEqual(soon.first?.days, 5)
        XCTAssertNil(soon.first?.turning)
        let may = cal.date(from: DateComponents(year: 2026, month: 5, day: 17, hour: 8))!
        let today = ConLayout.upcomingBirthdays(list, now: may, days: 0, calendar: cal)
        XCTAssertEqual(today.first?.days, 0)
        XCTAssertEqual(today.first?.turning, 36)
        // after the date it counts toward next year
        let june = cal.date(from: DateComponents(year: 2026, month: 5, day: 18))!
        XCTAssertTrue(ConLayout.upcomingBirthdays(list, now: june, days: 30, calendar: cal).isEmpty)
    }

    func testTheEditorsJSON() throws {
        let sam = try contact("Sam Rivera")
        var d = ConDraft(sam)
        XCTAssertEqual(d.phones.count, 2)
        d.phones.append(.init(label: "work", value: "  "))
        d.notes = "Changed"
        d.birthday = nil
        let b = d.body(creating: false)
        XCTAssertEqual((b["phones"] as? [[String: String]])?.count, 2, "a blank row is left out")
        XCTAssertEqual(b["notes"] as? String, "Changed")
        XCTAssertTrue(b["birthday"] is NSNull)
        XCTAssertEqual((b["dates"] as? [[String: String]])?.first?["value"], "2015-06-20")
        XCTAssertEqual((b["name"] as? [String: String])?["nickname"], "Sammy")
        XCTAssertEqual(b["groups"] as? [String], ["Family"])
        XCTAssertEqual(b["favorite"] as? Bool, true)
        XCTAssertFalse(ConDraft(book: "alex/contacts").valid)
        var n = ConDraft(book: "alex/contacts")
        n.emails = [.init(label: "home", value: "a@example.com")]
        XCTAssertTrue(n.valid)
    }

    func testGroupsDuplicatesPhotosAndIds() throws {
        XCTAssertEqual(try fixture("groups.json", as: ConGroups.self).groups.map(\.name), ["Family", "Work"])
        let dup = try fixture("duplicates.json", as: ConDuplicates.self).groups
        XCTAssertEqual(dup.first?.reason, "name")
        XCTAssertEqual(dup.first?.contacts.count, 2)
        let photos = try fixture("photos_people.json", as: ConPhotosPeople.self)
        XCTAssertTrue(photos.available)
        XCTAssertNil(photos.people.last?.name)
        XCTAssertEqual(photos.people.first?.face, 4812)
        let birthdays = try fixture("birthdays.json", as: ConBirthdays.self).birthdays
        XCTAssertEqual(birthdays.compactMap { ConDate(wire: $0.date) }.count, 2)
        XCTAssertEqual(try fixture("import.json", as: ConImported.self).imported, 3)
        XCTAssertEqual(try fixture("search.json", as: ConSearch.self).items.first?.kind, "contact")
        XCTAssertEqual(ConIDs.path("alex/my book/a b+c"), "alex/my%20book/a%20b+c")
        XCTAssertEqual(ConIDs.parent(of: "_family/family/abc"), "_family/family")
    }
}
