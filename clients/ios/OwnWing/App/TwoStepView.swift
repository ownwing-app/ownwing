import SwiftUI
import OwnWingCore
import OwnWingUI

/// Settings › Sign-in & security › Two-Step Codes, as the web's Security page: one switch. On asks
/// for a key in an authenticator (Passwords on this iPhone, or another device's app) and its first
/// code; off confirms, then Face ID (OwnWing wants a fresh check for it). A child can't turn
/// them off: their admin looks after their sign-in.
struct TwoStepPage: View {
    @Environment(AppModel.self) private var app
    @Environment(SettingsData.self) private var data
    @State private var setup = false
    @State private var askOff = false
    @State private var busy = false
    @State private var error: String?

    var on: Bool { data.account?.mfa == true }
    var child: Bool { (data.account?.user ?? app.person)?.kind == "child" }

    var body: some View {
        GroupedList {
            Section {
                Toggle(isOn: Binding(get: { on }, set: { want in
                    Haptics.selection()
                    if want { setup = true } else { askOff = true }
                })) {
                    SettingLabel(t("ios.settings.two_step", "Two-Step Codes")) { IconChip("lock.shield.fill", .blue) }
                }
                .disabled(busy || data.account == nil || (on && child))
                .accessibilityIdentifier("settings.two_step.toggle")
            } footer: {
                Text(on
                     ? t("ios.settings.two_step.footer_on", "On: a passcode sign-in also asks for the 6-digit code from your authenticator app.")
                     : t("ios.settings.two_step.footer_off", "With it on, a passcode alone can''t sign anyone in as you."))
            }
            if let error {
                Section { Text(error).foregroundStyle(Palette.danger) }
            }
        }
        .settingsTitle(t("ios.settings.two_step", "Two-Step Codes"))
        .navigationBarTitleDisplayMode(.inline)
        .sheet(isPresented: $setup) {
            TwoStepSetupSheet { Task { await data.load(app) } }
                .macSheet(height: 520)
        }
        .confirmationDialog(t("ios.settings.two_step.off_title", "Turn off two-step codes?"), isPresented: $askOff, titleVisibility: .visible) {
            Button(t("ios.settings.two_step.turn_off", "Turn Off"), role: .destructive) { turnOff() }
        } message: {
            Text(t("ios.settings.two_step.off_message", "A passcode alone will sign you in again."))
        }
        #if DEBUG
        // OWNWING_DEV_ROUTE=settings/two-step/setup: the setup sheet open, for screenshots
        .task { if DevFixture.route(endsWith: "two-step/setup") { try? await Task.sleep(for: .milliseconds(500)); setup = true } }
        #endif
    }

    func turnOff() {
        busy = true
        error = nil
        Task {
            defer { busy = false }
            guard await confirmIdentity(t("ios.settings.two_step.confirm_off", "Turn off two-step codes")) else { return }
            do {
                try await app.ownwingID.turnOffTwoStep(confirmed: true)
                Haptics.success()
                await data.load(app)
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
        }
    }
}

/// Turning two-step codes on: a new key, added to Passwords with one tap (iOS opens `otpauth://`
/// links there) or to another device's authenticator by its QR code or typed; then the first
/// 6-digit code it shows. Nothing changes until that code is right.
struct TwoStepSetupSheet: View {
    var done: () -> Void
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @Environment(\.openURL) private var openURL
    @State private var setup: OwnWingID.TwoStepSetup?
    @State private var code = ""
    @State private var busy = false
    @State private var message: (ok: Bool, text: String)?
    @State private var copied = false
    @FocusState private var typing: Bool

    var ready: Bool { !busy && code.filter(\.isNumber).count == 6 && message?.ok != true }

    var body: some View {
        NavigationStack {
            Form {
                if let setup {
                    Section {
                        if let url = URL(string: setup.uri) {
                            Button { openURL(url) } label: {
                                SettingLabel(t("ios.settings.two_step.add_passwords", "Add to Passwords"), chevron: true) { IconChip("key.fill", .gray) }
                            }
                            .foregroundStyle(Palette.label)
                            .accessibilityIdentifier("settings.two_step.passwords")
                        }
                        if let qr = QR.image(setup.uri) {
                            Image(platformImage: qr).interpolation(.none).resizable().scaledToFit()
                                .frame(width: 180, height: 180).padding(12)
                                .background(.white, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 6)
                                .accessibilityLabel(t("ios.settings.two_step.qr", "QR code of the key"))
                        }
                    } header: {
                        Text(t("ios.settings.two_step.add_header", "Add it to your authenticator"))
                    } footer: {
                        Text((AppleDevice.isMac ? t("ios.settings.two_step.add_footer_mac", "Passwords keeps the codes and fills them in on this Mac. For an authenticator on another device, scan the QR code or type the key.") : t("ios.settings.two_step.add_footer", "Passwords keeps the codes and fills them in on this iPhone. For an authenticator on another device, scan the QR code or type the key.")))
                    }
                    Section {
                        HStack {
                            Text(setup.groupedSecret).font(.body.monospaced()).foregroundStyle(Palette.label)
                                .textSelection(.enabled).environment(\.layoutDirection, .leftToRight)
                            Spacer(minLength: 8)
                            Button {
                                Pasteboard.copy(setup.secret)
                                Haptics.success()
                                copied = true
                            } label: {
                                Text(copied ? t("ios.settings.two_step.copied", "Copied") : t("ios.settings.two_step.copy", "Copy"))
                            }
                            .buttonStyle(.borderless)
                        }
                    } header: {
                        Text(t("ios.settings.two_step.key", "Or type this key"))
                    }
                    Section {
                        TextField(t("ios.settings.two_step.code", "Code"), text: $code, prompt: Text(verbatim: "000000"))
                            .keyboardType(.numberPad)
                            .textContentType(.oneTimeCode)
                            .font(.title3.monospacedDigit())
                            .focused($typing)
                            .onChange(of: code) { _, v in code = String(v.filter(\.isNumber).prefix(6)) }
                            .onSubmit(confirm)
                            .accessibilityIdentifier("settings.two_step.code")
                    } header: {
                        Text(t("ios.settings.two_step.then", "Then the 6-digit code it shows"))
                    } footer: {
                        if let message { Text(message.text).foregroundStyle(message.ok ? Palette.success : Palette.danger) }
                    }
                } else {
                    Section {
                        if let message { Text(message.text).foregroundStyle(Palette.danger) } else {
                            HStack { Spacer(); ProgressView(); Spacer() }
                        }
                    }
                }
            }
            .navigationTitle(t("ios.settings.two_step", "Two-Step Codes"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.settings.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(action: confirm) { if busy { ProgressView() } else { Text(t("ios.settings.two_step.turn_on", "Turn On")).bold() } }
                        .disabled(!ready)
                }
            }
        }
        .task { await begin() }
        .onDisappear(perform: done)
    }

    func begin() async {
        do {
            setup = try await app.ownwingID.beginTwoStep()
        } catch {
            #if DEBUG
            struct Sample: Decodable { struct Begin: Decodable { let data: OwnWingID.TwoStepSetup }; let begin: Begin }
            if app.devMode, let s = DevFixture.decode("OWNWING_DEV_TOTP", Sample.self) { setup = s.begin.data; return }
            #endif
            message = (false, Loadable<Int>.apiError(error).localizedDescription)
        }
    }

    func confirm() {
        guard ready else { return }
        busy = true
        message = nil
        Task {
            do {
                try await app.ownwingID.confirmTwoStep(code: code)
                Haptics.success()
                typing = false
                message = (true, t("ios.settings.two_step.on", "Two-step codes are on. A passcode sign-in now asks for one."))
                busy = false
                try? await Task.sleep(for: .seconds(1.8))
                dismiss()
            } catch {
                Haptics.error()
                message = (false, Loadable<Int>.apiError(error).localizedDescription)
                busy = false
            }
        }
    }
}
