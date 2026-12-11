// OwnWing in Finder: the iPhone's File Provider (clients/ios/FileProvider), built for the Mac into this
// app as its extension. This is the app's half, as FilesProviderHost is the iPhone's: it hands the
// extension the Files session it holds (a keychain group they share, `FilesProviderLink`), keeps the
// "OwnWing" domain registered while someone is signed in, and tells the extension when Files changed.
import AppKit
import FileProvider
import Foundation
import FilesCore
import OwnWingCore

enum Finder {
    static var domain: NSFileProviderDomain {
        NSFileProviderDomain(identifier: NSFileProviderDomainIdentifier(FilesProviderConfig.domainID), displayName: "OwnWing")
    }

    static var config: FilesProviderConfig? { FilesProviderConfig() }

    /// The session the extension works on now.
    static var link: FilesProviderLink? { config.flatMap { FilesProviderLink.load(from: $0.store()) } }

    /// Hands the extension `link` and makes sure OwnWing is in Finder; someone else's drive goes first.
    static func show(_ link: FilesProviderLink) async throws {
        guard let config else { throw DriveSetupError() }
        let before = Self.link
        if let before, before.sub != link.sub { try? await NSFileProviderManager.remove(domain) }
        FilesProviderLink.save(link, to: config.store())
        let known = try await NSFileProviderManager.domains()
        if !known.contains(where: { $0.identifier.rawValue == FilesProviderConfig.domainID }) {
            try await NSFileProviderManager.add(domain)
        }
        await signal()
    }

    /// OwnWing Drive quits: OwnWing leaves Finder's sidebar once what was waiting has been uploaded (a
    /// few seconds at most); the session stays, so it comes back when OwnWing Drive opens. Changes that
    /// still couldn't go are kept by macOS, and that folder opens.
    static func hide() async {
        guard NSFileProviderManager(for: domain) != nil else { return }
        await withTaskGroup(of: Void.self) { g in
            g.addTask { try? await NSFileProviderManager(for: Finder.domain)?.waitForStabilization() }
            g.addTask { try? await Task.sleep(for: .seconds(8)) }
            await g.next()
            g.cancelAll()
        }
        if let kept = try? await NSFileProviderManager.remove(domain, mode: .preserveDirtyUserData) {
            NSWorkspace.shared.open(kept)
        }
    }

    /// Takes OwnWing out of Finder, with what it downloaded, and forgets the session.
    static func remove() async {
        try? await NSFileProviderManager.remove(domain, mode: .removeAll)
        if let config { FilesProviderLink.save(nil, to: config.store()) }
    }

    /// Files changed something (or the session was renewed): Finder asks the extension what.
    static func signal() async {
        guard let manager = NSFileProviderManager(for: domain) else { return }
        try? await manager.signalEnumerator(for: .workingSet)
        try? await manager.signalErrorResolved(NSFileProviderError(.notAuthenticated))
    }

    /// OwnWing's folder in Finder (under ~/Library/CloudStorage).
    static func folder() async -> URL? {
        guard let manager = NSFileProviderManager(for: domain) else { return nil }
        return try? await manager.getUserVisibleURL(for: .rootContainer)
    }
}

/// A build without the keychain and app groups (signed without a profile): Finder can't be given
/// the session.
struct DriveSetupError: LocalizedError {
    var errorDescription: String? {
        t("drive.error.setup", "This copy of OwnWing Drive can't put OwnWing in Finder: it was built without its app group. Build it signed with your Apple team.")
    }
}
