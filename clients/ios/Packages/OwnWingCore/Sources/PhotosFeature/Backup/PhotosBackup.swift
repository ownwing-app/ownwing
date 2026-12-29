import Foundation
import Network
import Observation
import Photos
import UIKit
import BackgroundTasks
import OwnWingCore
import OwnWingUI
import PhotosCore

/// Phone backup (docs/decisions/0006-phone-backup.md): this iPhone's camera roll to the NAS, by
/// itself. One per app, alive even when Photos' screens are not (background launches).
///
/// A pass: find what is new (PhotoKit's persistent change token), ask the NAS which of it it
/// already has (no bytes sent), then per photo export its files, hash them, send the manifest and
/// hand the chunks to the background session; then follow photos the server is checking, and tell
/// the server where things stand (the web shows it). Passes run in the foreground (app opened,
/// photos changed, network back), in `BGProcessingTask`s, and for "Back up now" in a
/// `BGContinuedProcessingTask` with the system's progress UI.
@MainActor @Observable
public final class PhotosBackup {
    public static let shared = PhotosBackup()

    /// How to reach Photos: a fresh client each pass (it reads the latest session from the keychain),
    /// and a way to sign in again when the session ended.
    public struct Connection: Sendable {
        public let makeAPI: @Sendable () -> PhotosAPI
        public let reconnect: @Sendable () async -> Bool
        public init(makeAPI: @escaping @Sendable () -> PhotosAPI, reconnect: @escaping @Sendable () async -> Bool) {
            self.makeAPI = makeAPI; self.reconnect = reconnect
        }
    }

    // MARK: what the screens show

    public private(set) var settings: BackupSettings
    public private(set) var gate: BackupGate = .off
    public private(set) var counts = BackupCounts()
    public private(set) var running = false
    /// The photo being prepared or sent ("IMG_1234.HEIC") and its key (for the thumbnail).
    public private(set) var currentName: String?
    public private(set) var currentKey: String?
    public private(set) var issues: [BackupIssue] = []
    /// Left out by the person from Needs a look; each can come back.
    public private(set) var skippedByYou: [BackupIssue] = []
    /// Backed up, then deleted in Photos (in its trash, emptied, or missing): still on this iPhone.
    public private(set) var deletedInPhotos: [GonePhoto] = []
    @ObservationIgnored private var goneAt = Date.distantPast
    private(set) var access: BackupAccess = .notAsked
    /// When a photo last reached the server (kept across launches).
    public private(set) var lastBackup: Date?
    /// What stopped the last pass, in the person's words (nil once a pass goes through).
    public private(set) var lastError: String?
    public private(set) var device: BackupDevice?
    public private(set) var destination = "Camera Uploads"
    public private(set) var sorterMode: String?
    private(set) var albums: [BackupAlbum] = []
    /// Demo mode (UI tests, screenshots): fixed numbers, no PhotoKit, no network.
    public let demo: Bool

    var conditions = BackupConditions()
    private(set) var connection: Connection?
    let store: BackupStore
    let source: PhotoSourcing
    let transfer: BackupTransfer
    private let monitor = NWPathMonitor()
    private var chunkSize: Int64 = 16 << 20
    private var kickTask: Task<Void, Never>?
    private var launched = false
    private var observer: LibraryObserver?
    private var continued: AnyObject?
    /// When the NAS last could not be reached or said it was full: asked again after a while.
    private var problemAt: Date?

    static let processingID = AppIdentity.id("photos.backup.process")
    static let refreshID = AppIdentity.id("photos.backup.refresh")
    static let nowID = AppIdentity.id("photos.backup.now")
    /// Photos with chunks on their way at once; more wait for the next pass.
    static let maxInFlight = 6
    /// Chunks cut ahead per file (16 MiB each: 512 MB on the phone at most per video).
    static let window = 32

    private init() {
        // "1": a backup in full swing; "empty": a new phone with nothing backed up yet
        // "off": backup never turned on; "failing": on, but Photos refused the session (the red card)
        let demoMode = ProcessInfo.processInfo.environment["OWNWING_DEV_BACKUP_DEMO"] ?? ""
        let isDemo = ["1", "empty", "off", "failing"].contains(demoMode)
        demo = isDemo
        let store = BackupStore(folder: isDemo ? FileManager.default.temporaryDirectory.appendingPathComponent("PhotosBackupDemo") : BackupStore.defaultFolder())
        self.store = store
        self.source = isDemo ? DemoPhotoSource() as PhotoSourcing : PhotoSource() as PhotoSourcing
        self.transfer = BackupTransfer(store: store)
        settings = PhotosBackup.loadSettings(demo: demoMode)
        if isDemo { loadDemo(demoMode) } else { lastBackup = store.string("last-backup").flatMap(Double.init).map { Date(timeIntervalSince1970: $0) } }
    }

    /// A photo reached the server: kept across launches, so the card can tell a day without backup.
    private func backedUp(at d: Date = Date()) {
        lastBackup = d
        store.setString(String(d.timeIntervalSince1970), "last-backup")
    }

    // MARK: launch (AppDelegate)

    /// At launch, before the first screen: background tasks, the sessions iOS may want to hand
    /// answers to, and how to reach Photos (the keychain session, OwnWing to sign in again).
    public func launch() {
        guard !launched else { return }
        launched = true
        guard !demo else { return }
        BGTaskScheduler.shared.register(forTaskWithIdentifier: PhotosBackup.processingID, using: nil) { task in
            Task { @MainActor in PhotosBackup.shared.handle(task) }
        }
        BGTaskScheduler.shared.register(forTaskWithIdentifier: PhotosBackup.refreshID, using: nil) { task in
            Task { @MainActor in PhotosBackup.shared.handle(task) }
        }
        transfer.onChange = { _, status in
            // a 401 leaves the chunk queued; the next pass signs in again and sends it
            Task { @MainActor in
                PhotosBackup.shared.recount()
                PhotosBackup.shared.kick(after: 2)
            }
        }
        transfer.attach()
        UIDevice.current.isBatteryMonitoringEnabled = true
        monitor.pathUpdateHandler = { path in
            Task { @MainActor in PhotosBackup.shared.networkChanged(path) }
        }
        monitor.start(queue: DispatchQueue(label: "photos.backup.network"))
        NotificationCenter.default.addObserver(forName: .NSProcessInfoPowerStateDidChange, object: nil, queue: .main) { _ in
            Task { @MainActor in PhotosBackup.shared.kick() }
        }
        NotificationCenter.default.addObserver(forName: UIDevice.batteryStateDidChangeNotification, object: nil, queue: .main) { _ in
            Task { @MainActor in PhotosBackup.shared.kick() }
        }
        access = source.access()
        recount()
        if settings.enabled { startObserving() }
        schedule()
    }

    /// How to reach Photos: the app's own Photos client, and its way to connect Photos again through
    /// OwnWing (`AppModel`, which also signs the phone out when OwnWing itself refuses). Set before
    /// launch ends and again for each account; nothing runs until it is.
    public func configure(_ c: Connection) {
        connection = c
        sessionRenewed()
    }

    /// Photos holds a fresh session (signed in, or connected again): what the last one's refusal
    /// stopped goes again.
    public func sessionRenewed() {
        guard !demo else { return }
        conditions.signedIn = true
        if !running { lastError = nil }
        gate = BackupPolicy.gate(settings, conditions)
        if launched && !running { kick() }
    }

    /// The red card's "Sign in again": Photos once more through OwnWing.
    public func signInAgain() async {
        guard !demo, let c = connection else { return }
        if await c.reconnect() { sessionRenewed() } else { Haptics.warning() }
    }

    /// What the backup card warns about (red), or nil.
    public var alert: BackupAlert? { BackupAlert.of(settings, gate: gate, lastError: lastError, lastBackup: lastBackup) }

    /// After a sign-in: ask to turn backup on (it's off).
    public var asksAfterSignIn: Bool { BackupPrompt.shouldAsk(settings, photosAvailable: true) }

    public func handleEvents(_ identifier: String, completion: @escaping () -> Void) {
        transfer.handleEvents(identifier, completion: completion)
    }

    // MARK: settings

    static func loadSettings(demo mode: String) -> BackupSettings {
        if mode == "off" { return BackupSettings() }
        if ["1", "empty", "failing"].contains(mode) {
            var s = BackupSettings()
            s.enabled = true
            s.onboarded = true
            return s
        }
        guard let d = UserDefaults.standard.data(forKey: BackupSettings.key), let s = try? JSONDecoder().decode(BackupSettings.self, from: d) else { return BackupSettings() }
        return s
    }

    /// Change a setting; the next pass follows it (a narrower scope looks at the library again).
    public func update(_ change: (inout BackupSettings) -> Void) {
        let before = settings
        change(&settings)
        guard settings != before else { return }
        if !demo, let d = try? JSONEncoder().encode(settings) { UserDefaults.standard.set(d, forKey: BackupSettings.key) }
        if demo { gate = BackupPolicy.gate(settings, conditions); return }
        if before.cellular && !settings.cellular { Task { await transfer.cancelCellular() } }
        if !settings.enabled { Task { await transfer.cancelAll() } }
        if settings.enabled && !before.enabled { startObserving() }
        schedule()
        kick()
    }

    public func pause(_ length: BackupPolicy.PauseLength) {
        update { $0.pausedUntil = BackupPolicy.pauseEnd(length) }
        Haptics.selection()
    }

    public func resume() {
        update { $0.pausedUntil = nil }
        Haptics.selection()
    }

    /// Turned on from the first-run sheet: everything, or only from today on.
    public func turnOn(everything: Bool) async {
        if !demo {
            access = await source.requestAccess()
        }
        update {
            $0.enabled = true
            $0.onboarded = true
            $0.startDate = everything ? nil : Calendar.current.startOfDay(for: Date())
        }
        Haptics.success()
    }

    /// On again, with the choices made the first time (the red card's "Turn on backup").
    public func turnBackOn() async {
        if !demo { access = await source.requestAccess() }
        update { $0.enabled = true }
        Haptics.success()
    }

    /// The red card's "Try again": forget what the server answered last and go now.
    public func retryNow() {
        guard !demo else { return }
        conditions.reachable = true
        conditions.serverFull = false
        conditions.hasLibrary = true
        conditions.signedIn = true
        problemAt = nil
        lastError = nil
        gate = BackupPolicy.gate(settings, conditions)
        kick()
    }

    public func requestAccess() async {
        access = demo ? .full : await source.requestAccess()
        kick()
    }

    func loadAlbums() {
        albums = source.albums().sorted { $0.title.localizedCaseInsensitiveCompare($1.title) == .orderedAscending }
    }

    // MARK: actions

    /// "Back up now": a pass right away, carried on in the background with the system's progress.
    public func backUpNow() {
        if demo { Haptics.success(); return }
        if settings.isPaused(at: Date()) { update { $0.pausedUntil = nil } }
        startContinued()
        kick()
    }

    public func retry(_ issue: BackupIssue) { Task { await fix(.retry, [issue]) } }

    public func retryAll() { Task { await fix(.retry, issues) } }

    /// Needs a look: one fix for these photos (BackupIssueKind.fixes says which make sense).
    public func fix(_ f: BackupFix, _ list: [BackupIssue]) async {
        let keys = list.map(\.id)
        func requeue(_ i: inout BackupStore.Item) {
            i.state = .queued; i.checked = true; i.attempts = 0; i.nextTry = 0; i.error = nil; i.serverAsset = nil
        }
        switch f {
        case .openPhotos:
            if let u = URL(string: "photos-redirect://") { await UIApplication.shared.open(u) }
            return
        case .resume:
            if !demo, let c = connection, let id = device?.id, let d = try? await c.makeAPI().updateBackupDevice(id, paused: false) {
                device = d
                conditions.serverPaused = false
            }
            if settings.isPaused(at: Date()) { update { $0.pausedUntil = nil } }
            for k in keys { store.update(k, requeue) }
        case .retry:
            for k in keys { store.update(k, requeue) }
        case .sendOriginal:
            for k in keys { store.update(k) { requeue(&$0); $0.original = true } }
        case .skip:
            for k in keys {
                store.clearChunks(for: k)
                cleanExports(k)
                store.update(k) { $0.state = .skipped; $0.ignored = true; $0.error = nil; $0.serverAsset = nil }
            }
        case .remove:
            for k in keys { store.clearChunks(for: k) }
            store.remove(keys)
        }
        Haptics.tap()
        if demo {
            let gone = Set(keys)
            if f == .skip { skippedByYou = issues.filter { gone.contains($0.id) } + skippedByYou }
            issues.removeAll { gone.contains($0.id) }
            counts.failed = issues.count
            return
        }
        recount()
        kick()
    }

    // MARK: deleted in Photos

    /// Ask Photos which photos this iPhone backed up were deleted there since (at most every 30 s
    /// unless forced). A photo restored in Photos counts as backed up again.
    public func refreshGone(force: Bool = false) async {
        guard !demo, let c = connection, let dev = store.string("device").flatMap(Int64.init) else { return }
        guard force || Date().timeIntervalSince(goneAt) > 30 else { return }
        goneAt = Date()
        var list = try? await c.makeAPI().backupGone(device: dev)
        if list == nil, await c.reconnect() { list = try? await c.makeAPI().backupGone(device: dev) }
        guard let list else { return }
        var map: [String: String] = [:]
        for g in list where map[g.key] == nil { map[g.key] = g.asset.map { "trash:\($0)" } ?? g.why }
        store.setGone(map)
        recount()
    }

    /// Deleted in Photos › Back up again: put back what is still in Photos' trash, send the rest again.
    public func backUpAgain(_ photos: [GonePhoto]) async {
        if demo { deletedInPhotos.removeAll { p in photos.contains(p) }; counts.gone = deletedInPhotos.count; Haptics.success(); return }
        let trashed = photos.compactMap(\.trashedAsset)
        if !trashed.isEmpty, let c = connection { _ = try? await c.makeAPI().restore(trashed) }
        for p in photos where p.trashedAsset == nil {
            store.update(p.id) { $0.gone = nil; $0.again = true; $0.state = .queued; $0.checked = true; $0.attempts = 0; $0.nextTry = 0; $0.error = nil; $0.serverAsset = nil }
        }
        Haptics.success()
        await refreshGone(force: true)
        recount()
        kick()
    }

    /// Deleted in Photos › Delete from iPhone too (iOS asks first; Recently Deleted keeps them 30 days).
    /// Returns false when nothing was deleted (cancelled in iOS's prompt).
    @discardableResult
    public func deleteFromPhone(_ photos: [GonePhoto]) async -> Bool {
        if demo { deletedInPhotos.removeAll { p in photos.contains(p) }; counts.gone = deletedInPhotos.count; Haptics.success(); return true }
        let keys = photos.map(\.id)
        do { try await source.delete(keys) } catch { return false }
        store.remove(keys)
        Haptics.success()
        recount()
        FreeUpSpace.shared.refreshEstimate(force: true)
        return true
    }

    /// Skipped by you: back into the backup.
    public func backUpAgain(_ issue: BackupIssue) {
        if demo { skippedByYou.removeAll { $0.id == issue.id }; Haptics.tap(); return }
        store.update(issue.id) { $0.ignored = false; $0.state = .queued; $0.checked = true; $0.attempts = 0; $0.nextTry = 0; $0.error = nil }
        Haptics.tap()
        recount()
        kick()
    }

    /// Ask the NAS again about every photo (nothing is sent twice: it knows what it has).
    public func recheck() {
        guard !demo else { return }
        store.resetChecks()
        store.setValue(nil, "token")
        recount()
        kick()
    }

    /// Forget this iPhone on Photos: unfinished uploads stop; what is on the NAS stays.
    public func forgetDevice() async {
        guard !demo, let c = connection, let id = device?.id else { return }
        await transfer.cancelAll()
        try? await c.makeAPI().forgetBackupDevice(id)
        store.forgetAll()
        device = nil
        update { $0.enabled = false }
        recount()
    }

    /// Signed out of OwnWing: the next person on this phone starts their own backup, into their own
    /// library, from scratch (backup off, nothing remembered from the last person's library). What is
    /// on the NAS stays.
    public func signedOut() async {
        guard !demo else { return }
        await transfer.cancelAll()
        store.forgetAll()
        device = nil
        lastBackup = nil
        lastError = nil
        conditions.signedIn = true
        update { $0 = BackupSettings() }
        recount()
    }

    public func rename(_ name: String) async {
        let n = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !n.isEmpty, !demo, let c = connection, let id = device?.id else { return }
        if let d = try? await c.makeAPI().updateBackupDevice(id, name: n) { device = d }
    }

    // MARK: conditions

    private func networkChanged(_ path: NWPath) {
        let was = conditions.network
        if path.status != .satisfied { conditions.network = .none }
        else if path.usesInterfaceType(.wifi) || path.usesInterfaceType(.wiredEthernet) { conditions.network = .wifi }
        else if path.usesInterfaceType(.cellular) { conditions.network = .cellular }
        else { conditions.network = .other }
        conditions.constrained = path.isConstrained
        if was != conditions.network { conditions.reachable = true }
        kick(after: 1)
    }

    private func refreshConditions() {
        conditions.lowPower = ProcessInfo.processInfo.isLowPowerModeEnabled
        let b = UIDevice.current.batteryState
        conditions.charging = b == .charging || b == .full || b == .unknown
        access = source.access()
        conditions.photoAccess = access.canRead
    }

    func recount() {
        if demo { return }
        counts = store.counts()
        issues = store.inState(.failed, limit: 500).map { BackupIssue(id: $0.key, name: $0.name ?? t("ios.photos.photo", "Photo"), reason: $0.error ?? t("ios.photos.did_not_go_through", "It did not go through."), attempts: $0.attempts, nextTry: Date(timeIntervalSince1970: $0.nextTry)) }
        deletedInPhotos = store.goneItems(limit: 2_000).map { GonePhoto(id: $0.key, name: $0.name ?? t("ios.photos.photo", "Photo"), why: $0.gone ?? "deleted") }
        skippedByYou = store.ignoredItems().map { BackupIssue(id: $0.key, name: $0.name ?? t("ios.photos.photo", "Photo"), reason: t("ios.photos.left_out_by_you", "Left out by you"), attempts: $0.attempts, nextTry: .distantPast) }
        gate = BackupPolicy.gate(settings, conditions)
    }

    // MARK: passes

    /// A pass soon (several triggers close together make one).
    public func kick(after seconds: Double = 0.3) {
        guard !demo else { return }
        kickTask?.cancel()
        kickTask = Task { [weak self] in
            try? await Task.sleep(for: .seconds(seconds))
            guard !Task.isCancelled else { return }
            await self?.pass()
        }
    }

    /// The app came to the foreground.
    public func foreground() {
        guard !demo else { return }
        conditions.reachable = true
        kick(after: 1)
    }

    /// One pass. Returns true when it should go on (photos still due and nothing stops it).
    @discardableResult
    func pass() async -> Bool {
        guard !demo, !running, let c = connection else { return false }
        // "unreachable", "full" and "signed out" are only what was answered last time: ask again after 5 minutes
        if let t = problemAt, Date().timeIntervalSince(t) > 300 {
            conditions.reachable = true
            conditions.serverFull = false
            conditions.hasLibrary = true
            conditions.signedIn = true
            problemAt = nil
        }
        refreshConditions()
        gate = BackupPolicy.gate(settings, conditions)
        guard gate.canRun else { recount(); await report(c.makeAPI()); return false }
        running = true
        defer { running = false; currentName = nil; currentKey = nil; recount() }
        var api = c.makeAPI()
        var more = false
        for attempt in 0..<2 {
            do {
                try await prepareDevice(api)
                if conditions.serverPaused { gate = .pausedInPhotos; break }
                discover()
                try await checkQueued(api)
                try await followUploads(api)
                more = try await sendDue(api)
                conditions.reachable = true
                lastError = nil
                await refreshGone()
                break
            } catch let e as APIError {
                // never quiet: what stopped the pass is what the backup card says
                lastError = e.localizedDescription
                switch e {
                case .unauthorized:
                    // Photos refused the session (it ended, or OwnWing's address and issuer changed):
                    // connect again through OwnWing once; the app signs the phone out if OwnWing refuses too
                    if attempt == 0, await c.reconnect() { api = c.makeAPI(); lastError = nil; continue }
                    conditions.signedIn = false
                    lastError = t("ios.photos.alert.signed_out", "Your session with Photos ended. Sign in again to keep backing up.")
                    problemAt = Date()
                case .transport:
                    conditions.reachable = false
                    problemAt = Date()
                case .server(let status, _) where status == 403:
                    // behind the gateway: this person has no library of their own to back up to
                    conditions.hasLibrary = false
                    problemAt = Date()
                case .server(let status, _) where status == 507:
                    conditions.serverFull = true
                    problemAt = Date()
                default: break
                }
                break
            } catch is CancellationError {
                break
            } catch {
                lastError = error.localizedDescription
                break
            }
        }
        recount()
        await report(api)
        if counts.pending == 0, counts.done > 0, lastError == nil { backedUp() }
        return more && gate.canRun
    }

    /// Passes until nothing is due, the conditions stop it, or time is up (background tasks).
    func passes(until deadline: Date, progress: ((Int, Int) -> Void)? = nil) async {
        let startPending = max(counts.pending, 1)
        while Date() < deadline, !Task.isCancelled {
            let more = await pass()
            progress?(startPending - counts.pending, startPending)
            let flying = await transfer.inFlight()
            if !more && flying == 0 { break }
            try? await Task.sleep(for: .seconds(flying > 0 ? 3 : 1))
        }
    }

    private func prepareDevice(_ api: PhotosAPI) async throws {
        let ov = try await api.backupOverview()
        chunkSize = ov.chunk_size
        destination = ov.destination
        sorterMode = ov.sorter_mode
        conditions.serverFull = ov.storage.free < ov.storage.floor
        if conditions.serverFull { problemAt = Date() }
        let installID = PhotosBackup.installID()
        let known = store.string("device").flatMap(Int64.init), since = store.string("device_since").flatMap(Int64.init)
        if let known, let d = ov.devices.first(where: { $0.id == known && (since == nil || $0.created == since) }) {
            device = d
        } else {
            let d = try await api.registerBackupDevice(installID: installID, name: UIDevice.current.name, model: PhotosBackup.modelIdentifier())
            // a server that doesn't know this iPhone any more (new, or put back from a backup) is asked about every photo again
            if known != nil { store.resetChecks(); recount() }
            store.setString(String(d.id), "device")
            device = d
        }
        if let created = device?.created { store.setString(String(created), "device_since") }
        conditions.serverPaused = device?.paused ?? false
    }

    /// The same id after a reinstall (kept in the keychain), so the NAS knows it is the same phone.
    static func installID() -> String {
        let k = KeychainCredentialStore()
        if case .bearer(let id) = k.load("photos.backup.install") { return id }
        let id = UUID().uuidString.lowercased()
        k.save(.bearer(id), for: "photos.backup.install")
        return id
    }

    static func modelIdentifier() -> String {
        var u = utsname()
        uname(&u)
        return withUnsafeBytes(of: &u.machine) { p in String(decoding: p.prefix { $0 != 0 }, as: UTF8.self) }
    }

    private var scope: String {
        "\(settings.photos)|\(settings.videos)|\(settings.startDate?.timeIntervalSince1970 ?? 0)|\(settings.albums.sorted().joined(separator: ","))"
    }

    /// What is new since the last pass: the change token's inserted and updated photos, or the
    /// whole library (first pass, a token too old, or the settings changed what is in scope).
    private func discover() {
        let inAlbums = source.keys(inAlbums: settings.albums)
        if store.string("scope") == scope, let changes = source.changes(since: store.value("token")) {
            let fresh = source.assets(changes.changed).filter { BackupPlanner.wants($0, settings) && (inAlbums?.contains($0.key) ?? true) }
            // a photo edited after it was backed up is not sent again (its first version is on the NAS)
            store.add(fresh.map { (key: $0.key, kind: $0.kind.rawValue, created: $0.created) })
            store.remove(changes.deleted)
            store.setValue(changes.token, "token")
            return
        }
        let token = source.currentToken()
        let all = source.all(settings).filter { inAlbums?.contains($0.key) ?? true }
        store.add(all.map { (key: $0.key, kind: $0.kind.rawValue, created: $0.created) })
        // out of scope now (start date, albums, kinds): skipped, not forgotten
        let keep = Set(all.map(\.key))
        for state in [BackupItemState.queued, .failed] {
            for i in store.inState(state) where !keep.contains(i.key) { store.update(i.key) { $0.state = .skipped } }
        }
        // back in scope, unless the person left it out
        for i in store.inState(.skipped) where keep.contains(i.key) && !i.ignored { store.update(i.key) { $0.state = .queued } }
        store.setValue(token, "token")
        store.setString(scope, "scope")
    }

    /// Ask the NAS about queued photos, 200 at a time: no bytes leave the phone for what it has.
    private func checkQueued(_ api: PhotosAPI) async throws {
        guard let dev = device?.id else { return }
        while true {
            let batch = store.unchecked(limit: 200)
            if batch.isEmpty { return }
            let assets = source.assets(batch.map(\.key))
            let byKey = Dictionary(assets.map { ($0.key, $0) }, uniquingKeysWith: { a, _ in a })
            let items: [BackupCheckItem] = assets.map { a in
                BackupCheckItem(key: a.key, name: a.name, taken: a.created.map { BackupPlanner.localSeconds($0).seconds },
                                w: a.pixelWidth, h: a.pixelHeight, kind: a.kind.rawValue)
            }
            let answers = items.isEmpty ? [:] : try await api.checkBackup(device: dev, items: items)
            for i in batch {
                guard let a = byKey[i.key] else { store.remove([i.key]); continue }
                store.update(i.key) {
                    $0.checked = true
                    $0.name = a.name
                    switch answers[i.key] {
                    case .have: $0.state = .done
                    case .likely: $0.state = .done; $0.matched = true
                    default: break
                    }
                }
            }
            recount()
        }
    }

    /// Photos the server is checking or still receiving: done, failed, or more chunks to cut.
    private func followUploads(_ api: PhotosAPI) async throws {
        for i in store.inState(.verifying) + store.inState(.uploading) {
            guard let id = i.serverAsset else { store.update(i.key) { $0.state = .queued }; continue }
            let st = try await api.backupAsset(id)
            if st.isBackedUp {
                finish(i.key)
            } else if st.isFailed {
                fail(i.key, st.error ?? "Your server refused it.")
            } else if i.state == .uploading || st.resources.contains(where: { !$0.missing.isEmpty }) {
                try await topUp(i, st, api)
            }
        }
    }

    private func finish(_ key: String) {
        store.clearChunks(for: key)
        cleanExports(key)
        store.update(key) { $0.state = .done; $0.error = nil; $0.again = false; $0.gone = nil }
        backedUp()
    }

    private func fail(_ key: String, _ why: String) {
        store.clearChunks(for: key)
        cleanExports(key)
        store.update(key) {
            $0.state = .failed
            $0.attempts += 1
            $0.nextTry = Date().addingTimeInterval(BackupRetry.delay(afterAttempt: $0.attempts)).timeIntervalSince1970
            $0.error = why
            $0.serverAsset = nil
        }
        if issues.count < counts.failed + 1 { Haptics.warning() }
    }

    /// Start photos that are due, newest first, until enough are in flight.
    private func sendDue(_ api: PhotosAPI) async throws -> Bool {
        while true {
            refreshConditions()
            gate = BackupPolicy.gate(settings, conditions)
            guard case .go(let cellular, let videosToo) = gate else { return false }
            if store.inState(.uploading).count >= PhotosBackup.maxInFlight { return true }
            let due = store.due(limit: 20)
            guard let item = due.first(where: { videosToo || $0.kind != "video" }) else { return !due.isEmpty }
            do {
                try await send(item, api, cellular: cellular)
            } catch let e as APIError {
                if case .server(let status, let m) = e, !BackupRetry.isTransient(status: status), status != 507 { fail(item.key, m); continue }
                throw e
            } catch let e as BackupFailure {
                fail(item.key, e.localizedDescription)
            } catch {
                fail(item.key, error.localizedDescription)
            }
        }
    }

    /// The settings one photo is sent with: the original when the person asked for it on Needs a look.
    private func sending(_ item: BackupStore.Item) -> BackupSettings {
        var s = settings
        if item.original { s.edits = .original }
        return s
    }

    private func exportURL(_ key: String, _ role: BackupRole, _ name: String) -> URL {
        let safe = key.replacingOccurrences(of: "/", with: "_")
        let ext = (name as NSString).pathExtension
        return store.staging.appendingPathComponent("export-\(safe)-\(role.rawValue).\(ext)")
    }

    private func cleanExports(_ key: String) {
        let safe = key.replacingOccurrences(of: "/", with: "_")
        let dir = store.staging
        for f in (try? FileManager.default.contentsOfDirectory(atPath: dir.path)) ?? [] where f.hasPrefix("export-\(safe)-") {
            try? FileManager.default.removeItem(at: dir.appendingPathComponent(f))
        }
    }

    /// One photo: export its files, hash them, send the manifest, queue its chunks.
    private func send(_ item: BackupStore.Item, _ api: PhotosAPI, cellular: Bool) async throws {
        guard let dev = device?.id else { return }
        guard let a = source.assets([item.key]).first else { store.remove([item.key]); return }
        guard BackupPlanner.wants(a, settings) else { store.update(item.key) { $0.state = .skipped }; return }
        let picks = BackupPlanner.picks(a, sending(item))
        guard !picks.isEmpty else { throw BackupFailure.server("Nothing in this item can be backed up.") }
        currentName = a.name
        currentKey = a.key
        var resources: [BackupResource] = []
        for p in picks {
            let url = exportURL(a.key, p.role, p.name)
            try await source.export(a.key, p.resource, to: url, network: true)
            let (hex, size) = try await Task.detached(priority: .utility) { try BackupTransfer.sha256(of: url) }.value
            resources.append(BackupResource(role: p.role, name: p.name, size: size, sha256: hex))
            // Free up space reads it later: no need to read the file twice while it is unchanged
            store.setHash(a.key, p.resource, FileHash(size: size, sha256: hex, modified: a.modified))
        }
        let when = a.created.map { BackupPlanner.localSeconds($0) }
        let manifest = BackupManifest(device: dev, key: a.key, taken: when?.seconds, tz: when?.offsetMinutes, lat: a.lat, lon: a.lon,
                                      favorite: a.favorite, resources: resources, again: item.again ? true : nil)
        let st = try await api.beginBackup(manifest)
        store.update(a.key) {
            $0.bytes = resources.reduce(0) { $0 + $1.size }
            $0.serverAsset = st.id
            $0.name = a.name
            $0.state = st.isBackedUp ? .done : .uploading
        }
        if st.isBackedUp { finish(a.key); return }
        try await topUp(store.item(a.key)!, st, api, cellular: cellular)
    }

    /// Cut and queue the chunks the server still needs, a window at a time per file; files that
    /// went away meanwhile are exported again (and must hash the same).
    private func topUp(_ item: BackupStore.Item, _ st: BackupAssetState, _ api: PhotosAPI, cellular: Bool? = nil) async throws {
        let onCell = cellular ?? (conditions.network == .cellular)
        let rows = store.chunks(for: item.key)
        // chunks cut before but not on their way (offline, cancelled): queue them again
        for r in rows where r.state == "queued" {
            let f = store.staging.appendingPathComponent(r.file)
            guard FileManager.default.fileExists(atPath: f.path) else { continue }
            let sha = try BackupTransfer.sha256Bytes(of: f)
            transfer.enqueue(await api.chunkRequest(upload: r.upload, index: r.index, sha256: sha), file: f, chunk: r, cellular: onCell)
        }
        let known = Set(rows.filter { $0.state != "done" }.map { "\($0.upload)/\($0.index)" })
        var allCut = true
        for res in st.resources {
            let todo = res.missing.filter { !known.contains("\(res.upload)/\($0)") }
            if todo.isEmpty { continue }
            let src = exportURL(item.key, res.role, res.name)
            if !FileManager.default.fileExists(atPath: src.path) {
                guard let a = source.assets([item.key]).first, let pick = BackupPlanner.picks(a, sending(item)).first(where: { $0.role == res.role }) else { throw BackupFailure.gone }
                try await source.export(item.key, pick.resource, to: src, network: true)
            }
            let inFlight = rows.filter { $0.upload == res.upload && $0.state != "done" }.count
            let room = max(0, PhotosBackup.window - inFlight)
            for idx in todo.prefix(room) {
                let file = "chunk-\(res.upload)-\(idx)"
                let dest = store.staging.appendingPathComponent(file)
                let sha = try await Task.detached(priority: .utility) { try BackupTransfer.cut(src, index: idx, chunkSize: res.chunk_size, size: res.size, to: dest) }.value
                let chunk = BackupStore.Chunk(upload: res.upload, index: idx, key: item.key, file: file, state: "queued")
                store.addChunk(chunk)
                transfer.enqueue(await api.chunkRequest(upload: res.upload, index: idx, sha256: sha), file: dest, chunk: chunk, cellular: onCell)
            }
            if todo.count > room { allCut = false }
        }
        if allCut { cleanExports(item.key) }
        if st.resources.allSatisfy({ $0.missing.isEmpty }) { store.update(item.key) { $0.state = .verifying } }
    }

    /// Tell Photos where this phone stands (the web's Backup page shows it); Photos answers whether it
    /// paused this phone.
    private func report(_ api: PhotosAPI) async {
        guard !demo, let id = device?.id else { return }
        let state: String = running ? "uploading" : (gate.canRun ? (counts.pending > 0 ? "waiting" : "idle") : gateCode)
        let r = BackupReport(state: state, pending: counts.pending, pending_bytes: counts.pendingBytes, issues: counts.failed, current: currentName)
        if let paused = try? await api.reportBackup(id, r) { conditions.serverPaused = paused }
    }

    private var gateCode: String {
        switch gate {
        case .go: return "uploading"
        case .off: return "off"
        case .noAccess: return "no_access"
        case .signedOut: return "signed_out"
        case .noLibrary: return "no_library"
        case .paused: return "paused"
        case .pausedInPhotos: return "paused_in_photos"
        case .offline: return "offline"
        case .waitingForWiFi: return "waiting_for_wifi"
        case .lowDataMode: return "low_data"
        case .lowPowerMode: return "low_power"
        case .waitingForPower: return "waiting_for_power"
        case .unreachable: return "unreachable"
        case .serverFull: return "nas_full"
        }
    }

    // MARK: background tasks

    /// Ask iOS for time later: a processing task (network; power when "only while charging") and a
    /// quick refresh to notice new photos.
    func schedule() {
        guard !demo else { return }
        BGTaskScheduler.shared.cancel(taskRequestWithIdentifier: PhotosBackup.processingID)
        BGTaskScheduler.shared.cancel(taskRequestWithIdentifier: PhotosBackup.refreshID)
        guard settings.enabled else { return }
        let p = BGProcessingTaskRequest(identifier: PhotosBackup.processingID)
        p.requiresNetworkConnectivity = true
        p.requiresExternalPower = settings.chargingOnly
        p.earliestBeginDate = Date().addingTimeInterval(15 * 60)
        try? BGTaskScheduler.shared.submit(p)
        let r = BGAppRefreshTaskRequest(identifier: PhotosBackup.refreshID)
        r.earliestBeginDate = Date().addingTimeInterval(30 * 60)
        try? BGTaskScheduler.shared.submit(r)
    }

    private func handle(_ task: BGTask) {
        schedule()
        conditions.reachable = true
        conditions.serverFull = false
        let budget: TimeInterval = task is BGProcessingTask ? 20 * 60 : 25
        let work = Task { @MainActor in
            await passes(until: Date().addingTimeInterval(budget))
            task.setTaskCompleted(success: true)
        }
        task.expirationHandler = { work.cancel() }
    }

    /// "Back up now" continues when the app is left, with the system's progress (iOS 26).
    private func startContinued() {
        let id = "\(PhotosBackup.nowID).\(Int(Date().timeIntervalSince1970))"
        BGTaskScheduler.shared.register(forTaskWithIdentifier: id, using: nil) { task in
            Task { @MainActor in PhotosBackup.shared.handleContinued(task) }
        }
        let left = counts.pending
        let req = BGContinuedProcessingTaskRequest(identifier: id, title: t("ios.photos.backing_up_to_ownwing_photos", "Backing up to OwnWing Photos"), subtitle: t("ios.photos.photos_left", "{n, plural, one {# photo left} other {# photos left}}", ["n": left]))
        req.strategy = .fail
        try? BGTaskScheduler.shared.submit(req)
    }

    private func handleContinued(_ task: BGTask) {
        guard let ct = task as? BGContinuedProcessingTask else { task.setTaskCompleted(success: false); return }
        continued = ct
        conditions.reachable = true
        conditions.serverFull = false
        ct.progress.totalUnitCount = Int64(max(counts.pending, 1))
        let work = Task { @MainActor in
            await passes(until: Date().addingTimeInterval(3600)) { done, total in
                ct.progress.totalUnitCount = Int64(total)
                ct.progress.completedUnitCount = Int64(max(0, done))
                let left = max(0, total - done)
                ct.updateTitle(t("ios.photos.backing_up_to_ownwing_photos", "Backing up to OwnWing Photos"), subtitle: t("ios.photos.photos_left", "{n, plural, one {# photo left} other {# photos left}}", ["n": left]))
            }
            if counts.pending == 0 { Haptics.success() }
            ct.setTaskCompleted(success: true)
            continued = nil
        }
        ct.expirationHandler = { work.cancel() }
    }

    // MARK: photo library changes

    private func startObserving() {
        guard observer == nil, !demo, access.canRead else { return }
        observer = LibraryObserver { Task { @MainActor in PhotosBackup.shared.kick(after: 5) } }
    }

    // MARK: on this iPhone

    func thumbnail(_ key: String, side: CGFloat) async -> UIImage? { await source.thumbnail(key, side: side) }

    /// The newest photos on the phone with their backup state (the "On this iPhone" grid).
    func recent(limit: Int) -> [(key: String, state: BackupItemState?, gone: Bool)] {
        var s = BackupSettings()
        s.photos = true
        s.videos = true
        let keys = Array(source.all(s).prefix(limit).map(\.key))
        let states = demo ? DemoPhotoSource.states(keys) : store.states(keys)
        let gone = demo ? Set(deletedInPhotos.map(\.id)) : store.goneKeys(keys)
        return keys.map { ($0, states[$0], gone.contains($0)) }
    }

    // MARK: demo

    private func loadDemo(_ mode: String) {
        if mode != "1" {
            access = .full
            conditions = BackupConditions()
            if mode == "failing" {
                // on, but the server refused this phone's session: the red card, with what went wrong
                conditions.signedIn = false
                counts = BackupCounts(done: 12_402, pending: 41, pendingBytes: 184_549_376, failed: 0, gone: 0)
                lastBackup = Date().addingTimeInterval(-3 * 86400)
                lastError = t("ios.photos.alert.signed_out", "Your session with Photos ended. Sign in again to keep backing up.")
            }
            gate = BackupPolicy.gate(settings, conditions)
            destination = "Camera Uploads"
            sorterMode = "active"
            return
        }
        counts = BackupCounts(done: 12_402, pending: 312, pendingBytes: 1_288_490_188, failed: 4, gone: 3)
        deletedInPhotos = [
            GonePhoto(id: "demo-9", name: "IMG_8991.HEIC", why: "trash:4211"),
            GonePhoto(id: "demo-13", name: "IMG_8987.HEIC", why: "deleted"),
            GonePhoto(id: "demo-22", name: "IMG_8978.MOV", why: "deleted"),
        ]
        issues = [
            BackupIssue(id: "demo-1", name: "IMG_8812.MOV", reason: "Only in iCloud; it downloads when Wi-Fi allows.", attempts: 2, nextTry: Date().addingTimeInterval(600)),
            BackupIssue(id: "demo-2", name: "IMG_8790.HEIC", reason: "Your server was busy; it tries again by itself.", attempts: 1, nextTry: Date().addingTimeInterval(120)),
            BackupIssue(id: "demo-3", name: "IMG_8655.HEIC", reason: "IMG_8655.jpg is not the photo or video its name says", attempts: 3, nextTry: Date().addingTimeInterval(3600)),
            BackupIssue(id: "demo-4", name: "IMG_8601.MOV", reason: "This photo is no longer on the iPhone.", attempts: 1, nextTry: Date().addingTimeInterval(30)),
        ]
        access = .full
        conditions = BackupConditions()
        gate = BackupPolicy.gate(settings, conditions)
        running = true
        currentName = "IMG_9002.HEIC"
        currentKey = "demo-current"
        lastBackup = Date().addingTimeInterval(-120)
        destination = "Camera Uploads"
        sorterMode = "active"
        device = try? JSONDecoder().decode(BackupDevice.self, from: Data("""
        {"id":1,"name":"Test iPhone","folder":"Camera Uploads/Test iPhone","model":"iPhone18,1","created":0,"last_seen":0,"paused":false,
         "report":null,"report_at":null,"backed_up":12402,"bytes":0,"last_backup":null,"in_flight":3,"failed":2}
        """.utf8))
        albums = source.albums()
    }
}

/// A photo this iPhone backed up that was deleted in Photos since.
public struct GonePhoto: Identifiable, Hashable, Sendable {
    public let id: String
    public let name: String
    /// "trash:<asset id>", "deleted" or "missing"
    public let why: String
    /// Still in Photos' trash: the library photo to restore.
    public var trashedAsset: UInt32? { why.hasPrefix("trash:") ? UInt32(why.dropFirst(6)) : nil }
    public var inTrash: Bool { why.hasPrefix("trash") }
}

/// One photo that did not go through, with why and when it tries again.
public struct BackupIssue: Identifiable, Hashable, Sendable {
    public let id: String
    public let name: String
    public let reason: String
    public let attempts: Int
    public let nextTry: Date
    /// What went wrong, grouped by what fixes it.
    public var kind: BackupIssueKind { BackupIssueKind.of(reason) }
}

/// Tells the backup when the photo library changes while the app runs.
final class LibraryObserver: NSObject, PHPhotoLibraryChangeObserver, @unchecked Sendable {
    let changed: @Sendable () -> Void
    init(_ changed: @escaping @Sendable () -> Void) {
        self.changed = changed
        super.init()
        PHPhotoLibrary.shared().register(self)
    }
    deinit { PHPhotoLibrary.shared().unregisterChangeObserver(self) }
    func photoLibraryDidChange(_ changeInstance: PHChange) { changed() }
}

/// Fixed photos for demo mode (UI tests): no permission prompt, no PhotoKit.
final class DemoPhotoSource: PhotoSourcing, @unchecked Sendable {
    func access() -> BackupAccess { .full }
    func requestAccess() async -> BackupAccess { .full }
    func all(_ s: BackupSettings) -> [LocalAsset] {
        (0..<60).map { LocalAsset(key: "demo-\($0)", kind: $0 % 9 == 4 ? .video : .photo, created: Date().addingTimeInterval(Double(-$0) * 3600), resources: [.photo: "IMG_\(9000 - $0).HEIC"]) }
    }
    func changes(since token: Data?) -> (changed: [String], deleted: [String], token: Data?)? { ([], [], nil) }
    func currentToken() -> Data? { nil }
    func assets(_ keys: [String]) -> [LocalAsset] { all(BackupSettings()).filter { keys.contains($0.key) } }
    func albums() -> [BackupAlbum] {
        [BackupAlbum(id: "a1", title: t("ios.photos.favorites", "Favorites"), count: 214), BackupAlbum(id: "a2", title: t("ios.photos.recents", "Recents"), count: 12_714),
         BackupAlbum(id: "a3", title: t("ios.photos.cat.screenshots", "Screenshots"), count: 902), BackupAlbum(id: "a4", title: t("ios.photos.trip_to_rabat", "Trip to Rabat"), count: 88)]
    }
    func keys(inAlbums ids: [String]) -> Set<String>? { nil }
    func export(_ key: String, _ resource: LocalAsset.Resource, to url: URL, network: Bool) async throws {}
    func hash(_ key: String, _ resource: LocalAsset.Resource, network: Bool) async throws -> (hex: String, size: Int64) { (String(repeating: "0", count: 64), 1) }
    func delete(_ keys: [String]) async throws {}
    /// Soft colour fields instead of photos, so screenshots read as a library.
    func thumbnail(_ key: String, side: CGFloat) async -> UIImage? {
        let n = Int(key.split(separator: "-").last ?? "0") ?? 0
        let hues: [CGFloat] = [0.08, 0.55, 0.12, 0.33, 0.62, 0.02, 0.45, 0.14, 0.7, 0.28]
        let hue = hues[n % hues.count]
        let size = CGSize(width: side * 2, height: side * 2)
        return UIGraphicsImageRenderer(size: size).image { ctx in
            let top = UIColor(hue: hue, saturation: 0.35, brightness: 0.92, alpha: 1).cgColor
            let bottom = UIColor(hue: hue + 0.04, saturation: 0.55, brightness: 0.62, alpha: 1).cgColor
            let g = CGGradient(colorsSpace: CGColorSpaceCreateDeviceRGB(), colors: [top, bottom] as CFArray, locations: [0, 1])!
            ctx.cgContext.drawLinearGradient(g, start: .zero, end: CGPoint(x: size.width * 0.3, y: size.height), options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
        }
    }
    static func states(_ keys: [String]) -> [String: BackupItemState] {
        Dictionary(uniqueKeysWithValues: keys.enumerated().map { i, k in (k, i < 4 ? .uploading : i == 7 ? .failed : .done) })
    }
}
