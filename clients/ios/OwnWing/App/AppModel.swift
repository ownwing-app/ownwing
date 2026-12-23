import SwiftUI
import UIKit
import Observation
import CryptoKit
import LocalAuthentication
import OwnWingCore
import OwnWingUI
import PhotosCore
import PhotosFeature
import FilesCore
import FilesFeature
import NotesFeature
import CalendarCore
import CalendarFeature
import RemindersCore
import RemindersFeature
import ContactsCore
import ContactsFeature
import UICore
import UIFeature

/// One sign-in (OwnWing) for every module. The phone keeps an OwnWing refresh token; each module
/// gets its own credential by trading a five-minute OwnWing token (packages/contracts/auth/README.md), so
/// modules connect silently and reconnect by themselves when their session ends.
@MainActor @Observable
final class AppModel {
    /// The keychain: each account's items under its `sub` (`AccountScope`).
    private let keychain: CredentialStore
    /// The open account's view of it.
    private(set) var store: ScopedCredentialStore
    /// Everyone signed in on this iPhone, and the open one (a shared phone: tools/agent/design/multi-user.md).
    private(set) var accounts: PhoneAccounts
    /// "Add another account": the sign-in screen shows for someone else, with Cancel back to the open one.
    private(set) var addingAccount = false
    /// Bumped when another account opens: the screens start over (`RootView`).
    private(set) var accountGeneration = 0
    /// The open account's name for its keychain items and settings (`AccountScope.adding` while
    /// nobody is signed in, or until OwnWing says whose a new sign-in is).
    var scope: String { store.account }
    private(set) var ownwingID: OwnWingID
    /// The account's language, or the phone's own while it is Automatic (Settings › General › Language).
    let language = OwnWingLanguage()
    private(set) var clients: [ModuleID: APIClient] = [:]
    /// Signed in to Home on this phone.
    private(set) var signedIn: Bool
    /// Why the sign-in screen is showing when OwnWing ended this phone's session (shown on it).
    var signInNotice: String?
    /// The sign-out that launch started; a sign-in waits for it, so it can't undo the new session.
    private var cleanup: Task<Void, Never>?
    /// Modules holding a working credential.
    private(set) var connected: Set<ModuleID> = []
    /// Photos just connected (a sign-in, or connecting again) with phone backup off: ask once whether
    /// to turn it on (RootView). "Not now" sets it back; the next sign-in asks again.
    var askBackup = false
    private(set) var connectErrors: [ModuleID: String] = [:]
    private(set) var photos: PhotosModel
    private(set) var files: FilesModel
    private(set) var calendar: CalendarModel
    private(set) var reminders: RemindersModel
    private(set) var contacts: ContactsModel
    /// OwnWing's notifications: the counts, this device's alerts, the polling (NotificationsCenter.swift).
    let notifications = NotificationsCenter()
    /// Apple Health for the extensions that read some of it (HealthCenter.swift).
    let health = HealthCenter()
    /// Each module held through `OwnWingModule`, by id: the core ones that use it (`coreModules`)
    /// and each extension's native module this build holds (clients/ios/OwnWing/App/Extensions.swift).
    private(set) var extensions: [ModuleID: any OwnWingModule] = [:]
    /// Extensions that describe their screens as data (`ui` on `/api/apps`) and have no compiled
    /// module in this build: drawn natively by `AdaptiveModule` (packages/contracts/ui/README.md). A compiled
    /// module, when this build has one, wins.
    private(set) var adaptive: [ModuleID: AdaptiveModule] = [:]
    /// Core modules held through `OwnWingModule` (their id and look are in the core catalogue, so
    /// they aren't `register()`ed like an extension's).
    static let coreModules: [any OwnWingModule.Type] = [NotesModule.self]
    /// Every module type held through `OwnWingModule`.
    static var moduleTypes: [any OwnWingModule.Type] { coreModules + extensionModules }
    /// Bumped when a module reconnects so its screens rebuild with fresh state.
    private(set) var generation: [ModuleID: Int] = [:]
    private var connecting: Set<ModuleID> = []
    /// The module open full screen (nil: the hub). Set it through `open(_:entry:)` and `goHome()`.
    private(set) var openModule: ModuleID?
    /// Where the open module started: its main screen, or its own settings.
    private(set) var openEntry: ModuleEntry = .main
    /// An app picked in a sheet on the hub or on a module (the launcher, Settings): it opens once that
    /// sheet has gone (`openPending()` from the sheet's onDismiss). Opened under the sheet, the module
    /// stacked on top of it, and closing the module landed on the sheet instead of the hub.
    private var pending: (module: ModuleID?, entry: ModuleEntry)?
    /// Debug builds launched by clients/ios/scripts/dev-sim.sh: signed in to a test server, no lock.
    private(set) var devMode = false
    /// The person's OwnWing; nil until the first launch has asked for it (nothing is built in).
    private(set) var serverAddress: URL? = ServerSettings.ownwingID()

    static let ownwingIDKey = ServerSettings.ownwingIDKey
    /// What a module without an address says (OwnWing doesn't list it, none typed in Settings).
    static var notSetUp: String { t("ios.app.model.not_set_up", "Not set up on this server") }
    /// The username typed at sign-in (not a secret); Face ID sign-in sends it with the kept passcode.
    nonisolated static let usernameKey = "ownwingid.username"
    /// The apps the signed-in person has, kept so the hub shows only theirs at launch (ADR 0006).
    static let appsKey = "ownwingid.apps"

    /// Who is signed in (from OwnWing's account view), kept across launches so every module's
    /// avatar menu knows them at once; refreshed when the app opens. Per account, like the next two.
    private(set) var person: OwnWingID.Person?
    static let personKey = "ownwingid.person"
    /// Every app OwnWing lists for this person (`/api/apps`), native module or not: an
    /// extension without one will be a Safari tile in the launcher (tools/agent/design/extensions.md).
    private(set) var directory: [OwnWingID.AppEntry] = []
    static let directoryKey = "ownwing.apps"
    /// The modules this person has; nil = not known yet (all of them meanwhile).
    private(set) var allowed: [ModuleID]?
    /// The modules to show and connect, in the hub's order.
    var modules: [ModuleID] { ModuleID.allCases.filter { allowed?.contains($0) ?? true } }

    /// Each account's own keychain items: its OwnWing refresh token, each module's credential.
    static var credentialKeys: [String] { [OwnWingID.credentialKey] + ModuleID.allCases.map(\.rawValue) }
    /// Each account's own settings.
    static let accountSettings = [personKey, appsKey, directoryKey, OwnWingLanguage.key]
    /// This account's name for one of its settings.
    func key(_ setting: String) -> String { AccountScope.key(setting, account: scope) }

    init() {
        // the extensions' modules join the catalogue first: the hub, sign-in and settings list them
        for t in extensionModules { t.register() }
        let keychain = KeychainCredentialStore()
        self.keychain = keychain
        // once: a phone signed in before there were accounts moves its items under the person's sub
        let scope: String
        if let moved = AccountStorage.adoptSingle(store: keychain, defaults: .standard, credentials: AppModel.credentialKeys, settings: AppModel.accountSettings, personKey: AppModel.personKey) {
            accounts = moved.accounts
            scope = moved.scope
            StepUpKey.move(from: nil, to: scope)
            FaceSignIn.adoptSingle()
        } else {
            let list = AccountStorage.load(.standard)
            accounts = list
            scope = list.current ?? AccountScope.adding
        }
        // (locals until every property is set: @Observable's are accessors)
        let open = ScopedCredentialStore(keychain, account: scope)
        store = open
        StepUpKey.shared.scope = scope
        let b = AppModel.build(store: open)
        clients = b.clients
        ownwingID = b.id
        photos = b.photos
        files = b.files
        calendar = b.calendar
        reminders = b.reminders
        contacts = b.contacts
        extensions = b.extensions
        // a token OwnWing no longer takes (from an older build) is deleted; the phone then signs
        // out of every module too, so nothing stays half signed in, and signs in once more
        let unusable = OwnWingID.clearUnusable(in: open)
        signedIn = OwnWingID.hasSession(in: open)
        // a module counts as connected only with an address to reach it at
        connected = signedIn ? Set(ModuleID.allCases.filter { store.load($0.rawValue) != nil && ServerSettings.url(for: $0) != nil }) : []
        loadSaved()
        if unusable {
            signInNotice = t("ios.app.model.new_way", "OwnWing signs this iPhone in a new way. Sign in once more; your apps follow.")
            keepUsername()
            cleanup = Task { await self.signOut() }
        }
        #if DEBUG
        applyDevLaunch()
        #endif
        if !devMode { configureBackup() }
        let hid = ownwingID
        // step-up: Face ID with this phone's key, checked by the server
        if signedIn && StepUpKey.shared.exists { Task { await hid.setStepUpSigner(AppModel.stepUpSigner) } }
        // every module's sensitive actions ask through here (an extension's unlock, a backup restore…)
        OwnWingStepUp.provider = { [weak self] audience, reason, bioOnly in
            guard let self else { throw CancellationError() }
            return try await self.stepUp(audience: audience, reason: reason, bioOnly: bioOnly)
        }
        syncFilesProvider()
        notifications.attach(self)
        health.attach(self)
    }

    /// A step-up token for a module's server (packages/contracts/auth § Step-up). Face ID with this
    /// phone's key when it has one. Otherwise the OwnWing passcode (kept behind Face ID, or typed),
    /// which also registers a key, so the next time is Face ID alone. `bioOnly`: the passcode alone
    /// won't do (an extension's Face ID-only gate), so a key is made first if needed.
    func stepUp(audience: String, reason: String, bioOnly: Bool) async throws -> String {
        if StepUpKey.shared.exists {
            do {
                return try await ownwingID.stepUp(audience: audience)
            } catch StepUpKey.Failure.cancelled {
                throw CancellationError()
            } catch is OwnWingID.StepUpNeedsPasscode {
                // OwnWing has no key for this phone (its key was forgotten, or never made)
            } catch StepUpKey.Failure.noKey {
            } catch is CryptoKitError {
                // Face ID changed: the key is gone for good; the passcode makes a new one
            }
        }
        let passcode = try await passcodeForStepUp(reason: reason)
        var totp: String?
        var token: String
        do {
            token = try await ownwingID.stepUp(audience: audience, passcode: passcode)
        } catch let e as OwnWingID.CodeRequired {
            guard let c = await StepUpPrompt.ask(title: t("ios.app.model.two_step", "Two-step code"), message: e.message, code: true) else { throw CancellationError() }
            totp = c
            token = try await ownwingID.stepUp(audience: audience, passcode: passcode, totp: c)
        }
        // a key for next time (no Secure Enclave on the simulator: then the passcode each time)
        if let publicKey = StepUpKey.shared.make() {
            do {
                try await ownwingID.enrollStepUpKey(publicKey, passcode: passcode, totp: totp, attest: StepUpKey.attester)
                await ownwingID.setStepUpSigner(AppModel.stepUpSigner)
            } catch {
                StepUpKey.shared.forget()
            }
        }
        if bioOnly {
            guard StepUpKey.shared.exists else { throw APIError.unauthorized(t("ios.app.model.no_key", "This needs {biometry}, and this iPhone couldn't make its OwnWing key. Try again after signing in with your passcode.", ["biometry": Biometry.name])) }
            do { token = try await ownwingID.stepUp(audience: audience) } catch StepUpKey.Failure.cancelled { throw CancellationError() }
        }
        return token
    }

    /// The OwnWing passcode for a step-up: the one kept behind Face ID (Sign in with Face ID), or typed.
    private func passcodeForStepUp(reason: String) async throws -> String {
        if FaceSignIn.isOn {
            do {
                return try await FaceSignIn.read(reason: reason)
            } catch let e as LAError where e.code == .userCancel || e.code == .appCancel || e.code == .systemCancel {
                throw CancellationError()
            } catch {
                // Face ID changed or the passcode isn't kept any more: ask for it
            }
        }
        guard let p = await StepUpPrompt.ask(title: t("ios.app.model.confirm_title", "Confirm it's you"), message: t("ios.app.model.confirm_message", "{reason}\n\nEnter your OwnWing passcode. Next time, {biometry} will do.", ["reason": reason, "biometry": Biometry.name])) else { throw CancellationError() }
        return p
    }

    /// Signs a step-up challenge with this phone's Secure Enclave key (Face ID).
    static let stepUpSigner: @Sendable (Data) async throws -> Data = { message in try await StepUpKey.shared.sign(message) }

    #if DEBUG
    /// `OWNWING_DEV_PHOTOS_URL` + `OWNWING_DEV_PHOTOS_COOKIE` (a session from a dev server, e.g. Photos' test
    /// server and scripts/dev-signin.mjs), `OWNWING_DEV_FILES_URL` + `_TOKEN`, `OWNWING_DEV_CALENDAR_URL` +
    /// `_TOKEN`, `OWNWING_DEV_REMINDERS_URL` + `_TOKEN`, `OWNWING_DEV_CONTACTS_URL` + `_TOKEN`, an extension
    /// module's own (`OwnWingModule.devSession`), and `OWNWING_DEV_OPEN=photos`: straight into a module, no
    /// OwnWing, no Face ID. Debug builds only; release builds never read these.
    private func applyDevLaunch() {
        let env = ProcessInfo.processInfo.environment
        if let u = env["OWNWING_DEV_PHOTOS_URL"].flatMap(URL.init(string:)), let cookie = env["OWNWING_DEV_PHOTOS_COOKIE"], !cookie.isEmpty {
            let value = cookie.split(separator: "=", maxSplits: 1).last.map(String.init) ?? cookie
            ServerSettings.setURL(u, for: .photos)
            let c = APIClient(module: .photos, baseURL: u, store: MemoryCredentialStore([ModuleID.photos.rawValue: .cookies([PhotosAPI.cookie: value])]))
            clients[.photos] = c
            photos = PhotosModel(api: PhotosAPI(client: c))
            connected.insert(.photos)
            signedIn = true
            devMode = true
            PhotosBackup.shared.configure(.init(makeAPI: { PhotosAPI(client: c) }, reconnect: { false }))
        } else if ["1", "empty", "off", "failing"].contains(env["OWNWING_DEV_BACKUP_DEMO"] ?? "") {
            // Photos › Backup in demo mode (UI tests): fixed numbers, no server, no photo access
            let c = APIClient(module: .photos, baseURL: URL(string: "http://127.0.0.1:9")!, store: MemoryCredentialStore([ModuleID.photos.rawValue: .cookies([PhotosAPI.cookie: "demo"])]))
            clients[.photos] = c
            photos = PhotosModel(api: PhotosAPI(client: c))
            connected.insert(.photos)
            signedIn = true
            devMode = true
        }
        // the question asked after a sign-in when backup is off (screenshots)
        if env["OWNWING_DEV_BACKUP_PROMPT"] == "1" { askBackup = true }
        for t in AppModel.moduleTypes {
            guard let dev = t.devSession(env) else { continue }
            let m = t.info.id
            ServerSettings.setURL(dev.url, for: m)
            let c = APIClient(module: m, baseURL: dev.url, store: MemoryCredentialStore([m.rawValue: dev.credential]))
            clients[m] = c
            extensions[m] = t.init(client: c)
            connected.insert(m)
            signedIn = true
            devMode = true
        }
        // a fake OwnWing (an extension dev stack's own) for step-ups
        if let u = env["OWNWING_DEV_ID_URL"].flatMap(URL.init(string:)), let device = env["OWNWING_DEV_ID_DEVICE_TOKEN"], !device.isEmpty {
            ownwingID = OwnWingID(baseURL: u, store: MemoryCredentialStore([OwnWingID.credentialKey: .bearer(device)]))
        }
        // Files' dev server (apps/files/scripts/dev-server.sh) and a session from its dev-signin.mjs
        if let u = env["OWNWING_DEV_FILES_URL"].flatMap(URL.init(string:)), let token = env["OWNWING_DEV_FILES_TOKEN"], !token.isEmpty {
            let value = token.split(separator: "=", maxSplits: 1).last.map(String.init) ?? token
            ServerSettings.setURL(u, for: .files)
            let c = APIClient(module: .files, baseURL: u, store: MemoryCredentialStore([ModuleID.files.rawValue: .bearer(value)]))
            clients[.files] = c
            files = FilesModel(api: FilesAPI(client: c))
            connected.insert(.files)
            signedIn = true
            devMode = true
        }
        // Calendar's and Reminders' server (apps/calendar), a session from its phone exchange
        for (m, url, token) in [(ModuleID.calendar, env["OWNWING_DEV_CALENDAR_URL"], env["OWNWING_DEV_CALENDAR_TOKEN"]), (.reminders, env["OWNWING_DEV_REMINDERS_URL"], env["OWNWING_DEV_REMINDERS_TOKEN"])] {
            guard let u = url.flatMap(URL.init(string:)), let token, !token.isEmpty else { continue }
            let value = token.split(separator: "=", maxSplits: 1).last.map(String.init) ?? token
            ServerSettings.setURL(u, for: m)
            let c = APIClient(module: m, baseURL: u, store: MemoryCredentialStore([m.rawValue: .bearer(value)]))
            clients[m] = c
            if m == .calendar { calendar = CalendarModel(api: CalendarAPI(client: c)) } else { reminders = RemindersModel(api: CalendarAPI(client: c)) }
            connected.insert(m)
            signedIn = true
            devMode = true
        }
        // Contacts' server (apps/contacts), a session from its phone exchange
        if let u = env["OWNWING_DEV_CONTACTS_URL"].flatMap(URL.init(string:)), let token = env["OWNWING_DEV_CONTACTS_TOKEN"], !token.isEmpty {
            let value = token.split(separator: "=", maxSplits: 1).last.map(String.init) ?? token
            ServerSettings.setURL(u, for: .contacts)
            let c = APIClient(module: .contacts, baseURL: u, store: MemoryCredentialStore([ModuleID.contacts.rawValue: .bearer(value)]))
            clients[.contacts] = c
            contacts = ContactsModel(api: ContactsAPI(client: c))
            connected.insert(.contacts)
            signedIn = true
            devMode = true
        }
        // OWNWING_DEV_HOME=1 (dev-sim.sh, the hub routes): every module signed in to nowhere, so Home
        // draws each app ready, the same screen the web's and Android's screenshots show
        if env["OWNWING_DEV_HOME"] == "1" {
            let nowhere = URL(string: "http://127.0.0.1:9")!
            func demo(_ m: ModuleID) -> APIClient {
                let c = APIClient(module: m, baseURL: nowhere, store: MemoryCredentialStore([:]))
                clients[m] = c
                return c
            }
            if !connected.contains(.photos) { photos = PhotosModel(api: PhotosAPI(client: demo(.photos))) }
            if !connected.contains(.files) { files = FilesModel(api: FilesAPI(client: demo(.files))) }
            if !connected.contains(.calendar) { calendar = CalendarModel(api: CalendarAPI(client: demo(.calendar))) }
            if !connected.contains(.reminders) { reminders = RemindersModel(api: CalendarAPI(client: demo(.reminders))) }
            if !connected.contains(.contacts) { contacts = ContactsModel(api: ContactsAPI(client: demo(.contacts))) }
            for t in AppModel.moduleTypes where !connected.contains(t.info.id) { extensions[t.info.id] = t.init(client: demo(t.info.id)) }
            connected.formUnion(ModuleID.allCases)
            signedIn = true
            devMode = true
        }
        // OwnWing's launcher list from the contract's sample (dev-sim.sh passes it): the
        // launcher's Safari tiles for apps without a module (kept in memory only)
        // OWNWING_DEV_LANGUAGE=fr: the account's language, as if chosen in Settings › General › Language
        if let l = env["OWNWING_DEV_LANGUAGE"] { language.use(l) }
        if devMode, let json = env["OWNWING_DEV_APPS"], let list = OwnWingID.decodeApps(Data(json.utf8)) { directory = list; syncAdaptive() }
        applyDevAdaptive(env)
        // OWNWING_DEV_ORIENTATION=landscape: the app turned on its side, for screenshots (a script can't rotate
        // the simulator; simctl's screenshot stays in the device's portrait frame, so it comes out on its side)
        if env["OWNWING_DEV_ORIENTATION"] == "landscape" {
            Task { @MainActor in
                try? await Task.sleep(for: .milliseconds(1500))
                for case let scene as UIWindowScene in UIApplication.shared.connectedScenes {
                    scene.keyWindow?.rootViewController?.setNeedsUpdateOfSupportedInterfaceOrientations()
                    scene.requestGeometryUpdate(.iOS(interfaceOrientations: .landscapeRight)) { NSLog("OWNWING_DEV_ORIENTATION: %@", $0.localizedDescription) }
                }
            }
        }
        if let m = env["OWNWING_DEV_OPEN"].flatMap(ModuleID.init(appID:)) { open(m, entry: env["OWNWING_DEV_ROUTE"]?.hasSuffix("/entry-settings") == true ? .settings : .main) }
        // the sign-in screen, for screenshots (OWNWING_DEV_ROUTE=signin; signin-face: as if Face ID were on);
        // a simulator that never typed an address shows a placeholder one (kept in memory only)
        if let r = env["OWNWING_DEV_ROUTE"], r.hasPrefix("signin") {
            signedIn = false
            UserDefaults.standard.set(r == "signin-face", forKey: FaceSignIn.key)
            if serverAddress == nil { serverAddress = URL(string: "https://ownwing.example.com") }
        }
        // the first launch's server address screen (OWNWING_DEV_ROUTE=server)
        if env["OWNWING_DEV_ROUTE"] == "server" {
            signedIn = false
            devMode = false
            serverAddress = nil
        }
    }

    /// `ui/<example>`: one of packages/contracts/ui/examples drawn natively from a bundled fake extension
    /// (`OWNWING_DEV_UI` holds them, clients/ios/scripts/dev-sim.sh passes it); `ext/<id>`: an adaptive
    /// extension's own dev server (`OWNWING_DEV_EXT_URL`, `_TOKEN` a session, `_ENTRY` its first screen, `_COLOR`,
    /// `_ACCESSORY`, `_LIVE` its live document, followed as `/api/apps`' `ui.live` is: the Live Activity).
    private func applyDevAdaptive(_ env: [String: String]) {
        guard let route = env["OWNWING_DEV_ROUTE"] else { return }
        if route.hasPrefix("ui/"), let json = env["OWNWING_DEV_UI"], let docs = try? JSON.parse(json).map {
            var examples: [String: JSON] = [:]
            for (k, v) in docs.entries { examples[k] = v }
            let name = String(route.dropFirst(3)).split(separator: "/").first.map(String.init) ?? "tasks"
            // `ui/accessory` and `ui/accessory-tabs`: the accessory example drawn over a list and over a tab view
            let entry = name == "accessory" ? "tasks" : (name == "accessory-tabs" ? "actions" : name)
            let module = AdaptiveModule.dev(examples: examples, route: "/api/ui/\(entry)", accessory: entry == name ? nil : "/api/ui/accessory")
            let m = ModuleID(rawValue: module.appID)
            ModuleCatalog.register(ModuleInfo(id: m, title: module.name, subtitle: "", symbol: "square.grid.2x2", appIDs: [module.appID], order: 1000))
            ModuleLook.register(ModuleLook(mark: .monogram(id: module.appID, name: module.name, color: module.color), style: ModuleStyle(accent: Palette.accent, accent2: Palette.accent, accentInk: .white, accentSoft: Palette.accentSoft)), for: m)
            adaptive[m] = module
            // English only, so OWNWING_DEV_LANGUAGE=fr shows the language notice
            directory.append(OwnWingID.AppEntry(id: module.appID, name: module.name, url: "http://127.0.0.1:9", core: false, languages: []))
            connected.insert(m)
            signedIn = true
            devMode = true
            open(m)
        } else if route.hasPrefix("listing/"), let file = env["OWNWING_DEV_RECORDING"], let json = try? String(contentsOfFile: file, encoding: .utf8), let rec = try? JSON.parse(json),
                  let n = Int(route.dropFirst(8)), let shots = rec["shots"].list, shots.indices.contains(n),
                  let entry = shots[n]["screen"].string, let id = rec["app"]["id"].string, let routes = rec["routes"].map {
            // `listing/<n>`: the listing's picture n, drawn from an extension's recorded answers
            // (tools/scripts/app-listing/; `OWNWING_DEV_RECORDING` is its path on the Mac, which the simulator reads)
            var table: [String: JSON] = [:]
            for (k, v) in routes.entries { table[k] = v }
            let name = rec["app"]["name"].string ?? id
            let color = rec["app"]["color"].string.flatMap(Color.init(css:))
            let module = AdaptiveModule.recorded(routes: table, appID: id, name: name, color: color, entry: entry, accessory: rec["accessory"].string)
            let m = ModuleID(rawValue: id)
            let accent = color ?? Palette.accent
            ModuleCatalog.register(ModuleInfo(id: m, title: name, subtitle: "", symbol: "square.grid.2x2", appIDs: [id], order: 1000))
            ModuleLook.register(ModuleLook(mark: .monogram(id: id, name: name, color: color), style: ModuleStyle(accent: accent, accent2: accent, accentInk: .white, accentSoft: accent.opacity(0.15))), for: m)
            adaptive[m] = module
            connected.insert(m)
            signedIn = true
            devMode = true
            open(m)
        } else if route.hasPrefix("ext/"), let u = env["OWNWING_DEV_EXT_URL"].flatMap(URL.init(string:)), let token = env["OWNWING_DEV_EXT_TOKEN"], !token.isEmpty {
            let id = String(route.dropFirst(4)).split(separator: "/").first.map(String.init) ?? ""
            guard !id.isEmpty else { return }
            let m = ModuleID(rawValue: id)
            let value = token.split(separator: "=", maxSplits: 1).last.map(String.init) ?? token
            // its manifest's launcher colour and accessory, as OwnWing would give them (`_COLOR` "#EE5596", `_ACCESSORY` a path)
            let color = env["OWNWING_DEV_EXT_COLOR"].flatMap(Color.init(css:))
            let accent = color ?? Palette.accent
            ModuleCatalog.register(ModuleInfo(id: m, title: id, subtitle: "", symbol: "square.grid.2x2", appIDs: [id], order: 1000))
            ModuleLook.register(ModuleLook(mark: .monogram(id: id, name: id, color: color), style: color == nil ? ModuleLook.plain.style : ModuleStyle(accent: accent, accent2: accent, accentInk: .white, accentSoft: accent.opacity(0.15))), for: m)
            ServerSettings.setURL(u, for: m)
            let c = APIClient(module: m, baseURL: u, store: MemoryCredentialStore([id: .bearer(value)]))
            clients[m] = c
            adaptive[m] = AdaptiveModule(appID: id, name: id, color: color, entry: env["OWNWING_DEV_EXT_ENTRY"] ?? "/api/ui/home", accessory: env["OWNWING_DEV_EXT_ACCESSORY"], live: env["OWNWING_DEV_EXT_LIVE"], client: c, person: "dev", cacheRoot: nil) { false }
            connected.insert(m)
            signedIn = true
            devMode = true
            syncLive()
            open(m)
        }
    }
    #endif

    // MARK: opening apps

    /// Opens a module full screen (a tile on Home, a search hit, Today, a module's "‹ Home" menu), or the
    /// hub for nil. `entry: .settings` opens it at its own settings (Settings › Apps).
    func open(_ m: ModuleID?, entry: ModuleEntry = .main) {
        openEntry = m == nil ? .main : entry
        openModule = m
        if m == nil { forgetFound() }
    }

    /// Back on the hub: an item Home opened no longer brings the module back here (opened again from
    /// its tile, back is the module's own).
    private func forgetFound() {
        photos.foundPhoto = nil
        files.homeReturn.clear()
        calendar.homeReturn.clear()
        reminders.homeReturn.clear()
        contacts.homeReturn.clear()
        (extensions[.notes] as? NotesModule)?.model.homeReturn.clear()
    }

    /// Back to the hub, from anywhere in a module: its "‹ Home", a swipe down, signing out.
    func goHome() { open(nil) }

    /// An app picked inside a sheet: kept until the sheet has gone (`openPending()`).
    func openAfterDismiss(_ m: ModuleID?, entry: ModuleEntry = .main) { pending = (m, entry) }

    /// The sheet that picked an app has gone: open it now (nil: the hub). Nothing picked: nothing.
    func openPending() {
        guard let p = pending else { return }
        pending = nil
        open(p.module, entry: p.entry)
    }

    /// Every app (the launcher, "‹ Home"'s long press in a module): the native modules this
    /// person has, then each app OwnWing lists for them that this build has no module for
    /// (`directory`: an extension used in the browser), as a tile that opens it in Safari.
    /// `inSheet`: picked in the launcher sheet, so the pick opens once the sheet has gone (its
    /// presenter calls `openPending` on dismiss).
    func ownwingApps(current: ModuleID?, inSheet: Bool = false) -> OwnWingApps {
        let all = ModuleID.allCases.map { m in OwnWingAppEntry(id: m.rawValue, title: m.title, subtitle: m.subtitle, mark: m.mark, core: isCore(m)) }
        let mine = Set(modules.map(\.rawValue))
        return OwnWingApps(entries: all.filter { mine.contains($0.id) } + webApps, current: current?.rawValue) { [weak self] id in
            let m = id.map(ModuleID.init(rawValue:))
            if inSheet { self?.openAfterDismiss(m) } else { self?.open(m) }
        }
    }

    /// OwnWing's own app, or an extension's ("OwnWing apps" and "More apps"): what OwnWing says,
    /// else by id (an older server).
    func isCore(_ m: ModuleID) -> Bool {
        directory.first { $0.id == m.rawValue }?.core ?? OwnWingID.isCoreApp(m.rawValue)
    }

    /// The apps OwnWing lists for this person that have no native module here, each with its
    /// address: Safari tiles in the launcher.
    var webApps: [OwnWingAppEntry] {
        directory.compactMap { a in
            guard ModuleID(appID: a.id) == nil, a.id != OwnWingID.clientID, let url = URL(string: a.url), url.scheme == "https" || url.scheme == "http" else { return nil }
            return OwnWingAppEntry(id: a.id, title: a.name, subtitle: url.host ?? "", mark: .monogram(id: a.id, name: a.name, color: a.color.flatMap(Color.init(css:))), url: url, core: a.core)
        }
    }

    func client(_ m: ModuleID) -> APIClient { clients[m]! }
    func host(_ m: ModuleID) -> String { ServerSettings.url(for: m)?.host ?? "" }
    /// Whether this module has an address (from OwnWing, or typed in Settings).
    func isSetUp(_ m: ModuleID) -> Bool { ServerSettings.url(for: m) != nil }
    var ownwingIDHost: String { serverAddress?.host ?? "" }
    var deviceName: String { UIDevice.current.name }
    /// What OwnWing lists this as: the app on an iPhone or an iPad.
    var deviceKind: String {
        UIDevice.current.userInterfaceIdiom == .pad ? "ipad" : "iphone"
    }

    // MARK: OwnWing

    /// `totp`: the 6-digit code for someone with two-step codes on; without it OwnWing answers
    /// `OwnWingID.CodeRequired` and the sign-in screen asks for it.
    func signIn(username: String?, passcode: String, totp: String? = nil) async throws {
        await cleanup?.value
        let u = username?.trimmingCharacters(in: .whitespaces).lowercased()
        // a new step-up key, registered with this passcode (no key on the simulator)
        let key = StepUpKey.shared.make()
        do {
            try await ownwingID.signIn(username: u, passcode: passcode, deviceName: deviceName, deviceKind: deviceKind, totp: totp, stepUpKey: key)
        } catch {
            if key != nil { StepUpKey.shared.forget() }
            throw error
        }
        await ownwingID.setStepUpSigner(key != nil ? AppModel.stepUpSigner : nil)
        if let u, !u.isEmpty { UserDefaults.standard.set(u, forKey: AppModel.usernameKey) }
        signedIn = true
        addingAccount = false
        signInNotice = nil
        // who this is and which apps they have, before connecting any (and under whose name it's kept)
        if let a = try? await ownwingID.account() { await remember(a) }
        // App Attest for the key the sign-in registered, when OwnWing asks for it (not on the simulator)
        if let key { try? await ownwingID.enrollStepUpKey(key, passcode: nil, attest: StepUpKey.attester) }
        await connectAll()
    }

    /// Keeps who is signed in and their apps (the account view answers both), then where each app
    /// lives on this server. A sign-in that didn't know whose it was moves under their `sub` now.
    func remember(_ a: OwnWingID.Account) async {
        if let p = a.user {
            if scope != p.sub { await adopt(p) }
            accounts.update(sub: p.sub, username: p.username, name: p.name)
            AccountStorage.save(accounts, .standard)
        }
        person = a.user
        setLanguage(a.locale)
        if let p = a.user, let d = try? JSONEncoder().encode(p) { UserDefaults.standard.set(d, forKey: key(AppModel.personKey)) }
        guard let apps = a.apps else { return }
        // the apps' addresses first: an extension that describes its screens becomes a module here
        await discoverApps(fallback: apps)
        let mine = apps.compactMap { ModuleID(appID: $0.id) }
        allowed = mine
        UserDefaults.standard.set(mine.map(\.rawValue), forKey: key(AppModel.appsKey))
        if let open = openModule, !mine.contains(open) { goHome() }
    }

    /// The account's language (nil or "": Automatic), kept so the next launch starts in it before OwnWing answers.
    func setLanguage(_ tag: String?) {
        UserDefaults.standard.set(tag ?? "", forKey: key(OwnWingLanguage.key))
        language.use(tag)
    }

    /// What each app speaks, for the language list and the notices: this app (every core app in it), then each
    /// extension OwnWing lists with its languages.
    var languageApps: [LanguageCoverage.App] {
        [LanguageCoverage.App(name: "OwnWing", speaks: I18n.speaks)]
            + directory.filter { !$0.core }.compactMap { a in a.languages.map { LanguageCoverage.App(name: a.name, tags: $0) } }
    }

    /// Every app this person may open on this server, with its address: OwnWing's launcher list
    /// (`GET /api/apps`, core and extensions), kept whole for the launcher; each native module takes
    /// its address from it. A server without `/api/apps` yet: the account's `apps[].url` instead.
    /// Unreachable: the addresses kept from last time stay.
    func discoverApps(fallback: [OwnWingID.AppAccess]) async {
        guard !devMode else { return }
        let list: [OwnWingID.AppEntry]
        do {
            list = try await ownwingID.apps()
        } catch let e as APIError {
            guard case .server(let status, _) = e, [404, 405].contains(status) else { return }
            list = fallback.map { OwnWingID.AppEntry(id: $0.id, name: $0.name, url: $0.url) }
        } catch {
            return
        }
        directory = list
        if let d = try? JSONEncoder().encode(list) { UserDefaults.standard.set(d, forKey: key(AppModel.directoryKey)) }
        syncAdaptive()
        let before = Dictionary(uniqueKeysWithValues: ModuleID.allCases.map { ($0, ServerSettings.url(for: $0)) })
        for m in ServerSettings.setDiscovered(list.map { (id: $0.id, url: $0.url) }) {
            await moved(m, from: before[m] ?? nil)
        }
    }

    /// A module's address changed (OwnWing gave one, or another one, or Settings did). Its
    /// client follows; a credential made for the old address is dropped and the module reconnects.
    /// A first address keeps the credential the keychain already holds (a phone from before
    /// addresses came from OwnWing): it was made for this very server.
    private func moved(_ m: ModuleID, from old: URL?) async {
        let now = ServerSettings.url(for: m)
        await client(m).setBaseURL(now ?? ServerSettings.unset)
        connectErrors[m] = nil
        if old == nil, now != nil, store.load(m.rawValue) != nil {
            connected.insert(m)
            rebuild(m)
            return
        }
        connected.remove(m)
        await client(m).setCredential(nil)
        rebuild(m)
        // (sign-in's connectAll may have connected it meanwhile)
        if now != nil { Task { if !self.connected.contains(m) { await self.connect(m) } } }
    }

    /// Tells OwnWing how this phone opens and whether Face ID signs it in (the account pages show
    /// it), and answers every signed-in phone. nil when OwnWing can't be reached.
    @discardableResult func reportSecurity() async -> OwnWingID.Account? {
        guard signedIn, !devMode else { return nil }
        let a = try? await ownwingID.account(unlock: Biometry.code, faceSignIn: FaceSignIn.isOn)
        if let a { await remember(a) } else { await signedOutElsewhere() }
        return a
    }

    /// OwnWing ended this phone's session (signed out on the web, or its refresh token
    /// was refused): sign out of every module and show the sign-in screen, never half signed in.
    /// A network failure keeps the session.
    func signedOutElsewhere() async {
        guard signedIn, !devMode, await !ownwingID.isSignedIn else { return }
        signInNotice = t("ios.app.model.signed_out", "This iPhone was signed out of OwnWing. Sign in again.")
        await signOut()
    }

    /// Light or dark comes from the account (one setting for every app and device): take it when the
    /// app opens, so a change made on the web shows here too.
    /// When the app opens: who is signed in and their apps (the account view), then their theme.
    func refreshAccount() async {
        await reportSecurity()
        await syncTheme()
    }

    func syncTheme() async {
        guard signedIn, !devMode, let t = try? await ownwingID.theme(), ["system", "light", "dark"].contains(t) else { return }
        UserDefaults.standard.set(t, forKey: "ownwing.appearance")
    }

    /// The username stays for the next sign-in (Face ID sends it with the kept passcode); a phone
    /// that never typed one takes it from who was signed in.
    private func keepUsername() {
        let u = UserDefaults.standard.string(forKey: AppModel.usernameKey) ?? ""
        if u.isEmpty, let p = person, !p.username.isEmpty { UserDefaults.standard.set(p.username, forKey: AppModel.usernameKey) }
    }

    func signOut() async {
        keepUsername()
        await ownwingID.signOut()
        await ownwingID.setStepUpSigner(nil)
        StepUpKey.shared.forget()
        for m in ModuleID.allCases {
            switch m {
            case .photos: await photos.api.signOut()
            case .files: await files.api.signOut()
            case .calendar: await calendar.api.signOut()
            case .reminders: await reminders.api.signOut()
            case .contacts: await contacts.api.signOut()
            default:
                await extensions[m]?.signOut()
                await adaptive[m]?.signOut()
            }
            rebuild(m)
        }
        connected = []
        connectErrors = [:]
        syncFilesProvider()
        // the next sign-in starts on the hub, never inside the last person's app
        pending = nil
        goHome()
        signedIn = false
        // their live activities, alerts and focus sound go with them
        syncLive()
        // the next person on this phone starts their own backup from scratch, into their own library
        await PhotosBackup.shared.signedOut()
        person = nil
        allowed = nil
        directory = []
        // only this account leaves the phone; the one used last before it opens, if any
        AccountStorage.remove(defaults: AppModel.accountSettings, account: scope, in: .standard)
        accounts.remove(scope)
        AccountStorage.save(accounts, .standard)
        // the next person on this phone sees nothing of this one's (photos, pages)
        await ImageLoader.shared.removeAll()
        URLCache.shared.removeAllCachedResponses()
        if let next = accounts.current { await switchAccount(to: next) } else { await activate(AccountScope.adding) }
    }

    // MARK: accounts on a shared iPhone

    /// Every client and module, for one account's keychain items.
    private static func build(store: CredentialStore) -> (clients: [ModuleID: APIClient], id: OwnWingID, photos: PhotosModel, files: FilesModel, calendar: CalendarModel, reminders: RemindersModel, contacts: ContactsModel, extensions: [ModuleID: any OwnWingModule]) {
        var c: [ModuleID: APIClient] = [:]
        for m in ModuleID.allCases { c[m] = APIClient(module: m, baseURL: ServerSettings.url(for: m) ?? ServerSettings.unset, store: store) }
        var ext: [ModuleID: any OwnWingModule] = [:]
        for t in moduleTypes { ext[t.info.id] = t.init(client: c[t.info.id]!) }
        return (c, OwnWingID(baseURL: ServerSettings.ownwingID() ?? ServerSettings.unset, store: store), PhotosModel(api: PhotosAPI(client: c[.photos]!)), FilesModel(api: FilesAPI(client: c[.files]!)), CalendarModel(api: CalendarAPI(client: c[.calendar]!)), RemindersModel(api: CalendarAPI(client: c[.reminders]!)), ContactsModel(api: ContactsAPI(client: c[.contacts]!)), ext)
    }

    /// This account's person, apps and launcher list, as kept last time.
    private func loadSaved() {
        let d = UserDefaults.standard
        person = d.data(forKey: key(AppModel.personKey)).flatMap { try? JSONDecoder().decode(OwnWingID.Person.self, from: $0) }
        directory = d.data(forKey: key(AppModel.directoryKey)).flatMap { try? JSONDecoder().decode([OwnWingID.AppEntry].self, from: $0) } ?? []
        allowed = d.stringArray(forKey: key(AppModel.appsKey))?.map(ModuleID.init(rawValue:))
        language.use(d.string(forKey: key(OwnWingLanguage.key)))
        syncAdaptive()
        // an adaptive extension holding a session counts as connected, like any module with an address
        if signedIn { connected.formUnion(adaptive.keys.filter { store.load($0.rawValue) != nil && ServerSettings.url(for: $0) != nil }) }
    }

    /// Makes a module of each extension `/api/apps` lists with `ui` that this build has no compiled
    /// module for: its entry in the catalogue (hub, launcher, sign-in), its look, its client and its
    /// `AdaptiveModule`. Runs when the list changes, so it opens natively instead of in Safari.
    func syncAdaptive() {
        var next: [ModuleID: AdaptiveModule] = [:]
        var order = 1000
        for a in directory {
            guard let ui = a.ui, !a.core else { continue }
            let m = ModuleID(rawValue: a.id)
            // a compiled module (this build's) wins on the iPhone, and so does any other holder of the id
            if extensions[m] != nil { continue }
            let known = AppModel.adaptiveIDs.contains(a.id)
            if !known && ModuleCatalog.info(m) != nil { continue }
            order += 1
            let color = a.color.flatMap(Color.init(css:))
            if !known {
                AppModel.adaptiveIDs.insert(a.id)
                ModuleCatalog.register(ModuleInfo(id: m, title: a.name, subtitle: t("ios.app.model.adaptive_subtitle", "Opens here, in the app"), symbol: "square.grid.2x2", appIDs: [a.id], order: order))
                let accent = color ?? Palette.accent
                ModuleLook.register(ModuleLook(mark: .monogram(id: a.id, name: a.name, color: color), style: ModuleStyle(accent: accent, accent2: accent, accentInk: .white, accentSoft: accent.opacity(0.15))), for: m)
            }
            let client = clients[m] ?? APIClient(module: m, baseURL: ServerSettings.url(for: m) ?? ServerSettings.unset, store: store)
            clients[m] = client
            if let old = adaptive[m], old.client === client, old.entry == ui.entry, old.accessory == ui.accessory, old.live == ui.live, old.languages == a.languages ?? [] { next[m] = old; continue }
            next[m] = AdaptiveModule(appID: a.id, name: a.name, color: color, entry: ui.entry, accessory: ui.accessory, live: ui.live, languages: a.languages ?? [], client: client, person: scope) { [weak self] in
                await self?.renewAdaptive(m) ?? false
            }
        }
        adaptive = next
        syncLive()
    }

    /// The live activities follow the adaptive modules (revision 4, packages/contracts/ui/README.md § 2.2): only while signed in.
    func syncLive() {
        var colors: [String: String] = [:]
        for a in directory { if let c = a.color { colors[a.id] = c } }
        LiveCenter.shared.sync(signedIn ? Array(adaptive.values) : [], colors: colors)
        LiveCenter.shared.open = { [weak self] ext, path in self?.openLive(ext: ext, path: path) }
    }

    /// A tap on an extension's Live Activity or one of its alerts: the extension, at that screen (its `open`).
    func openLive(ext: String, path: String?) {
        let m = ModuleID(rawValue: ext)
        guard let module = adaptive[m] else { return }
        if let path { module.open(path: path) }
        open(m)
    }

    /// The ids of the extensions this app holds as adaptive modules (their catalogue entries are its own).
    nonisolated(unsafe) static var adaptiveIDs: Set<String> = []

    /// An adaptive extension's session ended (a 401): a fresh OwnWing token for a new one, in place,
    /// without rebuilding the screens that asked (packages/contracts/ui/README.md § 1).
    func renewAdaptive(_ m: ModuleID) async -> Bool {
        guard let a = adaptive[m], !devMode, signedIn else { return false }
        do {
            let token = try await ownwingID.token(for: m)
            try await a.signIn(ownwingToken: token, deviceName: "OwnWing on \(deviceName)")
            return true
        } catch {
            return false
        }
    }

    /// Switches to another account signed in on this phone (the avatar menu, Settings).
    func switchAccount(to sub: String) async {
        guard accounts.use(sub) else { return }
        AccountStorage.save(accounts, .standard)
        addingAccount = false
        await activate(sub)
    }

    /// "Add another account": the sign-in screen, for someone else. Cancel goes back.
    func beginAddingAccount() async {
        guard !devMode else { return }
        addingAccount = true
        await activate(AccountScope.adding)
    }

    func cancelAddingAccount() async {
        guard addingAccount, let back = accounts.current else { return }
        await switchAccount(to: back)
    }

    /// The app as one account sees it: its keychain items, its people's apps, its modules, from
    /// the hub. Nothing of the last account stays on screen or in the caches.
    private func activate(_ next: String) async {
        pending = nil
        goHome()
        if next != scope {
            await PhotosBackup.shared.signedOut()
            await ImageLoader.shared.removeAll()
            URLCache.shared.removeAllCachedResponses()
        }
        store = ScopedCredentialStore(keychain, account: next)
        StepUpKey.shared.scope = next
        let b = AppModel.build(store: store)
        clients = b.clients
        ownwingID = b.id
        photos = b.photos
        files = b.files
        calendar = b.calendar
        reminders = b.reminders
        contacts = b.contacts
        extensions = b.extensions
        configureBackup()
        for m in ModuleID.allCases { generation[m, default: 0] += 1 }
        accountGeneration += 1
        signedIn = OwnWingID.hasSession(in: store)
        connected = signedIn ? Set(ModuleID.allCases.filter { store.load($0.rawValue) != nil && ServerSettings.url(for: $0) != nil }) : []
        connectErrors = [:]
        loadSaved()
        // the sign-in screen (and Face ID sign-in) start from this account's username, a new one from
        // none; the last one signed out keeps theirs, for signing in again
        if addingAccount {
            UserDefaults.standard.set("", forKey: AppModel.usernameKey)
        } else if let u = person?.username ?? accounts.open?.username {
            UserDefaults.standard.set(u, forKey: AppModel.usernameKey)
        }
        if signedIn && StepUpKey.shared.exists { await ownwingID.setStepUpSigner(AppModel.stepUpSigner) }
        if signedIn { Task { await self.refreshAccount(); await self.connectAll() } }
        syncFilesProvider()
    }

    /// A sign-in under `adding` (or the one account from before accounts) learned whose it is:
    /// its keychain items and settings move under their `sub`, and it is the open account. The same
    /// person signed in twice keeps one account: the older session is signed out first.
    private func adopt(_ p: OwnWingID.Person) async {
        let from = scope
        if accounts.all.contains(where: { $0.sub == p.sub }) {
            await OwnWingID(baseURL: ServerSettings.ownwingID() ?? ServerSettings.unset, store: ScopedCredentialStore(keychain, account: p.sub)).signOut()
        }
        AccountStorage.move(AppModel.credentialKeys, from: from, to: p.sub, in: keychain)
        AccountStorage.move(defaults: AppModel.accountSettings, from: from, to: p.sub, in: .standard)
        StepUpKey.move(from: from, to: p.sub)
        store.account = p.sub
        StepUpKey.shared.scope = p.sub
        accounts.signedIn(PhoneAccount(sub: p.sub, username: p.username, name: p.name))
        AccountStorage.save(accounts, .standard)
        addingAccount = false
    }

    /// Every module without a credential gets one from OwnWing.
    func connectAll() async {
        await withTaskGroup(of: Void.self) { g in
            for m in modules where !connected.contains(m) {
                g.addTask { await self.connect(m) }
            }
        }
    }

    /// OwnWing token → the module's own credential. Called on sign-in and when a module answers 401.
    func connect(_ m: ModuleID) async {
        guard signedIn, !devMode, !connecting.contains(m), modules.contains(m) else { return }
        // no address: OwnWing doesn't list this app, and none was typed in Settings
        guard isSetUp(m) else { connectErrors[m] = AppModel.notSetUp; return }
        connecting.insert(m)
        defer { connecting.remove(m) }
        do {
            let token = try await ownwingID.token(for: m)
            switch m {
            case .photos: try await photos.api.signIn(ownwingToken: token)
            case .files: try await files.api.signIn(ownwingToken: token)
            case .calendar: try await calendar.api.signIn(ownwingToken: token)
            case .reminders: try await reminders.api.signIn(ownwingToken: token)
            case .contacts: try await contacts.api.signIn(ownwingToken: token)
            default:
                if let a = adaptive[m] { try await a.signIn(ownwingToken: token, deviceName: "OwnWing on \(deviceName)") } else { try await extensions[m]?.signIn(ownwingToken: token, deviceName: "OwnWing on \(deviceName)") }
            }
            connected.insert(m)
            connectErrors[m] = nil
            rebuild(m)
            if m == .files { syncFilesProvider() }
            if m == .photos {
                // a fresh Photos session: the phone backup picks up where it stopped, or, when it's
                // off, the phone asks once whether to turn it on
                PhotosBackup.shared.sessionRenewed()
                if PhotosBackup.shared.asksAfterSignIn { askBackup = true }
            }
        } catch {
            let e = Loadable<Int>.apiError(error)
            connectErrors[m] = e.localizedDescription
            // the phone itself was signed out of OwnWing (revoked on the web)
            if e.isUnauthorized { await signedOutElsewhere() }
        }
    }

    /// The phone backup reaches Photos with this account's Photos client, and when Photos refuses its
    /// session it connects again through here, as a screen's 401 does: never a second OwnWing
    /// client rotating the same refresh token (two at once look like a copied token and end the session).
    private func configureBackup() {
        let c = client(.photos)
        PhotosBackup.shared.configure(.init(makeAPI: { PhotosAPI(client: c) }, reconnect: { [weak self] in
            await self?.reconnectForBackup() ?? false
        }))
    }

    /// Photos answered the backup 401: drop the session and connect again (OwnWing refusing too signs
    /// the phone out and shows the sign-in). True when Photos holds a new session.
    private func reconnectForBackup() async -> Bool {
        guard signedIn, !devMode else { return false }
        connected.remove(.photos)
        await client(.photos).setCredential(nil)
        await connect(.photos)
        return connected.contains(.photos)
    }

    /// A module's session ended (401): drop it and reconnect through OwnWing once.
    func handleUnauthorized(_ m: ModuleID) {
        guard connected.contains(m) else { return }
        connected.remove(m)
        Task {
            await client(m).setCredential(nil)
            await connect(m)
        }
    }

    /// Settings › Apps › <app> › Server: the address typed for a module, or nil to go back to OwnWing's.
    func setServer(_ url: URL?, for m: ModuleID) async {
        ServerSettings.setURL(url, for: m)
        let now = ServerSettings.url(for: m)
        await client(m).setBaseURL(now ?? ServerSettings.unset)
        connected.remove(m)
        connectErrors[m] = nil
        await client(m).setCredential(nil)
        rebuild(m)
        await connect(m)
    }

    /// Where this phone's OwnWing is (the first launch, or Settings). Another server than
    /// before: the apps' addresses it gave are forgotten until it lists its own.
    func setOwnWingID(_ url: URL) async {
        let other = serverAddress.map { $0.host != url.host || $0.port != url.port } ?? true
        ServerSettings.setOwnWingID(url)
        serverAddress = url
        await ownwingID.setBaseURL(url)
        if other {
            let before = Dictionary(uniqueKeysWithValues: ModuleID.allCases.map { ($0, ServerSettings.url(for: $0)) })
            directory = []
            UserDefaults.standard.removeObject(forKey: key(AppModel.directoryKey))
            for m in ServerSettings.setDiscovered([]) { await moved(m, from: before[m] ?? nil) }
        }
    }

    /// The sign-in screen's "Use another server": back to the first launch's address screen.
    func changeServer() {
        guard !signedIn else { return }
        ServerSettings.setOwnWingID(nil)
        serverAddress = nil
    }

    /// OwnWing in the Files app: the extension reads the session this phone holds for Files (and the
    /// domain goes away with it when Files is signed out or this person leaves).
    func syncFilesProvider() {
        guard !devMode else { return }
        let on = signedIn && connected.contains(.files)
        let api = on ? files.api : nil
        let sub = person?.sub ?? accounts.open?.sub
        let username = person?.username ?? accounts.open?.username ?? ""
        Task { await FilesProviderHost.sync(api: api, sub: sub, username: username) }
    }

    private func rebuild(_ m: ModuleID) {
        switch m {
        case .photos: photos = PhotosModel(api: PhotosAPI(client: client(.photos)))
        case .files: files = FilesModel(api: FilesAPI(client: client(.files)))
        case .calendar: calendar = CalendarModel(api: CalendarAPI(client: client(.calendar)))
        case .reminders: reminders = RemindersModel(api: CalendarAPI(client: client(.reminders)))
        case .contacts: contacts = ContactsModel(api: ContactsAPI(client: client(.contacts)))
        default: if let t = extensions[m].map({ type(of: $0) }) { extensions[m] = t.init(client: client(m)) }
        }
        // (an adaptive module keeps its instance: its client already follows the address)
        generation[m, default: 0] += 1
    }
}
