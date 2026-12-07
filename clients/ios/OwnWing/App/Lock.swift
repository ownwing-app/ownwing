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

    func didEnterBackground() { backgroundedAt = Date() }

    func willEnterForeground() {
        if let t = backgroundedAt, Date().timeIntervalSince(t) > Lock.grace { locked = true }
        backgroundedAt = nil
    }

    func unlock() async {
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
        ctx2.localizedFallbackTitle = (AppleDevice.isMac ? t("ios.app.lock.use_passcode_mac", "Use Mac password") : t("ios.app.lock.use_passcode", "Use iPhone passcode"))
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

struct LockView: View {
    let lock: Lock
    var body: some View {
        VStack(spacing: 14) {
            Spacer()
            OwnWingMark(size: 64)
            Text(t("ios.app.lock.locked", "OwnWing is locked")).font(Platform.isMac ? .title.weight(.bold) : .title2.weight(.bold)).foregroundStyle(Palette.label)
            Text(t("ios.app.lock.unlock_to_open", "Unlock with {biometry} to open your apps.", ["biometry": Biometry.current.name])).font(Platform.isMac ? .body : .subheadline).foregroundStyle(Palette.label2)
            if let e = lock.error { Text(e).font(SignInMetrics.note).foregroundStyle(Palette.danger).multilineTextAlignment(.center) }
            if Platform.isMac {
                // a Mac's lock: the default push button under the words, Return unlocks
                unlockButton.primaryActionButton().padding(.top, 8)
                Spacer()
            } else {
                Spacer()
                unlockButton
                    .buttonStyle(PrimaryButtonStyle())
                    .frame(maxWidth: 420)
                    .padding(.horizontal, 24)
                    .padding(.bottom, 24)
            }
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Palette.bg.ignoresSafeArea())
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
            Card(padding: SignInMetrics.cardPadding) {
                VStack(alignment: .leading, spacing: SignInMetrics.spacing) {
                    FieldRow(t("ios.app.signin.code", "Code")) {
                        TextField(t("ios.app.signin.code_placeholder", "123 456"), text: $code)
                            .textContentType(.oneTimeCode).keyboardType(.numberPad)
                            .submitLabel(.go).onSubmit(submitCode)
                    }
                    if let error { ErrorLine(error) }
                    SignInButton(prominent: true, busy: busy, title: t("ios.app.signin.continue", "Continue"), action: submitCode)
                        .disabled(code.filter(\.isNumber).count != 6 || busy)
                }
            }
            Button(t("ios.app.signin.another_account", "Use Another Account")) { pending = nil; code = ""; error = nil }
                .font(.body.weight(.medium)).foregroundStyle(Palette.accentText)
            Text(t("ios.app.signin.lost_code", "Lost it? Your OwnWing admin can turn two-step codes off for you."))
                .font(SignInMetrics.note).foregroundStyle(Palette.label2).multilineTextAlignment(.center)
        }
    }

    /// Username and passcode in one card; with Face ID sign-in on, a button above them that starts
    /// Face ID only when tapped (it never starts by itself).
    var passcodeView: some View {
        SignInPage(title: t("ios.app.signin.title", "Sign in to OwnWing"), subtitle: t("ios.app.signin.subtitle", "One sign-in for all your OwnWing apps.")) {
            if let notice = app.signInNotice {
                Label(notice, systemImage: "info.circle.fill")
                    .font(SignInMetrics.note).foregroundStyle(Palette.accentText)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(14)
                    .background(Palette.accentSoft, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            }
            Card(padding: SignInMetrics.cardPadding) {
                VStack(alignment: .leading, spacing: SignInMetrics.spacing) {
                    if faceOn {
                        Button(action: withFace) {
                            Group {
                                if busy && usingFace { ProgressView().tint(Palette.primaryInk).controlSize(Platform.isMac ? .small : .regular) } else { Label(t("ios.app.signin.with_biometry", "Sign in with {biometry}", ["biometry": Biometry.current.name]), systemImage: Biometry.current.symbol) }
                            }
                            .frame(maxWidth: .infinity)
                        }
                        // the Mac: a large prominent push button across the card (Return stays the passcode's)
                        .wideActionButton()
                        .disabled(busy)
                        OrDivider()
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
                                Text(t("ios.app.signin.biometry_next_time", "Use {biometry} next time", ["biometry": Biometry.current.name])).font(.subheadline.weight(.medium)).foregroundStyle(Palette.label)
                                Text((AppleDevice.isMac ? t("ios.app.signin.passcode_stays_mac", "The passcode stays on this Mac, behind {biometry}.", ["biometry": Biometry.current.name]) : t("ios.app.signin.passcode_stays", "The passcode stays on this iPhone, behind {biometry}.", ["biometry": Biometry.current.name]))).font(.caption).foregroundStyle(Palette.label2)
                            }
                        }
                        .tint(Palette.accent)
                        #if os(macOS)
                        .toggleStyle(.checkbox)
                        #endif
                    }
                    if let error { ErrorLine(error) }
                    SignInButton(prominent: !faceOn, busy: busy && !usingFace, title: t("ios.app.signin.sign_in", "Sign In"), action: submit)
                        .disabled(passcode.isEmpty || username.trimmingCharacters(in: .whitespaces).isEmpty || busy)
                }
            }
            Text(t("ios.app.signin.new_here", "New here? Open the invite link you were sent, choose a passcode, then sign in here."))
                .font(SignInMetrics.note).foregroundStyle(Palette.label2).multilineTextAlignment(.center)
            VStack(spacing: 4) {
                Label(t("ios.app.signin.private", "OwnWing · {host} · private to your server", ["host": app.ownwingIDHost]), systemImage: "lock.fill")
                    .foregroundStyle(Palette.label2)
                if app.addingAccount {
                    // another person on this iPhone: back to whoever was open
                    Button(t("ios.app.signin.cancel_adding", "Cancel")) { Task { await app.cancelAddingAccount() } }
                        .fontWeight(.medium).foregroundStyle(Palette.accentText)
                        .disabled(busy)
                        #if os(macOS)
                        .keyboardShortcut(.cancelAction)
                        #endif
                } else {
                    Button(t("ios.app.signin.another_server", "Use Another Server")) { app.changeServer() }
                        .fontWeight(.medium).foregroundStyle(Palette.accentText)
                        .disabled(busy)
                }
            }
            .font(SignInMetrics.note)
            .padding(.top, 4)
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

/// The sign-in card's inside and the space between its parts: the iPhone's, and on the Mac a sign-in sheet's 20.
enum SignInMetrics {
    static var cardPadding: CGFloat { AppleDevice.isMac ? 20 : Metrics.cardPadding }
    static var spacing: CGFloat { AppleDevice.isMac ? 12 : 14 }
    /// a note under the card, a help line, a refusal: the iPhone's footnote, the Mac's 11 pt secondary
    static var note: Font { AppleDevice.isMac ? .subheadline : .footnote }
}

/// The sign-in screens' frame, as on OwnWing's web pages: the OwnWing mark, a title and a line, centred,
/// then the content in a column no wider than a phone.
struct SignInPage<Content: View>: View {
    let title: String
    let subtitle: String
    @ViewBuilder let content: () -> Content

    var body: some View {
        #if os(macOS)
        mac
        #else
        phone
        #endif
    }

    /// The Mac: a sign-in sheet's column in the middle of the window, 400 wide: the tile, a 22 pt title, a 13 pt line,
    /// the card; centred top to bottom while it fits, scrolling when it doesn't.
    var mac: some View {
        GeometryReader { geo in
            ScrollView {
                VStack(spacing: 20) {
                    VStack(spacing: 12) {
                        OwnWingMark(size: 64)
                        VStack(spacing: 4) {
                            Text(title).font(.title.weight(.bold)).foregroundStyle(Palette.label)
                            Text(subtitle).font(.body).foregroundStyle(Palette.label2)
                        }
                        .multilineTextAlignment(.center)
                    }
                    content()
                }
                .padding(20)
                .frame(maxWidth: 440)
                .frame(maxWidth: .infinity, minHeight: geo.size.height)
            }
        }
        .background(Palette.bg.ignoresSafeArea())
        .tint(Palette.accent)
    }

    var phone: some View {
        ScrollView {
            VStack(spacing: 20) {
                VStack(spacing: 14) {
                    OwnWingMark(size: 64)
                    VStack(spacing: 6) {
                        Text(title).font(.largeTitle.weight(.bold)).tracking(-0.4).foregroundStyle(Palette.label)
                        Text(subtitle).font(.body).foregroundStyle(Palette.label2)
                    }
                    .multilineTextAlignment(.center)
                }
                .padding(.top, 56)
                .padding(.bottom, 8)
                content()
            }
            .padding(.horizontal, 20)
            .padding(.bottom, 32)
            .frame(maxWidth: 460)
            .frame(maxWidth: .infinity)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(Palette.bg.ignoresSafeArea())
        .tint(Palette.accent)
    }
}

/// The card's action: the iPhone's full-width button (blue, or grey beside Face ID); on the Mac a large push button at
/// the card's trailing edge, the default one (Return) when it is the prominent one, as a Mac sheet's.
struct SignInButton: View {
    let prominent: Bool
    let busy: Bool
    let title: String
    let action: () -> Void

    var body: some View {
        let button = Button(action: action) {
            if busy {
                ProgressView().tint(prominent ? Palette.primaryInk : Palette.accentText).controlSize(Platform.isMac ? .small : .regular)
            } else {
                Text(title).frame(minWidth: Platform.isMac ? 64 : nil)
            }
        }
        if Platform.isMac {
            HStack {
                Spacer(minLength: 0)
                if prominent { button.primaryActionButton() } else { button.secondaryActionButton() }
            }
            .padding(.top, 4)
        } else if prominent {
            button.buttonStyle(PrimaryButtonStyle())
        } else {
            button.buttonStyle(SecondaryButtonStyle())
        }
    }
}

extension View {
    /// The Mac: a large prominent push button the card's width (the iPhone's full-width blue button elsewhere).
    @ViewBuilder func wideActionButton() -> some View {
        #if os(macOS)
        buttonStyle(.borderedProminent).controlSize(.large)
        #else
        buttonStyle(PrimaryButtonStyle())
        #endif
    }
}

/// "or", between Face ID and the passcode.
struct OrDivider: View {
    var body: some View {
        HStack(spacing: 12) {
            Rectangle().fill(Palette.separator).frame(height: 0.5)
            Text(t("ios.app.signin.or", "or")).font(.footnote.weight(.medium)).foregroundStyle(Palette.label2)
            Rectangle().fill(Palette.separator).frame(height: 0.5)
        }
        .accessibilityHidden(true)
    }
}

/// A refusal, in red, under the fields.
struct ErrorLine: View {
    let text: String
    init(_ text: String) { self.text = text }
    var body: some View {
        Label(text, systemImage: "exclamationmark.circle.fill").font(SignInMetrics.note).foregroundStyle(Palette.danger)
    }
}
