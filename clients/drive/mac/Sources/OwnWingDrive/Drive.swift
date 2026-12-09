// What OwnWing Drive knows and does: the account, the drive's state, signing in and out,
// connecting. Everything the menu and Settings show comes from here.
import AppKit
import DriveCore
import Foundation
import OwnWingCore
import ServiceManagement

/// The signed-in account (UserDefaults; its secrets are in the Keychain).
struct Account: Codable, Equatable {
    var address: URL
    var username: String
    var files: URL
    var appPasswordID: String
    var dav: URL { Address.dav(files) }
}

@MainActor @Observable
final class Drive {
    enum State: Equatable {
        case signedOut, disconnected, connecting, connected(URL), failed(String)
    }

    private(set) var account: Account?
    private(set) var state: State = .signedOut
    private(set) var signingIn = false
    var signInError: String?
    var connectAtLaunch: Bool {
        didSet { UserDefaults.standard.set(connectAtLaunch, forKey: "connectAtLaunch") }
    }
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

    init() {
        UserDefaults.standard.register(defaults: ["connectAtLaunch": true])
        connectAtLaunch = UserDefaults.standard.bool(forKey: "connectAtLaunch")
        if let d = UserDefaults.standard.data(forKey: "account"), let a = try? JSONDecoder().decode(Account.self, from: d), Keychain.get(.appPassword) != nil {
            account = a
            state = Mount.current(a.dav).map(State.connected) ?? .disconnected
        }
        let ws = NSWorkspace.shared.notificationCenter
        ws.addObserver(forName: NSWorkspace.didUnmountNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.volumesChanged() }
        }
        ws.addObserver(forName: NSWorkspace.didMountNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.volumesChanged() }
        }
        ws.addObserver(forName: NSWorkspace.didWakeNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self, self.connectAtLaunch, self.state == .disconnected else { return }
                Task { await self.connect() }
            }
        }
        Task { await launched() }
    }

    var server: Server? { account.map { Server(address: $0.address) } }

    /// The line at the top of the menu.
    var status: String {
        switch state {
        case .signedOut: t("drive.menu.signed_out", "Not signed in")
        case .disconnected: t("drive.menu.disconnected", "Not connected")
        case .connecting: t("drive.menu.connecting", "Connecting…")
        case .connected: t("drive.menu.connected", "Connected as {username}", ["username": account?.username ?? ""])
        case .failed: t("drive.menu.failed", "Can't reach your drive")
        }
    }

    // MARK: launch

    /// Keeps this Mac's OwnWing session alive (it ends after 60 days unused) and connects.
    private func launched() async {
        guard let server, let rt = Keychain.get(.refresh) else { return }
        do {
            let tokens = try await server.refresh(rt)
            if let next = tokens.refresh { Keychain.set(.refresh, next) }
        } catch let e as DriveError where e.kind == .signedOut {
            forget()
            return
        } catch {}
        if connectAtLaunch, state == .disconnected { await connect() }
    }

    private func volumesChanged() {
        guard let account else { return }
        switch (state, Mount.current(account.dav)) {
        case (.connecting, _): break
        case (_, .some(let p)): state = .connected(p)
        case (.connected, .none): state = .disconnected
        default: break
        }
    }

    // MARK: sign-in

    /// The browser sign-in: OwnWing at `typed`, back to a loopback address, then this Mac's app
    /// password for Files, then the drive.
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
            let lb = try BrowserReturn()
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
            let pw = try await server.makeAppPassword(access: tokens.access, name: t("drive.app_password.name", "{device} · OwnWing Drive", ["device": name]))
            if let rt = tokens.refresh { Keychain.set(.refresh, rt) }
            Keychain.set(.appPassword, pw.password)
            let a = Account(address: address, username: pw.username, files: files, appPasswordID: pw.id)
            UserDefaults.standard.set(try JSONEncoder().encode(a), forKey: "account")
            account = a
            state = .disconnected
            await connect()
        } catch {
            signInError = error.localizedDescription
        }
    }

    func cancelSignIn() { loopback?.stop() }

    /// Disconnects, revokes this Mac's app password and its OwnWing session, and forgets them.
    /// Offline, it only forgets: the app password is then revoked in OwnWing's settings.
    func signOut() async {
        if case .connected(let p) = state { try? await Mount.unmount(p) }
        if let server, let rt = Keychain.get(.refresh), let account {
            if let tokens = try? await server.refresh(rt) {
                try? await server.deleteAppPassword(access: tokens.access, id: account.appPasswordID)
                await server.revoke(tokens.refresh ?? rt)
            }
        }
        forget()
    }

    private func forget() {
        Keychain.delete(.refresh)
        Keychain.delete(.appPassword)
        UserDefaults.standard.removeObject(forKey: "account")
        account = nil
        state = .signedOut
    }

    // MARK: the drive

    func connect() async {
        guard let account, let pw = Keychain.get(.appPassword), state != .connecting else { return }
        state = .connecting
        do {
            state = .connected(try await Mount.mount(account.dav, user: account.username, password: pw))
        } catch {
            state = .failed(error.localizedDescription)
        }
    }

    func disconnect() async {
        guard case .connected(let p) = state else { return }
        do {
            try await Mount.unmount(p)
            state = .disconnected
        } catch {
            state = .failed(error.localizedDescription)
        }
    }

    func open() {
        guard case .connected(let p) = state else { return }
        NSWorkspace.shared.open(p)
    }

    func openOnTheWeb() {
        if let account { NSWorkspace.shared.open(account.files) }
    }

    var version: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "–"
    }
}
