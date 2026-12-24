import SwiftUI
import LocalAuthentication
import OwnWingCore
import OwnWingUI

/// Face ID / Touch ID before anything shows: on launch and after five minutes in the background.
@MainActor @Observable
final class Lock {
    private(set) var locked = true
    private(set) var error: String?
    private var backgroundedAt: Date?
    static let grace: TimeInterval = 5 * 60
    /// "Face ID only": no iPhone-passcode fallback when opening OwnWing (Settings)
    static let faceOnlyKey = "ownwing.lock.faceOnly"

    /// OWNWING_DEV_ROUTE=locked (Debug builds): the locked screen, for screenshots
    static var shown: Bool {
        #if DEBUG
        ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"] == "locked"
        #else
        false
        #endif
    }

    func didEnterBackground() { backgroundedAt = Date() }

    func willEnterForeground() {
        if let t = backgroundedAt, Date().timeIntervalSince(t) > Lock.grace { locked = true }
        backgroundedAt = nil
    }

    func unlock() async {
        if Lock.shown { return }
        let ctx = LAContext()
        var e: NSError?
        // "Face ID only": the face, no iPhone passcode; but a Face ID that is locked out after too
        // many misses still gets the passcode, or the app would be shut for good
        if UserDefaults.standard.bool(forKey: Lock.faceOnlyKey), ctx.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &e) {
            ctx.localizedFallbackTitle = ""
            do {
                if try await ctx.evaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, localizedReason: t("ios.app.lock.open_ownwing", "Open OwnWing")) {
                    locked = false
                    error = nil
                }
                return
            } catch let err as LAError where err.code == .biometryLockout {
                // fall through to the passcode below
            } catch {
                self.error = (error as? LAError)?.code == .userCancel ? nil : error.localizedDescription
                return
            }
        }
        let ctx2 = LAContext()
        ctx2.localizedFallbackTitle = t("ios.app.lock.use_passcode", "Use iPhone passcode")
        // Face ID, falling back to the iPhone's own passcode (never OwnWing's)
        guard ctx2.canEvaluatePolicy(.deviceOwnerAuthentication, error: &e) else {
            // no passcode set on the phone at all: nothing to check against
            locked = false
            return
        }
        do {
            if try await ctx2.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: t("ios.app.lock.open_ownwing", "Open OwnWing")) {
                locked = false
                error = nil
            }
        } catch {
            self.error = (error as? LAError)?.code == .userCancel ? nil : error.localizedDescription
        }
    }
}

/// Locked: Luna keeps watch until Face ID (or the iPhone's passcode) opens it.
struct LockView: View {
    let lock: Lock
    var body: some View {
        Moment(.locked, title: t("ios.app.lock.locked", "OwnWing is locked"),
               message: t("ios.app.lock.unlock_to_open", "Unlock with {biometry} to open your apps.", ["biometry": Biometry.current.name]),
               floor: 0.44, height: 230) {
            if let e = lock.error { Text(e).font(.footnote.weight(.semibold)).multilineTextAlignment(.center) }
            unlockButton.buttonStyle(.room(.ink))
        }
        .overlay(alignment: .topLeading) { AppMark(.home, size: 38).padding(.leading, 20).padding(.top, 5).accessibilityHidden(true) }
        .room(.ownwing)
        .task { await lock.unlock() }
    }

    var unlockButton: some View {
        Button { Task { await lock.unlock() } } label: { Label(t("ios.app.lock.unlock_with", "Unlock with {biometry}", ["biometry": Biometry.current.name]), systemImage: Biometry.current.symbol) }
    }
}

/// The one sign-in: the OwnWing passcode, or Face ID when the passcode is kept behind it. After
/// that, Face ID opens the app.
struct OwnWingSignInView: View {
    @Environment(AppModel.self) private var app
    @State private var passcode = ""
    @AppStorage(AppModel.usernameKey) private var username = ""
    @State private var busy = false
    @State private var error: String?
    @State private var keepForFace = true
    @State private var faceOn = FaceSignIn.isOn
    /// which button is busy (Face ID or the passcode)
    @State private var usingFace = false
    /// The passcode was right and OwnWing wants the two-step code too.
    @State private var pending: Pending?
    @State private var code = ""

    struct Pending {
        let username: String?
        let passcode: String
        /// keep the passcode behind Face ID once signed in
        let keep: Bool
        let message: String
    }

    var body: some View {
        if let pending { codeView(pending) } else { passcodeView }
    }

    /// Two-step codes: the 6-digit code from their authenticator (Passwords fills it in).
    func codeView(_ p: Pending) -> some View {
        SignInPage(title: t("ios.app.signin.code_title", "Enter your code"), subtitle: t("ios.app.signin.code_subtitle", "The 6-digit code from your authenticator app for OwnWing.")) {
            FieldRow(t("ios.app.signin.code", "Code")) {
                TextField(t("ios.app.signin.code_placeholder", "123 456"), text: $code)
                    .textContentType(.oneTimeCode).keyboardType(.numberPad)
                    .submitLabel(.go).onSubmit(submitCode)
            }
            if let error { ErrorLine(error) }
            SignInButton(busy: busy, title: t("ios.app.signin.continue", "Continue"), action: submitCode)
                .disabled(code.filter(\.isNumber).count != 6 || busy)
            Button(t("ios.app.signin.another_account", "Use Another Account")) { pending = nil; code = ""; error = nil }
                .typeface(.label).foregroundStyle(Palette.accentText).frame(maxWidth: .infinity, minHeight: 44)
            Text(t("ios.app.signin.lost_code", "Lost it? Your OwnWing admin can turn two-step codes off for you."))
                .font(.footnote).foregroundStyle(Palette.label2).multilineTextAlignment(.center).frame(maxWidth: .infinity)
        }
    }

    /// Username and passcode; with Face ID sign-in on, a second button that starts Face ID only when tapped (it
    /// never starts by itself).
    var passcodeView: some View {
        SignInPage(title: t("ios.app.signin.title", "Come on in"), subtitle: t("ios.app.signin.subtitle", "Sign in to OwnWing on {host}", ["host": app.ownwingIDHost])) {
            if let notice = app.signInNotice {
                Label(notice, systemImage: "info.circle")
                    .font(.footnote).foregroundStyle(Palette.label)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(14)
                    .background(Palette.accentSoft, in: RoundedRectangle(cornerRadius: Metrics.fieldRadius))
            }
            FieldRow(t("ios.app.signin.username", "Username")) {
                TextField(t("ios.app.signin.username", "Username"), text: $username)
                    .textContentType(.username).textInputAutocapitalization(.never).autocorrectionDisabled()
            }
            FieldRow(t("ios.app.signin.passcode", "Passcode")) {
                SecureField(t("ios.app.signin.passcode", "Passcode"), text: $passcode).textContentType(.password).submitLabel(.go).onSubmit(submit)
            }
            if Biometry.available && !faceOn {
                Toggle(isOn: $keepForFace) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(t("ios.app.signin.biometry_next_time", "Use {biometry} next time", ["biometry": Biometry.current.name])).font(.callout.weight(.semibold)).foregroundStyle(Palette.label)
                        Text(t("ios.app.signin.passcode_stays", "The passcode stays on this iPhone, behind {biometry}.", ["biometry": Biometry.current.name])).font(.footnote).foregroundStyle(Palette.label2)
                    }
                }
                .tint(Palette.accent)
            }
            if let error { ErrorLine(error) }
            SignInButton(busy: busy && !usingFace, title: t("ios.app.signin.sign_in", "Sign in"), action: submit)
                .disabled(passcode.isEmpty || username.trimmingCharacters(in: .whitespaces).isEmpty || busy)
            if faceOn {
                Button(action: withFace) {
                    if busy && usingFace { ProgressView().tint(Palette.accentText).controlSize(.regular) } else { Label(t("ios.app.signin.with_biometry", "Use {biometry}", ["biometry": Biometry.current.name]), systemImage: Biometry.current.symbol) }
                }
                .buttonStyle(.secondary)
                .disabled(busy)
            }
            Text(t("ios.app.signin.new_here", "New here? Open the invite link you were sent, choose a passcode, then sign in here."))
                .font(.footnote).foregroundStyle(Palette.label2).multilineTextAlignment(.center).frame(maxWidth: .infinity)
            Group {
                if app.addingAccount {
                    // another person on this iPhone: back to whoever was open
                    Button(t("ios.app.signin.cancel_adding", "Cancel")) { Task { await app.cancelAddingAccount() } }
                } else {
                    Button(t("ios.app.signin.another_server", "Use another server")) { app.changeServer() }
                }
            }
            .typeface(.label).foregroundStyle(Palette.accentText)
            .frame(maxWidth: .infinity, minHeight: 44)
            .disabled(busy)
        }
        // Face ID sign-in is each person's own (their username's)
        .onChange(of: username) { _, _ in faceOn = FaceSignIn.isOn }
    }

    func submit() {
        guard !busy, !passcode.isEmpty, !username.trimmingCharacters(in: .whitespaces).isEmpty else { return }
        busy = true
        error = nil
        let typed = passcode
        Task {
            do {
                try await app.signIn(username: username, passcode: typed)
                if Biometry.available && (keepForFace || faceOn) { try? FaceSignIn.save(typed) }
                passcode = ""
                Haptics.success()
                await app.reportSecurity()
            } catch let e as OwnWingID.CodeRequired {
                pending = Pending(username: username, passcode: typed, keep: Biometry.available && (keepForFace || faceOn), message: e.message)
                passcode = ""
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
            busy = false
        }
    }

    func withFace() {
        guard !busy else { return }
        let u = username.trimmingCharacters(in: .whitespaces)
        // the kept passcode goes with a username; ask for it before Face ID, not after
        guard !u.isEmpty else { error = t("ios.app.signin.enter_username", "Enter your username, then sign in with {biometry}.", ["biometry": Biometry.current.name]); return }
        busy = true
        usingFace = true
        error = nil
        Task {
            do {
                let kept = try await FaceSignIn.read(reason: t("ios.app.signin.reason", "Sign in to OwnWing"))
                do {
                    try await app.signIn(username: u, passcode: kept)
                } catch let e as OwnWingID.CodeRequired {
                    // the kept passcode was right; the code is what's missing
                    pending = Pending(username: u, passcode: kept, keep: false, message: e.message)
                    busy = false
                    return
                }
                Haptics.success()
                await app.reportSecurity()
            } catch let e as LAError where e.code == .userCancel || e.code == .appCancel || e.code == .systemCancel {
                // they chose the passcode instead
            } catch let e as FaceSignIn.Failure {
                faceOn = FaceSignIn.isOn
                self.error = e.localizedDescription
            } catch {
                Haptics.error()
                // a passcode changed at OwnWing: the kept one is stale
                if Loadable<Int>.apiError(error).isUnauthorized { FaceSignIn.clear(); faceOn = false }
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
            busy = false
            usingFace = false
        }
    }
}

extension OwnWingSignInView {
    func submitCode() {
        guard let p = pending, code.filter(\.isNumber).count == 6, !busy else { return }
        busy = true
        error = nil
        let typed = code
        Task {
            do {
                try await app.signIn(username: p.username, passcode: p.passcode, totp: typed)
                if p.keep { try? FaceSignIn.save(p.passcode) }
                pending = nil
                code = ""
                Haptics.success()
                await app.reportSecurity()
            } catch let e as OwnWingID.CodeRequired {
                Haptics.error()
                code = ""
                self.error = e.message
            } catch {
                Haptics.error()
                code = ""
                // locked after wrong codes, or the passcode stopped working: back to the start
                pending = nil
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
            busy = false
        }
    }
}

/// The sign-in screens' frame: Owen brings the key to the house, both on the paint, and what to fill in is on the
/// sheet under them, in a column no wider than a phone.
struct SignInPage<Content: View>: View {
    let title: String
    let subtitle: String
    @ViewBuilder let content: () -> Content

    var body: some View {
        ScrollView {
            VStack(spacing: 0) {
                SignInScene()
                VStack(alignment: .leading, spacing: 16) {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(title).typeface(.page).foregroundStyle(Palette.label).accessibilityAddTraits(.isHeader)
                        Text(subtitle).font(.callout.weight(.medium)).foregroundStyle(Brand.ink2)
                    }
                    content()
                }
                .padding(.horizontal, 20).padding(.top, 26).padding(.bottom, 32)
                .frame(maxWidth: 460)
                .frame(maxWidth: .infinity)
                .background(Brand.surface, in: UnevenRoundedRectangle(topLeadingRadius: Metrics.sheetRadius, topTrailingRadius: Metrics.sheetRadius))
                .background(alignment: .top) { Brand.paint.frame(height: Metrics.sheetRadius) }
            }
        }
        .scrollDismissesKeyboard(.interactively)
        .scrollBounceBehavior(.basedOnSize)
        .background { VStack(spacing: 0) { SignInScene.sky.frame(height: 200); Brand.surface }.ignoresSafeArea() }
        .room(.ownwing)
    }
}

/// The house on the paint, and Owen coming in with the key.
private struct SignInScene: View {
    static let sky = Color(light: 0xF5F7FF, dark: 0x323B78)

    var body: some View {
        ZStack(alignment: .bottom) {
            VStack(spacing: 0) { Self.sky; Brand.paint.frame(height: 84) }
            ZStack(alignment: .bottom) {
                DrawingView(.house, height: 222, alive: true).offset(x: 50)
                DrawingView(.owenKey, height: 106, alive: true).offset(x: -98, y: 6)
            }
            .padding(.bottom, 43)
        }
        .frame(height: 299)
        .frame(maxWidth: .infinity)
        .clipped()
        .accessibilityHidden(true)
    }
}

/// The page's action.
struct SignInButton: View {
    let busy: Bool
    let title: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            if busy { ProgressView().tint(Palette.accentInk).controlSize(.regular) } else { Text(title) }
        }
        .buttonStyle(.primary)
    }
}

/// A refusal, in red, under the fields.
struct ErrorLine: View {
    let text: String
    init(_ text: String) { self.text = text }
    var body: some View {
        Label(text, systemImage: "exclamationmark.circle.fill").font(.footnote).foregroundStyle(Palette.danger)
    }
}
