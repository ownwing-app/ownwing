import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import OwnWingCore

// Files phase 4 (packages/contracts/files/README.md § Phase 4): search by meaning, text in scans, document
// types, duplicates and similar files, storage tips, organise suggestions, the sensitive-file guard,
// and ask your files and summaries (only when the server has a GPU). The same endpoints as the web.

/// A document type the rules recognise (`doctype`); a type a newer server adds reads as `.other`.
public enum FilesDocType: String, Codable, Sendable, CaseIterable, Identifiable {
    case invoice, receipt, contract, id, payslip, tax, statement, letter, manual, screenshot, photo, other

    public var id: String { rawValue }

    public init(from decoder: Decoder) throws {
        let raw = try decoder.singleValueContainer().decode(String.self)
        self = FilesDocType(rawValue: raw) ?? .other
    }

    public init(code: String?) {
        self = code.flatMap(FilesDocType.init(rawValue:)) ?? .other
    }

    /// The search chips' words (the web's, in its order).
    public var label: String {
        switch self {
        case .invoice: t("ios.files.doctype.invoices", "Invoices")
        case .receipt: t("ios.files.doctype.receipts", "Receipts")
        case .contract: t("ios.files.doctype.contracts", "Contracts")
        case .id: t("ios.files.doctype.ids", "IDs")
        case .payslip: t("ios.files.doctype.payslips", "Payslips")
        case .tax: t("ios.files.doctype.taxes", "Taxes")
        case .statement: t("ios.files.doctype.statements", "Statements")
        case .letter: t("ios.files.doctype.letters", "Letters")
        case .manual: t("ios.files.doctype.manuals", "Manuals")
        case .screenshot: t("ios.files.doctype.screenshots", "Screenshots")
        case .photo: t("ios.files.doctype.photos", "Photos")
        case .other: t("ios.files.doctype.other", "Other")
        }
    }

    /// One of them (the details pane).
    public var single: String {
        switch self {
        case .invoice: t("ios.files.doctype.invoice", "Invoice")
        case .receipt: t("ios.files.doctype.receipt", "Receipt")
        case .contract: t("ios.files.doctype.contract", "Contract")
        case .id: t("ios.files.doctype.id", "Identity document")
        case .payslip: t("ios.files.doctype.payslip", "Payslip")
        case .tax: t("ios.files.doctype.tax", "Tax document")
        case .statement: t("ios.files.doctype.statement", "Statement")
        case .letter: t("ios.files.doctype.letter", "Letter")
        case .manual: t("ios.files.doctype.manual", "Manual")
        case .screenshot: t("ios.files.doctype.screenshot", "Screenshot")
        case .photo: t("ios.files.doctype.photo", "Photo")
        case .other: t("ios.files.doctype.document", "Document")
        }
    }

    /// The chips search offers, in the web's order (`other` is never a filter).
    public static var chips: [FilesDocType] { allCases.filter { $0 != .other } }
}

/// Why the guard flagged a file, in words.
public enum FilesSensitive {
    public static func label(_ code: String) -> String {
        switch code {
        case "id": t("ios.files.sensitive.id", "An identity document")
        case "iban": t("ios.files.sensitive.iban", "A bank account number (IBAN)")
        case "card": t("ios.files.sensitive.card", "A payment card number")
        default: t("ios.files.sensitive.other", "Something sensitive")
        }
    }
}

/// `GET /api/ai` (`ai-status.json`): Settings › Search & AI.
public struct FilesAIStatus: Codable, Sendable, Equatable {
    public struct TypeCount: Codable, Sendable, Hashable, Identifiable {
        public let type: FilesDocType
        public let count: Int
        public var id: String { type.rawValue }
    }
    /// on for this person
    public let on: Bool
    /// the server's models answer: meaning, OCR, similar files
    public let ml: Bool
    /// a GPU with the local language model: ask and summaries
    public let gpu: Bool
    public let total: Int
    public let indexed: Int
    public let running: Bool
    public let types: [TypeCount]
    /// files the guard flagged
    public let sensitive: Int

    enum CodingKeys: String, CodingKey { case on, ml, gpu, total, indexed, running, types, sensitive }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        on = try c.decodeIfPresent(Bool.self, forKey: .on) ?? true
        ml = try c.decodeIfPresent(Bool.self, forKey: .ml) ?? false
        gpu = try c.decodeIfPresent(Bool.self, forKey: .gpu) ?? false
        total = try c.decodeIfPresent(Int.self, forKey: .total) ?? 0
        indexed = try c.decodeIfPresent(Int.self, forKey: .indexed) ?? 0
        running = try c.decodeIfPresent(Bool.self, forKey: .running) ?? false
        types = (try? c.decodeIfPresent([TypeCount].self, forKey: .types)) ?? []
        sensitive = try c.decodeIfPresent(Int.self, forKey: .sensitive) ?? 0
    }

    /// How far indexing got, 0…1 (1 when there's nothing to read).
    public var progress: Double { total == 0 ? 1 : min(1, Double(indexed) / Double(total)) }
    public var done: Bool { indexed >= total }
}

/// `GET /api/nodes/{id}/ai` (`ai-node.json`).
public struct FilesNodeAI: Codable, Sendable, Equatable {
    public let indexed: Bool
    public let sensitive: [String]
    /// its words came from OCR (a picture or a scan)
    public let ocr: Bool
    public let doctype: FilesDocType?
    /// made for this content, when one was
    public let summary: String?

    enum CodingKeys: String, CodingKey { case indexed, sensitive, ocr, doctype, summary }
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        indexed = try c.decodeIfPresent(Bool.self, forKey: .indexed) ?? false
        sensitive = (try? c.decodeIfPresent([String].self, forKey: .sensitive)) ?? []
        ocr = try c.decodeIfPresent(Bool.self, forKey: .ocr) ?? false
        doctype = try? c.decodeIfPresent(FilesDocType.self, forKey: .doctype)
        summary = try c.decodeIfPresent(String.self, forKey: .summary)
    }
}

/// `GET /api/ai/duplicates` (`duplicates.json`): exact copies and near duplicates, biggest waste first.
public struct FilesDuplicates: Codable, Sendable {
    public struct Group: Codable, Sendable, Identifiable {
        /// `copies` (the same content) or `similar`
        public let kind: String
        public let wasted: Int64
        public let items: [FilesNode]
        public var id: String { "\(kind)-\(items.map(\.id).map(String.init).joined(separator: ","))" }
        public var copies: Bool { kind == "copies" }
    }
    public let groups: [Group]
    /// bytes the exact copies take beyond one of each
    public let wasted: Int64
}

/// `GET /api/ai/tips` (`tips.json`): where space goes.
public struct FilesTips: Codable, Sendable {
    public struct Bunch: Codable, Sendable {
        public let items: [FilesNode]
        public let bytes: Int64
    }
    public struct Dups: Codable, Sendable {
        public let groups: Int
        public let wasted: Int64
    }
    public struct Trash: Codable, Sendable {
        public let items: Int
        public let bytes: Int64
    }
    public let largest: [FilesNode]
    public let duplicates: Dups
    public let oldDownloads: Bunch
    public let installers: Bunch
    public let trash: Trash
}

/// An organise suggestion (`suggestions.json` items): a file left at the top of My Drive or in
/// Downloads, and the folder it seems to belong in.
public struct FilesSuggestion: Codable, Sendable, Identifiable {
    public struct Folder: Codable, Sendable, Hashable {
        /// none: a new folder by `name`, made at the top when accepted
        public let id: Int?
        public let name: String
        public let path: String
        public let new: Bool
    }
    public let item: FilesNode
    public let folder: Folder
    /// `meaning` (near the files in that folder) or `type` (the folder named for its type)
    public let why: String
    public var id: Int { item.id }

    /// "Next to similar files" or "Invoices go here", for the row.
    public var reason: String {
        why == "meaning"
            ? t("ios.files.tidy.why_meaning", "Next to files like it")
            : t("ios.files.tidy.why_type", "{type} go here", ["type": FilesDocType(code: item.doctype).label])
    }
}

/// A source of an answer (`ask.json` sources).
public struct FilesAskSource: Codable, Sendable, Identifiable, Hashable {
    /// its number in the answer: `[n]`
    public let n: Int
    public let id: Int
    public let name: String
    public let kind: FilesKind
    public let folderName: String?
    public let passage: String?
}

/// `POST /api/ai/ask`: the answer and the files it came from, or the server has no GPU.
public enum FilesAskAnswer: Sendable {
    case answer(text: String, sources: [FilesAskSource])
    case needsGPU(message: String)
}

/// `POST /api/nodes/{id}/summary`.
public enum FilesSummaryAnswer: Sendable, Equatable {
    case summary(String, cached: Bool)
    case needsGPU(message: String)
}

public enum FilesAIRules {
    /// The answer's `[n]` marks, in order, once each (to list the sources it cites first).
    public static func cited(_ answer: String) -> [Int] {
        var out: [Int] = []
        var i = answer.startIndex
        while let open = answer[i...].firstIndex(of: "[") {
            guard let close = answer[open...].firstIndex(of: "]") else { break }
            if let n = Int(answer[answer.index(after: open)..<close]), !out.contains(n) { out.append(n) }
            i = answer.index(after: close)
        }
        return out
    }

    /// A 409 `{needs: "gpu"}` body, or nil.
    static func needsGPU(_ data: Data) -> String? {
        guard let o = try? JSONSerialization.jsonObject(with: data) as? [String: Any], o["needs"] as? String == "gpu" else { return nil }
        return o["error"] as? String ?? ""
    }
}

public extension FilesAPI {
    /// Search with P4's filters: `meaning` false is the words search alone; a document type; only
    /// files the guard flagged.
    func search(_ q: String, kind: FilesKind? = nil, after: Date? = nil, starred: Bool = false, within: Int? = nil, tag: String? = nil, doctype: FilesDocType?, sensitive: Bool = false, meaning: Bool = true) async throws -> [FilesNode] {
        var query = [URLQueryItem(name: "q", value: q)]
        if let tag, !tag.isEmpty { query.append(.init(name: "tag", value: tag)) }
        if let kind { query.append(.init(name: "type", value: kind.rawValue)) }
        if let after { query.append(.init(name: "after", value: String(Int64((after.timeIntervalSince1970 * 1000).rounded())))) }
        if starred { query.append(.init(name: "starred", value: "true")) }
        if let within { query.append(.init(name: "in", value: String(within))) }
        if let doctype, doctype != .other { query.append(.init(name: "doctype", value: doctype.rawValue)) }
        if sensitive { query.append(.init(name: "sensitive", value: "true")) }
        if !meaning { query.append(.init(name: "meaning", value: "false")) }
        return try await (client.get("/api/search", query: query) as FilesItems).items
    }

    func aiStatus() async throws -> FilesAIStatus { try await client.get("/api/ai") }

    /// Settings › Search & AI.
    func setAI(on: Bool) async throws -> FilesAIStatus {
        struct Body: Encodable { let on: Bool }
        return try await write("PUT", "/api/ai", Body(on: on))
    }

    /// Forgets every vector, type and flag; the server reads everything again.
    func rebuildAI() async throws -> FilesAIStatus {
        let (data, _) = try await client.raw("POST", "/api/ai/rebuild", body: Data("{}".utf8), headers: Self.guardHeader)
        return try client.decode(FilesAIStatus.self, from: data)
    }

    func nodeAI(_ id: Int) async throws -> FilesNodeAI { try await client.get("/api/nodes/\(id)/ai") }
    func similar(_ id: Int) async throws -> [FilesNode] { try await (client.get("/api/nodes/\(id)/similar") as FilesItems).items }
    func duplicates() async throws -> FilesDuplicates { try await client.get("/api/ai/duplicates") }
    func tips() async throws -> FilesTips { try await client.get("/api/ai/tips") }

    func suggestions() async throws -> [FilesSuggestion] {
        struct Answer: Decodable { let items: [FilesSuggestion] }
        return try await (client.get("/api/ai/suggestions") as Answer).items
    }

    /// Moves the file where it was suggested (a new folder by that name at the top when `folder.id` is nil).
    @discardableResult
    func accept(_ s: FilesSuggestion) async throws -> FilesNode? {
        struct Body: Encodable { let folder: Int?; let name: String? }
        struct Answer: Decodable { let node: FilesNode? }
        let a: Answer = try await write("POST", "/api/ai/suggestions/\(s.item.id)/accept", Body(folder: s.folder.id, name: s.folder.id == nil ? s.folder.name : nil))
        return a.node
    }

    func dismiss(_ s: FilesSuggestion) async throws {
        _ = try await client.raw("POST", "/api/ai/suggestions/\(s.item.id)/dismiss", body: Data("{}".utf8), headers: Self.guardHeader)
    }

    /// A question about the person's own files (the server's local model; 409 without a GPU).
    func ask(_ question: String) async throws -> FilesAskAnswer {
        struct Body: Encodable { let question: String }
        struct Answer: Decodable { let answer: String; let sources: [FilesAskSource] }
        let (data, http) = try await client.raw("POST", "/api/ai/ask", body: try JSONEncoder().encode(Body(question: question)), headers: Self.guardHeader, answerErrors: true)
        if http.statusCode == 409, let m = FilesAIRules.needsGPU(data) { return .needsGPU(message: m) }
        if !(200..<300).contains(http.statusCode) {
            throw APIError.server(status: http.statusCode, message: APIClient.message(in: data) ?? HTTPURLResponse.localizedString(forStatusCode: http.statusCode))
        }
        let a = try client.decode(Answer.self, from: data)
        return .answer(text: a.answer, sources: a.sources)
    }

    /// A file's summary, kept by the server for this content (409 without a GPU).
    func summary(_ id: Int) async throws -> FilesSummaryAnswer {
        struct Answer: Decodable { let summary: String; let cached: Bool? }
        let (data, http) = try await client.raw("POST", "/api/nodes/\(id)/summary", body: Data("{}".utf8), headers: Self.guardHeader, answerErrors: true)
        if http.statusCode == 409, let m = FilesAIRules.needsGPU(data) { return .needsGPU(message: m) }
        if !(200..<300).contains(http.statusCode) {
            throw APIError.server(status: http.statusCode, message: APIClient.message(in: data) ?? HTTPURLResponse.localizedString(forStatusCode: http.statusCode))
        }
        let a = try client.decode(Answer.self, from: data)
        return .summary(a.summary, cached: a.cached ?? false)
    }
}
