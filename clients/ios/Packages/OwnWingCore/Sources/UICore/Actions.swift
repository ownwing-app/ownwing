import Foundation

/// What an `http` action sends (§ 4.5).
public struct UIHTTPCall: Sendable {
    public var method: String
    public var path: String
    public var body: JSON?
    public var multipart: Bool
    public var stepUp: Bool
    public var reason: String?
    /// a step-up token a `confirm` already got, for the http actions in its `then`
    public var stepUpToken: String?
    /// revision 3: a state path set from 0 to 1 while the body is sent, then null
    public var progress: String?
}

/// What a `download` action asks for (§ 4.5, revision 3).
public struct UIDownloadCall: Sendable {
    public var method: String
    public var path: String
    public var body: JSON?
    public var stepUp: Bool
    public var reason: String?
    public var stepUpToken: String?
    /// the name when the answer has no `Content-Disposition`
    public var filename: String?
    /// a state path set from 0 to 1 while the file arrives, then null
    public var progress: String?
    public var mode: String
}

/// The file a `download` fetched, in a temporary file the host deletes when the screen goes, or why not (status as `http`'s).
public struct UIDownloadResult: Sendable {
    public var status: Int
    public var body: JSON
    public var message: String?
    public var file: URL?
    public var fileName: String
    public var contentType: String?
    public var tooLarge: Bool
    public init(status: Int, body: JSON = .null, message: String? = nil, file: URL? = nil, fileName: String = "", contentType: String? = nil, tooLarge: Bool = false) {
        self.status = status; self.body = body; self.message = message; self.file = file; self.fileName = fileName; self.contentType = contentType; self.tooLarge = tooLarge
    }
    public var ok: Bool { (200..<300).contains(status) && file != nil && !tooLarge }
    public var json: JSON { .map(["status": .number(Double(status)), "body": body]) }
    public var errorMessage: String? { body["error"].string ?? message }

    /// the most a download may be: 200 MiB
    public static let limit = 200 * 1024 * 1024

    /// The file name: the answer's `Content-Disposition` filename, else `filename`, else the path's last part (§ 4.5); never a path.
    public static func name(contentDisposition: String?, filename: String?, path: String) -> String {
        func clean(_ s: String) -> String? {
            let last = s.split(whereSeparator: { $0 == "/" || $0 == "\\" }).last.map(String.init) ?? ""
            let t = last.trimmingCharacters(in: .whitespacesAndNewlines)
            return t.isEmpty || t == "." || t == ".." ? nil : t
        }
        if let cd = contentDisposition {
            // filename*=UTF-8''%E2%82%AC.csv wins over filename="…"
            if let r = cd.range(of: "filename*=", options: .caseInsensitive) {
                var v = String(cd[r.upperBound...]).split(separator: ";").first.map(String.init) ?? ""
                v = v.trimmingCharacters(in: .whitespaces)
                if let q = v.range(of: "''") { v = String(v[q.upperBound...]) }
                if let d = v.removingPercentEncoding, let n = clean(d) { return n }
            }
            if let r = cd.range(of: "filename=", options: .caseInsensitive) {
                var v = String(cd[r.upperBound...]).split(separator: ";").first.map(String.init) ?? ""
                v = v.trimmingCharacters(in: .whitespaces)
                if v.hasPrefix("\""), v.hasSuffix("\""), v.count >= 2 { v = String(v.dropFirst().dropLast()) }
                if let n = clean(v) { return n }
            }
        }
        if let f = filename, let n = clean(f) { return n }
        let bare = path.firstIndex(of: "?").map { String(path[..<$0]) } ?? path
        return clean(bare.removingPercentEncoding ?? bare) ?? "download"
    }
}

/// A toast's one button ("Undo"): runs `actions` in the context of the screen that showed the toast (§ 4.5).
public struct UIToastAction {
    public var label: String
    public var actions: [UIScreenAction]
    public var scope: ExprScope
    public init(label: String, actions: [UIScreenAction], scope: ExprScope) { self.label = label; self.actions = actions; self.scope = scope }
}

/// What came back: the status and the parsed JSON answer (null when none). Status 0: no connection.
public struct UIHTTPResult: Sendable {
    public var status: Int
    public var body: JSON
    /// the renderer's own words when there was no answer ("Couldn't reach …", "You're offline")
    public var message: String?
    public init(status: Int, body: JSON = .null, message: String? = nil) { self.status = status; self.body = body; self.message = message }
    public var ok: Bool { (200..<300).contains(status) }
    public var json: JSON { .map(["status": .number(Double(status)), "body": body]) }
    /// the server's message when it sent one, else the renderer's
    public var errorMessage: String? { body["error"].string ?? message }
}

/// The person cancelled, or a step-up was refused: the list stops quietly.
public struct UIActionStop: Error {}

/// What the renderer provides for actions to run (the screen's state, its transport, the platform).
@MainActor public protocol UIActionHost: AnyObject {
    /// A value with the expressions inside it evaluated (a string starting with `=`, in lists and maps too).
    func eval(_ value: JSON, scope: ExprScope) -> JSON
    func setState(_ values: [(String, JSON)], animate: JSON?)
    func performHTTP(_ call: UIHTTPCall) async -> UIHTTPResult
    func refresh(_ sources: [String]?) async
    func more(_ source: String) async
    func navigate(to path: String, present: String) async
    func replaceScreen(with body: JSON)
    func back()
    func open(url: URL)
    func share(text: String?, url: String?, title: String?)
    func copy(_ text: String, toast: String?)
    func haptic(_ style: String)
    /// `action` and `duration` (ms, 2,000–10,000; nil: the default) are revision 3's.
    func toast(_ message: String, style: String, action: UIToastAction?, duration: Double?)
    /// Fetches a file into a temporary file (step-up as `http`'s, at most 200 MiB).
    func download(_ call: UIDownloadCall) async -> UIDownloadResult
    /// Hands the file to the person (`save`: Save to Files, `share`: the share sheet); false when they cancelled.
    func deliver(_ file: UIDownloadResult, mode: String) async -> Bool
    /// Opens a `photo` field's camera or scanner; false when there is no such field.
    func capture(field: String) async -> Bool
    func scroll(to id: String, anchor: String, animate: Bool)
    /// Asks; true when the person confirmed.
    func confirm(title: String, message: String?, confirm: String?, cancel: String?, role: String?) async -> Bool
    /// A fresh check of the person (Face ID): the token for `X-OwnWing-Step-Up`. Throws when cancelled.
    func stepUp(reason: String?) async throws -> String
    var isOffline: Bool { get }
    func log(_ message: String)
    /// revision 4: asks the platform's permission to show notifications (once; an answer already given comes back at
    /// once) and gives whether they are allowed (§ 4.5 `allowNotifications`).
    func allowNotifications() async -> Bool
}

extension UIActionHost {
    /// A host with no notifications (a test, a preview): never allowed.
    public func allowNotifications() async -> Bool { false }
}

/// Runs a list of actions in order, each waiting for the one before (§ 4.5): a failure stops the
/// list and goes to the nearest `catch`, else a toast.
@MainActor public struct UIActionRunner {
    public unowned let host: UIActionHost
    public init(host: UIActionHost) { self.host = host }

    struct Context {
        /// what expressions in these actions read: the block's own names (`item`, `form`, `box`, `event`) over the screen's
        var scope: ExprScope
        var stepUpToken: String?
        func with(_ names: [String: JSON]) -> Context { Context(scope: LayeredScope(names, over: scope), stepUpToken: stepUpToken) }
    }

    /// `scope`: the block's names and the screen's; `locals`: more (`event`, `result`).
    public func run(_ actions: [UIScreenAction], scope: ExprScope, locals: [String: JSON] = [:]) async {
        do { try await runList(actions, Context(scope: scope).with(locals)) } catch {}
    }

    func runList(_ actions: [UIScreenAction], _ ctx: Context) async throws {
        var ctx = ctx
        for a in actions {
            if let cond = a["if"], !host.eval(cond, scope: ctx.scope).truthy { continue }
            try await runOne(a, &ctx)
        }
    }

    private func text(_ j: JSON?, _ ctx: Context) -> String? {
        guard let j else { return nil }
        let v = host.eval(j, scope: ctx.scope)
        return v.isNull ? nil : Expr.str(v)
    }

    func runOne(_ a: UIScreenAction, _ ctx: inout Context) async throws {
        switch a.kind {
        case "set":
            var values: [(String, JSON)] = []
            if let path = a["state"]?.string { values.append((path, host.eval(a["value"] ?? .null, scope: ctx.scope))) }
            if let m = a["values"]?.map { for (k, v) in m.entries { values.append((k, host.eval(v, scope: ctx.scope))) } }
            host.setState(values, animate: a["animate"])
        case "http":
            try await http(a, ctx)
        case "navigate":
            guard let to = text(a["to"], ctx), UIPath.isValid(to) else { host.log("navigate: a path on the extension's own address is needed"); throw UIActionStop() }
            await host.navigate(to: to, present: a["present"]?.string ?? "push")
        case "back": host.back()
        case "refresh":
            let names = a["sources"]?.list?.compactMap(\.string)
            await host.refresh(names)
        case "more":
            if let s = a["source"]?.string { await host.more(s) }
        case "open":
            guard let s = text(a["url"], ctx), let u = URL(string: s), u.scheme == "https" else { host.log("open: https:// only"); throw UIActionStop() }
            host.open(url: u)
        case "share":
            host.share(text: text(a["text"], ctx), url: text(a["url"], ctx), title: text(a["title"], ctx))
        case "copy":
            host.copy(text(a["text"], ctx) ?? "", toast: text(a["toast"], ctx))
        case "haptic": host.haptic(a["style"]?.string ?? "selection")
        case "toast":
            var action: UIToastAction?
            if case .map(let am)? = a["action"], let label = text(am["label"], ctx), !label.isEmpty {
                action = UIToastAction(label: label, actions: UIScreenAction.list(am["action"]), scope: ctx.scope)
            }
            host.toast(text(a["message"], ctx) ?? "", style: a["style"]?.string ?? "info", action: action, duration: a["duration"].flatMap { host.eval($0, scope: ctx.scope).number })
        case "download": try await download(a, ctx)
        case "capture":
            guard let field = text(a["field"], ctx), await host.capture(field: field) else { host.log("capture: no photo field named that on this screen"); throw UIActionStop() }
        case "scroll":
            if let to = text(a["to"], ctx) { host.scroll(to: to, anchor: a["anchor"]?.string ?? "start", animate: a["animate"]?.bool ?? true) }
        case "confirm":
            let ok = await host.confirm(title: text(a["title"], ctx) ?? "", message: text(a["message"], ctx), confirm: text(a["confirm"], ctx), cancel: text(a["cancel"], ctx), role: a["role"]?.string)
            guard ok else { throw UIActionStop() }
            var inner = ctx
            if a["stepUp"]?.bool == true {
                do { inner.stepUpToken = try await host.stepUp(reason: text(a["reason"], ctx)) } catch { throw UIActionStop() }
            }
            try await runList(a.actions("then"), inner)
        case "allowNotifications":
            // revision 4: then `result: {status: 200, body: {granted}}`; refused is still an answer, not a failure
            let granted = await host.allowNotifications()
            try await runList(a.actions("then"), ctx.with(["result": .map(["status": .number(200), "body": .map(["granted": .bool(granted)])])]))
        default:
            host.log("an action this version doesn't know: \(a.kind)")
        }
    }

    private func download(_ a: UIScreenAction, _ ctx: Context) async throws {
        let method = (text(a["method"], ctx) ?? "GET").uppercased()
        guard let path = text(a["path"], ctx), UIPath.isValid(path) else { host.log("download: a path on the extension's own address is needed"); throw UIActionStop() }
        let mode = text(a["mode"], ctx) == "share" ? "share" : "save"
        let call = UIDownloadCall(method: method, path: path, body: method == "GET" ? nil : a["body"].map { host.eval($0, scope: ctx.scope) }, stepUp: a["stepUp"]?.bool == true,
                                  reason: text(a["reason"], ctx), stepUpToken: ctx.stepUpToken, filename: text(a["filename"], ctx), progress: a["progress"]?.string, mode: mode)
        let result = await host.download(call)
        let inner = ctx.with(["result": result.json])
        guard result.ok else {
            let catches = a.actions("catch")
            if catches.isEmpty {
                host.toast(result.errorMessage ?? "Something went wrong", style: "error", action: nil, duration: nil)
            } else {
                try? await runList(catches, inner)
            }
            throw UIActionStop()
        }
        guard await host.deliver(result, mode: mode) else { throw UIActionStop() }
        try await runList(a.actions("then"), inner)
    }

    private func http(_ a: UIScreenAction, _ ctx: Context) async throws {
        let method = (text(a["method"], ctx) ?? "POST").uppercased()
        guard let path = text(a["path"], ctx), UIPath.isValid(path) else { host.log("http: a path on the extension's own address is needed"); throw UIActionStop() }
        let busy = a["busy"]?.string
        if let busy { host.setState([(busy, .bool(true))], animate: nil) }
        defer { if let busy { host.setState([(busy, .bool(false))], animate: nil) } }
        var call = UIHTTPCall(method: method, path: path, body: a["body"].map { host.eval($0, scope: ctx.scope) }, multipart: a["encoding"]?.string == "multipart", stepUp: a["stepUp"]?.bool == true, reason: text(a["reason"], ctx), stepUpToken: ctx.stepUpToken, progress: a["progress"]?.string)
        if method == "GET" { call.body = nil }
        let result: UIHTTPResult
        if host.isOffline && method != "GET" {
            result = UIHTTPResult(status: 0, message: "You're offline")
        } else {
            result = await host.performHTTP(call)
        }
        let inner = ctx.with(["result": result.json])
        if result.ok {
            if a["replace"]?.bool == true { host.replaceScreen(with: result.body) }
            switch a["refresh"] {
            case .bool(true)?: await host.refresh(nil)
            case .list(let l)?: await host.refresh(l.compactMap(\.string))
            default: break
            }
            try await runList(a.actions("then"), inner)
        } else {
            let catches = a.actions("catch")
            if catches.isEmpty {
                host.toast(result.errorMessage ?? "Something went wrong", style: "error", action: nil, duration: nil)
            } else {
                try? await runList(catches, inner)
            }
            throw UIActionStop()
        }
    }
}
