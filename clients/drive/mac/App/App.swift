// OwnWing Drive's two places: the menu under OwnWing's mark in the menu bar, and Settings.
import AppKit
import DriveCore
import OwnWingCore
import SwiftUI

@main
struct OwnWingDriveApp: App {
    @NSApplicationDelegateAdaptor(Quitting.self) private var quitting
    @State private var drive = Drive.shared

    var body: some Scene {
        MenuBarExtra {
            DriveMenu().environment(drive)
        } label: {
            MenuBarIcon().environment(drive)
        }
        Window(t("drive.settings.title", "OwnWing Drive Settings"), id: "settings") {
            SettingsScreen().environment(drive)
        }
        .windowResizability(.contentSize)
        .windowStyle(.titleBar)
        .defaultPosition(.center)
    }

    /// OwnWing's symbol, black on clear: macOS tints it for a light or dark menu bar.
    static let glyph: NSImage = {
        let img = NSImage(named: "MenuBar") ?? NSImage(systemSymbolName: "externaldrive.connected.to.line.below", accessibilityDescription: nil)!
        img.isTemplate = true
        return img
    }()
}

/// Quitting takes OwnWing out of Finder's sidebar first (`Drive.quit`); macOS waits for it.
final class Quitting: NSObject, NSApplicationDelegate {
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        Task { @MainActor in
            await Drive.shared.quit()
            sender.reply(toApplicationShouldTerminate: true)
        }
        return .terminateLater
    }
}

/// The mark in the menu bar; drawn at launch, so it opens Settings when nobody is signed in, and
/// again when the sign-in ends while it runs (Settings then says so, over the sign-in).
struct MenuBarIcon: View {
    @Environment(Drive.self) private var drive
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        Image(nsImage: OwnWingDriveApp.glyph)
            .accessibilityLabel("OwnWing Drive")
            .task { if drive.account == nil { showSettings(openWindow) } }
            .onChange(of: drive.account == nil) { _, signedOut in if signedOut { showSettings(openWindow) } }
    }
}

/// Opens Settings in front: OwnWing Drive has no Dock icon, so it comes forward first.
@MainActor func showSettings(_ open: OpenWindowAction) {
    NSApp.activate()
    open(id: "settings")
}

struct DriveMenu: View {
    @Environment(Drive.self) private var drive
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        Text(drive.status)
        if case .failed(let why) = drive.state {
            Text(why)
            Button(t("drive.menu.retry", "Try again")) { Task { await drive.renew() } }
        }
        Divider()
        if drive.account == nil {
            Button(t("drive.menu.signin", "Sign in…")) { showSettings(openWindow) }
        } else {
            Button(t("drive.menu.open", "Open in Finder")) { Task { await drive.open() } }.keyboardShortcut("o")
            Button(t("drive.menu.web", "Open Files on the web")) { drive.openOnTheWeb() }
        }
        Divider()
        Button(t("drive.menu.settings", "Settings…")) { showSettings(openWindow) }.keyboardShortcut(",")
        Divider()
        Button(t("drive.menu.quit", "Quit OwnWing Drive")) { NSApp.terminate(nil) }.keyboardShortcut("q")
    }
}

struct SettingsScreen: View {
    @Environment(Drive.self) private var drive
    @State private var typed = ""
    @State private var confirmSignOut = false

    var body: some View {
        @Bindable var drive = drive
        Form {
            if let a = drive.account {
                Section {
                    LabeledContent(t("drive.settings.username", "Signed in as"), value: a.username)
                    LabeledContent(t("drive.settings.server", "OwnWing"), value: Address.label(a.address))
                    LabeledContent(t("drive.settings.files", "Files"), value: Address.label(a.files))
                    Button(t("drive.settings.signout", "Sign out…"), role: .destructive) { confirmSignOut = true }
                } header: {
                    Text(t("drive.settings.account", "Account"))
                } footer: {
                    Text(t("drive.settings.account.foot", "This Mac is listed with your devices in OwnWing. Signing out takes OwnWing out of Finder, with the files it downloaded."))
                }
            } else {
                Section {
                    TextField(t("drive.settings.address", "OwnWing address"), text: $typed, prompt: Text(verbatim: "ownwing.example.com"))
                        .textContentType(.URL)
                        .onSubmit { signIn() }
                        .disabled(drive.signingIn)
                    if drive.signingIn {
                        HStack {
                            ProgressView().controlSize(.small)
                            Text(t("drive.settings.waiting", "Finish signing in in your browser."))
                            Spacer()
                            Button(t("drive.settings.cancel", "Cancel")) { drive.cancelSignIn() }
                        }
                    } else {
                        Button(t("drive.settings.signin", "Sign in with OwnWing")) { signIn() }
                            .buttonStyle(.borderedProminent)
                            .disabled(Address.normalize(typed) == nil)
                    }
                    if let e = drive.signInError { Text(e).foregroundStyle(.red) }
                } header: {
                    Text(t("drive.settings.account", "Account"))
                } footer: {
                    Text(t("drive.settings.signin.foot", "The address you sign in at in a browser. Your browser opens to sign in; OwnWing then appears in Finder's sidebar."))
                }
            }
            Section {
                Toggle(t("drive.settings.login", "Open at login"), isOn: $drive.openAtLogin)
            } header: {
                Text(t("drive.settings.drive", "Drive"))
            } footer: {
                Text(t("drive.settings.drive.foot", "OwnWing is in Finder's sidebar under Locations. A file downloads when you open it, and Finder can remove downloads to free up space. OwnWing Drive keeps Finder up to date while it's open."))
            }
            Section {
                LabeledContent(t("drive.settings.version", "Version"), value: drive.version)
            }
        }
        .formStyle(.grouped)
        .frame(width: 460)
        .fixedSize(horizontal: false, vertical: true)
        .confirmationDialog(t("drive.signout.title", "Sign out of OwnWing Drive?"), isPresented: $confirmSignOut) {
            Button(t("drive.settings.signout.confirm", "Sign out"), role: .destructive) { Task { await drive.signOut() } }
        } message: {
            Text(t("drive.signout.message", "OwnWing leaves Finder, with the files it downloaded, and this Mac is signed out of OwnWing."))
        }
        .onAppear { if typed.isEmpty { typed = UserDefaults.standard.string(forKey: "lastAddress") ?? "" } }
    }

    private func signIn() {
        guard !drive.signingIn, Address.normalize(typed) != nil else { return }
        UserDefaults.standard.set(typed, forKey: "lastAddress")
        Task { await drive.signIn(typed) }
    }
}
