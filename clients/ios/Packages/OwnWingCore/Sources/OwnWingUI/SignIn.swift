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
                Image(systemName: module.symbol)
                    .font(.system(size: 26, weight: .semibold))
                    .frame(width: 56, height: 56)
                    .foregroundStyle(module.style.accentInk)
                    .background(module.style.gradient, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                VStack(alignment: .leading, spacing: 4) {
                    Text(t("ios.ui.sign_in_to", "Sign in to {app}", ["app": module.title])).font(.largeTitle.weight(.bold)).foregroundStyle(Palette.label)
                    Text(host).font(.subheadline).foregroundStyle(Palette.label2)
                }
                Card { VStack(spacing: 14) { fields } }
                if let error {
                    Label(error, systemImage: "exclamationmark.circle.fill").font(.footnote).foregroundStyle(Palette.danger)
                }
                Button(action: submit) {
                    if busy { ProgressView().tint(Palette.primaryInk).controlSize(.regular) } else { Text(actionTitle) }
                }
                .buttonStyle(PrimaryButtonStyle())
                .disabled(!canSubmit || busy)
                .opacity(canSubmit ? 1 : 0.5)
                Text(t("ios.ui.sign_in_note", "OwnWing keeps the session in this iPhone's keychain. Change the server address in Settings."))
                    .font(.footnote).foregroundStyle(Palette.label2)
            }
            .padding(20)
        }
        .shellBackground()
    }
}

/// A labelled field in the sign-in card: a 48 pt well.
public struct FieldRow<Field: View>: View {
    let label: String
    let field: Field
    public init(_ label: String, @ViewBuilder field: () -> Field) { self.label = label; self.field = field() }
    public var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(label).font(.footnote.weight(.medium)).foregroundStyle(Palette.label2)
            field
                .font(.body)
                .tint(Palette.accent)
                .padding(.horizontal, 14)
                .frame(minHeight: 48)
                .background(Palette.card2, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        }
    }
}
