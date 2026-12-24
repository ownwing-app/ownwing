import Foundation
import SwiftUI
import OwnWingCore
import OwnWingUI
import UICore

/// An extension's answers recorded once on its demo data (the web preview's `--record`, run by
/// tools/scripts/app-listing/) and replayed with no server, so the listing's iPhone pictures show
/// exactly what the web's and Android's show. GETs answer from the recording (the exact address, else the
/// one on the same path that shares the most of its query); writes answer `{}`; the event stream stays quiet.
/// Its pictures (`base64`) are put in the image cache before a screen opens (`AdaptiveModule.recorded`).
public struct UIRecordedServer: AdaptiveTransport {
    static let host = URL(string: "https://app.example.com")!
    let routes: [String: JSON]

    /// `routes`: the recording's `routes` object, address → `{type, body}` (a picture: `{type, base64}`).
    public init(routes: [String: JSON]) { self.routes = routes }

    public func origin() async -> URL? { Self.host }
    public func imageHeaders() async -> [String: String] { [:] }
    public func events(path: String) -> AsyncStream<String> { AsyncStream { _ in } }

    public func send(_ r: AdaptiveRequest) async -> AdaptiveResponse {
        if r.method != "GET" { return AdaptiveResponse(status: 200, data: JSON.map([:]).serializedData()) }
        let path = r.path.split(separator: "?", maxSplits: 1).first.map(String.init) ?? r.path
        let hit = routes[r.path] ?? routes.keys.sorted()
            .filter { ($0.split(separator: "?", maxSplits: 1).first.map(String.init) ?? $0) == path }
            .max { Self.shared($0, r.path) < Self.shared($1, r.path) }.flatMap { routes[$0] }
        guard let hit else {
            return AdaptiveResponse(status: 404, data: JSON.map(["error": .string("not in the recording: \(r.path)")]).serializedData(), headers: ["content-type": "application/json"])
        }
        return AdaptiveResponse(status: 200, data: hit["body"].serializedData(), headers: ["content-type": hit["type"].string ?? "application/json"])
    }
}

extension UIRecordedServer {
    /// How many of its query's pairs two addresses have in common.
    static func shared(_ a: String, _ b: String) -> Int {
        func pairs(_ s: String) -> Set<Substring> { Set(s.split(separator: "?", maxSplits: 1).dropFirst().first?.split(separator: "&") ?? []) }
        return pairs(a).intersection(pairs(b)).count
    }
}

extension AdaptiveModule {
    /// A recorded extension (`UIRecordedServer`) opened on `entry`, in its manifest's colour, with its accessory.
    public static func recorded(routes: [String: JSON], appID: String, name: String, color: UInt32?, entry: String, accessory: String?) -> AdaptiveModule {
        for (path, answer) in routes {
            if let data = answer["base64"].string.flatMap({ Data(base64Encoded: $0) }), let url = UIImageBlock.resolve(path, origin: UIRecordedServer.host) {
                ImageLoader.shared.keep(data, for: url, maxPixel: 1200)
            }
        }
        let client = APIClient(module: ModuleID(rawValue: appID), baseURL: URL(string: "http://127.0.0.1:9")!, store: MemoryCredentialStore([:]))
        let m = AdaptiveModule(appID: appID, name: name, color: color, entry: entry, accessory: accessory, client: client, person: "dev", cacheRoot: nil, transport: UIRecordedServer(routes: routes), stepUp: { _ in "dev" }) { false }
        m.context.dev = true
        return m
    }
}
