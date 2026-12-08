import FileProvider
import UIKit
import OwnWingCore
import OwnWingUI
import FilesCore

/// The app's half of OwnWing in the Files app (clients/ios/FileProvider): it hands the extensions the
/// session it holds (a keychain group they share, `FilesProviderLink`), keeps the domain registered
/// while a person is signed in to Files, and tells the extension when the server's event stream
/// names a change. One domain, one person: another account on the phone gets a fresh domain.
public enum FilesProviderHost {
    private static let sub = "files.provider.sub"

    private static var domain: NSFileProviderDomain {
        NSFileProviderDomain(identifier: NSFileProviderDomainIdentifier(FilesProviderConfig.domainID), displayName: "OwnWing")
    }

    /// Signed in to Files as `person`: link and register. `api` nil: signed out, unlink and remove.
    public static func sync(api: FilesAPI?, sub person: String?, username: String) async {
        guard let config = FilesProviderConfig() else { return }
        let store = config.store()
        let defaults = UserDefaults.standard
        guard let api, let person, case .bearer(let token)? = await api.client.currentCredential() else {
            FilesProviderLink.save(nil, to: store)
            defaults.removeObject(forKey: sub)
            try? await NSFileProviderManager.remove(domain)
            return
        }
        let url = await api.client.baseURL
        let device = await UIDevice.current.name
        let link = FilesProviderLink(url: url, token: token, sub: person, username: username, device: device)
        // someone else's drive was in the Files app: it goes first
        if let before = defaults.string(forKey: sub), before != person { try? await NSFileProviderManager.remove(domain) }
        FilesProviderLink.save(link, to: store)
        defaults.set(person, forKey: sub)
        let known = (try? await NSFileProviderManager.domains()) ?? []
        if !known.contains(where: { $0.identifier.rawValue == FilesProviderConfig.domainID }) {
            do { try await NSFileProviderManager.add(domain) } catch { return }
        }
        await signalChange()
    }

    /// The server changed something: the Files app asks the extension what.
    public static func signalChange() async {
        guard let manager = NSFileProviderManager(for: domain) else { return }
        try? await manager.signalEnumerator(for: .workingSet)
        // a session that was refused before may work now
        try? await manager.signalErrorResolved(NSFileProviderError(.notAuthenticated))
    }
}
