import Foundation
import OwnWingCore

/// What Contacts' server answers (packages/contracts/contacts/README.md, apps/contacts/server/src/api.rs).
/// Decoding is lenient: a field a server leaves out takes its empty value, a value a newer server
/// adds to an enum reads as `.other`.

extension KeyedDecodingContainer {
    func lenient<T: Decodable>(_ key: Key, _ fallback: T) -> T {
        ((try? decodeIfPresent(T.self, forKey: key)) ?? nil) ?? fallback
    }
    func lenient<T: Decodable>(_ key: Key) -> T? {
        (try? decodeIfPresent(T.self, forKey: key)) ?? nil
    }
}

/// Someone in the household: a book's owner, a person to share with.
public struct ConPerson: Codable, Sendable, Hashable, Identifiable {
    public let sub: String
    public let username: String
    public let name: String
    public var id: String { sub }

    public init(sub: String, username: String = "", name: String) {
        self.sub = sub; self.username = username; self.name = name
    }

    enum CodingKeys: String, CodingKey { case sub, username, name }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        sub = c.lenient(.sub, "")
        username = c.lenient(.username, "")
        name = c.lenient(.name, "")
    }

    public var display: String { name.isEmpty ? username : name }
}

/// Yours on a book (`role`), or what a grant gives (`viewer`, `editor`).
public enum ConRole: String, Codable, Sendable, Hashable {
    case owner
    case editor
    case viewer
    /// a value a newer server adds
    case other

    public init(from decoder: Decoder) throws {
        let raw = try decoder.singleValueContainer().decode(String.self)
        self = ConRole(rawValue: raw) ?? .other
    }
}

/// A share: a person or the whole family, as a viewer or an editor.
public struct ConGrant: Codable, Sendable, Hashable {
    public struct Grantee: Codable, Sendable, Hashable {
        /// "person" or "family"
        public let kind: String
        public let sub: String
        public init(kind: String, sub: String) { self.kind = kind; self.sub = sub }
        public static let family = Grantee(kind: "family", sub: "")
        public var isFamily: Bool { kind == "family" }
    }
    public var grantee: Grantee
    public var role: ConRole
    public init(grantee: Grantee, role: ConRole) { self.grantee = grantee; self.role = role }
}

/// An address book: yours, the family's, or shared with you.
public struct ConBook: Codable, Sendable, Hashable, Identifiable {
    public let id: String
    public let owner: ConPerson
    public let slug: String
    public var name: String
    public var color: String
    public let role: ConRole
    public let readonly: Bool
    public let family: Bool
    public var grants: [ConGrant]
    public let ctag: String
    public let count: Int

    enum CodingKeys: String, CodingKey { case id, owner, slug, name, color, role, readonly, family, grants, ctag, count }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        owner = c.lenient(.owner, ConPerson(sub: "", name: ""))
        slug = c.lenient(.slug, String(id.split(separator: "/").last ?? ""))
        name = c.lenient(.name, "")
        color = c.lenient(.color, "#8e8e93")
        role = c.lenient(.role, .viewer)
        readonly = c.lenient(.readonly, false)
        family = c.lenient(.family, false)
        grants = c.lenient(.grants, [])
        ctag = c.lenient(.ctag, "")
        count = c.lenient(.count, 0)
    }

    /// Contacts can be added and changed in it.
    public var writable: Bool { !readonly && (role == .owner || role == .editor) }
    /// Its owner can share it (books of yours that aren't the family's).
    public var shareable: Bool { role == .owner && !family }
}

/// A phone, an email, a website, a social profile: a label and a value.
public struct ConLabeled: Codable, Sendable, Hashable {
    public var label: String
    public var value: String
    public init(label: String = "", value: String = "") { self.label = label; self.value = value }
    enum CodingKeys: String, CodingKey { case label, value }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        label = c.lenient(.label, "")
        value = c.lenient(.value, "")
    }
}

public struct ConAddress: Codable, Sendable, Hashable {
    public var label: String
    public var street: String
    public var city: String
    public var region: String
    public var postalCode: String
    public var country: String
    public init(label: String = "", street: String = "", city: String = "", region: String = "", postalCode: String = "", country: String = "") {
        self.label = label; self.street = street; self.city = city; self.region = region; self.postalCode = postalCode; self.country = country
    }
    enum CodingKeys: String, CodingKey { case label, street, city, region, postalCode, country }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        label = c.lenient(.label, ""); street = c.lenient(.street, ""); city = c.lenient(.city, "")
        region = c.lenient(.region, ""); postalCode = c.lenient(.postalCode, ""); country = c.lenient(.country, "")
    }

    /// The lines of a mailing label: street, then "city, region postcode", then country.
    public var lines: [String] {
        let place = [city, [region, postalCode].filter { !$0.isEmpty }.joined(separator: " ")].filter { !$0.isEmpty }.joined(separator: ", ")
        return [street, place, country].filter { !$0.isEmpty }
    }
    public var isEmpty: Bool { lines.isEmpty }
}

public struct ConRelation: Codable, Sendable, Hashable {
    public var label: String
    public var name: String
    public init(label: String = "", name: String = "") { self.label = label; self.name = name }
    enum CodingKeys: String, CodingKey { case label, name }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        label = c.lenient(.label, "")
        name = c.lenient(.name, "")
    }
}

public struct ConName: Codable, Sendable, Hashable {
    public var prefix = ""
    public var given = ""
    public var middle = ""
    public var family = ""
    public var suffix = ""
    public var nickname = ""
    public var phoneticGiven = ""
    public var phoneticFamily = ""
    public init() {}
    enum CodingKeys: String, CodingKey { case prefix, given, middle, family, suffix, nickname, phoneticGiven, phoneticFamily }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        prefix = c.lenient(.prefix, ""); given = c.lenient(.given, ""); middle = c.lenient(.middle, "")
        family = c.lenient(.family, ""); suffix = c.lenient(.suffix, ""); nickname = c.lenient(.nickname, "")
        phoneticGiven = c.lenient(.phoneticGiven, ""); phoneticFamily = c.lenient(.phoneticFamily, "")
    }
}

public enum ConKind: String, Codable, Sendable, Hashable {
    case person
    case company
    /// a value a newer server adds
    case other

    public init(from decoder: Decoder) throws {
        let raw = try decoder.singleValueContainer().decode(String.self)
        self = ConKind(rawValue: raw) ?? .other
    }
}

/// The Photos person a contact is linked to.
public struct ConPhotosPerson: Codable, Sendable, Hashable {
    public let id: Int
    public let name: String?
    public init(id: Int, name: String?) { self.id = id; self.name = name }
    enum CodingKeys: String, CodingKey { case id, name }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        id = try c.decode(Int.self, forKey: .id)
        name = c.lenient(.name)
    }
}

/// A date without a time zone: `YYYY-MM-DD`, or `--MM-DD` when the year isn't known.
public struct ConDate: Sendable, Hashable {
    public var month: Int
    public var day: Int
    public var year: Int?
    public init(month: Int, day: Int, year: Int? = nil) { self.month = month; self.day = day; self.year = year }

    public init?(wire: String) {
        let s = wire.trimmingCharacters(in: .whitespaces)
        let parts: [Substring]
        if s.hasPrefix("--") {
            parts = s.dropFirst(2).split(separator: "-")
            guard parts.count == 2, let m = Int(parts[0]), let d = Int(parts[1]), Self.valid(m, d) else { return nil }
            self.init(month: m, day: d, year: nil)
        } else {
            parts = s.split(separator: "-")
            guard parts.count == 3, let y = Int(parts[0]), let m = Int(parts[1]), let d = Int(parts[2]), Self.valid(m, d) else { return nil }
            // iOS writes 1604 for "no year"
            self.init(month: m, day: d, year: y <= 1604 ? nil : y)
        }
    }

    static func valid(_ m: Int, _ d: Int) -> Bool { (1...12).contains(m) && (1...31).contains(d) }

    /// What the server takes.
    public var wire: String {
        let md = String(format: "%02d-%02d", month, day)
        guard let year else { return "--" + md }
        return String(format: "%04d-", year) + md
    }

    private static var gregorian: Calendar {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = TimeZone(identifier: "UTC") ?? .current
        return c
    }

    /// For a date picker: noon UTC of that day (the year 2000, a leap year, without one).
    public var date: Date {
        var dc = DateComponents()
        dc.year = year ?? 2000; dc.month = month; dc.day = day; dc.hour = 12
        return Self.gregorian.date(from: dc) ?? Date()
    }

    public init(date: Date, withYear: Bool) {
        let c = Self.gregorian.dateComponents([.year, .month, .day], from: date)
        self.init(month: c.month ?? 1, day: c.day ?? 1, year: withYear ? c.year : nil)
    }

    /// Their age on `now`, when the year is known.
    public func age(on now: Date = Date(), calendar: Calendar = .current) -> Int? {
        guard let year else { return nil }
        let n = calendar.dateComponents([.year, .month, .day], from: now)
        guard let ny = n.year, let nm = n.month, let nd = n.day else { return nil }
        var a = ny - year
        if (nm, nd) < (month, day) { a -= 1 }
        return a >= 0 ? a : nil
    }
}

/// A date of a contact besides the birthday: an anniversary, or the person's own label.
public struct ConDated: Codable, Sendable, Hashable {
    public var label: String
    public var value: String
    public init(label: String = "", value: String = "") { self.label = label; self.value = value }
    enum CodingKeys: String, CodingKey { case label, value }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        label = c.lenient(.label, "")
        value = c.lenient(.value, "")
    }
    public var date: ConDate? { ConDate(wire: value) }
}

/// One contact. `id` is `<owner>/<slug>/<name>`.
public struct ConContact: Codable, Sendable, Hashable, Identifiable {
    public let id: String
    public let uid: String
    public var book: String
    public var kind: ConKind
    public var displayName: String
    public var name: ConName
    public var company: String
    public var department: String
    public var title: String
    public var phones: [ConLabeled]
    public var emails: [ConLabeled]
    public var addresses: [ConAddress]
    public var urls: [ConLabeled]
    public var social: [ConLabeled]
    public var birthday: String?
    public var dates: [ConDated]
    public var relations: [ConRelation]
    public var notes: String
    public var groups: [String]
    public var favorite: Bool
    public let hasPhoto: Bool
    public let photoTag: String
    public var photosPerson: ConPhotosPerson?
    public let role: ConRole
    public let readonly: Bool
    public let etag: String
    public let updated: Int64

    enum CodingKeys: String, CodingKey {
        case id, uid, book, kind, displayName, name, company, department, title, phones, emails, addresses, urls, social
        case birthday, dates, relations, notes, groups, favorite, hasPhoto, photoTag, photosPerson, role, readonly, etag, updated
    }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        uid = c.lenient(.uid, "")
        book = c.lenient(.book, ConIDs.parent(of: id))
        kind = c.lenient(.kind, .person)
        displayName = c.lenient(.displayName, "")
        name = c.lenient(.name, ConName())
        company = c.lenient(.company, "")
        department = c.lenient(.department, "")
        title = c.lenient(.title, "")
        phones = c.lenient(.phones, [])
        emails = c.lenient(.emails, [])
        addresses = c.lenient(.addresses, [])
        urls = c.lenient(.urls, [])
        social = c.lenient(.social, [])
        birthday = c.lenient(.birthday)
        dates = c.lenient(.dates, [])
        relations = c.lenient(.relations, [])
        notes = c.lenient(.notes, "")
        groups = c.lenient(.groups, [])
        favorite = c.lenient(.favorite, false)
        hasPhoto = c.lenient(.hasPhoto, false)
        photoTag = c.lenient(.photoTag, "")
        photosPerson = c.lenient(.photosPerson)
        role = c.lenient(.role, .viewer)
        readonly = c.lenient(.readonly, false)
        etag = c.lenient(.etag, "")
        updated = c.lenient(.updated, 0)
    }

    public var writable: Bool { !readonly && (role == .owner || role == .editor) }
    public var birthdayDate: ConDate? { birthday.flatMap(ConDate.init(wire:)) }
    public var isCompany: Bool { kind == .company }

    /// "Example Co", "Designer · Example Co": what goes under the name.
    public var subtitle: String {
        if isCompany { return department }
        return [title, company].filter { !$0.isEmpty }.joined(separator: " · ")
    }

    /// The name shown, never empty (an unnamed card shows its first email or phone, else a dash).
    public var shownName: String {
        if !displayName.isEmpty { return displayName }
        return emails.first?.value ?? phones.first?.value ?? "—"
    }

    /// Letters for a photo-less avatar: given and family initials, or the first two of a company.
    public var initials: String {
        if !isCompany, let g = name.given.first {
            return String(g).uppercased() + (name.family.first.map { String($0).uppercased() } ?? "")
        }
        let words = shownName.split(separator: " ")
        var out = words.first?.first.map(String.init) ?? "?"
        if words.count > 1, let c = words.last?.first { out.append(c) }
        return out.uppercased()
    }
}

public enum ConSortBy: String, Codable, Sendable, Hashable {
    case given
    case family
}

/// `GET /api/settings`.
public struct ConSettings: Codable, Sendable, Hashable {
    public var sortBy: ConSortBy
    public var displayOrder: ConSortBy
    public init(sortBy: ConSortBy = .family, displayOrder: ConSortBy = .given) { self.sortBy = sortBy; self.displayOrder = displayOrder }
    enum CodingKeys: String, CodingKey { case sortBy, displayOrder }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        sortBy = ((try? c.decodeIfPresent(ConSortBy.self, forKey: .sortBy)) ?? nil) ?? .family
        displayOrder = ((try? c.decodeIfPresent(ConSortBy.self, forKey: .displayOrder)) ?? nil) ?? .given
    }
}

/// `GET /api/me`.
public struct ConMe: Codable, Sendable {
    public struct Person: Codable, Sendable, Hashable {
        public let sub: String
        public let username: String
        public let name: String
        public let scopes: [String]
        enum CodingKeys: String, CodingKey { case sub, username, name, scopes }
        public init(from d: Decoder) throws {
            let c = try d.container(keyedBy: CodingKeys.self)
            sub = c.lenient(.sub, "")
            username = c.lenient(.username, "")
            name = c.lenient(.name, "")
            scopes = c.lenient(.scopes, [])
        }
    }
    public struct Dav: Codable, Sendable, Hashable {
        public let url: String
        public let username: String
    }
    public let person: Person
    public let scopes: [String]
    public let app: String
    public let theme: String
    public let locale: String?
    public let dav: Dav?
    public let settings: ConSettings

    enum CodingKeys: String, CodingKey { case person, scopes, app, theme, locale, dav, settings }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        person = try c.decode(Person.self, forKey: .person)
        scopes = c.lenient(.scopes, person.scopes)
        app = c.lenient(.app, "contacts")
        theme = c.lenient(.theme, "system")
        locale = c.lenient(.locale)
        dav = c.lenient(.dav)
        settings = c.lenient(.settings, ConSettings())
    }
}

public struct ConPeople: Codable, Sendable { public let people: [ConPerson] }
public struct ConBooks: Codable, Sendable { public let books: [ConBook] }
public struct ConContacts: Codable, Sendable { public let contacts: [ConContact] }

/// A group (a label on contacts) and how many contacts have it.
public struct ConGroup: Codable, Sendable, Hashable, Identifiable {
    public let name: String
    public let count: Int
    public var id: String { name }
    enum CodingKeys: String, CodingKey { case name, count }
    public init(name: String, count: Int) { self.name = name; self.count = count }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        name = try c.decode(String.self, forKey: .name)
        count = c.lenient(.count, 0)
    }
}
public struct ConGroups: Codable, Sendable { public let groups: [ConGroup] }

/// `GET /api/duplicates`: contacts that look like the same person, grouped.
public struct ConDuplicates: Codable, Sendable {
    public struct Group: Codable, Sendable, Hashable, Identifiable {
        /// "name", "email" or "phone"
        public let reason: String
        public let contacts: [ConContact]
        public var id: String { contacts.map(\.id).joined(separator: "|") }
        enum CodingKeys: String, CodingKey { case reason, contacts }
        public init(from d: Decoder) throws {
            let c = try d.container(keyedBy: CodingKeys.self)
            reason = c.lenient(.reason, "name")
            contacts = c.lenient(.contacts, [])
        }
    }
    public let groups: [Group]
}

/// `GET /api/search`: the shape every OwnWing app answers.
public struct ConSearch: Codable, Sendable {
    public struct Item: Codable, Sendable, Hashable, Identifiable {
        public let id: String
        public let title: String
        public let subtitle: String
        public let kind: String
        public let url: String
        enum CodingKeys: String, CodingKey { case id, title, subtitle, kind, url }
        public init(from d: Decoder) throws {
            let c = try d.container(keyedBy: CodingKeys.self)
            id = try c.decode(String.self, forKey: .id)
            title = c.lenient(.title, "")
            subtitle = c.lenient(.subtitle, "")
            kind = c.lenient(.kind, "contact")
            url = c.lenient(.url, "")
        }
    }
    public let app: String
    public let items: [Item]
}

/// `POST …/import`.
public struct ConImported: Codable, Sendable {
    public let imported: Int
    public let merged: Int
    public let skipped: Int
    enum CodingKeys: String, CodingKey { case imported, merged, skipped }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        imported = c.lenient(.imported, 0)
        merged = c.lenient(.merged, 0)
        skipped = c.lenient(.skipped, 0)
    }
}

/// `{ok, changed}` from the group endpoints, `{ok}` from the others.
public struct ConOK: Codable, Sendable {
    public let ok: Bool?
    public let changed: Int?
}

/// `GET /api/photos/people`: Photos' people, when the install has Photos.
public struct ConPhotosPeople: Codable, Sendable {
    public struct Person: Codable, Sendable, Hashable, Identifiable {
        public let id: Int
        public let name: String?
        public let count: Int
        /// the id of a face to show (`/api/photos/faces/{face}`)
        public let face: Int?
        enum CodingKeys: String, CodingKey { case id, name, count, face }
        public init(from d: Decoder) throws {
            let c = try d.container(keyedBy: CodingKeys.self)
            id = try c.decode(Int.self, forKey: .id)
            name = c.lenient(.name)
            count = c.lenient(.count, 0)
            face = c.lenient(.face)
        }
    }
    public let available: Bool
    public let people: [Person]
    enum CodingKeys: String, CodingKey { case available, people }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        available = c.lenient(.available, false)
        people = c.lenient(.people, [])
    }
}

/// `GET /internal/birthdays` (the service network, Calendar asks); decoded here so the contract
/// fixture is checked on the phone's side too.
public struct ConBirthdays: Codable, Sendable {
    public struct Item: Codable, Sendable, Hashable {
        public let uid: String
        public let name: String
        public let date: String
    }
    public let birthdays: [Item]
}

/// The phone's session: `POST /api/auth/phone` answers it.
public struct ConSession: Codable, Sendable {
    public let token: String
    public let person: ConPerson?
}

/// Ids: a book is `<owner>/<slug>`, a contact `<owner>/<slug>/<name>`.
public enum ConIDs {
    /// Each part URL-encoded, joined by `/`: what goes after `/api/contacts/`.
    public static func path(_ id: String) -> String {
        var allowed = CharacterSet.urlPathAllowed
        allowed.remove(charactersIn: "/?#%")
        return id.split(separator: "/", omittingEmptySubsequences: false)
            .map { String($0).addingPercentEncoding(withAllowedCharacters: allowed) ?? String($0) }
            .joined(separator: "/")
    }

    /// The book a contact's id is in.
    public static func parent(of id: String) -> String {
        let parts = id.split(separator: "/", omittingEmptySubsequences: false)
        return parts.count >= 3 ? parts.prefix(2).joined(separator: "/") : id
    }
}
