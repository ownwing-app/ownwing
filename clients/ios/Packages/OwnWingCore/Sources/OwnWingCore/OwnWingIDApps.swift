import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

/// Where each app lives on this server: OwnWing's launcher list (tools/agent/design/extensions.md
/// § Launcher). `GET /api/apps` with the phone's bearer answers every app the person may open,
/// core and extensions alike, each with its public address. The phone takes each module's address
/// from it; an app with no native module (an extension) is kept too, for the launcher's Safari
/// tiles. Until a server has `/api/apps`, the account's `apps[].url` gives the same addresses.
extension OwnWingID {
    /// One app the person may open: `{id, name, url, icon, color, core, ui?}`. Decoded leniently:
    /// only `id` and `url` are needed.
    public struct AppEntry: Codable, Sendable, Equatable, Identifiable {
        public let id: String
        public let name: String
        public let url: String
        /// the launcher icon's address (absolute, or relative to `url`)
        public let icon: String?
        /// the launcher tile's colour, `#RRGGBB`
        public let color: String?
        /// an extension's own mark, the absolute address of a PNG of its manifest icon (public, no
        /// sign-in); nil when it has none (a monogram on `color` stands in)
        public let mark: String?
        /// OwnWing's own app (not an extension); an older server omits it, so the id decides
        public let core: Bool
        /// an adaptive extension's screens (packages/contracts/ui/README.md): the path of its first one on `url`;
        /// nil when it describes none
        public let ui: AdaptiveUI?
        /// the languages it speaks besides English, as BCP 47 tags (packages/contracts/auth/README.md § Languages);
        /// nil: OwnWing doesn't know
        public let languages: [String]?
        /// what it reads of this phone's health data, once the person says yes (packages/contracts/health/README.md)
        public let health: Health.Request?

        /// `ui` on `/api/apps`: `{entry, accessory?, live?}`, the path of the first screen document, of
        /// the accessory drawn on every screen, and of the live document (revision 4: what runs, shown on the Lock
        /// Screen and in the Dynamic Island, and its alerts; packages/contracts/ui/README.md § 2.2)
        public struct AdaptiveUI: Codable, Sendable, Equatable {
            public let entry: String
            public let accessory: String?
            public let live: String?
            public init(entry: String, accessory: String? = nil, live: String? = nil) { self.entry = entry; self.accessory = accessory; self.live = live }

            public init(from decoder: Decoder) throws {
                let c = try decoder.container(keyedBy: CodingKeys.self)
                entry = try c.decode(String.self, forKey: .entry)
                accessory = try? c.decodeIfPresent(String.self, forKey: .accessory)
                live = try? c.decodeIfPresent(String.self, forKey: .live)
            }
        }

        public init(id: String, name: String, url: String, icon: String? = nil, color: String? = nil, mark: String? = nil, core: Bool? = nil, ui: AdaptiveUI? = nil, languages: [String]? = nil, health: Health.Request? = nil) {
            self.id = id; self.name = name; self.url = url; self.icon = icon; self.color = color; self.mark = mark
            self.core = core ?? OwnWingID.isCoreApp(id)
            self.ui = ui
            self.languages = languages
            self.health = health
        }

        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            id = try c.decode(String.self, forKey: .id)
            url = try c.decode(String.self, forKey: .url)
            name = (try? c.decodeIfPresent(String.self, forKey: .name)) ?? id
            icon = try? c.decodeIfPresent(String.self, forKey: .icon)
            color = try? c.decodeIfPresent(String.self, forKey: .color)
            mark = (try? c.decodeIfPresent(String.self, forKey: .mark)).flatMap { $0.isEmpty ? nil : $0 }
            core = (try? c.decodeIfPresent(Bool.self, forKey: .core)) ?? OwnWingID.isCoreApp(id)
            ui = try? c.decodeIfPresent(AdaptiveUI.self, forKey: .ui)
            languages = try? c.decodeIfPresent([String].self, forKey: .languages)
            health = try? c.decodeIfPresent(Health.Request.self, forKey: .health)
        }
    }

    /// OwnWing's own apps: the launcher's "OwnWing apps" group (the rest are "More apps").
    public static let coreAppIDs: Set<String> = ["photos", "files", "notes", "calendar", "reminders", "contacts"]
    public static func isCoreApp(_ id: String) -> Bool { coreAppIDs.contains(id) }

    /// `{apps: [...]}`, bare or in OwnWing's `{ok, data}` envelope. nil: not that shape.
    public static func decodeApps(_ data: Data) -> [AppEntry]? {
        struct List: Decodable { let apps: [AppEntry] }
        struct Wrapped: Decodable { let data: List }
        let d = JSONDecoder()
        if let l = try? d.decode(List.self, from: data) { return l.apps }
        if let w = try? d.decode(Wrapped.self, from: data) { return w.data.apps }
        return nil
    }

    /// The apps this person may open on this server, with their addresses (`GET /api/apps`). A 401
    /// refreshes once and retries. A server without the route answers `APIError.server(404, …)`.
    public func apps() async throws -> [AppEntry] {
        do {
            return try await fetchApps(bearer: try await bearer())
        } catch let e as APIError where e.isUnauthorized && credential?.hasPrefix("hrt_") == true {
            return try await fetchApps(bearer: try await refresh())
        }
    }

    private func fetchApps(bearer: String) async throws -> [AppEntry] {
        var req = URLRequest(url: APIClient.join(baseURL, "/api/apps", []))
        req.setValue("Bearer \(bearer)", forHTTPHeaderField: "Authorization")
        req.setValue("application/json", forHTTPHeaderField: "Accept")
        let data: Data, response: URLResponse
        do { (data, response) = try await session.data(for: req) } catch {
            throw APIError.transport(APIClient.describe(error, host: baseURL.host ?? "OwnWing"))
        }
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        if status == 200, let apps = OwnWingID.decodeApps(data) { return apps }
        let message = APIClient.message(in: data) ?? t("ios.core.id_answered", "OwnWing answered {status}.", ["status": status])
        throw status == 401 ? APIError.unauthorized(message) : APIError.server(status: status, message: message)
    }
}
