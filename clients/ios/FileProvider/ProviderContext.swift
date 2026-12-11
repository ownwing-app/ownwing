import FileProvider
import Foundation
import OwnWingCore
import FilesCore

/// What the File Provider runs on: the session the app handed it (never its own sign-in), Files'
/// API on it, and what the Files app has been told (change tracking, `FilesProviderState`). The app
/// renews the session (OwnWing Drive on the Mac does daily), so the link is read again whenever its
/// keychain item changes.
final class ProviderContext: @unchecked Sendable {
    let domain: NSFileProviderDomain
    private let config: FilesProviderConfig?
    private let stateURL: URL?
    private let lock = NSLock()
    private var state: FilesProviderState
    private var current: (link: FilesProviderLink, api: FilesAPI)?

    init(domain: NSFileProviderDomain) {
        self.domain = domain
        let config = FilesProviderConfig()
        self.config = config
        let link = config.flatMap { FilesProviderLink.load(from: $0.store()) }
        current = link.map { ($0, $0.api()) }
        if let link, let folder = config?.folder() {
            let url = folder.appendingPathComponent("\(link.sub).json")
            stateURL = url
            state = FilesProviderState.load(from: url)
        } else {
            stateURL = nil
            state = FilesProviderState()
        }
    }

    /// The session the app holds now (the same person's: another one gets a fresh domain).
    var link: FilesProviderLink? { fresh()?.link }
    var api: FilesAPI? { fresh()?.api }

    private func fresh() -> (link: FilesProviderLink, api: FilesAPI)? {
        let now = config.flatMap { FilesProviderLink.load(from: $0.store()) }
        lock.lock()
        defer { lock.unlock() }
        if let now, now != current?.link, now.sub == current?.link.sub ?? now.sub { current = (now, now.api()) }
        if now == nil { current = nil }
        return current
    }

    /// The API, or "sign in" (the app holds the session: open OwnWing).
    func requireAPI() throws -> FilesAPI {
        guard let api else { throw NSFileProviderError(.notAuthenticated) }
        return api
    }

    // MARK: what Files knows

    private func edit<T>(_ body: (inout FilesProviderState) -> T) -> T {
        lock.lock()
        defer { lock.unlock() }
        let out = body(&state)
        if let stateURL { state.save(to: stateURL) }
        return out
    }

    var anchor: NSFileProviderSyncAnchor { NSFileProviderSyncAnchor(edit { $0.anchorData }) }

    /// A folder Files was just handed (`0`: the trash).
    func absorb(folder: Int, _ children: [FilesNode]) { edit { $0.absorb(folder: folder, children: children) } }

    func forget(_ id: Int) { edit { $0.forget(id) } }

    /// What changed since `anchor`: the folders Files has looked at, listed again. Throws
    /// `syncAnchorExpired` for an anchor it didn't give out.
    func changes(since anchor: NSFileProviderSyncAnchor) async throws -> (FilesProviderState.Delta, NSFileProviderSyncAnchor) {
        let api = try requireAPI()
        let (resume, folders) = edit { ($0.canResume(from: anchor.rawValue), $0.foldersToRefresh(named: nil)) }
        guard resume else { throw NSFileProviderError(.syncAnchorExpired) }
        var delta = FilesProviderState.Delta()
        // the folders Files has looked at (the root and the trash first), a few dozen at most
        for f in folders.prefix(48) {
            let children: [FilesNode]
            do {
                children = f == 0 ? try await api.trash() : try await api.children(f == 1 ? nil : f).items
            } catch let e as APIError {
                if case .server(let status, _) = e, status == 404 || status == 423 { forget(f); delta.merge(FilesProviderState.Delta(updated: [], deleted: f == 1 ? [] : [f])); continue }
                throw e
            }
            let d = edit { $0.apply(folder: f, children: children) }
            delta.merge(d)
        }
        return (delta, edit { NSFileProviderSyncAnchor($0.anchorData) })
    }
}

/// The server's answers in the Files app's words.
enum ProviderError {
    static func map(_ error: Error) -> Error {
        if error is NSFileProviderError { return error }
        if let e = error as? APIError {
            switch e {
            case .unauthorized, .notConfigured: return NSFileProviderError(.notAuthenticated)
            case .transport: return NSFileProviderError(.serverUnreachable)
            case .decoding: return NSFileProviderError(.cannotSynchronize)
            case .server(let status, let message):
                let code: NSFileProviderError.Code = switch status {
                case 404, 423: .noSuchItem
                case 409: .filenameCollision
                case 413, 507: .insufficientQuota
                case 403: .cannotSynchronize
                default: .serverUnreachable
                }
                return NSError(domain: NSFileProviderErrorDomain, code: code.rawValue, userInfo: [NSLocalizedDescriptionKey: message])
            }
        }
        return error
    }
}

/// A completion handler carried into a task.
struct Sendably<T>: @unchecked Sendable {
    let value: T
    init(_ value: T) { self.value = value }
}
