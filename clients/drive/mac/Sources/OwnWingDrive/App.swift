// OwnWing Drive's two places: the menu under OwnWing's mark in the menu bar, and Settings.
import AppKit
import DriveCore
import OwnWingCore
import SwiftUI

@main
struct OwnWingDriveApp: App {
    @State private var drive = Drive()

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

/// The mark in the menu bar; drawn at launch, so it opens Settings when nobody is signed in yet.
struct MenuBarIcon: View {
    @Environment(Drive.self) private var drive
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        Image(nsImage: OwnWingDriveApp.glyph)
            .accessibilityLabel("OwnWing Drive")
            .task { if drive.account == nil { showSettings(openWindow) } }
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
        if case .failed(let why) = drive.state { Text(why) }
        Divider()
        if case .connected = drive.state {
            Button(t("drive.menu.open", "Open in Finder")) { drive.open() }.keyboardShortcut("o")
        }
        switch drive.state {
        case .signedOut:
            Button(t("drive.menu.signin", "Sign in…")) { showSettings(openWindow) }
        case .connected:
            Button(t("drive.menu.disconnect", "Disconnect")) { Task { await drive.disconnect() } }
        case .connecting:
            Button(t("drive.menu.connect", "Connect")) {}.disabled(true)
        case .disconnected, .failed:
            Button(t("drive.menu.connect", "Connect")) { Task { await drive.connect() } }
        }
        if drive.account != nil {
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
                    Text(t("drive.settings.account.foot", "OwnWing Drive signs in to Files with its own app password, named for this Mac. Signing out revokes it."))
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
                    Text(t("drive.settings.signin.foot", "The address you sign in at in a browser. Your browser opens to sign in; OwnWing Drive then makes its own app password for Files."))
                }
            }
            Section {
                Toggle(t("drive.settings.auto", "Connect when OwnWing Drive starts"), isOn: $drive.connectAtLaunch)
                Toggle(t("drive.settings.login", "Open at login"), isOn: $drive.openAtLogin)
            } header: {
                Text(t("drive.settings.drive", "Drive"))
            } footer: {
                Text(t("drive.settings.drive.foot", "Your files open over the network in Finder, under Locations; nothing is kept on this Mac."))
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
            Text(t("drive.signout.message", "The drive disconnects from Finder and this Mac's app password is revoked."))
        }
        .onAppear { if typed.isEmpty { typed = UserDefaults.standard.string(forKey: "lastAddress") ?? "" } }
    }

    private func signIn() {
        guard !drive.signingIn, Address.normalize(typed) != nil else { return }
        UserDefaults.standard.set(typed, forKey: "lastAddress")
        Task { await drive.signIn(typed) }
    }
}
