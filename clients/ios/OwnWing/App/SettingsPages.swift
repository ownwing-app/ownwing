import SwiftUI
import OwnWingCore
import OwnWingUI

// Settings' pages, each in the same grouped structure as the root: a header when the page is about
// one thing (you, an app), groups of rows, footers that explain, anything destructive alone at the end.

// MARK: - You

/// Your OwnWing account: who you are on this server, and what you did lately.
struct ProfilePage: View {
    @Environment(AppModel.self) private var app
    @Environment(SettingsData.self) private var data
    @Environment(\.openURL) private var openURL
    /// your storage across the apps (StorageViews.swift)
    @State private var storage = StorageLoader()

    var person: OwnWingID.Person? { data.account?.user ?? app.person }

    var body: some View {
        GroupedList {
            if let p = person {
                Section {
                    VStack(spacing: 8) {
                        OwnWingAvatar(name: p.name, seed: p.sub, size: 88)
                        Text(p.name).font(.title2.weight(.bold)).foregroundStyle(Palette.label)
                        Text("@\(p.username)").font(.subheadline).foregroundStyle(Palette.label2)
                    }
                    .frame(maxWidth: .infinity)
                    .listRowBackground(Color.clear)
                }
                Section {
                    LabeledContent(t("ios.settings.profile.name", "Name"), value: p.name)
                    LabeledContent(t("ios.settings.profile.username", "Username"), value: "@\(p.username)")
                    LabeledContent(t("ios.settings.profile.account", "Account"), value: AccountKind.label(p.kind, owner: p.isOwner))
                    if let since = data.account?.this?.createdAt {
                        LabeledContent((AppleDevice.isMac ? t("ios.settings.profile.since_mac", "On this Mac since") : t("ios.settings.profile.since", "On this iPhone since")), value: dayText(since))
                    }
                } footer: {
                    Text(p.isOwner ? t("ios.settings.profile.owner_about", "You run this server: you have every app, and you manage people.") : AccountKind(rawValue: p.kind)?.about ?? "")
                }
            }
            AccountStorageSection(storage: storage)
            AccountsSection()
            if !data.events.isEmpty {
                Section(t("ios.settings.profile.recent", "Recent activity")) {
                    ForEach(data.events) { e in
                        EventRow(event: e, names: person.map { [$0.sub: OwnWingID.you] } ?? [:], unknown: t("ios.settings.profile.an_admin", "An admin"))
                    }
                }
            }
            Section {
                Button { if let u = app.serverAddress { openURL(u) } } label: {
                    SettingLabel(t("ios.settings.profile.safari", "OwnWing in Safari"), external: true) { IconChip("safari.fill", .blue) }
                }
                .foregroundStyle(Palette.label)
            } footer: {
                Text(t("ios.settings.profile.safari_footer", "The same account in a browser at {host}: your sites, and new passkeys.", ["host": app.ownwingIDHost.isEmpty ? t("ios.settings.your_server", "your server") : app.ownwingIDHost]))
            }
        }
        .settingsTitle(t("ios.settings.ownwing_id", "OwnWing"))
        .navigationBarTitleDisplayMode(.inline)
        .task { await storage.load(app) }
    }
}

// MARK: - An app

/// One app: open it, or its own settings; the server it talks to and whether it's connected.
struct AppSettingsPage: View {
    let module: ModuleID
    @Environment(AppModel.self) private var app
    @Environment(SettingsData.self) private var data

    /// The core modules whose own settings can open straight from here (`ModuleEntry.settings`);
    /// an extension's says so itself (`OwnWingModule.hasSettings`).
    static let withSettings: Set<ModuleID> = [.photos, .files, .calendar, .reminders, .contacts]

    var hasSettings: Bool {
        Self.withSettings.contains(module) || app.extensions[module].map { type(of: $0).hasSettings } ?? false
    }

    var access: OwnWingID.AppAccess? { data.account?.apps?.first { ModuleID(appID: $0.id) == module } }

    var body: some View {
        GroupedList {
            Section {
                HStack(spacing: 16) {
                    AppMark(module.mark, size: 64)
                    VStack(alignment: .leading, spacing: 3) {
                        Text(module.title).font(.title2.weight(.bold)).foregroundStyle(Palette.label)
                        Text(module.subtitle).font(.subheadline).foregroundStyle(Palette.label2).lineLimit(2)
                        status.font(.footnote.weight(.medium))
                    }
                }
                .padding(.vertical, 6)
            }
            Section {
                Button { open(.main) } label: {
                    SettingLabel(t("ios.settings.app.open", "Open {app}", ["app": module.title])) { IconChip("arrow.up.forward.app.fill", .blue) }
                }
                .foregroundStyle(Palette.label)
                .accessibilityIdentifier("settings.app.open")
                if hasSettings {
                    Button { open(.settings) } label: {
                        SettingLabel(t("ios.settings.app.settings", "{app} Settings", ["app": module.title])) { IconChip("gearshape.fill", .gray) }
                    }
                    .foregroundStyle(Palette.label)
                    .accessibilityIdentifier("settings.app.settings")
                }
            } footer: {
                Text(hasSettings
                     ? t("ios.settings.app.settings_footer", "Settings opens inside {app}, as it does from the app's avatar menu.", ["app": module.title])
                     : t("ios.settings.app.settings_inside", "This app's own settings are inside it, in its avatar menu."))
            }
            Section {
                ServerRow(module: module)
                LabeledContent(t("ios.settings.app.status", "Status")) { status }
            } header: {
                Text(t("ios.settings.server", "Server"))
            } footer: {
                Text(ServerSettings.override(for: module) != nil
                     ? (AppleDevice.isMac ? t("ios.settings.app.server_typed_mac", "Typed on this Mac. Clear it to use the address OwnWing gives.") : t("ios.settings.app.server_typed", "Typed on this iPhone. Clear it to use the address OwnWing gives."))
                     : t("ios.settings.app.server_given", "From OwnWing. Type another address to use that one instead."))
            }
        }
        .settingsTitle(module.title)
        .navigationBarTitleDisplayMode(.inline)
    }

    var status: some View {
        let (text, color): (String, Color) = app.connected.contains(module) ? (t("ios.settings.connected", "Connected"), Palette.success)
            : !app.isSetUp(module) ? (AppModel.notSetUp, Palette.label2)
            : app.connectErrors[module].map { ($0, Palette.danger) } ?? (t("ios.settings.connecting", "Connecting…"), Palette.label2)
        return Label { Text(text).foregroundStyle(Palette.label2).lineLimit(2) } icon: {
            Circle().fill(color).frame(width: 8, height: 8)
        }
        .labelStyle(DotLabelStyle())
    }

    /// Settings closes first; the app opens once it has gone (`AppModel.openPending`).
    func open(_ entry: ModuleEntry) {
        Haptics.impact(.medium)
        app.openAfterDismiss(module, entry: entry)
        data.close()
    }
}

/// A state dot before a line of text.
struct DotLabelStyle: LabelStyle {
    func makeBody(configuration: Configuration) -> some View {
        HStack(spacing: 6) { configuration.icon; configuration.title }
    }
}

// MARK: - Sign-in & security

/// Face ID & Passcode: what opens OwnWing on this iPhone, and the OwnWing passcode.
struct SecurityPage: View {
    @Environment(AppModel.self) private var app
    @Environment(SettingsData.self) private var data
    @AppStorage(Lock.faceOnlyKey) private var faceOnly = false
    @State private var faceSignIn = FaceSignIn.isOn
    @State private var askPasscode = false
    @State private var changing = false

    static var title: String { Biometry.available ? t("ios.settings.security.title_bio", "{unlock} & Passcode", ["unlock": Biometry.current.name]) : t("ios.settings.security.title", "Passcode") }
    var child: Bool { (data.account?.user ?? app.person)?.kind == "child" }

    var body: some View {
        GroupedList {
            if Biometry.available {
                Section {
                    Toggle(t("ios.settings.security.sign_in_with", "Sign In with {unlock}", ["unlock": Biometry.current.name]), isOn: Binding(get: { faceSignIn }, set: { on in
                        if on { askPasscode = true } else { FaceSignIn.clear(); faceSignIn = false; Haptics.selection(); report() }
                    }))
                } footer: {
                    Text((AppleDevice.isMac ? t("ios.settings.security.sign_in_footer_mac", "Instead of typing your OwnWing passcode. It stays on this Mac, behind {unlock}.", ["unlock": Biometry.current.name]) : t("ios.settings.security.sign_in_footer", "Instead of typing your OwnWing passcode. It stays on this iPhone, behind {unlock}.", ["unlock": Biometry.current.name])))
                }
                Section {
                    Toggle(t("ios.settings.security.require", "Require {unlock}", ["unlock": Biometry.current.name]), isOn: Binding(get: { faceOnly }, set: { faceOnly = $0; Haptics.selection(); report() }))
                } header: {
                    Text(t("ios.settings.security.opening", "Opening OwnWing"))
                } footer: {
                    Text(faceOnly
                         ? (AppleDevice.isMac ? t("ios.settings.security.only_footer_mac", "Only {unlock} opens OwnWing, never the Mac's password (it still works after too many misses). OwnWing locks after five minutes away.", ["unlock": Biometry.current.name]) : t("ios.settings.security.only_footer", "Only {unlock} opens OwnWing, never the iPhone passcode (it still works after too many misses). OwnWing locks after five minutes away.", ["unlock": Biometry.current.name]))
                         : (AppleDevice.isMac ? t("ios.settings.security.either_footer_mac", "{unlock} opens OwnWing, or the Mac's password when {unlock} fails. OwnWing locks after five minutes away.", ["unlock": Biometry.current.name]) : t("ios.settings.security.either_footer", "{unlock} opens OwnWing, or the iPhone passcode when {unlock} fails. OwnWing locks after five minutes away.", ["unlock": Biometry.current.name])))
                }
            }
            Section {
                if child {
                    LabeledContent(t("ios.settings.security.passcode", "OwnWing Passcode"), value: t("ios.settings.security.set_by_admin", "Set by your admin"))
                } else {
                    Button(t("ios.settings.security.change", "Change OwnWing Passcode")) { changing = true }
                }
            } footer: {
                Text(child
                     ? t("ios.settings.security.child_footer", "Your OwnWing admin looks after your passcode.")
                     : t("ios.settings.security.passcode_footer", "Your OwnWing passcode signs you in on a new device and adds a passkey. A short sentence is easy to remember."))
            }
        }
        .settingsTitle(Self.title)
        .navigationBarTitleDisplayMode(.inline)
        .sheet(isPresented: $askPasscode) {
            KeepPasscodeSheet { faceSignIn = FaceSignIn.isOn; report() }
                .presentationDetents([.medium])
                .macSheet(height: 220)
        }
        .sheet(isPresented: $changing) { ChangePasscodeSheet().presentationDetents([.medium, .large]).macSheet(height: 320) }
    }

    /// OwnWing lists how this iPhone opens and signs in (Devices).
    func report() { Task { data.account = await app.reportSecurity() ?? data.account } }
}

/// Passkeys: every one you have, and where each has signed in; a new one is made in Safari.
struct PasskeysPage: View {
    @Environment(AppModel.self) private var app
    @Environment(SettingsData.self) private var data
    @Environment(\.openURL) private var openURL

    var child: Bool { (data.account?.user ?? app.person)?.kind == "child" }

    var body: some View {
        GroupedList {
            Section {
                if let list = data.account?.passkeyList, !list.isEmpty {
                    ForEach(list) { PasskeyRow(passkey: $0) }
                } else {
                    Text(data.loading ? t("ios.settings.asking", "Asking OwnWing…") : t("ios.settings.passkeys.none", "No passkeys yet.")).foregroundStyle(Palette.label2)
                }
            } footer: {
                Text(t("ios.settings.passkeys.footer", "A passkey signs you in to OwnWing in a browser with the unlock of the device you use. An iCloud Keychain passkey reaches your iPhone, iPad and Mac by itself."))
            }
            if !child {
                Section {
                    Button { if let u = app.serverAddress { openURL(u) } } label: {
                        SettingLabel(t("ios.settings.passkeys.add", "Add a Passkey in Safari"), external: true) { IconChip("plus", .blue) }
                    }
                    .foregroundStyle(Palette.label)
                } footer: {
                    Text(t("ios.settings.passkeys.add_footer", "Passkeys are made in a browser, at {host}.", ["host": app.ownwingIDHost.isEmpty ? t("ios.settings.your_ownwing_id", "your OwnWing address") : app.ownwingIDHost]))
                }
            }
        }
        .settingsTitle(t("ios.settings.passkeys", "Passkeys"))
        .navigationBarTitleDisplayMode(.inline)
    }
}

/// Devices: this iPhone, then every other app and browser signed in to OwnWing; sign any one
/// out, or all the others at once.
struct DevicesPage: View {
    @Environment(AppModel.self) private var app
    @Environment(SettingsData.self) private var data
    @State private var signingOut: SignedIn?
    @State private var othersAsk = false
    @State private var error: String?

    var child: Bool { (data.account?.user ?? app.person)?.kind == "child" }

    var body: some View {
        GroupedList {
            if let a = data.account {
                let rows = SignedIn.all(a)
                let this = rows.filter(\.this)
                let others = rows.filter { !$0.this }
                if !this.isEmpty {
                    Section((AppleDevice.isMac ? t("ios.settings.devices.this_mac", "This Mac") : t("ios.settings.devices.this", "This iPhone"))) {
                        ForEach(this) { d in row(d) }
                    }
                }
                Section {
                    if others.isEmpty {
                        Text(t("ios.settings.devices.nowhere", "Nowhere else.")).foregroundStyle(Palette.label2)
                    }
                    ForEach(others) { d in row(d) }
                } header: {
                    Text(t("ios.settings.devices.others", "Other devices and browsers"))
                } footer: {
                    Text(t("ios.settings.devices.footer", "Signing one out ends its OwnWing sign-in, so it needs to sign in again. In a browser, an app already open keeps its own session until it runs out."))
                }
                if !child && !others.isEmpty {
                    Section {
                        Button(t("ios.settings.devices.sign_out_others", "Sign Out of Other Devices"), role: .destructive) { othersAsk = true }
                            .foregroundStyle(Palette.danger)
                    } footer: {
                        Text((AppleDevice.isMac ? t("ios.settings.devices.others_footer_mac", "Every other browser and OwnWing app of yours. This Mac stays signed in.") : t("ios.settings.devices.others_footer", "Every other browser and OwnWing app of yours. This iPhone stays signed in.")))
                    }
                }
            } else {
                Section {
                    Text(data.loading ? t("ios.settings.asking", "Asking OwnWing…") : (data.error ?? (AppleDevice.isMac ? t("ios.settings.devices.not_answering_mac", "OwnWing isn't answering. Can this Mac reach your server?") : t("ios.settings.devices.not_answering", "OwnWing isn't answering. Can this iPhone reach your server?"))))
                        .foregroundStyle(Palette.label2)
                }
            }
            if let error {
                Section { Text(error).foregroundStyle(Palette.danger) }
            }
        }
        .settingsTitle(t("ios.settings.devices", "Devices"))
        .navigationBarTitleDisplayMode(.inline)
        .refreshable { await data.load(app) }
        .confirmationDialog(signingOut.map { t("ios.settings.devices.sign_out_title", "Sign {device} out of OwnWing?", ["device": $0.title]) } ?? "", isPresented: Binding(get: { signingOut != nil }, set: { if !$0 { signingOut = nil } }), titleVisibility: .visible) {
            Button(t("ios.settings.sign_out", "Sign Out"), role: .destructive) { if let d = signingOut { revoke(d) } }
        } message: { Text(t("ios.settings.devices.sign_out_message", "It will need to sign in again.")) }
        .confirmationDialog(t("ios.settings.devices.others_title", "Sign out of other devices?"), isPresented: $othersAsk, titleVisibility: .visible) {
            Button(t("ios.settings.devices.sign_out_others", "Sign Out of Other Devices"), role: .destructive) { signOutOthers() }
        } message: { Text((AppleDevice.isMac ? t("ios.settings.devices.others_message_mac", "Every other browser and OwnWing app of yours needs to sign in again. This Mac stays signed in.") : t("ios.settings.devices.others_message", "Every other browser and OwnWing app of yours needs to sign in again. This iPhone stays signed in."))) }
    }

    /// A device; a tap asks to sign it out (a child may sign out only this iPhone).
    @ViewBuilder func row(_ d: SignedIn) -> some View {
        if !child || d.this {
            Button { signingOut = d } label: { SignedInRow(item: d) }
                .foregroundStyle(Palette.label)
                .swipeActions { Button(t("ios.settings.sign_out", "Sign Out"), role: .destructive) { signingOut = d } }
        } else {
            SignedInRow(item: d)
        }
    }

    func revoke(_ d: SignedIn) {
        let me = d.this
        Task {
            do {
                try await app.ownwingID.revoke(d.id)
                Haptics.success()
                if me { await app.signOut(); data.close() } else { await data.load(app) }
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
        }
    }

    func signOutOthers() {
        Task {
            do {
                try await app.ownwingID.signOutOthers()
                Haptics.success()
                await data.load(app)
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
        }
    }
}

// MARK: - General

/// Light, dark or automatic: one setting for every app, here and on the web (OwnWing keeps it).
struct AppearancePage: View {
    @Environment(AppModel.self) private var app
    @AppStorage(OwnWingAppearance.key) private var appearance = OwnWingAppearance.system.rawValue

    var body: some View {
        GroupedList {
            Section {
                ForEach(OwnWingAppearance.allCases) { a in
                    Button {
                        Haptics.selection()
                        appearance = a.rawValue
                        Task { try? await app.ownwingID.setTheme(a.rawValue) }
                    } label: {
                        HStack {
                            Text(a.label).foregroundStyle(Palette.label)
                            Spacer()
                            if appearance == a.rawValue {
                                Image(systemName: "checkmark").font(.body.weight(.semibold)).foregroundStyle(Palette.accentText)
                            }
                        }
                    }
                    .accessibilityAddTraits(appearance == a.rawValue ? .isSelected : [])
                }
            } footer: {
                Text((AppleDevice.isMac ? t("ios.settings.appearance.footer_mac", "Automatic follows the Mac. The choice is one for every OwnWing app, on this Mac and on the web.") : t("ios.settings.appearance.footer", "Automatic follows the iPhone. The choice is one for every OwnWing app, on this iPhone and on the web.")))
            }
        }
        .settingsTitle(t("ios.settings.appearance", "Appearance"))
        .navigationBarTitleDisplayMode(.inline)
    }
}

// MARK: - Language

/// The app's language: the iPhone's (iOS's own per-app Language setting) or the OwnWing account's, the
/// one the web apps speak. The account's own language is chosen here too (OwnWing keeps it).
struct LanguagePage: View {
    @Environment(AppModel.self) private var app
    @Environment(\.openURL) private var openURL
    @State private var failed: String?

    private var language: OwnWingLanguage { app.language }

    var body: some View {
        GroupedList {
            Section {
                choice(.phone, (AppleDevice.isMac ? t("ios.settings.language.same_iphone_mac", "Same as Mac") : t("ios.settings.language.same_iphone", "Same as iPhone")))
                choice(.account, t("ios.settings.language.same_account", "Same as my OwnWing account"))
            } footer: {
                Text((AppleDevice.isMac ? t("ios.settings.language.footer_mac", "Same as Mac follows the language you set for OwnWing in System Settings. Same as my OwnWing account speaks the language you picked for your account, so this Mac and the web agree.") : t("ios.settings.language.footer", "Same as iPhone follows the language you set for OwnWing in iOS Settings. Same as my OwnWing account speaks the language you picked for your account, so this iPhone and the web agree.")))
            }
            if app.signedIn {
                Section {
                    Picker(selection: Binding(get: { accountTag }, set: { setAccount($0) })) {
                        Text(t("ios.settings.language.automatic", "Automatic")).tag("")
                        ForEach(I18n.locales, id: \.bcp47) { l in Text(l.name).tag(l.bcp47) }
                    } label: {
                        Text(t("ios.settings.language.account", "Account language"))
                    }
                    .pickerStyle(.navigationLink)
                } header: {
                    Text(t("ios.settings.language.account_header", "My OwnWing account"))
                } footer: {
                    Text(failed ?? (AppleDevice.isMac ? t("ios.settings.language.account_footer_mac", "One language for every OwnWing app, on this Mac and on the web. Automatic follows each device's own language.") : t("ios.settings.language.account_footer", "One language for every OwnWing app, on this iPhone and on the web. Automatic follows each device's own language.")))
                }
            }
            Section {
                Button {
                    Platform.openLanguageSettings()
                } label: {
                    SettingLabel((AppleDevice.isMac ? t("ios.settings.language.open_settings_mac", "Mac Language Settings") : t("ios.settings.language.open_settings", "iPhone Language Settings")), external: true) { IconChip("gearshape.fill", .gray) }
                }
                .foregroundStyle(Palette.label)
            } footer: {
                Text((AppleDevice.isMac ? t("ios.settings.language.open_footer_mac", "macOS lets each app have its own language: System Settings › General › Language & Region › Applications.") : t("ios.settings.language.open_footer", "iOS lets each app have its own language: Settings › OwnWing › Language.")))
            }
        }
        .settingsTitle(t("ios.settings.language", "Language"))
        .navigationBarTitleDisplayMode(.inline)
        // the page's own strings follow a change at once
        .id(language.revision)
    }

    /// The account's language as a picker tag ("" = automatic; a tag the phone doesn't know = automatic).
    private var accountTag: String {
        guard let code = I18n.match(language.accountLocale) else { return "" }
        return I18n.info(code).bcp47
    }

    private func choice(_ s: OwnWingLanguage.Source, _ label: String) -> some View {
        Button {
            Haptics.selection()
            language.choose(s)
        } label: {
            HStack {
                Text(label).foregroundStyle(Palette.label)
                Spacer()
                if language.source == s {
                    Image(systemName: "checkmark").font(.body.weight(.semibold)).foregroundStyle(Palette.accentText)
                }
            }
        }
        .accessibilityAddTraits(language.source == s ? .isSelected : [])
    }

    private func setAccount(_ tag: String) {
        let before = language.accountLocale
        failed = nil
        language.accountChanged(tag)
        guard !app.devMode else { return }
        Task {
            do { try await app.ownwingID.setLocale(tag) }
            catch {
                language.accountChanged(before)
                failed = t("ios.settings.language.failed", "Couldn't change the language. Try again.")
            }
        }
    }
}

// MARK: - Server

/// Where this iPhone's OwnWing is. Each app's own address is on its page under Apps.
struct OwnWingIDPage: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        GroupedList {
            Section {
                OwnWingIDRow()
            } header: {
                Text(t("ios.settings.server.address", "Address"))
            } footer: {
                Text(t("ios.settings.server.address_footer", "The address you sign in at in a browser. A new one is checked before it's kept. Each app's own server is under Apps."))
            }
            Section {
                LabeledContent(t("ios.settings.server.connected", "Apps connected"), value: t("ios.settings.server.connected_value", "{n} of {total}", ["n": app.connected.count, "total": app.modules.count]))
            }
        }
        .settingsTitle(t("ios.settings.ownwing_id", "OwnWing"))
        .navigationBarTitleDisplayMode(.inline)
    }
}

/// Trusting the server's own certificate authority (OwnWing's default on a home network).
struct CertificatePage: View {
    var body: some View {
        GroupedList {
            Section {
                step(1, t("ios.settings.cert.step1", "On the server, run ./ownwing ca. It writes ownwing-root-ca.crt to the data folder."))
                step(2, (AppleDevice.isMac ? t("ios.settings.cert.step2_mac", "Open that file on this Mac, then trust it in Keychain Access.") : t("ios.settings.cert.step2", "AirDrop or mail that file to this iPhone and open it.")))
                step(3, t("ios.settings.cert.step3", "Settings › Profile Downloaded › Install."))
                step(4, t("ios.settings.cert.step4", "Settings › General › About › Certificate Trust Settings: turn the OwnWing root on."))
            } header: {
                Text(t("ios.settings.cert.header", "Your server's own certificate"))
            } footer: {
                Text(t("ios.settings.cert.footer", "Step 4 is easy to miss: an installed profile alone isn''t trusted by apps. Skip all this if your server''s certificates come from Let''s Encrypt."))
            }
        }
        .settingsTitle(t("ios.settings.certificate", "Certificate"))
        .navigationBarTitleDisplayMode(.inline)
    }

    func step(_ n: Int, _ text: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            Text("\(n)").font(.subheadline.weight(.semibold)).monospacedDigit().foregroundStyle(Palette.accentText)
                .frame(width: 22, height: 22).background(Palette.accentSoft, in: Circle())
            Text(text).foregroundStyle(Palette.label)
        }
        .padding(.vertical, 2)
    }
}

/// About: the logo, the line, and this build.
struct AboutPage: View {
    @Environment(AppModel.self) private var app

    static var version: String { Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "–" }
    static var build: String { Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String ?? "–" }

    var body: some View {
        GroupedList {
            Section {
                VStack(spacing: 10) {
                    OwnWingMark(size: 84)
                    Text("OwnWing").font(.title.weight(.bold)).foregroundStyle(Palette.label)
                    Text(t("ios.settings.about.tagline", "Your agentic private cloud.")).font(.subheadline).foregroundStyle(Palette.label2)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 8)
                .listRowBackground(Color.clear)
            }
            Section {
                LabeledContent(t("ios.settings.about.version", "Version"), value: Self.version)
                LabeledContent(t("ios.settings.about.build", "Build"), value: Self.build)
                LabeledContent(t("ios.settings.ownwing_id", "OwnWing"), value: app.ownwingIDHost.isEmpty ? "–" : app.ownwingIDHost)
                LabeledContent(t("ios.settings.apps", "Apps"), value: app.modules.map(\.title).joined(separator: ", "))
            } footer: {
                Text((AppleDevice.isMac ? t("ios.settings.about.footer_mac", "A native app for your own server: every screen is drawn on this Mac, and it talks to nothing but your server.") : t("ios.settings.about.footer", "A native app for your own server: every screen is drawn on this iPhone, and it talks to nothing but your server.")))
            }
        }
        .settingsTitle(t("ios.settings.about", "About"))
        .navigationBarTitleDisplayMode(.inline)
    }
}
