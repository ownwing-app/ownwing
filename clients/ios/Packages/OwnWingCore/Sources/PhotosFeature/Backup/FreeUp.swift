#if os(iOS)
import Foundation
import Observation
import Photos
import OwnWingCore
import OwnWingUI
import PhotosCore

/// Free up space (docs/decisions/0006-phone-backup.md § Free up space): delete from this iPhone, in
/// one go, the photos and videos the NAS already holds. The rules are `FreeUpRules` (PhotosCore).
///
/// 1. **Estimate** (the floating button): the phone's own record (backed up) and the person's
///    choices only. Cheap, a guess; it never decides anything.
/// 2. **Check** (the sheet opens): every file backup sends for each photo is read from the phone
///    and hashed (cached per photo version), and the NAS is asked whether it holds each one now.
/// 3. **Delete** (the big button): the same again on the photos as they are at that moment, then
///    `PHAssetChangeRequest.deleteAssets` for what still passes. iOS asks too; Recently Deleted
///    keeps them 30 days.
@MainActor @Observable
public final class FreeUpSpace {
    public static let shared = FreeUpSpace()
    /// The trash: the button, the row and the sheet (the owner's choice, 2026-11-30).
    static let symbol = "trash"

    enum Phase: Equatable {
        case idle
        /// Reading files on the phone and asking the NAS.
        case checking(done: Int, total: Int)
        case ready
        case deleting
        case finished(count: Int, bytes: Int64)
        case failed(String)
        /// This app has never backed up (a fresh install): nothing can be confirmed yet.
        case notBackedUp
    }

    /// Whether this app has backed up at all (its device is registered with the library).
    var hasBackedUp: Bool { backup.store.string("device") != nil }

    /// The button's number: from the phone's record only (nothing is deleted on its strength).
    private(set) var estimate = FreeUpPlan()
    private(set) var phase: Phase = .idle
    /// What the NAS confirmed: this is what the big button deletes (after one more check).
    private(set) var plan = FreeUpPlan()
    var presenting = false
    var options: FreeUpOptions {
        didSet {
            guard options != oldValue else { return }
            if let d = try? JSONEncoder().encode(options) { UserDefaults.standard.set(d, forKey: FreeUpOptions.key) }
            replan()
            refreshEstimate(force: true)
        }
    }
    /// "Hide until more is backed up": the button stays away until more than this can be freed.
    private(set) var hiddenBelow: Int64

    @ObservationIgnored private var checked: [FreeUpCandidate] = []
    @ObservationIgnored private var held: [String: [Bool]] = [:]
    @ObservationIgnored private var estimateTask: Task<Void, Never>?
    @ObservationIgnored private var estimatedAt = Date.distantPast
    @ObservationIgnored private var trailing: Task<Void, Never>?
    /// Recounts are at most this far apart while photos are being backed up.
    static let recount: TimeInterval = 2
    @ObservationIgnored private var work: Task<Void, Never>?
    /// Photos the last check found the NAS doesn't hold (not catalogued yet, only in iCloud, a
    /// copy from before): left out of the button's count for a while, so the button doesn't offer
    /// what a check just said it can't free.
    @ObservationIgnored private var unconfirmed: [String: Date] = [:]
    static let unconfirmedFor: TimeInterval = 3600

    /// (a new key: the old one hid the button until 1 GB more was backed up)
    static let hiddenKey = "photos.freeup.hidden-at"
    /// Files read at once.
    static let parallel = 4

    private var backup: PhotosBackup { .shared }

    private init() {
        options = UserDefaults.standard.data(forKey: FreeUpOptions.key).flatMap { try? JSONDecoder().decode(FreeUpOptions.self, from: $0) } ?? FreeUpOptions()
        hiddenBelow = Int64(UserDefaults.standard.integer(forKey: FreeUpSpace.hiddenKey))
    }

    // MARK: the button

    var showsButton: Bool {
        // as soon as anything backed up is still on the phone (owner's choice, 2026-11-30: no minimum)
        estimate.count > 0 && estimate.bytes > hiddenBelow && backup.access.canRead && !presenting
    }

    func hideForNow() {
        hiddenBelow = estimate.bytes
        UserDefaults.standard.set(Int(hiddenBelow), forKey: FreeUpSpace.hiddenKey)
        Haptics.tap()
    }

    func open() {
        presenting = true
        Haptics.tap()
        check()
    }

    /// Recount what could go, from the phone's record (backed up) and the choices; at most every
    /// `recount` seconds unless forced. A call inside that window isn't dropped: one more recount
    /// runs when it ends, so the button grows as the last photos of a backup land (not only the
    /// next time Photos opens).
    func refreshEstimate(force: Bool = false) {
        if backup.demo { estimate = backup.counts.done > 0 ? FreeUpSpace.demoPlan : FreeUpPlan(); return }
        let wait = FreeUpSpace.recount - Date().timeIntervalSince(estimatedAt)
        if !force && wait > 0 {
            guard trailing == nil else { return }
            trailing = Task { [weak self] in
                try? await Task.sleep(for: .seconds(wait))
                guard !Task.isCancelled else { return }
                self?.trailing = nil
                self?.refreshEstimate(force: true)
            }
            return
        }
        trailing?.cancel()
        trailing = nil
        guard backup.access.canRead else { estimate = FreeUpPlan(); return }
        estimatedAt = Date()
        let store = backup.store, source = backup.source, s = backup.settings, o = options
        estimateTask?.cancel()
        estimateTask = Task { [weak self] in
            // photos deleted in Photos never count (throttled with the backup's own refresh)
            await self?.backup.refreshGone()
            let cs = await Task.detached(priority: .utility) { FreeUpSpace.backedUp(store: store, source: source, s) }.value
            guard !Task.isCancelled, let self else { return }
            self.estimate = FreeUpRules.estimate(self.counted(cs), s, o)
        }
    }

    /// Without what a check just found the NAS doesn't hold (for an hour).
    private func counted(_ cs: [FreeUpCandidate]) -> [FreeUpCandidate] {
        let now = Date()
        unconfirmed = unconfirmed.filter { now.timeIntervalSince($0.value) < FreeUpSpace.unconfirmedFor }
        return unconfirmed.isEmpty ? cs : cs.filter { unconfirmed[$0.asset.key] == nil }
    }

    /// Photos the phone's record says are backed up, as PhotoKit has them now (newest first), and
    /// those deleted in Photos since (marked: they stay, and the sheet says why).
    nonisolated static func backedUp(store: BackupStore, source: PhotoSourcing, _ s: BackupSettings) -> [FreeUpCandidate] {
        let keys = store.inState(.done, limit: 500_000).map(\.key)
        let gone = Set(store.goneItems().map(\.key))
        var out: [FreeUpCandidate] = []
        out.reserveCapacity(keys.count)
        for start in stride(from: 0, to: keys.count, by: 500) {
            for a in source.assets(Array(keys[start..<min(start + 500, keys.count)])) {
                let deleted = gone.contains(a.key)
                if deleted || FreeUpRules.prefilter(a, state: .done, s, FreeUpOptions()) == nil {
                    out.append(FreeUpCandidate(asset: a, state: .done, deletedInPhotos: deleted))
                }
            }
        }
        return out.sorted { ($0.asset.created ?? .distantPast) > ($1.asset.created ?? .distantPast) }
    }

    // MARK: check

    /// Read every file that must be on the NAS and ask the NAS about it.
    func check() {
        work?.cancel()
        if backup.demo { demoCheck(); return }
        work = Task { [weak self] in await self?.runCheck() }
    }

    private func runCheck() async {
        guard hasBackedUp else { phase = .notBackedUp; return }
        phase = .checking(done: 0, total: max(estimate.count, 1))
        await backup.refreshGone(force: true)
        let store = backup.store, source = backup.source, s = backup.settings
        let cs = await Task.detached(priority: .userInitiated) { FreeUpSpace.backedUp(store: store, source: source, s) }.value
        if Task.isCancelled { return }
        do {
            let (hashed, answers) = try await confirm(cs) { [weak self] done in self?.phase = .checking(done: done, total: cs.count) }
            if Task.isCancelled { return }
            checked = hashed
            held = answers
            let now = Date()
            for c in hashed {
                switch FreeUpRules.verdict(c, held: answers[c.asset.key], s, FreeUpOptions()) {
                case .keep(.notConfirmed), .keep(.livePartial), .keep(.notOnPhone): unconfirmed[c.asset.key] = now
                default: unconfirmed[c.asset.key] = nil
                }
            }
            replan()
            phase = .ready
        } catch is CancellationError {
        } catch {
            phase = .failed(FreeUpSpace.words(error))
        }
    }

    /// The plan again for new choices (keep recent, favorites): no need to read or ask again.
    private func replan() {
        guard phase == .ready || !checked.isEmpty else { return }
        plan = FreeUpRules.plan(checked, held: held, backup.settings, options)
        estimate = FreeUpRules.estimate(counted(checked), backup.settings, options)
    }

    /// Hash what each photo needs (from the cache while the photo is unchanged) and ask the NAS.
    private func confirm(_ cs: [FreeUpCandidate], progress: @escaping @MainActor (Int) -> Void) async throws -> ([FreeUpCandidate], [String: [Bool]]) {
        guard let device = backup.store.string("device").flatMap(Int64.init), let conn = backup.connection else {
            throw FreeUpError.noDevice
        }
        let store = backup.store, source = backup.source, s = backup.settings
        var out = cs
        var done = 0
        try await withThrowingTaskGroup(of: (Int, [LocalAsset.Resource: FileHash]).self) { group in
            var next = cs.indices.makeIterator()
            for _ in 0..<FreeUpSpace.parallel {
                guard let i = next.next() else { break }
                let a = cs[i].asset, skip = cs[i].deletedInPhotos
                group.addTask(priority: .userInitiated) { (i, skip ? [:] : await FreeUpSpace.hashes(a, s, store: store, source: source)) }
            }
            while let (i, h) = try await group.next() {
                try Task.checkCancellation()
                out[i].hashes = h
                done += 1
                if done % 8 == 0 || done == cs.count { progress(done) }
                if let j = next.next() {
                    let a = cs[j].asset, skip = cs[j].deletedInPhotos
                    group.addTask(priority: .userInitiated) { (j, skip ? [:] : await FreeUpSpace.hashes(a, s, store: store, source: source)) }
                }
            }
        }
        // ask, 200 at a time; a session that ended is renewed once
        let questions = out.compactMap { FreeUpRules.question($0, s) }
        var answers: [String: [Bool]] = [:]
        var api = conn.makeAPI()
        var renewed = false
        var start = 0
        while start < questions.count {
            let part = Array(questions[start..<min(start + 200, questions.count)])
            do {
                answers.merge(try await api.verifyBackup(device: device, items: part)) { $1 }
                start += part.count
            } catch APIError.unauthorized(_) where !renewed {
                renewed = true
                guard await conn.reconnect() else { throw APIError.unauthorized("") }
                api = conn.makeAPI()
            }
        }
        return (out, answers)
    }

    /// The hashes of the files backup sends for this photo, read from the phone only (never from
    /// iCloud: a file that is not here is not freed). Cached per photo version.
    nonisolated static func hashes(_ a: LocalAsset, _ s: BackupSettings, store: BackupStore, source: PhotoSourcing) async -> [LocalAsset.Resource: FileHash] {
        var out: [LocalAsset.Resource: FileHash] = [:]
        for p in FreeUpRules.required(a, s) {
            if let h = store.hash(a.key, p.resource), h.isCurrent(for: a) { out[p.resource] = h; continue }
            guard let (hex, size) = try? await source.hash(a.key, p.resource, network: false) else { continue }
            let h = FileHash(size: size, sha256: hex, modified: a.modified)
            store.setHash(a.key, p.resource, h)
            out[p.resource] = h
        }
        return out
    }

    // MARK: delete

    /// Check the confirmed photos once more as they are right now, then delete what still passes.
    func delete() {
        guard phase == .ready, !plan.isEmpty else { return }
        work?.cancel()
        if backup.demo { phase = .finished(count: plan.count, bytes: plan.bytes); Haptics.success(); return }
        let keys = plan.keys
        work = Task { [weak self] in await self?.runDelete(keys) }
    }

    private func runDelete(_ keys: [String]) async {
        phase = .deleting
        let store = backup.store, source = backup.source, s = backup.settings, o = options
        do {
            // the photos as they are now (an edit since the check changes their hashes), the
            // phone's record now, and the NAS asked again
            await backup.refreshGone(force: true)
            let fresh = await Task.detached(priority: .userInitiated) {
                source.assets(keys).map { a in
                    let item = store.item(a.key)
                    return FreeUpCandidate(asset: a, state: item?.state, deletedInPhotos: item?.gone != nil)
                }
            }.value
            let (hashed, answers) = try await confirm(fresh) { _ in }
            let final = FreeUpRules.plan(hashed, held: answers, s, o)
            guard !final.isEmpty else {
                phase = .failed(t("ios.photos.freeup.unconfirmed", "Nothing could be confirmed on your server just now, so nothing was deleted."))
                return
            }
            try await source.delete(final.keys)
            phase = .finished(count: final.count, bytes: final.bytes)
            checked.removeAll { final.keys.contains($0.asset.key) }
            estimate = FreeUpPlan()
            Haptics.success()
            backup.kick(after: 2)
            refreshEstimate(force: true)
        } catch let e as PHPhotosError where e.code == .userCancelled {
            phase = .ready
        } catch is CancellationError {
            phase = .ready
        } catch {
            phase = .failed(FreeUpSpace.words(error))
        }
    }

    func closed() {
        work?.cancel()
        presenting = false
        if case .finished = phase { phase = .idle; plan = FreeUpPlan(); checked = []; held = [:] }
        if case .checking = phase { phase = .idle }
    }

    static func words(_ e: Error) -> String {
        switch e {
        case FreeUpError.noDevice: return t("ios.photos.freeup.no_device", "This iPhone hasn't backed up to OwnWing Photos yet.")
        case APIError.unauthorized(_): return t("ios.photos.freeup.sign_in_again", "Sign in to OwnWing Photos again, then try once more.")
        case APIError.transport(_): return t("ios.photos.freeup.unreachable", "Your server can't be reached. Nothing was deleted.")
        default: return t("ios.photos.freeup.cant_confirm", "Your server couldn't confirm the photos ({error}). Nothing was deleted.", ["error": e.localizedDescription])
        }
    }

    // MARK: demo (screenshots, UI tests)

    static let demoPlan = FreeUpPlan(keys: (0..<60).map { "demo-\($0)" }, photos: 1_198, videos: 86, bytes: 2_412_000_000,
                                     kept: [.notBackedUp: 4, .deletedInPhotos: 3, .notOnPhone: 12, .livePartial: 1])

    private func demoCheck() {
        let total = FreeUpSpace.demoPlan.count
        work = Task { [weak self] in
            for step in 1...6 {
                self?.phase = .checking(done: total * step / 6, total: total)
                try? await Task.sleep(for: .milliseconds(180))
            }
            self?.plan = FreeUpSpace.demoPlan
            self?.phase = .ready
        }
    }
}

enum FreeUpError: Error { case noDevice }

extension FreeUpRules {
    /// The button's number: what the phone's record would let go with these choices (no hashes,
    /// no NAS). Never used to delete.
    static func estimate(_ cs: [FreeUpCandidate], _ s: BackupSettings, _ o: FreeUpOptions) -> FreeUpPlan {
        var p = FreeUpPlan()
        for c in cs {
            if let r = prefilter(c.asset, state: c.state, deletedInPhotos: c.deletedInPhotos, s, o) { p.kept[r, default: 0] += 1; continue }
            p.keys.append(c.asset.key)
            p.bytes += c.asset.bytesOnPhone
            if c.asset.kind == .video { p.videos += 1 } else { p.photos += 1 }
        }
        return p
    }
}
#endif
