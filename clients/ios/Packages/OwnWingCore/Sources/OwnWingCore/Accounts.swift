import Foundation

/// Several people signed in on one shared iPhone (tools/agent/design/multi-user.md): each keeps their own
/// OwnWing ID refresh token, module credentials and Face ID step-up key, every keychain item and
/// per-person setting under their `sub` (`AccountScope`). The list and which one is open live in
/// UserDefaults (no secrets); the one used last opens at launch. Signing out removes only that one.
public struct PhoneAccount: Codable, Equatable, Sendable, Identifiable {
    public let sub: String
    public var username: String
    public var name: String
    public var lastUsed: Date
    public var id: String { sub }

    public init(sub: String, username: String, name: String, lastUsed: Date = Date()) {
        self.sub = sub
        self.username = username
        self.name = name
        self.lastUsed = lastUsed
    }
}

/// The accounts on this phone and the open one.
public struct PhoneAccounts: Codable, Equatable, Sendable {
    public private(set) var all: [PhoneAccount] = []
    /// the open account's `sub`; nil when nobody is signed in
    public private(set) var current: String?

    public init(all: [PhoneAccount] = [], current: String? = nil) {
        self.all = all
        self.current = current.flatMap { c in all.contains { $0.sub == c } ? c : nil }
    }

    public var open: PhoneAccount? { all.first { $0.sub == current } }
    /// Everyone else signed in here, the most recently used first.
    public var others: [PhoneAccount] { all.filter { $0.sub != current }.sorted { $0.lastUsed > $1.lastUsed } }

    /// Signed in (a new account, or the same person again): kept, and now the open one.
    public mutating func signedIn(_ a: PhoneAccount, at now: Date = Date()) {
        var a = a
        a.lastUsed = now
        if let i = all.firstIndex(where: { $0.sub == a.sub }) { all[i] = a } else { all.append(a) }
        current = a.sub
    }

    /// Who an account is, as OwnWing ID says now (a renamed person).
    public mutating func update(sub: String, username: String, name: String) {
        guard let i = all.firstIndex(where: { $0.sub == sub }) else { return }
        all[i].username = username
        all[i].name = name
    }

    /// Opens another account signed in here; false when it isn't one.
    @discardableResult
    public mutating func use(_ sub: String, at now: Date = Date()) -> Bool {
        guard let i = all.firstIndex(where: { $0.sub == sub }) else { return false }
        all[i].lastUsed = now
        current = sub
        return true
    }

    /// Signed out: gone from this phone. The open one is then the one used last, or nobody.
    public mutating func remove(_ sub: String) {
        all.removeAll { $0.sub == sub }
        if current == sub || current == nil { current = all.max { $0.lastUsed < $1.lastUsed }?.sub }
    }
}

/// How an account's keychain items and settings are named: `<sub>/<key>`.
public enum AccountScope {
    /// The scope a sign-in writes to until OwnWing ID says whose it is (then it moves to their `sub`).
    public static let adding = "+adding"

    public static func key(_ key: String, account: String) -> String { "\(account)/\(key)" }
}

/// A credential store seen through one account: each key under `<account>/`. The account can change
/// in place (a new sign-in learning whose it is), so the clients holding this store keep working.
public final class ScopedCredentialStore: CredentialStore, @unchecked Sendable {
    private let base: CredentialStore
    private let lock = NSLock()
    private var scope: String

    public init(_ base: CredentialStore, account: String) {
        self.base = base
        self.scope = account
    }

    public var account: String {
        get { lock.lock(); defer { lock.unlock() }; return scope }
        set { lock.lock(); scope = newValue; lock.unlock() }
    }

    public func load(_ key: String) -> Credential? { base.load(AccountScope.key(key, account: account)) }
    public func save(_ credential: Credential?, for key: String) { base.save(credential, for: AccountScope.key(key, account: account)) }
}

/// Where the accounts are kept, and moving an account's items from one name to another.
public enum AccountStorage {
    public static let listKey = "ownwing.accounts"

    public static func load(_ defaults: UserDefaults) -> PhoneAccounts {
        defaults.data(forKey: listKey).flatMap { try? JSONDecoder().decode(PhoneAccounts.self, from: $0) } ?? PhoneAccounts()
    }

    public static func save(_ accounts: PhoneAccounts, _ defaults: UserDefaults) {
        if let d = try? JSONEncoder().encode(accounts) { defaults.set(d, forKey: listKey) }
    }

    /// Moves each credential in `keys` from scope `from` (nil: the unscoped names of a phone signed
    /// in before there were accounts) to scope `to`, replacing what `to` held.
    public static func move(_ keys: [String], from: String?, to: String, in store: CredentialStore) {
        for k in keys {
            let old = from.map { AccountScope.key(k, account: $0) } ?? k
            let new = AccountScope.key(k, account: to)
            guard old != new else { continue }
            let c = store.load(old)
            store.save(c, for: new)
            store.save(nil, for: old)
        }
    }

    /// The same for settings in UserDefaults.
    public static func move(defaults keys: [String], from: String?, to: String, in defaults: UserDefaults) {
        for k in keys {
            let old = from.map { AccountScope.key(k, account: $0) } ?? k
            let new = AccountScope.key(k, account: to)
            guard old != new else { continue }
            if let v = defaults.object(forKey: old) { defaults.set(v, forKey: new) } else { defaults.removeObject(forKey: new) }
            defaults.removeObject(forKey: old)
        }
    }

    /// Removes an account's settings.
    public static func remove(defaults keys: [String], account: String, in defaults: UserDefaults) {
        for k in keys { defaults.removeObject(forKey: AccountScope.key(k, account: account)) }
    }

    /// Once, at the first launch of a build with accounts: the phone's one account, signed in with
    /// the unscoped names, moves under its `sub` (the person kept from last time; `adding` when
    /// none was kept, and it moves again once OwnWing ID says whose it is). Nil when there was none.
    /// `personKey`: where the person (`OwnWingID.Person`, JSON) was kept.
    public static func adoptSingle(store: CredentialStore, defaults: UserDefaults, credentials: [String], settings: [String], personKey: String) -> (accounts: PhoneAccounts, scope: String)? {
        guard load(defaults).all.isEmpty, store.load(OwnWingID.credentialKey) != nil else { return nil }
        let person = defaults.data(forKey: personKey).flatMap { try? JSONDecoder().decode(OwnWingID.Person.self, from: $0) }
        let scope = person?.sub ?? AccountScope.adding
        move(credentials, from: nil, to: scope, in: store)
        move(defaults: settings, from: nil, to: scope, in: defaults)
        var accounts = PhoneAccounts()
        if let person { accounts.signedIn(PhoneAccount(sub: person.sub, username: person.username, name: person.name)) }
        save(accounts, defaults)
        return (accounts, scope)
    }
}
