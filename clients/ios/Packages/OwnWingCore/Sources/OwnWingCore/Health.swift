import Foundation

/// What an extension reads of this phone's health data, and what the phone sends it
/// (packages/contracts/health/README.md). Pure: the app's HealthCenter asks HealthKit and posts; which days go,
/// what a day holds and the workouts' names on the wire are decided here.
public enum Health {
    /// What an extension may ask to read.
    public enum Kind: String, Codable, Sendable, CaseIterable {
        case activeEnergy, restingEnergy, steps, workouts, weight, bodyFat
    }

    /// `health` on `/api/apps`: where it goes, and what it reads (a kind this build doesn't know is left out).
    public struct Request: Codable, Sendable, Equatable {
        public let path: String
        public let read: [Kind]
        public init(path: String, read: [Kind]) { self.path = path; self.read = read }

        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            path = try c.decode(String.self, forKey: .path)
            read = try c.decode([String].self, forKey: .read).compactMap(Kind.init(rawValue:))
        }
    }

    public struct Workout: Codable, Sendable, Equatable {
        public let id: String
        public let type: String
        public let start: String
        public let minutes: Int
        public let kcal: Int?
        public init(id: String, type: String, start: Date, minutes: Int, kcal: Int?) {
            self.id = id; self.type = type; self.minutes = minutes; self.kcal = kcal
            self.start = ISO8601DateFormatter().string(from: start)
        }
    }

    /// One calendar day on this phone. nil: no data (or refused: the system never says which).
    public struct Day: Codable, Sendable, Equatable {
        public let day: String
        public var activeKcal: Int?
        public var restingKcal: Int?
        public var steps: Int?
        public var weightKg: Double?
        public var bodyFatPct: Double?
        public var workouts: [Workout]?
        public init(day: String, activeKcal: Int? = nil, restingKcal: Int? = nil, steps: Int? = nil, weightKg: Double? = nil, bodyFatPct: Double? = nil, workouts: [Workout]? = nil) {
            self.day = day; self.activeKcal = activeKcal; self.restingKcal = restingKcal; self.steps = steps
            self.weightKg = weightKg; self.bodyFatPct = bodyFatPct; self.workouts = workouts
        }

        public var isEmpty: Bool {
            activeKcal == nil && restingKcal == nil && steps == nil && weightKg == nil && bodyFatPct == nil && (workouts ?? []).isEmpty
        }
    }

    public struct Post: Codable, Sendable, Equatable {
        public let source: String
        public let timeZone: String
        public let days: [Day]
        public init(source: String = "apple-health", timeZone: String, days: [Day]) { self.source = source; self.timeZone = timeZone; self.days = days }
    }

    /// The first post's days, and how far back each later one starts again (a watch that synced late).
    public static let firstDays = 90
    public static let overlapDays = 2
    /// In front, at most one look every ten minutes.
    public static let everySeconds: Double = 600

    /// The first day to send: 90 days with today the first time, else two days before the last post that worked.
    public static func start(lastSent: Date?, now: Date, calendar: Calendar) -> Date {
        let today = calendar.startOfDay(for: now)
        let first = calendar.date(byAdding: .day, value: -(firstDays - 1), to: today) ?? today
        guard let lastSent, lastSent <= now else { return first }
        let again = calendar.date(byAdding: .day, value: -overlapDays, to: calendar.startOfDay(for: lastSent)) ?? today
        return max(first, again)
    }

    /// Every calendar day from `start` to `now`, each with its first and last moment (a day may have 23 or 25 hours).
    public static func days(from start: Date, to now: Date, calendar: Calendar) -> [(key: String, from: Date, to: Date)] {
        var out: [(key: String, from: Date, to: Date)] = []
        var d = calendar.startOfDay(for: start)
        while d <= now, let next = calendar.date(byAdding: .day, value: 1, to: d) {
            out.append((key(d, calendar), d, next))
            d = next
        }
        return out
    }

    /// `2026-12-21` in the phone's time zone, whatever its calendar (Buddhist, Persian…) or digits.
    public static func key(_ date: Date, _ calendar: Calendar) -> String {
        var g = Calendar(identifier: .gregorian)
        g.timeZone = calendar.timeZone
        let c = g.dateComponents([.year, .month, .day], from: date)
        func two(_ n: Int) -> String { n < 10 ? "0\(n)" : "\(n)" }
        return "\(c.year ?? 0)-\(two(c.month ?? 0))-\(two(c.day ?? 0))"
    }

    /// What goes: the empty days before the first with data are left out, the later ones stay (they replace).
    public static func post(_ days: [Day], timeZone: TimeZone) -> Post? {
        let kept = Array(days.drop { $0.isEmpty })
        return kept.isEmpty ? nil : Post(timeZone: timeZone.identifier, days: kept)
    }
}
