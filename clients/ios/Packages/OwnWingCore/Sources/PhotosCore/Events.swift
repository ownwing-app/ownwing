import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import OwnWingCore

/// One Server-Sent Event.
public struct SSEEvent: Hashable, Sendable {
    /// "message" when the server named none
    public var event: String
    public var data: String
    public var id: String?
}

/// A streaming parser for `text/event-stream` (the WHATWG rules Photos' axum `Sse` follows): feed it
/// bytes as they arrive, in chunks of any size; it hands back each event once its blank line comes.
/// Comment lines (`:` keep-alives) and `retry:` are skipped.
public struct SSEParser: Sendable {
    private var buffer = Data()
    private var event = ""
    private var data: [String] = []
    private var id: String?
    private var sawCR = false

    public init() {}

    public mutating func feed(_ chunk: Data) -> [SSEEvent] {
        var out: [SSEEvent] = []
        for byte in chunk {
            // a line ends at LF, CR or CRLF
            if sawCR {
                sawCR = false
                if byte == 0x0A { continue }
            }
            if byte == 0x0A || byte == 0x0D {
                sawCR = byte == 0x0D
                if let e = line(String(decoding: buffer, as: UTF8.self)) { out.append(e) }
                buffer.removeAll(keepingCapacity: true)
            } else {
                buffer.append(byte)
            }
        }
        return out
    }

    public mutating func feed(_ text: String) -> [SSEEvent] { feed(Data(text.utf8)) }

    private mutating func line(_ l: String) -> SSEEvent? {
        if l.isEmpty {
            defer { event = ""; data = [] }
            guard !data.isEmpty else { return nil }
            return SSEEvent(event: event.isEmpty ? "message" : event, data: data.joined(separator: "\n"), id: id)
        }
        if l.hasPrefix(":") { return nil }
        let field: Substring, value: Substring
        if let colon = l.firstIndex(of: ":") {
            field = l[..<colon]
            var v = l[l.index(after: colon)...]
            if v.hasPrefix(" ") { v = v.dropFirst() }
            value = v
        } else {
            field = Substring(l); value = ""
        }
        switch field {
        case "event": event = String(value)
        case "data": data.append(String(value))
        case "id": id = String(value)
        default: break
        }
        return nil
    }

    /// Photos' `/api/events`: `event: change` with the new generation as data.
    public static func generation(of e: SSEEvent) -> Int? {
        guard e.event == "change" || e.event == "message" else { return nil }
        return Int(e.data.trimmingCharacters(in: .whitespaces))
    }
}

/// Streams `/api/events` with a data delegate (works on Apple platforms and on Linux alike).
final class EventStreamTask: NSObject, URLSessionDataDelegate, @unchecked Sendable {
    private let lock = NSLock()
    private var parser = SSEParser()
    private let continuation: AsyncThrowingStream<Int, Error>.Continuation
    private var session: URLSession?
    private var last: Int?

    init(continuation: AsyncThrowingStream<Int, Error>.Continuation) {
        self.continuation = continuation
    }

    func start(_ request: URLRequest) {
        let config = URLSessionConfiguration.default
        config.httpShouldSetCookies = false
        config.httpCookieAcceptPolicy = .never
        config.httpCookieStorage = nil
        config.timeoutIntervalForRequest = 60 // keep-alives arrive every 20 s
        config.timeoutIntervalForResource = 7 * 24 * 3600
        let s = URLSession(configuration: config, delegate: self, delegateQueue: nil)
        lock.withLock { session = s }
        s.dataTask(with: request).resume()
    }

    func cancel() {
        lock.withLock { session }?.invalidateAndCancel()
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse, completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        if status == 401 {
            continuation.finish(throwing: APIError.unauthorized(""))
            completionHandler(.cancel)
        } else if !(200..<300).contains(status) {
            continuation.finish(throwing: APIError.server(status: status, message: HTTPURLResponse.localizedString(forStatusCode: status)))
            completionHandler(.cancel)
        } else {
            completionHandler(.allow)
        }
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        let generations: [Int] = lock.withLock {
            parser.feed(data).compactMap(SSEParser.generation).filter { g in
                defer { last = g }
                return g != last
            }
        }
        for g in generations { continuation.yield(g) }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        if let error, (error as NSError).code != NSURLErrorCancelled {
            continuation.finish(throwing: APIError.transport(error.localizedDescription))
        } else {
            continuation.finish()
        }
        session.finishTasksAndInvalidate()
    }
}
