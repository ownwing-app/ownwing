import Foundation
import SwiftUI
import OwnWingCore
import UICore

/// An extension's answers recorded once on its demo data (the web preview's `--record`, run by
/// tools/scripts/store-listing/) and replayed with no server, so the Store listing's iPhone pictures show
/// exactly what the web's and Android's show. GETs answer from the recording (the exact address, else the
/// first one on the same path); writes answer `{}`; the event stream stays quiet.
public struct UIRecordedServer: AdaptiveTransport {
    let routes: [String: JSON]

    /// `routes`: the recording's `routes` object, address → `{type, body}`.
    public init(routes: [String: JSON]) { self.routes = routes }

    public func origin() async -> URL? { URL(string: "https://app.example.com") }
    public func imageHeaders() async -> [String: String] { [:] }
    public func events(path: String) -> AsyncStream<String> { AsyncStream { _ in } }

    public func send(_ r: AdaptiveRequest) async -> AdaptiveResponse {
        if r.method != "GET" { return AdaptiveResponse(status: 200, data: JSON.map([:]).serializedData()) }
        let path = r.path.split(separator: "?", maxSplits: 1).first.map(String.init) ?? r.path
        let hit = routes[r.path] ?? routes.keys.sorted().first { ($0.split(separator: "?", maxSplits: 1).first.map(String.init) ?? $0) == path }.flatMap { routes[$0] }
        guard let hit else {
            return AdaptiveResponse(status: 404, data: JSON.map(["error": .string("not in the recording: \(r.path)")]).serializedData(), headers: ["content-type": "application/json"])
        }
        return AdaptiveResponse(status: 200, data: hit["body"].serializedData(), headers: ["content-type": hit["type"].string ?? "application/json"])
    }
}

extension AdaptiveModule {
    /// A recorded extension (`UIRecordedServer`) opened on `entry`, in its manifest's colour, with its accessory.
    public static func recorded(routes: [String: JSON], appID: String, name: String, color: Color?, entry: String, accessory: String?) -> AdaptiveModule {
        let client = APIClient(module: ModuleID(rawValue: appID), baseURL: URL(string: "http://127.0.0.1:9")!, store: MemoryCredentialStore([:]))
        let m = AdaptiveModule(appID: appID, name: name, color: color, entry: entry, accessory: accessory, client: client, person: "dev", cacheRoot: nil, transport: UIRecordedServer(routes: routes), stepUp: { _ in "dev" }) { false }
        m.context.dev = true
        return m
    }
}
