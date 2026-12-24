import SwiftUI
import OwnWingCore

/// The frame every module's sign-in uses: who it is, where it points, the fields, one action.
public struct SignInScreen<Fields: View>: View {
    let module: ModuleID
    let host: String
    let error: String?
    let busy: Bool
    let actionTitle: String
    let canSubmit: Bool
    let submit: () -> Void
    let fields: Fields

    public init(module: ModuleID, host: String, error: String?, busy: Bool, actionTitle: String = t("ios.ui.sign_in", "Sign in"), canSubmit: Bool, submit: @escaping () -> Void, @ViewBuilder fields: () -> Fields) {
        self.module = module; self.host = host; self.error = error; self.busy = busy; self.actionTitle = actionTitle
        self.canSubmit = canSubmit; self.submit = submit; self.fields = fields()
    }

    public var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                AppMark(module.mark, size: 56)
                VStack(alignment: .leading, spacing: 4) {
                    Text(t("ios.ui.sign_in_to", "Sign in to {app}", ["app": module.title])).typeface(.page).foregroundStyle(Palette.label)
                    Text(host).font(.subheadline).foregroundStyle(Palette.label2)
                }
                VStack(spacing: 14) { fields }
                if let error {
                    Label(error, systemImage: "exclamationmark.circle.fill").font(.footnote).foregroundStyle(Palette.danger)
                }
                Button(action: submit) {
                    if busy { ProgressView().tint(module.style.on).controlSize(.regular) } else { Text(actionTitle) }
                }
                .buttonStyle(.primary)
                .disabled(!canSubmit || busy)
                Text(t("ios.ui.sign_in_note", "OwnWing keeps the session in this iPhone's keychain. Change the server address in Settings."))
                    .font(.footnote).foregroundStyle(Palette.label2)
            }
            .padding(20)
        }
        .shellBackground()
        .room(module.style)
    }
}

/// A labelled field.
public struct FieldRow<Field: View>: View {
    let label: String
    let field: Field
    public init(_ label: String, @ViewBuilder field: () -> Field) { self.label = label; self.field = field() }
    public var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(label).font(.subheadline.weight(.medium)).foregroundStyle(Brand.ink2)
            field
                .fieldShell()
        }
    }
}
