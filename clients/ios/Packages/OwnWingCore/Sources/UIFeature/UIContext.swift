import SwiftUI
import Observation
import OwnWingCore
import OwnWingUI
import UICore
import os

let uiLog = Logger(subsystem: "app.ownwing", category: "adaptive-ui")

/// One request to the extension (packages/contracts/ui/README.md § 1).
public struct AdaptiveRequest: Sendable {
    public var method: String
    public var path: String
    public var body: Data?
    public var contentType: String?
    public var headers: [String: String] = [:]
    public init(method: String, path: String, body: Data? = nil, contentType: String? = nil, headers: [String: String] = [:]) {
        self.method = method; self.path = path; self.body = body; self.contentType = contentType; self.headers = headers
    }
}

/// Status 0: no connection (`message` says why).
public struct AdaptiveResponse: Sendable {
    public var status: Int
    public var data: Data
    public var headers: [String: String]
    public var message: String?
    public init(status: Int, data: Data = Data(), headers: [String: String] = [:], message: String? = nil) {
        self.status = status; self.data = data; self.headers = headers; self.message = message
    }
}

/// A file fetched into a temporary file (the `download` action, § 4.5).
public struct AdaptiveDownload: Sendable {
    public var status: Int
    public var file: URL?
    public var headers: [String: String]
    public var message: String?
    /// the answer passed the limit and was dropped
    public var tooLarge: Bool
    public init(status: Int, file: URL? = nil, headers: [String: String] = [:], message: String? = nil, tooLarge: Bool = false) {
        self.status = status; self.file = file; self.headers = headers; self.message = message; self.tooLarge = tooLarge
    }
}

/// How a screen reaches its extension: the real one signs requests with the module's session; a
/// fake serves the bundled examples for the simulator's dev routes.
public protocol AdaptiveTransport: Sendable {
    func send(_ request: AdaptiveRequest) async -> AdaptiveResponse
    /// `send`, reporting 0–1 as the body goes out (revision 3: `http.progress`).
    func send(_ request: AdaptiveRequest, progress: (@Sendable (Double) -> Void)?) async -> AdaptiveResponse
    /// Fetches the answer into a temporary file, at most `limit` bytes, reporting 0–1 (revision 3: `download`).
    func download(_ request: AdaptiveRequest, limit: Int, progress: @escaping @Sendable (Double) -> Void) async -> AdaptiveDownload
    /// The extension's Server-Sent Events stream: each event's name.
    func events(path: String) -> AsyncStream<String>
    /// Where the extension lives, and the headers images from it need.
    func origin() async -> URL?
    func imageHeaders() async -> [String: String]
}

extension AdaptiveTransport {
    public func send(_ request: AdaptiveRequest, progress: (@Sendable (Double) -> Void)?) async -> AdaptiveResponse {
        let r = await send(request)
        progress?(1)
        return r
    }

    /// For a fake: the answer's bytes into a temporary file.
    public func download(_ request: AdaptiveRequest, limit: Int, progress: @escaping @Sendable (Double) -> Void) async -> AdaptiveDownload {
        let r = await send(request)
        guard (200..<300).contains(r.status) else { return AdaptiveDownload(status: r.status, headers: r.headers, message: r.message) }
        guard r.data.count <= limit else { return AdaptiveDownload(status: r.status, headers: r.headers, tooLarge: true) }
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("ownwing-download-" + UUID().uuidString)
        do { try r.data.write(to: url) } catch { return AdaptiveDownload(status: 0, message: error.localizedDescription) }
        progress(1)
        return AdaptiveDownload(status: r.status, file: url, headers: r.headers)
    }
}

/// Reports an upload's progress; redirects as everywhere (never to another host).
final class UploadProgress: SameHostRedirects, @unchecked Sendable {
    let report: @Sendable (Double) -> Void
    init(_ report: @escaping @Sendable (Double) -> Void) { self.report = report; super.init() }
    func urlSession(_ session: URLSession, task: URLSessionTask, didSendBodyData bytesSent: Int64, totalBytesSent: Int64, totalBytesExpectedToSend: Int64) {
        if totalBytesExpectedToSend > 0 { report(min(1, Double(totalBytesSent) / Double(totalBytesExpectedToSend))) }
    }
}

/// Reports a download's progress and stops it past `limit` bytes.
final class DownloadProgress: SameHostRedirects, URLSessionDownloadDelegate, @unchecked Sendable {
    let report: @Sendable (Double) -> Void
    let limit: Int64
    private let lock = NSLock()
    private var over = false
    var exceeded: Bool { lock.lock(); defer { lock.unlock() }; return over }
    init(limit: Int, _ report: @escaping @Sendable (Double) -> Void) { self.limit = Int64(limit); self.report = report; super.init() }
    func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didWriteData bytesWritten: Int64, totalBytesWritten: Int64, totalBytesExpectedToWrite: Int64) {
        if totalBytesWritten > limit || totalBytesExpectedToWrite > limit {
            lock.lock(); over = true; lock.unlock()
            downloadTask.cancel()
            return
        }
        if totalBytesExpectedToWrite > 0 { report(min(1, Double(totalBytesWritten) / Double(totalBytesExpectedToWrite))) }
    }
    func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didFinishDownloadingTo location: URL) {}
}

/// A redirect to another host is never followed (the token never leaves the extension): the 3xx is the answer.
class SameHostRedirects: NSObject, URLSessionTaskDelegate, @unchecked Sendable {
    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
        if let from = task.originalRequest?.url, let to = request.url, UIDocLimits.followsRedirect(from: from, to: to) { completionHandler(request) } else { completionHandler(nil) }
    }
}

/// The module's session over HTTP: the headers of § 1, one renewal on a 401.
public final class ClientTransport: AdaptiveTransport, @unchecked Sendable {
    let client: APIClient
    let session: URLSession
    /// Trades OwnWing's token for a new session of the extension; true when it worked.
    let renew: @Sendable () async -> Bool

    /// what the extension speaks besides English
    let languages: [String]

    public init(client: APIClient, languages: [String] = [], renew: @escaping @Sendable () async -> Bool) {
        self.client = client
        self.languages = languages
        self.renew = renew
        session = URLSession(configuration: APIClient.configuration(), delegate: SameHostRedirects(), delegateQueue: nil)
    }

    func make(_ r: AdaptiveRequest) async -> URLRequest {
        var req = URLRequest(url: await client.url(r.path))
        req.httpMethod = r.method
        req.setValue("application/vnd.ownwing.ui+json, application/json", forHTTPHeaderField: "Accept")
        req.setValue(I18n.language(among: languages).bcp47, forHTTPHeaderField: "Accept-Language")
        req.setValue(TimeZone.current.identifier, forHTTPHeaderField: "X-OwnWing-Time-Zone")
        req.setValue("1", forHTTPHeaderField: "X-OwnWing-UI")
        req.setValue("ios", forHTTPHeaderField: "X-OwnWing-Platform")
        for (k, v) in await client.authHeaders() { req.setValue(v, forHTTPHeaderField: k) }
        if let b = r.body {
            req.httpBody = b
            req.setValue(r.contentType ?? "application/json", forHTTPHeaderField: "Content-Type")
        }
        for (k, v) in r.headers { req.setValue(v, forHTTPHeaderField: k) }
        return req
    }

    public func send(_ r: AdaptiveRequest) async -> AdaptiveResponse { await send(r, progress: nil) }

    public func send(_ r: AdaptiveRequest, progress: (@Sendable (Double) -> Void)?) async -> AdaptiveResponse {
        var renewed = false
        while true {
            do {
                var request = await make(r)
                let data: Data, resp: URLResponse
                if let progress, let body = r.body {
                    request.httpBody = nil
                    (data, resp) = try await session.upload(for: request, from: body, delegate: UploadProgress(progress))
                } else {
                    (data, resp) = try await session.data(for: request)
                }
                guard let http = resp as? HTTPURLResponse else { return AdaptiveResponse(status: 0, message: t("ios.ui.no_answer", "No answer")) }
                if http.statusCode == 401, !renewed {
                    renewed = true
                    if await renew() { continue }
                }
                var h: [String: String] = [:]
                for (k, v) in http.allHeaderFields { if let k = k as? String, let v = v as? String { h[k.lowercased()] = v } }
                return AdaptiveResponse(status: http.statusCode, data: data, headers: h)
            } catch {
                let host = await client.baseURL.host ?? ""
                return AdaptiveResponse(status: 0, message: APIClient.describe(error, host: host))
            }
        }
    }

    /// Streamed to a temporary file (never held in memory), at most `limit` bytes; the token goes in the headers only.
    public func download(_ r: AdaptiveRequest, limit: Int, progress: @escaping @Sendable (Double) -> Void) async -> AdaptiveDownload {
        var renewed = false
        while true {
            let delegate = DownloadProgress(limit: limit, progress)
            do {
                var request = await make(r)
                request.setValue("*/*", forHTTPHeaderField: "Accept")
                let (location, resp) = try await session.download(for: request, delegate: delegate)
                guard let http = resp as? HTTPURLResponse else { return AdaptiveDownload(status: 0, message: t("ios.ui.no_answer", "No answer")) }
                if http.statusCode == 401, !renewed {
                    renewed = true
                    try? FileManager.default.removeItem(at: location)
                    if await renew() { continue }
                }
                var h: [String: String] = [:]
                for (k, v) in http.allHeaderFields { if let k = k as? String, let v = v as? String { h[k.lowercased()] = v } }
                guard (200..<300).contains(http.statusCode) else {
                    // the answer is the error body: small, kept as the file's bytes for the message
                    let body = (try? Data(contentsOf: location)) ?? Data()
                    try? FileManager.default.removeItem(at: location)
                    return AdaptiveDownload(status: http.statusCode, headers: h, message: String(data: body.prefix(4096), encoding: .utf8))
                }
                let kept = FileManager.default.temporaryDirectory.appendingPathComponent("ownwing-download-" + UUID().uuidString)
                try FileManager.default.moveItem(at: location, to: kept)
                progress(1)
                return AdaptiveDownload(status: http.statusCode, file: kept, headers: h)
            } catch {
                if delegate.exceeded { return AdaptiveDownload(status: 200, tooLarge: true) }
                let host = await client.baseURL.host ?? ""
                return AdaptiveDownload(status: 0, message: APIClient.describe(error, host: host))
            }
        }
    }

    public func events(path: String) -> AsyncStream<String> {
        AsyncStream { continuation in
            let task = Task {
                var delay = 2.0
                while !Task.isCancelled {
                    do {
                        var req = await make(AdaptiveRequest(method: "GET", path: path))
                        req.setValue("text/event-stream", forHTTPHeaderField: "Accept")
                        req.timeoutInterval = 3600
                        let (bytes, resp) = try await session.bytes(for: req)
                        if (resp as? HTTPURLResponse)?.statusCode == 200 {
                            delay = 2
                            var name = ""
                            for try await line in bytes.lines {
                                if line.hasPrefix("event:") { name = line.dropFirst(6).trimmingCharacters(in: .whitespaces) }
                                else if line.isEmpty { if !name.isEmpty { continuation.yield(name) }; name = "" }
                            }
                        }
                    } catch {}
                    try? await Task.sleep(for: .seconds(delay))
                    delay = min(60, delay * 2)
                }
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }

    public func origin() async -> URL? { await client.baseURL }
    public func imageHeaders() async -> [String: String] { await client.authHeaders() }
}

/// What a whole adaptive module shares: who it is, how it reaches its server, where it keeps screens
/// offline, how it asks for Face ID.
@MainActor
public final class AdaptiveContext {
    public let appID: String
    public let appName: String
    public let accent: Color
    /// what the extension speaks besides English, as BCP 47 tags
    public let languages: [String]
    public let transport: AdaptiveTransport
    public let cache: UIScreenCache?
    /// revision 3: the state a document's `persist` keeps on this device (nil in the simulator's fake)
    public let persist: UIPersistStore?
    /// A fresh Face ID check for this extension (`OwnWingStepUp.token(for:reason:)`).
    public let stepUp: @Sendable (_ reason: String) async throws -> String
    /// An app of OwnWing a link may open instead of Safari (an address in `/api/apps` with a module): true when it did.
    public var openApp: @MainActor (URL) -> Bool = { _ in false }
    /// The extension's session ended and renewing failed.
    public var unauthorized: @MainActor () -> Void = {}
    /// Debug: drawing a bundled fake, so screens show their warnings.
    public var dev = false
    /// Runs after every successful `http` other than GET on any screen of the extension: the accessory refreshes (§ 2.1).
    public var mutationHandler: (@MainActor () -> Void)?
    /// Revision 4: the moments the extension's live document is fetched again (§ 2.2): one of its screens appears, a
    /// successful `http` other than GET on a screen or the accessory, an event on a screen's stream. Set by whoever
    /// shows the live activity (the app's `LiveCenter`); nil when the extension has no `ui.live`.
    public var liveHandler: (@MainActor () -> Void)?
    /// Set when a request came back 401 twice.
    public private(set) var signedOut = false

    public init(appID: String, appName: String, accent: Color, languages: [String] = [], transport: AdaptiveTransport, cache: UIScreenCache?, persist: UIPersistStore? = nil, stepUp: @escaping @Sendable (String) async throws -> String) {
        self.appID = appID; self.appName = appName; self.accent = accent; self.languages = languages; self.transport = transport; self.cache = cache; self.persist = persist; self.stepUp = stepUp
    }

    /// The language of its screens: the person's when it speaks it, else English, so a page is never half and half.
    public var language: I18nLocale { I18n.language(among: languages) }
    public var locale: Locale { Locale(identifier: language.bcp47) }

    func sessionEnded() {
        guard !signedOut else { return }
        signedOut = true
        UITableWidths.clear(extensionID: appID)
        unauthorized()
    }

    func clearSignedOut() { signedOut = false }
}

/// One entry of a navigation stack: a screen path, and the state of the screen it shows.
struct UIScreenRef: Identifiable, Hashable {
    let id = UUID()
    let path: String
}

/// A stack of screens (the module's, or one sheet's own).
@MainActor @Observable
final class UINavigator {
    var stack: [UIScreenRef] = []
    var sheet: UIScreenRef?
    var cover: UIScreenRef?
    @ObservationIgnored var screens: [UUID: UIScreenModel] = [:]
    @ObservationIgnored weak var parent: UINavigator?
    /// `sheet` and `cover` open their own stack with their own navigator
    @ObservationIgnored var children: [UUID: UINavigator] = [:]
    let isModal: Bool
    /// `replace` on the first screen, which isn't on the stack: another first screen
    @ObservationIgnored var replaceFirst: ((UIScreenRef) -> Void)?

    init(isModal: Bool = false, parent: UINavigator? = nil) { self.isModal = isModal; self.parent = parent }

    /// The model of a screen on this stack (made when it first appears).
    func model(for ref: UIScreenRef, context: AdaptiveContext) -> UIScreenModel {
        if let m = screens[ref.id] { return m }
        let m = UIScreenModel(path: ref.path, context: context, navigator: self)
        screens[ref.id] = m
        return m
    }

    /// Screens that left the stack stop their work (their sources, events and clock).
    func prune(keeping live: Set<UUID>) {
        for (id, m) in screens where !live.contains(id) {
            m.stop()
            screens[id] = nil
        }
    }
}

/// A short message over the screen (the `toast` action).
struct UIToast: Identifiable {
    let id = UUID()
    let message: String
    let style: String
    /// revision 3: one button ("Undo"), and how long the toast stays (ms)
    var action: UIToastAction?
    var duration: Double = 4000
}

extension UIToast: Equatable {
    static func == (a: UIToast, b: UIToast) -> Bool { a.id == b.id }
}
