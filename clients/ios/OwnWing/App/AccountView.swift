import SwiftUI
import OwnWingCore
import OwnWingUI
#if canImport(LocalAuthentication)
import LocalAuthentication
#endif

// The pieces Settings' account pages share (SettingsView.swift, SettingsPages.swift, PeopleView.swift):
// the kinds of account, Face ID before an admin change, an activity row, changing the passcode,
// and the appearance setting.

func dayText(_ ms: Double) -> String { Date(timeIntervalSince1970: ms / 1000).formatted(Date.FormatStyle(date: .abbreviated, time: .omitted).locale(I18n.locale)) }

/// The kinds of account, in the web's words (`kindLabel`, `kindAbout`).
enum AccountKind: String, CaseIterable, Identifiable {
    case admin, member, child, guest
    var id: String { rawValue }
    var label: String {
        switch self {
        case .admin: t("ios.app.account.kind_admin", "Admin")
        case .member: t("ios.app.account.kind_member", "Member")
        case .child: t("ios.app.account.kind_child", "Child")
        case .guest: t("ios.app.account.kind_guest", "Guest")
        }
    }
    var about: String {
        switch self {
        case .admin: t("ios.app.account.about_admin", "Their own apps and data, and they manage people.")
        case .member: t("ios.app.account.about_member", "Their own apps and data; they manage their own sign-in.")
        case .child: t("ios.app.account.about_child", "Only what you allow; you look after their sign-in.")
        case .guest: t("ios.app.account.about_guest", "No space of their own; only what is shared with them.")
        }
    }
    static func label(_ kind: String, owner: Bool = false) -> String { owner ? t("ios.app.account.kind_owner", "Owner") : (AccountKind(rawValue: kind)?.label ?? t("ios.app.account.kind_member", "Member")) }
}

/// Face ID (or the iPhone passcode) right before an admin change. OwnWing checks it: the change
/// carries a step-up token signed by this phone's key, which reuses this Face ID instead of asking
/// again (`StepUpKey`).
@MainActor func confirmIdentity(_ reason: String) async -> Bool {
    #if canImport(LocalAuthentication)
    let ctx = LAContext()
    var e: NSError?
    guard ctx.canEvaluatePolicy(.deviceOwnerAuthentication, error: &e) else { return false }
    let ok = (try? await ctx.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: reason)) ?? false
    if ok { StepUpKey.shared.remember(ctx) }
    return ok
    #else
    return true
    #endif
}

struct EventRow: View {
    let event: OwnWingID.AuditEvent
    let names: [String: String]
    var unknown: String? = nil
    var body: some View {
        let d = OwnWingID.describe(event, names: names, unknown: unknown)
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            Circle().fill(tint(d.tone)).frame(width: 8, height: 8)
            VStack(alignment: .leading, spacing: 2) {
                Text(d.text).font(.subheadline).foregroundStyle(Palette.label)
                if let ip = event.ip { Text(t("ios.app.account.from_ip", "from {ip}", ["ip": ip])).font(.caption).foregroundStyle(Palette.label2) }
            }
            Spacer(minLength: 8)
            Text(agoText(event.at)).font(.caption).foregroundStyle(Palette.label2)
        }
        .padding(.vertical, 2)
        .accessibilityElement(children: .combine)
    }
    func tint(_ tone: OwnWingID.Tone) -> Color {
        switch tone {
        case .ok: Palette.success
        case .off: Palette.danger
        case .admin: Palette.accentText
        case .plain: Palette.label3
        }
    }
}

/// Change your passcode: the current one, then the new one twice (as on the web).
struct ChangePasscodeSheet: View {
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var current = ""
    @State private var new = ""
    @State private var again = ""
    @State private var busy = false
    @State private var error: String?

    var body: some View {
        NavigationStack {
            GroupedList {
                Section { SecureField(t("ios.app.account.current_passcode", "Current passcode"), text: $current).textContentType(.password) }
                Section {
                    SecureField(t("ios.app.account.new_passcode", "New passcode"), text: $new).textContentType(.newPassword)
                    SecureField(t("ios.app.account.again", "Again"), text: $again).textContentType(.newPassword)
                } footer: {
                    Text(error ?? t("ios.app.account.passcode_help", "At least 8 characters. A short sentence is easy to remember. If Sign in with {biometry} is on, it keeps the new one.", ["biometry": Biometry.current.name]))
                        .foregroundStyle(error == nil ? Palette.label2 : Palette.danger)
                }
            }
            .navigationTitle(t("ios.app.account.change_passcode", "Change passcode"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.app.account.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(action: save) { if busy { ProgressView() } else { Text(t("ios.app.account.save", "Save")) } }.disabled(busy || current.isEmpty || new.count < 8 || again.isEmpty)
                }
            }
        }
    }

    func save() {
        guard new == again else { error = t("ios.app.account.different", "The two passcodes are different."); return }
        busy = true
        error = nil
        let (c, n) = (current, new)
        Task {
            do {
                try await app.ownwingID.changePasscode(current: c, new: n)
                if FaceSignIn.isOn { try? FaceSignIn.save(n) }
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

/// Light, dark, or the iPhone's choice ("Automatic", as iOS says), for every app: one setting,
/// kept by OwnWing so the web follows it too.
enum OwnWingAppearance: String, CaseIterable, Identifiable {
    case system, light, dark
    static let key = "ownwing.appearance"
    var id: String { rawValue }
    var label: String {
        switch self {
        case .system: t("ios.app.account.appearance_auto", "Automatic")
        case .light: t("ios.app.account.appearance_light", "Light")
        case .dark: t("ios.app.account.appearance_dark", "Dark")
        }
    }
    var scheme: ColorScheme? { self == .light ? .light : self == .dark ? .dark : nil }
}
