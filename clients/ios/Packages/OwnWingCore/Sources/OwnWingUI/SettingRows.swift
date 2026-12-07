import SwiftUI
import OwnWingCore

// The rows of every settings screen, OwnWing's and each module's (ownwing-design § A settings
// screen): an icon chip, a label, a value in `label-2`; the person's card first, Sign out last.

/// A 29 pt icon chip: a white glyph on a coloured rounded square, as Apple's Settings draws them (20 pt on the Mac, as
/// System Settings draws its own).
public struct IconChip: View {
    /// The chip's side, for a mark or an avatar standing in a chip's place in a row.
    public static let size: CGFloat = AppleDevice.isMac ? 20 : 29
    let symbol: String
    let color: Color
    var glyph: Color = .white
    public init(_ symbol: String, _ tone: Tone) { self.symbol = symbol; self.color = tone.color }
    /// A module's own chip colours (its theme's tones, a state's colour), glyph white unless said.
    public init(_ symbol: String, color: Color, glyph: Color = .white) { self.symbol = symbol; self.color = color; self.glyph = glyph }

    /// The chips' colours: the system's, never OwnWing's retired orange.
    public enum Tone: Sendable {
        case blue, green, red, gray, indigo, purple, pink, teal
        public var color: Color {
            switch self {
            case .blue: Color(hex: 0x1068F0)
            case .green: Color(hex: 0x34C759)
            case .red: Color(hex: 0xFF3B30)
            case .gray: Color(hex: 0x8E8E93)
            case .indigo: Color(hex: 0x5856D6)
            case .purple: Color(hex: 0xAF52DE)
            case .pink: Color(hex: 0xFF2D55)
            case .teal: Color(hex: 0x30B0C7)
            }
        }
    }

    public var body: some View {
        Image(systemName: symbol)
            .font(.system(size: Metrics.type(15), weight: .semibold))
            .foregroundStyle(glyph)
            .frame(width: Self.size, height: Self.size)
            .background(color.gradient, in: RoundedRectangle(cornerRadius: AppleDevice.isMac ? 5 : 7, style: .continuous))
            .accessibilityHidden(true)
    }
}

/// A Settings row: its chip, its label (a line under it when there is a `subtitle`), and a value on
/// the right in `label-2`. `external`: it opens Safari, so it ends with an arrow; `chevron`: a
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
                    Text(title).foregroundStyle(Palette.label).lineLimit(1)
                    if let subtitle { Text(subtitle).font(AppleDevice.isMac ? .subheadline : .footnote).foregroundStyle(Palette.label2).lineLimit(2) }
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

/// A chip and a label, 14 pt apart (8 on the Mac), centred on the row (Settings' rhythm).
public struct SettingLabelStyle: LabelStyle {
    public init() {}
    public func makeBody(configuration: Configuration) -> some View {
        HStack(spacing: AppleDevice.isMac ? 8 : 14) {
            configuration.icon
            configuration.title
        }
    }
}

/// The person's card that opens every settings screen, as Apple's Settings opens with your Apple
/// Account: their avatar, their name, "OwnWing account, devices and sign-in".
public struct OwnWingPersonCard: View {
    let name: String
    let seed: String
    public init(name: String, seed: String) { self.name = name; self.seed = seed }
    public var body: some View {
        // the Mac: System Settings' account row, a 40 pt avatar beside a 13 pt bold name
        HStack(spacing: AppleDevice.isMac ? 10 : 14) {
            OwnWingAvatar(name: name, seed: seed, size: AppleDevice.isMac ? 40 : 60)
            VStack(alignment: .leading, spacing: 2) {
                Text(name).font(AppleDevice.isMac ? .headline : .title2.weight(.semibold)).foregroundStyle(Palette.label).lineLimit(1)
                Text(t("ios.settings.profile_subtitle", "OwnWing account, devices and sign-in")).font(.subheadline).foregroundStyle(Palette.label2).lineLimit(1)
            }
        }
        .padding(.vertical, 4)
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
                    HStack {
                        OwnWingPersonCard(name: account.name, seed: account.sub)
                        Spacer(minLength: 8)
                        Image(systemName: "chevron.forward").font(.footnote.weight(.semibold)).foregroundStyle(Palette.label3)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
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
                SettingLabel(t("ios.ui.light_or_dark", "Light or dark"), value: t("ios.ui.your_account", "Your OwnWing account"), chevron: true) { IconChip("circle.lefthalf.filled", .blue) }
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
                    Text(t("ios.ui.sign_out", "Sign out")).frame(maxWidth: .infinity)
                }
                .foregroundStyle(Palette.danger)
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
            Text((AppleDevice.isMac ? t("ios.ui.sign_out_message_mac", "Every app on this Mac signs out. You'll need to sign in again.") : t("ios.ui.sign_out_message", "Every app on this iPhone signs out. You'll need to sign in again.")))
        }
    }
}
