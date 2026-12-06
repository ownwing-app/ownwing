import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import OwnWingCore

/// Contacts' API, the same one the web uses (packages/contracts/contacts/README.md). Sign-in is OwnWing ID:
/// the app's token (aud "contacts") becomes a session, sent as `Authorization: Bearer`. Every change
/// sends `X-Contacts: 1` (the server's CSRF guard).
public struct ContactsAPI: Sendable {
    public let client: APIClient
    public init(client: APIClient) { self.client = client }

    public static let guardHeader = ["X-Contacts": "1"]

    // MARK: sign-in

    /// A five-minute OwnWing token → the server's own session.
    @discardableResult
    public func signIn(ownwingToken: String) async throws -> ConSession {
        let s: ConSession = try await write("POST", "/api/auth/phone", ["token": ownwingToken])
        await client.setCredential(.bearer(s.token))
        return s
    }

    public func signOut() async {
        _ = try? await client.raw("POST", "/api/logout", body: Data("{}".utf8), headers: Self.guardHeader)
        await client.setCredential(nil)
    }

    // MARK: who, settings

    public func me() async throws -> ConMe { try await client.get("/api/me") }
    public func people() async throws -> [ConPerson] { try await (client.get("/api/people") as ConPeople).people }
    public func settings() async throws -> ConSettings { try await client.get("/api/settings") }

    /// Changes only what is given.
    public func saveSettings(sortBy: ConSortBy? = nil, displayOrder: ConSortBy? = nil) async throws -> ConSettings {
        var body: [String: Any] = [:]
        if let sortBy { body["sortBy"] = sortBy.rawValue }
        if let displayOrder { body["displayOrder"] = displayOrder.rawValue }
        return try await send("PUT", "/api/settings", body)
    }

    // MARK: books

    public func books() async throws -> [ConBook] { try await (client.get("/api/books") as ConBooks).books }

    public func createBook(name: String, color: String? = nil, family: Bool = false) async throws -> ConBook {
        var body: [String: Any] = ["name": name, "family": family]
        if let color { body["color"] = color }
        return try await send("POST", "/api/books", body)
    }

    public func updateBook(_ id: String, name: String? = nil, color: String? = nil) async throws -> ConBook {
        var body: [String: Any] = [:]
        if let name { body["name"] = name }
        if let color { body["color"] = color }
        return try await send("PATCH", "/api/books/\(ConIDs.path(id))", body)
    }

    /// Deletes it (the owner), or leaves one shared with you.
    public func deleteBook(_ id: String) async throws {
        _ = try await client.raw("DELETE", "/api/books/\(ConIDs.path(id))", headers: Self.guardHeader)
    }

    /// Who it is shared with (the owner only): the whole list.
    public func setGrants(_ id: String, _ grants: [ConGrant]) async throws -> ConBook {
        struct Body: Encodable { let grants: [ConGrant] }
        return try await write("PUT", "/api/books/\(ConIDs.path(id))/grants", Body(grants: grants))
    }

    /// A whole book, as vCards or Google-style CSV.
    public func exportBook(_ id: String, csv: Bool) async throws -> Data {
        let (data, _) = try await client.raw("GET", "/api/books/\(ConIDs.path(id))/export", query: [.init(name: "format", value: csv ? "csv" : "vcard")], headers: ["Accept": csv ? "text/csv" : "text/vcard"])
        return data
    }

    /// Every contact you can see (or `book`'s), as vCards or CSV.
    public func exportAll(csv: Bool, book: String? = nil) async throws -> Data {
        var q: [URLQueryItem] = [.init(name: "format", value: csv ? "csv" : "vcard")]
        if let book { q.append(.init(name: "book", value: book)) }
        let (data, _) = try await client.raw("GET", "/api/contacts/export", query: q, headers: ["Accept": csv ? "text/csv" : "text/vcard"])
        return data
    }

    /// One card.
    public func export(_ contact: String, csv: Bool = false) async throws -> Data {
        let (data, _) = try await client.raw("GET", "/api/contacts/\(ConIDs.path(contact))/export", query: [.init(name: "format", value: csv ? "csv" : "vcard")], headers: ["Accept": csv ? "text/csv" : "text/vcard"])
        return data
    }

    /// A .vcf or a Google or Outlook .csv into a book (`format` auto finds out which).
    public func importFile(_ data: Data, into book: String, format: String = "auto", csv: Bool) async throws -> ConImported {
        var h = Self.guardHeader
        h["Content-Type"] = csv ? "text/csv" : "text/vcard"
        let (out, _) = try await client.raw("POST", "/api/books/\(ConIDs.path(book))/import", query: [.init(name: "format", value: format)], body: data, headers: h)
        return try client.decode(ConImported.self, from: out)
    }

    // MARK: contacts

    /// Everything you can see; the filters are the server's, the phone mostly filters what it holds.
    public func contacts(book: String? = nil, group: String? = nil, favorites: Bool = false, q: String? = nil) async throws -> [ConContact] {
        var query: [URLQueryItem] = []
        if let book { query.append(.init(name: "book", value: book)) }
        if let group { query.append(.init(name: "group", value: group)) }
        if favorites { query.append(.init(name: "favorites", value: "1")) }
        if let q, !q.isEmpty { query.append(.init(name: "q", value: q)) }
        return try await (client.get("/api/contacts", query: query) as ConContacts).contacts
    }

    public func contact(_ id: String) async throws -> ConContact { try await client.get("/api/contacts/\(ConIDs.path(id))") }

    public func create(_ d: ConDraft) async throws -> ConContact {
        try await send("POST", "/api/contacts", d.body(creating: true))
    }

    /// Saves a change; a new `book` moves the contact.
    public func update(_ c: ConContact, _ d: ConDraft) async throws -> ConContact {
        var body = d.body(creating: false)
        if !c.etag.isEmpty { body["etag"] = c.etag }
        if d.book == c.book { body["book"] = nil }
        return try await send("PATCH", "/api/contacts/\(ConIDs.path(c.id))", body)
    }

    /// One field set or cleared (the favourite star, groups).
    public func patch(_ c: ConContact, _ fields: [String: Any]) async throws -> ConContact {
        try await send("PATCH", "/api/contacts/\(ConIDs.path(c.id))", fields)
    }

    public func delete(_ id: String) async throws {
        _ = try await client.raw("DELETE", "/api/contacts/\(ConIDs.path(id))", headers: Self.guardHeader)
    }

    // MARK: photos

    /// Where a contact's picture is (`photoTag` changes with it, so a changed picture isn't a cached one).
    public func photoURL(_ c: ConContact) async -> URL {
        let base = await client.baseURL
        return APIClient.join(base, "/api/contacts/\(ConIDs.path(c.id))/photo", [.init(name: "v", value: c.photoTag)])
    }

    public func setPhoto(_ c: ConContact, _ image: Data, type: String = "image/jpeg") async throws -> ConContact {
        var h = Self.guardHeader
        h["Content-Type"] = type
        let (out, _) = try await client.raw("PUT", "/api/contacts/\(ConIDs.path(c.id))/photo", body: image, headers: h)
        return try client.decode(ConContact.self, from: out)
    }

    public func removePhoto(_ c: ConContact) async throws -> ConContact {
        let (out, _) = try await client.raw("DELETE", "/api/contacts/\(ConIDs.path(c.id))/photo", headers: Self.guardHeader)
        return try client.decode(ConContact.self, from: out)
    }

    // MARK: Photos link

    /// Photos' people, when the install has Photos (`available` false otherwise).
    public func photosPeople() async throws -> ConPhotosPeople { try await client.get("/api/photos/people") }

    public func photosFaceURL(_ face: Int) async -> URL {
        APIClient.join(await client.baseURL, "/api/photos/faces/\(face)", [])
    }

    /// Links (or, with nil, unlinks) a Photos person; their face becomes the photo when `usePhoto`.
    public func linkPhotosPerson(_ c: ConContact, personId: Int?, usePhoto: Bool = true) async throws -> ConContact {
        let body: [String: Any] = ["personId": personId.map { $0 as Any } ?? NSNull(), "usePhoto": usePhoto]
        return try await send("POST", "/api/contacts/\(ConIDs.path(c.id))/photos-link", body)
    }

    // MARK: groups

    public func groups() async throws -> [ConGroup] { try await (client.get("/api/groups") as ConGroups).groups }

    public func renameGroup(_ from: String, to: String) async throws {
        let _: ConOK = try await send("POST", "/api/groups/rename", ["from": from, "to": to])
    }

    public func deleteGroup(_ name: String) async throws {
        let _: ConOK = try await send("POST", "/api/groups/delete", ["name": name])
    }

    public func setMembers(_ name: String, add: [String] = [], remove: [String] = []) async throws {
        let _: ConOK = try await send("PUT", "/api/groups/members", ["name": name, "add": add, "remove": remove])
    }

    // MARK: duplicates

    public func duplicates() async throws -> [ConDuplicates.Group] { try await (client.get("/api/duplicates") as ConDuplicates).groups }

    /// The fields of all, into `keep` (default: the first); the others are deleted.
    public func merge(_ ids: [String], keep: String? = nil) async throws -> ConContact {
        var body: [String: Any] = ["ids": ids]
        if let keep { body["keep"] = keep }
        return try await send("POST", "/api/duplicates/merge", body)
    }

    // MARK: search

    public func search(_ q: String, limit: Int = 30) async throws -> ConSearch {
        try await client.get("/api/search", query: [.init(name: "q", value: q), .init(name: "limit", value: String(limit))])
    }

    // MARK: helpers

    public func write<T: Decodable>(_ method: String, _ path: String, _ body: some Encodable) async throws -> T {
        let (data, _) = try await client.raw(method, path, body: try JSONEncoder().encode(body), headers: Self.guardHeader)
        return try client.decode(T.self, from: data)
    }

    /// A body with nulls in it (`NSNull()` clears a field).
    public func send<T: Decodable>(_ method: String, _ path: String, _ body: [String: Any], query: [URLQueryItem] = []) async throws -> T {
        let (data, _) = try await client.raw(method, path, query: query, body: try JSONSerialization.data(withJSONObject: body), headers: Self.guardHeader)
        return try client.decode(T.self, from: data)
    }
}
