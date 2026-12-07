import SwiftUI
import AppKit
import OwnWingCore
import OwnWingUI
import UIFeature

/// One window: the first launch's server address, the sign-in, the lock, then the window's sidebar and its app. The
/// same steps and screens as the iPhone's RootView; only the frame around them is the Mac's.
struct MacRootView: View {
    @Environment(AppModel.self) private var app
    @Environment(Lock.self) private var lock
    @AppStorage(OwnWingAppearance.key) private var appearance = OwnWingAppearance.system.rawValue

    var body: some View {
        Group {
            if app.serverAddress == nil && !app.devMode {
                // the first launch: where this person's OwnWing is (nothing is built in)
                MacCard { ServerAddressView() }
            } else if !app.signedIn {
                MacCard { OwnWingSignInView() }
            } else if lock.locked && !app.devMode {
                MacCard { LockView(lock: lock) }
            } else {
                MacWindow()
                    .task { await app.connectAll() }
                    .task { await app.refreshAccount() }
            }
        }
        // the language in force: a change made in Settings rebuilds the screens; another account starts them over
        .id("\(app.language.appliedRevision)-\(app.accountGeneration)")
        .modifier(LanguageEnvironment(language: app.language))
        // OwnWing's blue for everything the shell draws; each module sets its own inside it
        .tint(Palette.accent)
        // the shared screens draw their own fields (Home's pill, the sign-in card), as on the iPhone
        .textFieldStyle(.plain)
        // a button as the shared screens mean it (the iPhone's default): its label in the tint, a list row with no
        // push-button bezel around it, a toolbar item the system's own; a screen that wants a bordered or prominent one says so
        .buttonStyle(MacButtonStyle())
        .preferredColorScheme(OwnWingAppearance(rawValue: appearance)?.scheme)
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didResignActiveNotification)) { _ in lock.didEnterBackground() }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
            lock.willEnterForeground()
            LiveCenter.shared.refreshAll()
        }
        // the menu bar's live item and an alert: the extension, at its screen (packages/contracts/ui/README.md § 2.2 `open`)
        .onOpenURL { url in
            if let link = OwnWingLiveLink.parse(url) { app.openLive(ext: link.ext, path: link.path) }
        }
    }
}

/// A button as the shared screens mean it, the iPhone's default: in the content its label in the tint with no
/// push-button bezel (which would also clip a list row); in the toolbar the system's own toolbar button (a borderless
/// one there shrinks the glass capsule to a sliver). A toolbar item is the one place the system sets a toolbar label style.
struct MacButtonStyle: PrimitiveButtonStyle {
    func makeBody(configuration: Configuration) -> some View { Resolved(configuration: configuration) }

    private struct Resolved: View {
        let configuration: Configuration
        @Environment(\.toolbarLabelStyle) private var toolbar

        var body: some View {
            if toolbar != nil {
                Button(configuration).buttonStyle(.automatic)
            } else {
                Button(configuration).buttonStyle(.borderless)
            }
        }
    }
}

/// The sign-in, lock and address screens: the iPhone's steps as a Mac sign-in sheet's column (`SignInPage`, 440 wide,
/// centred top to bottom) in the middle of the window, which keeps the main window's minimum.
struct MacCard<Content: View>: View {
    @ViewBuilder var content: Content
    var body: some View {
        content
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(Palette.bg.ignoresSafeArea())
            .frame(minWidth: 480, minHeight: 520)
    }
}
