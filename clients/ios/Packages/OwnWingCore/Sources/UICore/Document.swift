import Foundation

/// A screen document (packages/contracts/ui/README.md § 2) decoded from JSON. Blocks and actions keep their
/// properties as raw `JSON`: every property may be an expression, resolved by the renderer when it
/// draws, and an unknown property, block type or action is carried along, never refused (§ 13).

/// The paths a document may name: on the extension's own address, never another host (§ 1).
public enum UIPath {
    /// nil when `path` is fine, else why not.
    public static func problem(_ path: String) -> String? {
        guard path.hasPrefix("/") else { return "a path starts with /" }
        if path.hasPrefix("//") || path.hasPrefix("/\\") { return "a path never names a host" }
        if path.unicodeScalars.contains(where: { $0.value < 0x20 || $0 == "\\" }) { return "a path has no control characters" }
        return nil
    }

    public static func isValid(_ path: String) -> Bool { problem(path) == nil }

    /// The path's query parameters, strings (§ 8.3 `params`).
    public static func params(_ path: String) -> JSONMap {
        var m = JSONMap()
        guard let q = path.firstIndex(of: "?") else { return m }
        var query = String(path[path.index(after: q)...])
        if let h = query.firstIndex(of: "#") { query = String(query[..<h]) }
        for pair in query.split(separator: "&", omittingEmptySubsequences: true) {
            let kv = pair.split(separator: "=", maxSplits: 1, omittingEmptySubsequences: false)
            let k = String(kv[0]).replacingOccurrences(of: "+", with: " ").removingPercentEncoding ?? String(kv[0])
            let v = kv.count > 1 ? (String(kv[1]).replacingOccurrences(of: "+", with: " ").removingPercentEncoding ?? String(kv[1])) : ""
            m[k] = .string(v)
        }
        return m
    }

    /// `<path>&<param>=<cursor>` (or `?`), the cursor percent-encoded (§ 6.2).
    public static func adding(_ path: String, param: String, value: String) -> String {
        let enc = value.addingPercentEncoding(withAllowedCharacters: .urlQueryValueAllowed) ?? value
        return path + (path.contains("?") ? "&" : "?") + param + "=" + enc
    }
}

public extension CharacterSet {
    /// What stays unescaped in one query value.
    static let urlQueryValueAllowed: CharacterSet = {
        var s = CharacterSet.alphanumerics
        s.insert(charactersIn: "-._~")
        return s
    }()
}

/// One block: `{"type": "<name>", …}` and everything else it carries.
public struct UIBlock: Equatable, Sendable {
    public let type: String
    public let props: JSONMap

    public init(type: String, props: JSONMap = JSONMap()) { self.type = type; self.props = props }

    public init?(_ json: JSON) {
        guard case .map(let m) = json, let t = m["type"]?.string else { return nil }
        type = t
        props = m
    }

    public subscript(key: String) -> JSON? { props[key] }
    public var id: String? { props["id"]?.string }

    /// The blocks in a list property (`children`); entries that aren't blocks are skipped.
    public func blocks(_ key: String) -> [UIBlock] {
        (props[key]?.list ?? []).compactMap(UIBlock.init)
    }
    public var children: [UIBlock] { blocks("children") }
    public func block(_ key: String) -> UIBlock? { props[key].flatMap(UIBlock.init) }
    public func actions(_ key: String) -> [UIScreenAction] { UIScreenAction.list(props[key]) }

    /// The block types this renderer draws; anything else is the block's `fallback` or the placeholder (§ 13).
    public static let known: Set<String> = [
        "vstack", "hstack", "zstack", "overlay", "absolute", "grid", "scroll", "spacer", "divider", "text", "image", "icon", "shape", "path",
        "repeat", "if", "switch", "list", "settings", "section", "row", "detail", "form", "field", "button", "menuButton", "tabs", "segmented",
        "chart", "map", "media", "empty", "sheet", "alert", "progress",
        // revision 2
        "timer", "document", "table", "richtext",
        // revision 5
        "scanner",
    ]
}

/// An action: `{"do": "<kind>", …}` (§ 4.5).
public struct UIScreenAction: Equatable, Sendable {
    public let kind: String
    public let props: JSONMap

    public init(kind: String, props: JSONMap = JSONMap()) { self.kind = kind; self.props = props }

    public init?(_ json: JSON) {
        guard case .map(let m) = json, let k = m["do"]?.string else { return nil }
        kind = k
        props = m
    }

    public subscript(key: String) -> JSON? { props[key] }
    public func actions(_ key: String) -> [UIScreenAction] { UIScreenAction.list(props[key]) }

    /// Where a property takes actions it takes one or a list.
    public static func list(_ json: JSON?) -> [UIScreenAction] {
        switch json {
        case .map?: return UIScreenAction(json!).map { [$0] } ?? []
        case .list(let l)?: return l.compactMap(UIScreenAction.init)
        default: return []
        }
    }
}

/// `{id, label, icon, placement, role, action | menu, if, disabled}` (§ 4.4); `label` and the rest stay
/// raw (expressions allowed).
public struct UIToolbarItem: Equatable, Sendable {
    public let raw: JSONMap
    public var id: String { raw["id"]?.string ?? raw["label"]?.string ?? "" }
    public var primary: Bool { (raw["placement"]?.string ?? "primary") == "primary" }
    public var action: [UIScreenAction] { UIScreenAction.list(raw["action"]) }
    public var menu: [JSON]? { raw["menu"]?.list }
}

/// A document-level keyboard shortcut with no control of its own (§ 4.4): `{keys, action, label, if}`.
public struct UIDocShortcut: Equatable, Sendable {
    public let shortcut: UIShortcut
    public let label: String
    public let action: [UIScreenAction]
    public let condition: JSON?
}

/// One entry of `data`: where a name's value comes from (§ 6.1).
public struct UISourceSpec: Equatable, Sendable {
    public let name: String
    public let url: JSON?
    public let value: JSON?
    public let select: String?
    public let pageItems: String?
    public let pageNext: String?
    public let pageParam: String?
    public let interval: Double?
    public let on: [String]
    public let cache: Bool

    init(name: String, _ json: JSON) {
        self.name = name
        url = json["url"].isNull && json.map?["url"] == nil ? nil : json["url"]
        value = json.map?["value"]
        select = json["select"].string
        let page = json["page"]
        pageItems = page["items"].string
        pageNext = page["next"].string
        pageParam = page["param"].string
        interval = json["interval"].number.map { max(15, $0) }
        on = (json["on"].list ?? []).compactMap(\.string)
        cache = json["cache"].bool ?? true
    }

    public var paged: Bool { pageItems != nil }
}

/// A screen document.
public struct UIScreenDocument: Equatable, Sendable {
    public static let version = 1

    public let version: Int
    public let title: JSON
    public let subtitle: JSON
    public let largeTitle: Bool
    public let toolbar: [UIToolbarItem]
    public let state: JSONMap
    public let sources: [UISourceSpec]
    public let eventsURL: String?
    public let searchBind: String?
    public let searchPlaceholder: JSON
    public let searchSubmit: [UIScreenAction]
    public let onAppear: [UIScreenAction]
    public let cache: Bool
    public let body: UIBlock
    /// revision 3: replaces the `accent` token on this screen (an expression or a colour); null: the extension's colour
    public let accent: JSON
    /// revision 3: state key → `screen` or `app`, kept on this device between visits (§ 7)
    public let persist: [String: String]
    /// revision 3: shortcuts with no button of their own, the valid ones (at most 50)
    public let shortcuts: [UIDocShortcut]
    /// revision 4: `{keepAwake, dim, shift}` (each may be an expression), present when the screen is ambient (§ 2.3)
    public let ambient: JSONMap?
    /// the document as it arrived (kept offline whole)
    public let raw: JSON

    /// A document with a greater `version` than this renderer knows is the placeholder alone (§ 13).
    public var isNewer: Bool { version > UIScreenDocument.version }

    public enum Failure: Error, Equatable, CustomStringConvertible {
        case notADocument, tooLarge
        public var description: String { self == .tooLarge ? "This screen is too large" : "Not a screen" }
    }

    public static let maxBytes = 512 * 1024
    public static let maxBlocks = 5000
    public static let maxNesting = 48

    public init(json: JSON, size: Int? = nil) throws {
        guard case .map(let m) = json else { throw Failure.notADocument }
        if (size ?? 0) > UIScreenDocument.maxBytes { throw Failure.tooLarge }
        raw = json
        version = m["version"]?.int ?? 1
        title = m["title"] ?? .null
        subtitle = m["subtitle"] ?? .null
        largeTitle = m["largeTitle"]?.bool ?? false
        toolbar = (m["toolbar"]?.list ?? []).compactMap { $0.map.map(UIToolbarItem.init) }
        state = m["state"]?.map ?? JSONMap()
        var specs: [UISourceSpec] = []
        for (k, v) in (m["data"]?.map ?? JSONMap()).entries.prefix(32) { specs.append(UISourceSpec(name: k, v)) }
        sources = specs
        eventsURL = m["events"]?["url"].string
        searchBind = m["search"]?["bind"].string
        searchPlaceholder = m["search"]?["placeholder"] ?? .null
        searchSubmit = UIScreenAction.list(m["search"]?["onSubmit"])
        onAppear = UIScreenAction.list(m["onAppear"])
        cache = m["cache"]?.bool ?? true
        accent = m["accent"] ?? .null
        var keep: [String: String] = [:]
        for (k, v) in (m["persist"]?.map ?? JSONMap()).entries { if let w = v.string, w == "screen" || w == "app" { keep[k] = w } }
        persist = keep
        var shortcuts: [UIDocShortcut] = []
        for j in (m["shortcuts"]?.list ?? []).prefix(UIShortcut.maxPerDocument) {
            guard case .success(let sc) = UIShortcut.parse(j["keys"].string ?? ""), let label = j["label"].string else { continue }
            shortcuts.append(UIDocShortcut(shortcut: sc, label: label, action: UIScreenAction.list(j["action"]), condition: j.map?["if"]))
        }
        self.shortcuts = shortcuts
        ambient = m["ambient"]?.map
        if version > UIScreenDocument.version {
            body = UIBlock(type: "newer")
        } else {
            body = m["body"].flatMap(UIBlock.init) ?? UIBlock(type: "vstack")
            var count = 0
            if !UIScreenDocument.within(.map(m["body"]?.map ?? JSONMap()), depth: 1, count: &count) { throw Failure.tooLarge }
        }
    }

    /// Whether a block tree stays within § 15's block count and nesting.
    static func within(_ j: JSON, depth: Int, count: inout Int) -> Bool {
        guard case .map(let m) = j else { return true }
        let isBlock = m["type"]?.string != nil
        var d = depth
        if isBlock {
            count += 1
            if count > maxBlocks || depth > maxNesting { return false }
            d += 1
        }
        for key in ["children", "tabs", "cases"] {
            switch m[key] {
            case .list(let l)?: for c in l where !within(c, depth: d, count: &count) { return false }
            case .map(let cm)?: for c in cm.values where !within(c, depth: d, count: &count) { return false }
            default: break
            }
        }
        for key in ["template", "then", "else", "default", "body", "content", "trailing", "fallback"] {
            if let c = m[key], !within(c, depth: d, count: &count) { return false }
        }
        return true
    }

    /// Decodes a document from the bytes the extension sent.
    public static func decode(_ data: Data) throws -> UIScreenDocument {
        guard let json = try? JSON.parse(data) else { throw Failure.notADocument }
        return try UIScreenDocument(json: json, size: data.count)
    }
}
