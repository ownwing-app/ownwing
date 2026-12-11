// What OwnWing Drive knows and does: the account, OwnWing's state in Finder, signing in and out, and
// keeping Files' session alive for the File Provider. Everything the menu and Settings show comes from here.
import AppKit
import DriveCore
import FilesCore
import Foundation
import OwnWingCore
import ServiceManagement

/// The signed-in account (UserDefaults; its secrets are in the Keychain).
struct Account: Codable, Equatable {
    var address: URL
    var files: URL
    var username: String
    /// "Alice's Mac": conflict copies are named after it
    var device: String
}

@MainActor @Observable
final class Drive {
    /// The one the app, its menu and quitting share.
    static let shared = Drive()

    enum State: Equatable {
        case signedOut, starting, ready, failed(String)
    }

    private(set) var account: Account?
    private(set) var state: State = .signedOut
    private(set) var signingIn = false
    var signInError: String?
    /// macOS's own login item for this app (System Settings › General › Login Items).
    var openAtLogin: Bool {
        get { _ = loginTick; return SMAppService.mainApp.status == .enabled }
        set {
            do { try newValue ? SMAppService.mainApp.register() : SMAppService.mainApp.unregister() } catch { signInError = error.localizedDescription }
            loginTick += 1
        }
    }
    private var loginTick = 0
    private var loopback: BrowserReturn?
    private var renewing: Task<Void, Never>?
    private var listening: Task<Void, Never>?
    private var renewedAt: Date?
    /// Files' session lasts a day: renewed well before.
    private static let renewEvery: TimeInterval = 6 * 3600

    init() {
        if let d = UserDefaults.standard.data(forKey: "account"), let a = try? JSONDecoder().decode(Account.self, from: d), Keychain.get(.refresh) != nil {
            account = a
            state = .starting
        }
        NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.didWakeNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.renewIfDue() }
        }
        Task { await launched() }
    }

    var server: Server? { account.map { Server(address: $0.address) } }

    /// The line at the top of the menu.
    var status: String {
        switch state {
        case .signedOut: t("drive.menu.signed_out", "Not signed in")
        case .starting: t("drive.menu.connecting", "Connecting…")
        case .ready: t("drive.menu.ready", "In Finder as {username}", ["username": account?.username ?? ""])
        case .failed: t("drive.menu.failed", "Can't reach your drive")
        }
    }

    // MARK: Files' session

    /// At launch: OwnWing back in Finder as it was, then a new Files session (which says whether the
    /// sign-in still holds), the event stream, and a renewal every few hours.
    private func launched() async {
        guard account != nil else { return }
        if let link = Finder.link { try? await Finder.show(link) }
        await renew()
        Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(15 * 60))
                self?.renewIfDue()
            }
        }
    }

    private func renewIfDue() {
        guard account != nil else { return }
        if case .failed = state { Task { await renew() }; return }
        if let at = renewedAt, Date().timeIntervalSince(at) < Self.renewEvery { return }
        Task { await renew() }
    }

    /// OwnWing's refresh token → an access token → Files' session (the old one replaced), handed to
    /// Finder. One at a time: two refreshes with the same token would end this Mac's session.
    func renew() async {
        if let renewing { return await renewing.value }
        let task = Task { await renewNow() }
        renewing = task
        await task.value
        renewing = nil
    }

    private func renewNow() async {
        guard let server, let account, let rt = Keychain.get(.refresh) else { return }
        do {
            let tokens = try await server.refresh(rt)
            if let next = tokens.refresh { Keychain.set(.refresh, next) }
            let token = try await server.exchange(access: tokens.access)
            let session = try await server.filesSession(at: account.files, ownwingToken: token, replacing: Finder.link?.token)
            try await Finder.show(FilesProviderLink(url: account.files, token: session.token, sub: session.sub, username: session.username, device: account.device))
            renewedAt = Date()
            state = .ready
            listen()
        } catch let e as DriveError where e.kind == .signedOut {
            // OwnWing ended this Mac's session (signed out from the account page, or unused too long)
            await forget()
            signInError = t("drive.signin.expired", "This Mac's sign-in to OwnWing ended. Sign in again to see OwnWing in Finder.")
        } catch {
            state = .failed(error.localizedDescription)
        }
    }

    /// Quitting: OwnWing leaves Finder's sidebar (it comes back when OwnWing Drive opens).
    func quit() async {
        listening?.cancel()
        listening = nil
        if account != nil { await Finder.hide() }
    }

    /// Files' event stream (`/api/events`): a change makes Finder ask the extension again. A refused
    /// session renews it.
    private func listen() {
        guard listening == nil else { return }
        listening = Task { [weak self] in
            var wait: Double = 1
            while !Task.isCancelled {
                guard let link = Finder.link else { return }
                do {
                    var req = URLRequest(url: link.url.appendingPathComponent("api/events"))
                    req.setValue("Bearer \(link.token)", forHTTPHeaderField: "Authorization")
                    req.setValue("text/event-stream", forHTTPHeaderField: "Accept")
                    req.timeoutInterval = 3600
                    let (bytes, response) = try await URLSession.shared.bytes(for: req)
                    let status = (response as? HTTPURLResponse)?.statusCode ?? 0
                    if status == 401 {
                        await self?.renew()
                    } else if status == 200 {
                        wait = 1
                        for try await line in bytes.lines {
                            guard line.hasPrefix("data:"), let data = line.dropFirst(5).trimmingCharacters(in: .whitespaces).data(using: .utf8),
                                  let e = try? JSONDecoder().decode(FilesEvent.self, from: data) else { continue }
                            if e.type == "hello" || e.type == "changed" { await Finder.signal() }
                        }
                    }
                } catch {
                    if Task.isCancelled { return }
                }
                try? await Task.sleep(for: .seconds(wait))
                wait = min(wait * 2, 60)
            }
        }
    }

    // MARK: sign-in

    /// The browser sign-in: OwnWing at `typed`, back to a loopback address, then Files' session
    /// and OwnWing in Finder.
    func signIn(_ typed: String) async {
        signInError = nil
        guard let address = Address.normalize(typed) else {
            signInError = t("drive.error.address", "Type the address you sign in at in a browser, like ownwing.example.com.")
            return
        }
        loopback?.stop()
        signingIn = true
        defer { signingIn = false; loopback = nil }
        let server = Server(address: address)
        do {
            try await server.check()
            let lb = try BrowserReturn(host: Address.label(address))
            loopback = lb
            let redirect = try await lb.start()
            let attempt = Attempt()
            NSWorkspace.shared.open(server.authorizeURL(redirect: redirect, attempt: attempt))
            guard let back = await lb.callback() else { return }
            NSApp.activate()
            guard let code = server.code(from: back, attempt: attempt) else {
                signInError = t("drive.signin.failed", "Sign-in didn't finish")
                return
            }
            let name = Host.current().localizedName ?? "Mac"
            let tokens = try await server.redeem(code: code, redirect: redirect, attempt: attempt, deviceName: name)
            let files = try await server.filesURL(access: tokens.access)
            let session = try await server.filesSession(at: files, ownwingToken: try await server.exchange(access: tokens.access))
            if let rt = tokens.refresh { Keychain.set(.refresh, rt) }
            try await Finder.show(FilesProviderLink(url: files, token: session.token, sub: session.sub, username: session.username, device: name))
            let a = Account(address: address, files: files, username: session.username, device: name)
            UserDefaults.standard.set(try JSONEncoder().encode(a), forKey: "account")
            account = a
            renewedAt = Date()
            state = .ready
            listen()
            await open()
        } catch {
            signInError = error.localizedDescription
        }
    }

    func cancelSignIn() { loopback?.stop() }

    /// Takes OwnWing out of Finder and signs this Mac out of OwnWing (its device session ends).
    func signOut() async {
        if let server, let rt = Keychain.get(.refresh) { await server.revoke(rt) }
        await forget()
    }

    private func forget() async {
        listening?.cancel()
        listening = nil
        await Finder.remove()
        Keychain.delete(.refresh)
        UserDefaults.standard.removeObject(forKey: "account")
        account = nil
        renewedAt = nil
        state = .signedOut
    }

    // MARK: places

    /// OwnWing's folder in a Finder window.
    func open() async {
        if let url = await Finder.folder() { NSWorkspace.shared.open(url) }
    }

    func openOnTheWeb() {
        if let account { NSWorkspace.shared.open(account.files) }
    }

    var version: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "–"
    }
}
