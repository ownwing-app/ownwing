import SwiftUI
import OwnWingCore

/// The bell: Home's beside the avatar, each module's in its top row, with the unread count as a badge (none at 0).
public struct NotificationsBell: View {
    let count: Int
    var size: CGFloat

    public init(count: Int, size: CGFloat = 20) {
        self.count = count
        self.size = size
    }

    public var body: some View {
        Image(systemName: "bell")
            .font(.system(size: size, weight: .medium))
            .overlay(alignment: .topTrailing) {
                if let n = Notifications.badge(count) { ToolBadge(n).offset(x: size * 0.55, y: -size * 0.35) }
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(NotificationsBell.label(count))
    }

    /// `Notifications`, or `Notifications, {count} unread`.
    public static func label(_ count: Int) -> String {
        count > 0 ? t("ios.notifications.bell_unread", "Notifications, {count} unread", ["count": count]) : t("ios.notifications.title", "Notifications")
    }
}

/// A count on a tool of the top row: ink on the paint, and what is opposite to ink on it.
public struct ToolBadge: View {
    let text: String
    public init(_ text: String) { self.text = text }
    public var body: some View {
        Text(verbatim: text).font(.system(size: 11, weight: .bold)).monospacedDigit()
            .foregroundStyle(Brand.onInk)
            .padding(.horizontal, 5)
            .frame(minWidth: 18, minHeight: 18)
            .background(Brand.ink, in: Capsule())
            .fixedSize()
    }
}

/// A module's own Notifications place, from the app around it: its unread count and how to open it. The shell sets
/// it (`ModuleScreen`); nil (a test, a preview) hides the bell.
public struct ModuleNotifications: Sendable {
    public let unread: Int
    let action: @MainActor @Sendable () -> Void
    public init(unread: Int, open: @escaping @MainActor @Sendable () -> Void) { self.unread = unread; self.action = open }
    @MainActor public func open() { action() }
}

private struct ModuleNotificationsKey: EnvironmentKey {
    static let defaultValue: ModuleNotifications? = nil
}

public extension EnvironmentValues {
    var moduleNotifications: ModuleNotifications? {
        get { self[ModuleNotificationsKey.self] }
        set { self[ModuleNotificationsKey.self] = newValue }
    }
}

/// A module's bell, for its top bar: opens the module's Notifications (the inbox for that app only).
public struct ModuleNotificationsButton: View {
    @Environment(\.moduleNotifications) private var notifications
    public init() {}

    public var body: some View {
        if let notifications {
            Button { Haptics.tap(); notifications.open() } label: {
                NotificationsBell(count: notifications.unread, size: 19)
                    .frame(minWidth: 36, minHeight: 44)
            }
            .accessibilityLabel(NotificationsBell.label(notifications.unread))
            .accessibilityIdentifier("module.notifications")
        }
    }
}
