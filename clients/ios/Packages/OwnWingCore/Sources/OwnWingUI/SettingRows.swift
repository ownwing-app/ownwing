import SwiftUI
import OwnWingCore

// The rows of every settings screen, OwnWing's and each module's: an icon on its tile, a label, a value;
// the person's card first, Sign out last.

/// A row's icon on its tile: the app's own soft colour, the icon in its text colour.
public struct IconChip: View {
    /// The tile's side, for a logo or an avatar standing in its place in a row.
    public static let size: CGFloat = 34
    let symbol: String
    let color: Color?
    @Environment(\.room) private var room
    /// `color`: a thing's own (a calendar's, a list's) instead of the app's.
    public init(_ symbol: String, color: Color? = nil) { self.symbol = symbol; self.color = color }

    public var body: some View {
        let style = color?.room ?? room
        Image(systemName: symbol)
            .font(.system(size: 16, weight: .semibold))
            .foregroundStyle(style.text)
            .frame(width: Self.size, height: Self.size)
            .background(style.soft, in: RoundedRectangle(cornerRadius: 11))
            .accessibilityHidden(true)
    }
}

/// A Settings row: its chip, its label (a line under it when there is a `subtitle`), and a value on
/// the right. `external`: it opens Safari, so it ends with an arrow; `chevron`: a
/// button that opens a page (a `NavigationLink` draws its own).
public struct SettingLabel<Icon: View>: View {
    let title: String
    var subtitle: String?
    var value: String?
    var external = false
    var chevron = false
    let icon: Icon

    public init(_ title: String, subtitle: String? = nil, value: String? = nil, external: Bool = false, chevron: Bool = false, @ViewBuilder icon: () -> Icon) {
        self.title = title; self.subtitle = subtitle; self.value = value; self.external = external; self.chevron = chevron; self.icon = icon()
    }

    public var body: some View {
        HStack(spacing: 8) {
            Label {
                VStack(alignment: .leading, spacing: 1) {
                    Text(title).fontWeight(.medium).foregroundStyle(Palette.label).lineLimit(2)
                    if let subtitle { Text(subtitle).font(.footnote).foregroundStyle(Palette.label2).lineLimit(2) }
                }
            } icon: {
                icon
            }
            .labelStyle(SettingLabelStyle())
            Spacer(minLength: 8)
            if let value { Text(value).foregroundStyle(Palette.label2).lineLimit(1).monospacedDigit() }
            if external {
                Image(systemName: "arrow.up.forward").font(.footnote.weight(.semibold)).foregroundStyle(Palette.label3)
            } else if chevron {
                Image(systemName: "chevron.forward").font(.footnote.weight(.semibold)).foregroundStyle(Palette.label3)
            }
        }
    }
}

/// A chip and a label, 14 pt apart, centred on the row (Settings' rhythm).
public struct SettingLabelStyle: LabelStyle {
    public init() {}
    public func makeBody(configuration: Configuration) -> some View {
        HStack(spacing: 14) {
            configuration.icon
            configuration.title
        }
    }
}

/// The person's card that opens every settings screen: their initials, their name, "OwnWing account, devices and sign-in".
public struct OwnWingPersonCard: View {
    let name: String
    @Environment(\.room) private var room
    public init(name: String) { self.name = name }
    public var body: some View {
        HStack(spacing: 14) {
            OwnWingAvatar(name: name, me: true, size: 52)
            VStack(alignment: .leading, spacing: 2) {
                Text(name).typeface(.number(20)).foregroundStyle(Palette.label).lineLimit(1)
                Text(t("ios.settings.profile_subtitle", "OwnWing account, devices and sign-in")).font(.subheadline).foregroundStyle(Brand.ink2)
            }
            Spacer(minLength: 8)
            Image(systemName: "chevron.forward").font(.footnote.weight(.semibold)).foregroundStyle(Palette.label)
        }
        .padding(16)
        .background(room.soft, in: RoundedRectangle(cornerRadius: Metrics.cardRadius))
        .contentShape(Rectangle())
    }
}

/// A module's Settings, first group: who is signed in; a tap opens Your OwnWing account. Settings
/// shown in a sheet pass `open` (close the sheet, then `openAccount`): Your OwnWing account is a
/// sheet of the app's, and only one sheet shows at a time.
public struct ModuleSettingsYou: View {
    @Environment(\.ownwingAccount) private var account
    var open: (() -> Void)?
    public init(open: (() -> Void)? = nil) { self.open = open }
    public var body: some View {
        if let account {
            Section {
                Button { if let open { open() } else { account.openAccount() } } label: {
                    OwnWingPersonCard(name: account.name)
                }
                .buttonStyle(PressStyle())
                .listRowInsets(.sheet)
                .listRowSeparator(.hidden)
                .accessibilityIdentifier("module.settings.account")
            }
        }
    }
}

/// "Light or dark" in a module's Appearance group: one setting for every app, in Your OwnWing account.
/// `open`: as `ModuleSettingsYou`'s, for settings shown in a sheet.
public struct ModuleSettingsScheme: View {
    @Environment(\.ownwingAccount) private var account
    var open: (() -> Void)?
    public init(open: (() -> Void)? = nil) { self.open = open }
    public var body: some View {
        if let account {
            Button { if let open { open() } else { account.openAccount() } } label: {
                SettingLabel(t("ios.ui.light_or_dark", "Light or dark"), value: t("ios.ui.your_account", "Your OwnWing account"), chevron: true) { IconChip("circle.lefthalf.filled") }
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
        }
    }
}

/// A module's Settings, last group: Sign out, alone and red, with the avatar menu's confirmation.
public struct ModuleSettingsSignOut: View {
    @Environment(\.ownwingAccount) private var account
    @State private var confirm = false
    public init() {}
    public var body: some View {
        if let account {
            Section {
                Button(role: .destructive) { confirm = true } label: {
                    Text(t("ios.ui.sign_out", "Sign out"))
                }
                .buttonStyle(.room(.danger, wide: true, small: true))
                .listRowSeparator(.hidden)
                .accessibilityIdentifier("module.settings.signout")
                .ownwingSignOutConfirmation(isPresented: $confirm, account: account)
            }
        }
    }
}

public extension View {
    /// "Sign out of OwnWing?": the one confirmation before a module signs the iPhone out of every app.
    func ownwingSignOutConfirmation(isPresented: Binding<Bool>, account: OwnWingAccount?) -> some View {
        confirmationDialog(t("ios.ui.sign_out_title", "Sign out of OwnWing?"), isPresented: isPresented, titleVisibility: .visible) {
            Button(t("ios.ui.sign_out", "Sign out"), role: .destructive) { account?.signOut() }
        } message: {
            Text(t("ios.ui.sign_out_message", "Every app on this iPhone signs out. You'll need to sign in again."))
        }
    }
}
