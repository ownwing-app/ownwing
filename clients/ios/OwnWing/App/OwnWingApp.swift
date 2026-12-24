import SwiftUI
import UIKit
import UserNotifications
import OwnWingUI
import PhotosFeature

@main
struct OwnWingApp: App {
    @UIApplicationDelegateAdaptor(AppDelegate.self) private var delegate
    @State private var app = AppModel()

    var body: some Scene {
        WindowGroup {
            RootView()
                .environment(app)
                .ownwingMotion()
        }
    }
}

/// What has to be ready before the first screen, even when iOS launches the app in the background:
/// Photos' phone backup registers its background tasks, and takes the answers iOS kept for its
/// upload sessions while the app was closed; the live activities' controls find their handler.
final class AppDelegate: NSObject, UIApplicationDelegate {
    func application(_ application: UIApplication, didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil) -> Bool {
        RoomBarLook.install()
        PhotosBackup.shared.launch()
        // OwnWing's notifications: background app refresh looks for new ones (NotificationsCenter.swift)
        NotificationsCenter.registerBackground()
        // the adaptive extensions' live activities: alerts shown in front too, their actions and the Live Activity's
        // controls run here (packages/contracts/ui/README.md § 2.2); set before launching ends, as iOS asks
        UNUserNotificationCenter.current().delegate = LiveCenter.shared
        return true
    }

    func application(_ application: UIApplication, handleEventsForBackgroundURLSession identifier: String, completionHandler: @escaping () -> Void) {
        PhotosBackup.shared.handleEvents(identifier, completion: completionHandler)
    }
}
