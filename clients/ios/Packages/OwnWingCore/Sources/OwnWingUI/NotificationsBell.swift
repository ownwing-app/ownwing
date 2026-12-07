import SwiftUI
import OwnWingCore

/// The bell (`.claude/skills/ownwing-design/references/notifications.md`): Home's beside the avatar, each module's in
/// its top bar, with the unread count as a badge (the accent fill, white, `99+` above 99; none at 0).
public struct NotificationsBell: View {
    let count: Int
    var size: CGFloat
    var tint: Color?

    public init(count: Int, size: CGFloat = 20, tint: Color? = nil) {
        self.count = count
        self.size = size
        self.tint = tint
    }

    public var body: some View {
        Image(systemName: "bell")
            .font(.system(size: size, weight: .regular))
            .foregroundStyle(tint ?? Palette.label)
            .overlay(alignment: .topTrailing) {
                if let badge = Notifications.badge(count) {
                    Text(verbatim: badge)
                        .font(.system(size: 11, weight: .semibold)).monospacedDigit()
                        .foregroundStyle(.white)
                        .padding(.horizontal, 5)
                        .frame(minWidth: 18, minHeight: 18)
                        .background(Palette.accent, in: Capsule())
                        .fixedSize()
                        .offset(x: size * 0.55, y: -size * 0.35)
                }
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(NotificationsBell.label(count))
    }

    /// `Notifications`, or `Notifications, {count} unread`.
    public static func label(_ count: Int) -> String {
        count > 0 ? t("ios.notifications.bell_unread", "Notifications, {count} unread", ["count": count]) : t("ios.notifications.title", "Notifications")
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
    var tint: Color?
    public init(tint: Color? = nil) { self.tint = tint }

    public var body: some View {
        if let notifications {
            Button { Haptics.tap(); notifications.open() } label: {
                NotificationsBell(count: notifications.unread, size: 17, tint: tint)
            }
            .accessibilityLabel(NotificationsBell.label(notifications.unread))
            .accessibilityIdentifier("module.notifications")
        }
    }
}
