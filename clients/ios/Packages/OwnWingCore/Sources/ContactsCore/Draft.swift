import Foundation

/// The labels the editors offer (the contract's keywords); a person's own text is also a label.
public enum ConLabels {
    public static let phone = ["mobile", "iphone", "home", "work", "main", "home-fax", "work-fax", "pager", "other"]
    public static let email = ["home", "work", "other"]
    public static let address = ["home", "work", "other"]
    public static let url = ["homepage", "home", "work", "other"]
    public static let date = ["anniversary", "other"]
    public static let relation = ["spouse", "partner", "child", "parent", "mother", "father", "sibling", "brother", "sister", "friend", "assistant", "manager", "other"]
    public static let social = ["mastodon", "x", "facebook", "instagram", "linkedin", "github", "other"]

    /// The label a new row starts with.
    public static func first(_ list: [String]) -> String { list.first ?? "" }
}

/// What the editor holds for a contact: new, or a copy of one being changed. Lists replace the
/// whole list on the server, so every row is sent; blank rows are left out.
public struct ConDraft: Equatable, Sendable {
    public struct Item: Equatable, Sendable, Identifiable {
        public var id = UUID()
        public var label: String
        public var value: String
        public init(label: String = "", value: String = "") { self.label = label; self.value = value }
    }
    public struct Address: Equatable, Sendable, Identifiable {
        public var id = UUID()
        public var label: String
        public var street = ""
        public var city = ""
        public var region = ""
        public var postalCode = ""
        public var country = ""
        public init(label: String = "") { self.label = label }
        init(_ a: ConAddress) {
            label = a.label; street = a.street; city = a.city; region = a.region; postalCode = a.postalCode; country = a.country
        }
        var isEmpty: Bool { [street, city, region, postalCode, country].allSatisfy { $0.trimmingCharacters(in: .whitespaces).isEmpty } }
    }
    public struct Relation: Equatable, Sendable, Identifiable {
        public var id = UUID()
        public var label: String
        public var name: String
        public init(label: String = "", name: String = "") { self.label = label; self.name = name }
    }
    public struct Dated: Equatable, Sendable, Identifiable {
        public var id = UUID()
        public var label: String
        public var date: ConDate
        public init(label: String = "", date: ConDate) { self.label = label; self.date = date }
    }

    public var book: String
    public var kind: ConKind = .person
    public var name = ConName()
    public var company = ""
    public var department = ""
    public var title = ""
    public var phones: [Item] = []
    public var emails: [Item] = []
    public var addresses: [Address] = []
    public var urls: [Item] = []
    public var social: [Item] = []
    public var birthday: ConDate?
    public var dates: [Dated] = []
    public var relations: [Relation] = []
    public var notes = ""
    public var groups: [String] = []
    public var favorite = false

    public init(book: String) { self.book = book }

    public init(_ c: ConContact) {
        book = c.book; kind = c.kind == .other ? .person : c.kind; name = c.name
        company = c.company; department = c.department; title = c.title
        phones = c.phones.map { Item(label: $0.label, value: $0.value) }
        emails = c.emails.map { Item(label: $0.label, value: $0.value) }
        addresses = c.addresses.map(Address.init)
        urls = c.urls.map { Item(label: $0.label, value: $0.value) }
        social = c.social.map { Item(label: $0.label, value: $0.value) }
        birthday = c.birthdayDate
        dates = c.dates.compactMap { d in d.date.map { Dated(label: d.label, date: $0) } }
        relations = c.relations.map { Relation(label: $0.label, name: $0.name) }
        notes = c.notes; groups = c.groups; favorite = c.favorite
    }

    private static func filled(_ items: [Item]) -> [[String: String]] {
        items.filter { !$0.value.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
            .map { ["label": $0.label, "value": $0.value.trimmingCharacters(in: .whitespacesAndNewlines)] }
    }

    /// The JSON the server takes (every editable field; the book of a change moves the contact).
    public func body(creating: Bool) -> [String: Any] {
        var b: [String: Any] = [
            "kind": kind.rawValue,
            "name": [
                "prefix": name.prefix, "given": name.given, "middle": name.middle, "family": name.family, "suffix": name.suffix,
                "nickname": name.nickname, "phoneticGiven": name.phoneticGiven, "phoneticFamily": name.phoneticFamily,
            ],
            "company": company, "department": department, "title": title,
            "phones": Self.filled(phones), "emails": Self.filled(emails), "urls": Self.filled(urls), "social": Self.filled(social),
            "addresses": addresses.filter { !$0.isEmpty }.map { a -> [String: String] in
                ["label": a.label, "street": a.street, "city": a.city, "region": a.region, "postalCode": a.postalCode, "country": a.country]
            },
            "dates": dates.map { ["label": $0.label, "value": $0.date.wire] },
            "relations": relations.filter { !$0.name.trimmingCharacters(in: .whitespaces).isEmpty }.map { ["label": $0.label, "name": $0.name] },
            "notes": notes, "groups": groups, "favorite": favorite,
        ]
        b["birthday"] = birthday.map { $0.wire as Any } ?? NSNull()
        b["book"] = book
        _ = creating
        return b
    }

    /// Something to call it by: a name, a company, a phone or an email.
    public var valid: Bool {
        let parts = [name.given, name.family, name.nickname, name.middle, company] + phones.map(\.value) + emails.map(\.value)
        return parts.contains { !$0.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
    }
}

/// The list's order and A–Z sections, and the search over what is loaded.
public enum ConLayout {
    public struct Section: Identifiable, Sendable {
        public let letter: String
        public let contacts: [ConContact]
        public var id: String { letter }
    }

    /// The text a card sorts by: the family name (else the display name) or the given name first.
    public static func sortKey(_ c: ConContact, by: ConSortBy) -> String {
        let n = c.name
        let key: String
        if c.isCompany || (n.given.isEmpty && n.family.isEmpty) {
            key = c.shownName
        } else if by == .family {
            key = [n.family, n.given, n.middle].filter { !$0.isEmpty }.joined(separator: " ")
        } else {
            key = [n.given, n.middle, n.family].filter { !$0.isEmpty }.joined(separator: " ")
        }
        return key.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: nil)
    }

    /// The section a card goes in: its first letter, `#` for anything else.
    public static func letter(_ c: ConContact, by: ConSortBy) -> String {
        guard let f = sortKey(c, by: by).first else { return "#" }
        let s = String(f).uppercased()
        return s.unicodeScalars.first.map { CharacterSet.letters.contains($0) } == true ? s : "#"
    }

    public static func sorted(_ list: [ConContact], by: ConSortBy) -> [ConContact] {
        list.sorted { a, b in
            let ka = sortKey(a, by: by), kb = sortKey(b, by: by)
            return ka == kb ? a.id < b.id : ka.localizedStandardCompare(kb) == .orderedAscending
        }
    }

    public static func sections(_ list: [ConContact], by: ConSortBy) -> [Section] {
        var order: [String] = []
        var map: [String: [ConContact]] = [:]
        for c in sorted(list, by: by) {
            let l = letter(c, by: by)
            if map[l] == nil { order.append(l) }
            map[l, default: []].append(c)
        }
        // "#" last
        let letters = order.filter { $0 != "#" } + order.filter { $0 == "#" }
        return letters.map { Section(letter: $0, contacts: map[$0] ?? []) }
    }

    /// Does the card match what was typed? Every word has to be somewhere in it (names, company,
    /// phone digits, emails, groups, notes).
    public static func matches(_ c: ConContact, _ query: String) -> Bool {
        let words = query.split(separator: " ").map { fold(String($0)) }.filter { !$0.isEmpty }
        if words.isEmpty { return true }
        let n = c.name
        let hay = fold(([c.displayName, n.given, n.middle, n.family, n.nickname, c.company, c.department, c.title, c.notes]
            + c.emails.map(\.value) + c.groups + c.urls.map(\.value) + c.phones.map(\.value)).joined(separator: " "))
        let digits = c.phones.map { $0.value.filter(\.isNumber) }.joined(separator: " ")
        return words.allSatisfy { w in
            hay.contains(w) || (w.allSatisfy(\.isNumber) && digits.contains(w))
        }
    }

    static func fold(_ s: String) -> String { s.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: nil) }

    /// What the books' list groups by, like the web: yours, the family's, shared with you.
    public enum BookGroup: Sendable, Hashable { case mine, family, shared }

    public static func bookGroups(_ books: [ConBook]) -> [(group: BookGroup, books: [ConBook])] {
        [(.mine, books.filter { $0.role == .owner && !$0.family }),
         (.family, books.filter(\.family)),
         (.shared, books.filter { $0.role != .owner && !$0.family })]
    }

    /// Where a new contact goes: your first book you can write in.
    public static func defaultBook(_ books: [ConBook]) -> ConBook? {
        books.first { $0.role == .owner && !$0.family && $0.writable } ?? books.first(where: \.writable)
    }
}

public extension ConLayout {
    /// A birthday coming up: the card, in how many days (0 = today) and the age they turn (when the year is known).
    struct Birthday: Identifiable, Sendable, Hashable {
        public let contact: ConContact
        public let days: Int
        public let turning: Int?
        public var id: String { contact.id }
    }

    /// Birthdays within `days` days of `now`, soonest first.
    static func upcomingBirthdays(_ list: [ConContact], now: Date = Date(), days: Int = 30, calendar: Calendar = .current) -> [Birthday] {
        let today = calendar.startOfDay(for: now)
        var out: [Birthday] = []
        for c in list {
            guard let b = c.birthdayDate else { continue }
            let year = calendar.component(.year, from: today)
            for y in [year, year + 1] {
                // 29 February in a common year is the 1st of March
                var dc = DateComponents(year: y, month: b.month, day: b.day)
                if b.month == 2, b.day == 29, calendar.date(from: dc).map({ calendar.component(.month, from: $0) }) != 2 { dc = DateComponents(year: y, month: 3, day: 1) }
                guard let d = calendar.date(from: dc) else { continue }
                let n = calendar.dateComponents([.day], from: today, to: d).day ?? -1
                if n >= 0 {
                    if n <= days { out.append(Birthday(contact: c, days: n, turning: b.year.map { y - $0 })) }
                    break
                }
            }
        }
        return out.sorted { $0.days == $1.days ? $0.contact.id < $1.contact.id : $0.days < $1.days }
    }
}
