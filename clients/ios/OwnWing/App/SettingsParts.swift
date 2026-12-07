import SwiftUI
import OwnWingCore
import OwnWingUI

/// A module's address typed on this iPhone; the placeholder shows the one OwnWing gives.
struct ServerRow: View {
    let module: ModuleID
    @Environment(AppModel.self) private var app
    @State private var text = ""
    @State private var invalid = false

    var saved: String { ServerSettings.override(for: module)?.absoluteString ?? "" }

    var body: some View {
        HStack {
            // the Mac's form names the field beside it ("Address  [app.example.com]"); the iPhone shows the placeholder alone
            TextField(t("ios.settings.server.address", "Address"), text: $text, prompt: Text(verbatim: ServerSettings.discovered(for: module)?.absoluteString ?? "\(module.title.lowercased()).example.com"))
                .keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
                .onSubmit(save)
                .foregroundStyle(invalid ? Palette.danger : Palette.label)
            if text != saved {
                Button(t("ios.settings.save", "Save"), action: save).font(.footnote.weight(.semibold))
            }
        }
        .onAppear { text = saved }
    }

    func save() {
        // cleared: back to the address OwnWing gives
        if text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            invalid = false
            text = ""
            Task { await app.setServer(nil, for: module) }
            return
        }
        guard let url = ServerSettings.normalize(text) else { invalid = true; return }
        invalid = false
        text = url.absoluteString
        Task { await app.setServer(url, for: module) }
    }
}

/// OwnWing's address; a new one is checked before it is kept.
struct OwnWingIDRow: View {
    @Environment(AppModel.self) private var app
    @State private var text = ""
    @State private var error: String?
    @State private var busy = false

    var saved: String { app.serverAddress?.absoluteString ?? "" }

    var body: some View {
        HStack {
            // the group's header names it ("Address"): the field fills the row, on the Mac too
            TextField(t("ios.settings.server.address", "Address"), text: $text, prompt: Text(verbatim: "ownwing.example.com"))
                .labelsHidden()
                .keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
                .onSubmit(save)
                .foregroundStyle(error != nil ? Palette.danger : Palette.label)
            if busy {
                ProgressView()
            } else if text != saved {
                Button(t("ios.settings.save", "Save"), action: save).font(.footnote.weight(.semibold))
            }
        }
        .onAppear { text = saved }
        if let error { Text(error).font(.footnote).foregroundStyle(Palette.danger) }
    }

    func save() {
        guard !busy else { return }
        guard let url = ServerSettings.normalize(text) else { error = t("ios.settings.enter_address", "Enter an address, like ownwing.example.com."); return }
        text = url.absoluteString
        busy = true
        error = nil
        Task {
            do {
                try await OwnWingID.check(url)
                await app.setOwnWingID(url)
            } catch {
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
            busy = false
        }
    }
}

/// One thing signed in to OwnWing: the app on an iPhone / iPad / Mac, or a browser.
struct SignedIn: Identifiable {
    let id: String
    let title: String
    let symbol: String
    let badge: String
    let this: Bool
    let detail: String?
    let since: Double
    let lastUsedAt: Double?

    /// This phone first, then the most recently used.
    static func all(_ a: OwnWingID.Account) -> [SignedIn] {
        let unlocks = ["faceid": "Face ID", "touchid": "Touch ID", "opticid": "Optic ID", "passcode": t("ios.settings.the_passcode", "the passcode")]
        let apps = a.devices.map { d -> SignedIn in
            let this = d.id == a.deviceId
            let kind = d.kind ?? (d.name.contains("iPad") ? "ipad" : "iphone")
            let opens = d.unlock.flatMap { unlocks[$0] }.map { d.faceSignIn == true ? t("ios.settings.opens_signs_in", "Opens with {unlock}, signs in with it", ["unlock": $0]) : t("ios.settings.opens_with", "Opens with {unlock}", ["unlock": $0]) }
            return SignedIn(id: d.id, title: d.name, symbol: OwnWingID.Kind.symbol(kind), badge: this ? t("ios.settings.this_device", "This {device}", ["device": OwnWingID.Kind.name(kind)]) : t("ios.settings.ownwing_app", "OwnWing app"), this: this, detail: opens, since: d.createdAt, lastUsedAt: d.lastUsedAt)
        }
        let browsers = (a.browsers ?? []).map { b in
            SignedIn(id: b.id, title: b.title, symbol: OwnWingID.Kind.symbol(b.device), badge: t("ios.settings.browser", "Browser"), this: false,
                     detail: t("ios.settings.signed_in_with", "Signed in with {method}", ["method": b.amr == "passkey" ? OwnWingID.Kind.unlock(b.device) : t("ios.settings.the_passcode", "the passcode")]), since: b.createdAt, lastUsedAt: b.lastUsedAt)
        }
        return (apps + browsers).sorted { ($0.this ? 0 : 1, -($0.lastUsedAt ?? 0)) < ($1.this ? 0 : 1, -($1.lastUsedAt ?? 0)) }
    }
}

func agoText(_ ms: Double?) -> String {
    guard let ms else { return t("ios.settings.not_yet", "not yet") }
    let d = Date(timeIntervalSince1970: ms / 1000)
    return Date.now.timeIntervalSince(d) < 120 ? t("ios.settings.now", "now") : d.formatted(.relative(presentation: .named).locale(I18n.locale))
}

struct SignedInRow: View {
    let item: SignedIn
    var since: String { Date(timeIntervalSince1970: item.since / 1000).formatted(.dateTime.day().month(.abbreviated).year().locale(I18n.locale)) }
    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: item.symbol).font(.system(size: Metrics.type(16), weight: .medium)).frame(width: 30)
                .foregroundStyle(item.this ? Palette.accentText : Palette.label2)
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    Text(item.title).font(.body.weight(item.this ? .semibold : .regular)).lineLimit(1)
                    Text(item.badge).font(.caption2.weight(.bold)).padding(.horizontal, 6).padding(.vertical, 2)
                        .foregroundStyle(item.this ? Palette.accentText : Palette.label2)
                        .background(item.this ? Palette.accentSoft : Palette.card2, in: Capsule())
                        .fixedSize()
                }
                if let d = item.detail { Text(d).font(.caption).foregroundStyle(.secondary).lineLimit(2) }
                Text(item.lastUsedAt == nil ? t("ios.settings.since_unused", "Since {date} · not used yet", ["date": since]) : t("ios.settings.since_active", "Since {date} · active {ago}", ["date": since, "ago": agoText(item.lastUsedAt)]))
                    .font(.caption).foregroundStyle(.secondary).lineLimit(1)
            }
        }
        .padding(.vertical, 2)
        .accessibilityElement(children: .combine)
    }
}

/// A passkey, and every device it has signed in on (iPhone, iPad, Mac…).
struct PasskeyRow: View {
    let passkey: OwnWingID.Passkey
    var apple: Bool { ["iphone", "ipad", "mac"].contains(passkey.device) }
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 12) {
                Image(systemName: passkey.device == "mac" ? "touchid" : apple ? "faceid" : "key.horizontal")
                    .font(.system(size: Metrics.type(16), weight: .medium)).frame(width: 30).foregroundStyle(.secondary)
                VStack(alignment: .leading, spacing: 2) {
                    Text(passkey.synced && apple ? t("ios.settings.icloud_passkey", "iCloud Keychain passkey") : t("ios.settings.passkey_on", "{unlock} on {device}", ["unlock": OwnWingID.Kind.unlock(passkey.device), "device": OwnWingID.Kind.name(passkey.device)]))
                    Text(passkey.synced ? t("ios.settings.passkey_made_synced", "Made on {device} · syncs to your Apple devices", ["device": OwnWingID.Kind.name(passkey.device)]) : t("ios.settings.passkey_made_local", "Made on {device} · stays on that device", ["device": OwnWingID.Kind.name(passkey.device)]))
                        .font(.caption).foregroundStyle(.secondary)
                }
            }
            VStack(alignment: .leading, spacing: 6) {
                ForEach(passkey.devices, id: \.device) { d in
                    HStack(spacing: 8) {
                        Image(systemName: OwnWingID.Kind.symbol(d.device)).font(.caption).frame(width: 18)
                        Text(OwnWingID.Kind.name(d.device)).font(.subheadline.weight(.medium))
                        Spacer(minLength: 8)
                        Text(d.lastUsedAt == nil ? t("ios.settings.not_used_yet", "not used yet") : t("ios.settings.used_ago", "used {ago}", ["ago": agoText(d.lastUsedAt)])).font(.caption).foregroundStyle(.secondary)
                    }
                }
            }
            .padding(.leading, 42)
        }
        .padding(.vertical, 4)
    }
}

/// Turning on "Sign in with Face ID": the OwnWing passcode once, checked by OwnWing, then kept
/// behind Face ID.
struct KeepPasscodeSheet: View {
    var done: () -> Void
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var passcode = ""
    @State private var busy = false
    @State private var error: String?

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    SecureField(t("ios.settings.ownwing_passcode", "OwnWing passcode"), text: $passcode).textContentType(.password).submitLabel(.done).onSubmit(save)
                } footer: {
                    Text(error ?? (AppleDevice.isMac ? t("ios.settings.keep_footer_mac", "OwnWing checks it, then it stays on this Mac behind {unlock}. Signing in again becomes a glance.", ["unlock": Biometry.current.name]) : t("ios.settings.keep_footer", "OwnWing checks it, then it stays on this iPhone behind {unlock}. Signing in again becomes a glance.", ["unlock": Biometry.current.name])))
                        .foregroundStyle(error == nil ? Palette.label2 : Palette.danger)
                }
            }
            .navigationTitle(t("ios.settings.keep_title", "Sign in with {unlock}", ["unlock": Biometry.current.name]))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.settings.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(action: save) { if busy { ProgressView() } else { Text(t("ios.settings.turn_on", "Turn on")) } }.disabled(passcode.isEmpty || busy)
                }
            }
        }
        .onDisappear(perform: done)
    }

    func save() {
        guard !passcode.isEmpty, !busy else { return }
        busy = true
        error = nil
        let typed = passcode
        Task {
            do {
                try await app.ownwingID.verify(passcode: typed)
                try FaceSignIn.save(typed)
                Haptics.success()
                dismiss()
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
            busy = false
        }
    }
}

extension View {
    /// A Settings page's Save on the Mac: the default push button (Return) at the bottom trailing edge of the pane, as
    /// the Settings window's toolbar holds the panes; the iPhone keeps its Save in the top bar (the page's own toolbar,
    /// which skips it on the Mac).
    @ViewBuilder func macSaveBar(_ shown: Bool, busy: Bool, disabled: Bool, action: @escaping () -> Void) -> some View {
        #if os(macOS)
        safeAreaInset(edge: .bottom, spacing: 0) {
            if shown {
                HStack {
                    Spacer()
                    Button(action: action) {
                        if busy { ProgressView().controlSize(.small) } else { Text(t("ios.settings.save", "Save")) }
                    }
                    .buttonStyle(.borderedProminent)
                    .keyboardShortcut(.defaultAction)
                    .disabled(disabled)
                }
                .padding(.horizontal, 20)
                .padding(.vertical, 12)
                .background(.background)
            }
        }
        #else
        self
        #endif
    }
}
