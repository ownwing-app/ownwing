import SwiftUI
import UIKit
import HealthKit
import OwnWingCore
import OwnWingUI
import UICore
import UIFeature

// Apple Health for the extensions that read some of it (packages/contracts/health/README.md,
// tools/agent/decisions/0023-health.md): this app asks the person, reads each day's totals and posts them to the
// extension, on the session its screens use. Read only; nothing goes anywhere else.

/// The first-open question, shown over the extension.
struct HealthOffer: Identifiable {
    let link: HealthCenter.Link
    var id: String { link.id }
}

/// Which extensions read what, the person's answers, and the sending. One for the app (`AppModel.health`).
@MainActor @Observable
final class HealthCenter {
    /// An extension that reads health data (`health` on `/api/apps`).
    struct Link: Identifiable, Equatable {
        let id: String
        let name: String
        let color: String?
        let request: Health.Request
        var module: ModuleID { ModuleID(rawValue: id) }
    }

    enum Outcome: Equatable { case sent, nothing, locked, failed(String) }

    @ObservationIgnored static weak var current: HealthCenter?
    @ObservationIgnored weak var app: AppModel?
    @ObservationIgnored private let store = HKHealthStore()
    @ObservationIgnored private var lastLook: Date?

    /// The question on screen, if any.
    var offer: HealthOffer?
    /// The extensions being sent to now.
    private(set) var sending: Set<String> = []
    /// The last look's outcome for each, this launch.
    private(set) var outcomes: [String: Outcome] = [:]
    /// Bumped when an answer or a last-sent time changes (they live in UserDefaults).
    private var revision = 0

    func attach(_ app: AppModel) {
        self.app = app
        Self.current = self
    }

    static var available: Bool { HKHealthStore.isHealthDataAvailable() }

    /// The extensions this phone can send to: they declare it, and this app draws them.
    var links: [Link] {
        guard Self.available, let app else { return [] }
        #if DEBUG
        if app.devMode, !app.directory.contains(where: { $0.health != nil }) { return [Self.sample] }
        #endif
        return app.directory.compactMap { a in
            guard let h = a.health, !h.read.isEmpty, UIPath.isValid(h.path), app.adaptive[ModuleID(rawValue: a.id)] != nil else { return nil }
            return Link(id: a.id, name: a.name, color: a.color, request: h)
        }
    }

    #if DEBUG
    static let sample = Link(id: "sample-notes", name: "Sample Notes", color: "#FFC83D", request: Health.Request(path: "/api/health", read: Health.Kind.allCases))
    #endif

    // MARK: the person's answer (this phone's, this account's)

    private func agreedKey(_ id: String) -> String? { app?.key("health.agreed.\(id)") }
    private func sentKey(_ id: String) -> String? { app?.key("health.sent.\(id)") }

    /// What they agreed to send; nil: never answered, empty: no.
    private func agreed(_ link: Link) -> [String]? {
        _ = revision
        return agreedKey(link.id).flatMap { UserDefaults.standard.stringArray(forKey: $0) }
    }

    /// On: they said yes to everything it reads now.
    func isOn(_ link: Link) -> Bool {
        guard let a = agreed(link), !a.isEmpty else { return false }
        return link.request.read.allSatisfy { a.contains($0.rawValue) }
    }

    /// Never answered, or it reads something more than what they said yes to.
    func undecided(_ link: Link) -> Bool {
        guard let a = agreed(link) else { return true }
        return !a.isEmpty && !isOn(link)
    }

    func lastSent(_ link: Link) -> Date? {
        _ = revision
        guard let k = sentKey(link.id) else { return nil }
        let t = UserDefaults.standard.double(forKey: k)
        return t > 0 ? Date(timeIntervalSince1970: t) : nil
    }

    /// An extension's screens came up: asks once.
    func opened(_ module: ModuleID) {
        guard offer == nil, let link = links.first(where: { $0.module == module }), undecided(link), app?.devMode == false else { return }
        offer = HealthOffer(link: link)
    }

    /// Yes: the system's own sheet (each kind, allowed or not), then the last 90 days.
    func connect(_ link: Link) async {
        guard let k = agreedKey(link.id) else { return }
        do {
            try await store.requestAuthorization(toShare: [], read: Self.types(link.request.read))
        } catch {
            outcomes[link.id] = .failed(error.localizedDescription)
            return
        }
        UserDefaults.standard.set(link.request.read.map(\.rawValue), forKey: k)
        revision += 1
        await send(link)
    }

    /// Not now, or off in Settings: nothing more is sent, and turning it on again starts from the beginning.
    func disconnect(_ link: Link) {
        guard let k = agreedKey(link.id), let s = sentKey(link.id) else { return }
        UserDefaults.standard.set([String](), forKey: k)
        UserDefaults.standard.removeObject(forKey: s)
        outcomes[link.id] = nil
        revision += 1
    }

    // MARK: when

    /// In front: now, then at most every ten minutes, as long as the view that starts it (Home's).
    func watch() async {
        await look()
        for await _ in NotificationCenter.default.notifications(named: UIApplication.didBecomeActiveNotification) { await look() }
    }

    /// One look at every extension that is on (`force`: in background app refresh, whatever the last look).
    func look(force: Bool = false) async {
        guard let app, app.signedIn, !app.devMode else { return }
        let now = Date()
        if !force, let lastLook, now.timeIntervalSince(lastLook) < Health.everySeconds { return }
        let on = links.filter { isOn($0) }
        guard !on.isEmpty else { return }
        lastLook = now
        for link in on { await send(link) }
    }

    // MARK: sending

    func send(_ link: Link) async {
        #if DEBUG
        // a dev build has no extension to post to: the queries run for real, the answer stays here (HealthUITests)
        if app?.devMode == true {
            do {
                let now = Date()
                let days = try await read(link.request.read, from: Health.start(lastSent: nil, now: now, calendar: .current), to: now, calendar: .current)
                outcomes[link.id] = Health.post(days, timeZone: .current) == nil ? .nothing : .sent
            } catch { outcomes[link.id] = .failed(error.localizedDescription) }
            return
        }
        #endif
        guard let app, let module = app.adaptive[link.module], let sentKey = sentKey(link.id), !sending.contains(link.id) else { return }
        sending.insert(link.id)
        defer { sending.remove(link.id) }
        let now = Date()
        let calendar = Calendar.current
        do {
            let days = try await read(link.request.read, from: Health.start(lastSent: lastSent(link), now: now, calendar: calendar), to: now, calendar: calendar)
            guard let post = Health.post(days, timeZone: calendar.timeZone) else { outcomes[link.id] = .nothing; return }
            let answer = await module.context.transport.send(AdaptiveRequest(method: "POST", path: link.request.path, body: try JSONEncoder().encode(post)))
            guard (200..<300).contains(answer.status) else {
                outcomes[link.id] = .failed(answer.message ?? t("ios.health.refused", "{app} answered {status}.", ["app": link.name, "status": answer.status]))
                return
            }
            // turned off, or another account, while it went: that answer stands
            guard isOn(link), self.sentKey(link.id) == sentKey else { return }
            UserDefaults.standard.set(now.timeIntervalSince1970, forKey: sentKey)
            outcomes[link.id] = .sent
            revision += 1
        } catch let e as HKError where e.code == .errorDatabaseInaccessible {
            // the phone is locked: health data is closed, and an empty day must not replace a real one
            outcomes[link.id] = .locked
        } catch {
            outcomes[link.id] = .failed(error.localizedDescription)
        }
    }

    // MARK: reading

    static func types(_ kinds: [Health.Kind]) -> Set<HKObjectType> {
        Set(kinds.flatMap { k -> [HKObjectType] in
            switch k {
            case .activeEnergy: [HKQuantityType(.activeEnergyBurned)]
            case .restingEnergy: [HKQuantityType(.basalEnergyBurned)]
            case .steps: [HKQuantityType(.stepCount)]
            // a workout's own calories are active energy
            case .workouts: [HKWorkoutType.workoutType(), HKQuantityType(.activeEnergyBurned)]
            case .weight: [HKQuantityType(.bodyMass)]
            case .bodyFat: [HKQuantityType(.bodyFatPercentage)]
            }
        })
    }

    private func read(_ kinds: [Health.Kind], from start: Date, to now: Date, calendar: Calendar) async throws -> [Health.Day] {
        let days = Health.days(from: start, to: now, calendar: calendar)
        guard let first = days.first, let last = days.last else { return [] }
        let range = HKQuery.predicateForSamples(withStart: first.from, end: last.to, options: .strictStartDate)

        func totals(_ id: HKQuantityTypeIdentifier, _ options: HKStatisticsOptions, _ unit: HKUnit) async throws -> [String: Double] {
            let q = HKStatisticsCollectionQueryDescriptor(predicate: .quantitySample(type: HKQuantityType(id), predicate: range), options: options, anchorDate: first.from, intervalComponents: DateComponents(day: 1))
            var out: [String: Double] = [:]
            let found: HKStatisticsCollection
            do { found = try await q.result(for: store) } catch let e as HKError where e.code == .errorNoData { return out }
            for s in found.statistics() {
                guard let v = options == .cumulativeSum ? s.sumQuantity() : s.mostRecentQuantity() else { continue }
                out[Health.key(s.startDate, calendar)] = v.doubleValue(for: unit)
            }
            return out
        }

        let active = kinds.contains(.activeEnergy) ? try await totals(.activeEnergyBurned, .cumulativeSum, .kilocalorie()) : [:]
        let resting = kinds.contains(.restingEnergy) ? try await totals(.basalEnergyBurned, .cumulativeSum, .kilocalorie()) : [:]
        let steps = kinds.contains(.steps) ? try await totals(.stepCount, .cumulativeSum, .count()) : [:]
        let weight = kinds.contains(.weight) ? try await totals(.bodyMass, .mostRecent, .gramUnit(with: .kilo)) : [:]
        let fat = kinds.contains(.bodyFat) ? try await totals(.bodyFatPercentage, .mostRecent, .percent()) : [:]
        var workouts: [String: [Health.Workout]] = [:]
        if kinds.contains(.workouts) {
            let q = HKSampleQueryDescriptor(predicates: [.workout(range)], sortDescriptors: [SortDescriptor(\.startDate)])
            for w in try await q.result(for: store) {
                let kcal = w.statistics(for: HKQuantityType(.activeEnergyBurned))?.sumQuantity()?.doubleValue(for: .kilocalorie())
                workouts[Health.key(w.startDate, calendar), default: []].append(Health.Workout(id: w.uuid.uuidString, type: Self.name(w.workoutActivityType), start: w.startDate, minutes: Int((w.duration / 60).rounded()), kcal: kcal.map { Int($0.rounded()) }))
            }
        }
        return days.map { d in
            Health.Day(day: d.key, activeKcal: active[d.key].map { Int($0.rounded()) }, restingKcal: resting[d.key].map { Int($0.rounded()) }, steps: steps[d.key].map { Int($0.rounded()) },
                       weightKg: weight[d.key].map { ($0 * 100).rounded() / 100 }, bodyFatPct: fat[d.key].map { ($0 * 1000).rounded() / 10 }, workouts: kinds.contains(.workouts) ? workouts[d.key] ?? [] : nil)
        }
    }

    /// The contract's names (packages/contracts/health/README.md § The post).
    static func name(_ t: HKWorkoutActivityType) -> String {
        switch t {
        case .running: "running"
        case .walking: "walking"
        case .hiking: "hiking"
        case .cycling, .handCycling: "cycling"
        case .swimming: "swimming"
        case .traditionalStrengthTraining, .functionalStrengthTraining: "strength"
        case .coreTraining: "core"
        case .highIntensityIntervalTraining, .crossTraining, .mixedCardio, .jumpRope: "hiit"
        case .yoga, .flexibility, .mindAndBody: "yoga"
        case .pilates, .barre: "pilates"
        case .rowing: "rowing"
        case .elliptical: "elliptical"
        case .stairClimbing, .stairs, .stepTraining: "stairs"
        case .cardioDance, .socialDance: "dance"
        case .soccer: "football"
        case .basketball: "basketball"
        case .tennis: "tennis"
        case .boxing, .kickboxing, .martialArts, .wrestling: "martialArts"
        case .climbing: "climbing"
        default: "other"
        }
    }
}
