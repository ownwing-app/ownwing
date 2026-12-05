// OwnWing for Mac: the menu-bar app. Signs in (the system browser through ASWebAuthenticationSession),
// adds the File Provider domain (OwnWing in Finder's sidebar), follows Files' change stream and tells
// Finder when something changed, and holds the settings: pause, the folders shown, sign out.
import AppKit
import AuthenticationServices
import FileProvider
import SwiftUI

let domain = NSFileProviderDomain(identifier: NSFileProviderDomainIdentifier("ownwing"), displayName: "OwnWing")

struct Folder: Identifiable, Hashable {
    let id: Int
    let name: String
    var shown: Bool
}

@MainActor @Observable
final class AppModel: NSObject, ASWebAuthenticationPresentationContextProviding {
    var address = Shared.idURL ?? ""
    var status = t("desktop.status.signedout", "Not signed in")
    var signedIn = false
    var paused = false
    var folders: [Folder] = []
    var busy = false
    private var engine: SyncEngine?
    private var session: ASWebAuthenticationSession?

    override init() {
        super.init()
        if let id = Shared.idURL, let e = SyncEngine(idURL: id) {
            engine = e
            Task { await reload() }
        }
    }

    nonisolated func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        MainActor.assumeIsolated { NSApplication.shared.keyWindow ?? NSWindow() }
    }

    /// An engine call off the main thread (they block on the network).
    private func run<T>(_ work: @escaping @Sendable (SyncEngine) throws -> T) async throws -> T {
        guard let e = engine else { throw EngineError(code: "signed_out", message: "") }
        return try await Task.detached { UncheckedSendable(try work(e)) }.value.value
    }

    /// A call whose answer doesn't matter.
    private func fire(_ method: String, _ args: [String: Any] = [:]) async {
        let a = UncheckedSendable(args)
        _ = try? await run { e -> Bool in
            _ = try e.call(method, a.value)
            return true
        }
    }

    func reload() async {
        do {
            let st = try await run { try $0.object("status") }
            signedIn = st["signedIn"] as? Bool ?? false
            paused = st["paused"] as? Bool ?? false
            guard signedIn else {
                status = t("desktop.status.signedout", "Not signed in")
                return
            }
            let excluded = Set(st["excluded"] as? [Int] ?? [])
            let kids = try await run { try $0.list("list", ["id": 1]) }
            folders = kids.filter { $0["folder"] as? Bool == true }.compactMap { n in
                guard let id = n["id"] as? Int, let name = n["name"] as? String else { return nil }
                return Folder(id: id, name: name, shown: !excluded.contains(id))
            }
            // left-out folders aren't in "list": keep them in the menu, unticked
            for id in excluded where !folders.contains(where: { $0.id == id }) {
                if let n = try? await run({ try $0.object("item", ["id": id]) }), let name = n["name"] as? String {
                    folders.append(Folder(id: id, name: name, shown: false))
                }
            }
            folders.sort { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
            status = paused ? t("desktop.status.paused", "Paused") : t("desktop.status.uptodate", "Up to date")
            watch()
        } catch let e as EngineError where e.signedOut {
            signedIn = false
            status = t("desktop.status.signedout", "Not signed in")
        } catch {
            status = t("desktop.status.offline", "Can't reach OwnWing: trying again")
        }
    }

    private var watching = false

    /// Files' change stream on a thread of its own: Finder hears about each change.
    private func watch() {
        guard !watching, let e = engine else { return }
        watching = true
        Thread.detachNewThread {
            while true {
                do {
                    try e.watch {
                        NSFileProviderManager(for: domain)?.signalEnumerator(for: .workingSet) { _ in }
                    }
                } catch let err as EngineError where err.signedOut {
                    return
                } catch {}
                Thread.sleep(forTimeInterval: 10)
            }
        }
    }

    func signIn() {
        var addr = address.trimmingCharacters(in: .whitespaces)
        while addr.hasSuffix("/") { addr.removeLast() }
        guard addr.hasPrefix("https://"), let e = SyncEngine(idURL: addr) else {
            status = t("desktop.signin.https", "The address starts with https://")
            return
        }
        engine = e
        busy = true
        Task {
            do {
                let begin = try await run { try $0.object("signin.begin", ["redirectUri": "ownwing-desktop://auth/callback"]) }
                guard let s = begin["url"] as? String, let url = URL(string: s) else { return }
                let callback: URL = try await withCheckedThrowingContinuation { cont in
                    let session = ASWebAuthenticationSession(url: url, callbackURLScheme: "ownwing-desktop") { url, error in
                        if let url { cont.resume(returning: url) } else { cont.resume(throwing: error ?? EngineError(code: "signin", message: "")) }
                    }
                    session.presentationContextProvider = self
                    self.session = session
                    session.start()
                }
                let cb = callback.absoluteString
                _ = try await run { e -> Bool in
                    _ = try e.call("signin.finish", ["callback": cb])
                    return true
                }
                Shared.idURL = addr
                try await NSFileProviderManager.add(domain)
                await reload()
            } catch {
                status = t("desktop.status.signinfailed", "Sign-in didn't finish: {error}", ["error": error.localizedDescription])
            }
            busy = false
        }
    }

    func signOut() {
        Task {
            await fire("signout")
            try? await NSFileProviderManager.remove(domain)
            Shared.idURL = nil
            engine = nil
            signedIn = false
            folders = []
            status = t("desktop.status.signedout", "Not signed in")
        }
    }

    func togglePause() {
        let method = paused ? "resume" : "pause"
        Task {
            await fire(method)
            await reload()
            try? await NSFileProviderManager(for: domain)?.signalEnumerator(for: .workingSet)
        }
    }

    func setShown(_ folder: Folder, _ on: Bool) {
        let ids = folders.filter { $0.id == folder.id ? !on : !$0.shown }.map(\.id)
        Task {
            await fire("exclude", ["ids": ids])
            await reload()
            try? await NSFileProviderManager(for: domain)?.signalEnumerator(for: .rootContainer)
        }
    }

    func openInFinder() {
        Task {
            if let url = try? await NSFileProviderManager(for: domain)?.getUserVisibleURL(for: .rootContainer) {
                NSWorkspace.shared.open(url)
            }
        }
    }
}

struct MenuView: View {
    @Bindable var model: AppModel

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Image(systemName: model.paused ? "pause.circle" : "checkmark.icloud")
                Text(model.status).font(.headline)
            }
            Divider()
            if model.signedIn {
                Button(t("desktop.menu.open", "Open in Finder"), action: model.openInFinder)
                Button(model.paused ? t("desktop.menu.resume", "Resume syncing") : t("desktop.menu.pause", "Pause syncing"), action: model.togglePause)
                if !model.folders.isEmpty {
                    Text(t("desktop.menu.folders", "Folders shown in Finder")).font(.subheadline).foregroundStyle(.secondary)
                    ScrollView {
                        VStack(alignment: .leading) {
                            ForEach(model.folders) { f in
                                Toggle(f.name, isOn: Binding(get: { f.shown }, set: { model.setShown(f, $0) }))
                            }
                        }
                    }.frame(maxHeight: 200)
                }
                Divider()
                Button(t("desktop.menu.signout", "Sign out"), action: model.signOut)
            } else {
                Text(t("desktop.signin.address", "OwnWing ID address")).font(.subheadline)
                TextField("https://id.example.com", text: $model.address).textFieldStyle(.roundedBorder).onSubmit(model.signIn)
                Button(t("desktop.signin.button", "Sign in"), action: model.signIn).disabled(model.busy).keyboardShortcut(.defaultAction)
            }
            Button(t("desktop.menu.quit", "Quit OwnWing")) { NSApplication.shared.terminate(nil) }
        }
        .padding()
        .frame(width: 300)
    }
}

@main
struct OwnWingApp: App {
    @State private var model = AppModel()

    var body: some Scene {
        MenuBarExtra("OwnWing", systemImage: "externaldrive.badge.icloud") {
            MenuView(model: model)
        }
        .menuBarExtraStyle(.window)
    }
}
