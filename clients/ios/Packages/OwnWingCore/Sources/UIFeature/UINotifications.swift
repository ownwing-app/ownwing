import Foundation
import Observation
import UserNotifications

/// Whether this app may show notifications, as `env.notifications` reads it (packages/contracts/ui/README.md § 8.3,
/// revision 4): `granted`, `denied` or `default` (not asked yet). One for the app; read again when the app comes to
/// the foreground and after the `allowNotifications` action (§ 4.5).
@Observable public final class UINotifications: @unchecked Sendable {
    public static let shared = UINotifications()

    /// set on the main actor only
    public private(set) var status = "default"

    static func name(_ s: UNAuthorizationStatus) -> String {
        switch s {
        case .authorized, .provisional, .ephemeral: return "granted"
        case .denied: return "denied"
        case .notDetermined: return "default"
        @unknown default: return "unsupported"
        }
    }

    @MainActor public func refresh() async {
        let s = await UNUserNotificationCenter.current().notificationSettings()
        let n = Self.name(s.authorizationStatus)
        if n != status { status = n }
    }

    /// Asks the system once (`.alert`, `.sound`); after that the answer is the one given. True when allowed.
    @MainActor public func request() async -> Bool {
        let center = UNUserNotificationCenter.current()
        let s = await center.notificationSettings()
        var granted = Self.name(s.authorizationStatus) == "granted"
        if s.authorizationStatus == .notDetermined {
            granted = (try? await center.requestAuthorization(options: [.alert, .sound])) ?? false
        }
        await refresh()
        return granted
    }
}
