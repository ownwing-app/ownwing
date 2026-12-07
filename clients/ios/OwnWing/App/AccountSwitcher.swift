import SwiftUI
import OwnWingCore
import OwnWingUI

/// Settings › OwnWing: the other people signed in on this iPhone (a shared phone), each a tap
/// away, and "Add another account". Every module's avatar menu has the same (`ModuleAccountMenu`).
struct AccountsSection: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        if !app.devMode {
            Section {
                ForEach(app.accounts.others) { a in
                    Button {
                        Haptics.selection()
                        Task { await app.switchAccount(to: a.sub) }
                    } label: {
                        HStack(spacing: 12) {
                            OwnWingAvatar(name: a.name, seed: a.sub, size: 32)
                            VStack(alignment: .leading, spacing: 1) {
                                Text(a.name).foregroundStyle(Palette.label)
                                Text("@\(a.username)").font(.caption).foregroundStyle(Palette.label2)
                            }
                            Spacer()
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityIdentifier("settings.account.\(a.username)")
                }
                Button {
                    Task { await app.beginAddingAccount() }
                } label: {
                    SettingLabel(t("ios.settings.accounts.add", "Add another account")) { IconChip("person.badge.plus", .blue) }
                }
                .foregroundStyle(Palette.label)
                .accessibilityIdentifier("settings.account.add")
            } header: {
                Text(app.accounts.others.isEmpty ? (AppleDevice.isMac ? t("ios.settings.accounts.title_one_mac", "Accounts on this Mac") : t("ios.settings.accounts.title_one", "Accounts on this iPhone")) : t("ios.settings.accounts.switch", "Switch account"))
            } footer: {
                Text(t("ios.settings.accounts.footer", "Each person keeps their own sign-in and apps here. Signing out removes only the account that's open."))
            }
        }
    }
}
