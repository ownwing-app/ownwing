// The browser's way back (RFC 8252 § 7.3): a listener on 127.0.0.1 at a port the system picks. It
// answers `/auth/callback` with a short page and hands the full address to the app; anything else
// is a 404. It stops after the first callback or ten minutes.
import Foundation
import Network
import OwnWingCore

final class BrowserReturn: @unchecked Sendable {
    private let listener: NWListener
    /// The OwnWing the person signs in to, for the page's footnote.
    private let host: String
    private let queue = DispatchQueue(label: "app.ownwing.drive.loopback")
    private var waiting: CheckedContinuation<URL?, Never>?
    private var done = false
    private var started = false

    /// Listens; `port` once ready.
    init(host: String) throws {
        self.host = host
        let p = NWParameters.tcp
        p.requiredLocalEndpoint = .hostPort(host: "127.0.0.1", port: .any)
        listener = try NWListener(using: p)
    }

    /// Starts and gives the redirect address, `http://127.0.0.1:<port>/auth/callback`.
    func start() async throws -> String {
        try await withCheckedThrowingContinuation { (c: CheckedContinuation<String, Error>) in
            // runs on `queue`, like everything that touches the state
            listener.stateUpdateHandler = { [self] state in
                guard !started else { return }
                switch state {
                case .ready:
                    started = true
                    c.resume(returning: "http://127.0.0.1:\(listener.port?.rawValue ?? 0)/auth/callback")
                case .failed(let e):
                    started = true
                    c.resume(throwing: e)
                default: break
                }
            }
            listener.newConnectionHandler = { [weak self] conn in self?.serve(conn) }
            listener.start(queue: queue)
        }
    }

    /// The callback address the browser came back to, or nil after ten minutes (or `stop()`).
    func callback() async -> URL? {
        await withCheckedContinuation { c in
            queue.async {
                if self.done { c.resume(returning: nil); return }
                self.waiting = c
                self.queue.asyncAfter(deadline: .now() + 600) { self.finish(nil) }
            }
        }
    }

    func stop() { queue.async { self.finish(nil) } }

    private func finish(_ url: URL?) {
        guard !done else { return }
        done = true
        listener.cancel()
        waiting?.resume(returning: url)
        waiting = nil
    }

    private func serve(_ conn: NWConnection) {
        conn.start(queue: queue)
        conn.receive(minimumIncompleteLength: 1, maximumLength: 16_384) { [weak self] data, _, _, _ in
            guard let self else { conn.cancel(); return }
            let line = data.flatMap { String(data: $0, encoding: .utf8) }?.split(separator: "\r\n").first.map(String.init) ?? ""
            let parts = line.split(separator: " ")
            let target = parts.count >= 2 && parts[0] == "GET" ? String(parts[1]) : ""
            let port = self.listener.port?.rawValue ?? 0
            if target.hasPrefix("/auth/callback"), let url = URL(string: "http://127.0.0.1:\(port)\(target)") {
                let ok = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems?.contains { $0.name == "code" } ?? false
                self.respond(conn, "200 OK", Self.page(ok: ok, host: self.host)) { self.finish(url) }
            } else {
                self.respond(conn, "404 Not Found", "") {}
            }
        }
    }

    private func respond(_ conn: NWConnection, _ status: String, _ body: String, then: @escaping @Sendable () -> Void) {
        let b = Data(body.utf8)
        let head = "HTTP/1.1 \(status)\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: \(b.count)\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
        conn.send(content: Data(head.utf8) + b, completion: .contentProcessed { _ in
            conn.cancel()
            then()
        })
    }

    /// "You're signed in" (or not) as OwnWing's brand moment: clients/drive/page.html with OwnWing's
    /// tile, in the person's language, light or dark.
    static func page(ok: Bool, host: String) -> String {
        let (title, text) = ok
            ? (t("drive.signin.done", "You're signed in"), t("drive.signin.close", "You can close this window. OwnWing Drive is connecting your files."))
            : (t("drive.signin.failed", "Sign-in didn't finish"), t("drive.signin.again", "Close this window and choose Sign in with OwnWing again."))
        func esc(_ s: String) -> String {
            s.replacingOccurrences(of: "&", with: "&amp;").replacingOccurrences(of: "<", with: "&lt;").replacingOccurrences(of: ">", with: "&gt;").replacingOccurrences(of: "\"", with: "&quot;")
        }
        func file(_ name: String, _ ext: String) -> String {
            Bundle.main.url(forResource: name, withExtension: ext).flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? ""
        }
        let lang = I18n.info(I18n.current.code)
        let fill: [(String, String)] = [
            ("{{lang}}", lang.bcp47), ("{{dir}}", lang.rightToLeft ? "rtl" : "ltr"),
            ("{{title}}", esc(title)), ("{{body}}", esc(text)), ("{{badge}}", ok ? "ok" : "failed"), ("{{content}}", ""),
            ("{{foot}}", esc(t("drive.page.foot", "OwnWing · {host} · private to your server", ["host": host]))),
            ("{{mark}}", file("ownwing-icon", "svg")),
        ]
        var page = file("page", "html")
        if page.isEmpty { return "<!doctype html><meta charset=utf-8><title>OwnWing Drive</title><h1>\(esc(title))</h1><p>\(esc(text))</p>" }
        for (k, v) in fill { page = page.replacingOccurrences(of: k, with: v) }
        return page
    }
}
