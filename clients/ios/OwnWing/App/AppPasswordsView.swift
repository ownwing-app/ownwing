import SwiftUI
import OwnWingCore
import OwnWingUI

/// Settings › Sign-in & security › App Passwords, as the web's (apps/auth/web/src/AppPasswords.tsx):
/// one per device for the sync clients OwnWing doesn't write (a Mac's Calendar, Thunderbird, rclone),
/// each app read only or read & write, shown once; revoke one or all. Making one asks for Face ID
/// (OwnWing wants a fresh check).
struct AppPasswordsPage: View {
    @Environment(AppModel.self) private var app
    @State private var list: OwnWingID.AppPasswordList?
    @State private var error: String?
    @State private var adding = false
    @State private var revoking: OwnWingID.AppPassword?
    @State private var askAll = false

    var body: some View {
        GroupedList {
            Section {
                if let list {
                    if list.passwords.isEmpty {
                        Text(t("ios.apppw.empty", "No app passwords yet.")).foregroundStyle(Palette.label2)
                    }
                    ForEach(list.passwords) { p in
                        AppPasswordRow(password: p)
                            .swipeActions { Button(t("ios.apppw.revoke", "Revoke"), role: .destructive) { revoking = p } }
                            .contextMenu { Button(t("ios.apppw.revoke", "Revoke"), systemImage: "trash", role: .destructive) { revoking = p } }
                    }
                    if !list.apps.isEmpty {
                        Button { adding = true } label: {
                            SettingLabel(t("ios.apppw.add", "Add App Password")) { IconChip("plus", .blue) }
                        }
                        .foregroundStyle(Palette.accentText)
                        .accessibilityIdentifier("settings.apppw.add")
                    }
                } else {
                    Text(error ?? t("ios.settings.asking", "Asking OwnWing…")).foregroundStyle(error == nil ? Palette.label2 : Palette.danger)
                }
            } header: {
                Text(t("ios.apppw.head", "Passwords"))
            } footer: {
                Text((AppleDevice.isMac ? t("ios.apppw.footer_mac", "For the calendar, contacts and files apps that ask for a password instead of signing in with OwnWing. One per device; each is shown once. This Mac's own Calendar, Reminders and Contacts are set up in Settings › This Mac.") : t("ios.apppw.footer", "For the calendar, contacts and files apps that ask for a password instead of signing in with OwnWing. One per device; each is shown once. This iPhone's own Calendar, Reminders and Contacts are set up in Settings › This iPhone.")))
            }
            if let list, list.passwords.count > 1 {
                Section {
                    Button(t("ios.apppw.revoke_all", "Revoke All"), role: .destructive) { askAll = true }
                        .frame(maxWidth: .infinity)
                        .foregroundStyle(Palette.danger)
                }
            }
        }
        .settingsTitle(t("ios.apppw.title", "App Passwords"))
        .navigationBarTitleDisplayMode(.inline)
        .refreshable { await load() }
        .task { await load() }
        .sheet(isPresented: $adding) {
            AddAppPasswordSheet(apps: list?.apps ?? []) { Task { await load() } }
                .macSheet(height: 400)
        }
        .confirmationDialog(t("ios.apppw.revoke_title", "Revoke “{name}”?", ["name": revoking?.name ?? ""]), isPresented: Binding(get: { revoking != nil }, set: { if !$0 { revoking = nil } }), titleVisibility: .visible) {
            Button(t("ios.apppw.revoke", "Revoke"), role: .destructive) { if let p = revoking { revoke(p) } }
        } message: {
            Text(t("ios.apppw.revoke_message", "The apps using it stop syncing until they get a new one."))
        }
        .confirmationDialog(t("ios.apppw.revoke_all_title", "Revoke every app password?"), isPresented: $askAll, titleVisibility: .visible) {
            Button(t("ios.apppw.revoke_all", "Revoke All"), role: .destructive) { revokeAll() }
        } message: {
            Text(t("ios.apppw.revoke_all_message", "Every calendar, contacts and files app signed in with one stops syncing."))
        }
        #if DEBUG
        // OWNWING_DEV_ROUTE=settings/app-passwords/add: the add sheet open, for screenshots
        .task { if DevFixture.route(endsWith: "app-passwords/add") { try? await Task.sleep(for: .milliseconds(500)); adding = true } }
        #endif
    }

    func load() async {
        do {
            list = try await app.ownwingID.appPasswords()
            error = nil
        } catch {
            #if DEBUG
            struct Sample: Decodable { let list: DevFixture.Envelope<OwnWingID.AppPasswordList> }
            if app.devMode, let s = DevFixture.decode("OWNWING_DEV_APP_PASSWORDS", Sample.self) { list = s.list.data; return }
            #endif
            self.error = Loadable<Int>.apiError(error).localizedDescription
        }
    }

    func revoke(_ p: OwnWingID.AppPassword) {
        Task {
            do {
                try await app.ownwingID.revokeAppPassword(p.id)
                Haptics.success()
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
            await load()
        }
    }

    func revokeAll() {
        Task {
            do {
                _ = try await app.ownwingID.revokeAllAppPasswords()
                Haptics.success()
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
            await load()
        }
    }
}

/// An app's name and chip, as the web shows them.
enum AppPasswordApp {
    static func name(_ id: String) -> String {
        switch id {
        case "calendar": t("ios.apppw.app.calendar", "Calendar")
        case "reminders": t("ios.apppw.app.reminders", "Reminders")
        case "contacts": t("ios.apppw.app.contacts", "Contacts")
        case "files": t("ios.apppw.app.files", "Files")
        default: id
        }
    }

    static func chip(_ id: String) -> IconChip {
        switch id {
        case "calendar": IconChip("calendar", .red)
        case "reminders": IconChip("checklist", .indigo)
        case "contacts": IconChip("person.crop.circle.fill", .gray)
        default: IconChip("folder.fill", .blue)
        }
    }

    /// "Calendar, Contacts (read only)".
    static func summary(_ p: OwnWingID.AppPassword) -> String {
        p.appIDs.map { p.readOnly($0) ? t("ios.apppw.read_only", "{app} (read only)", ["app": name($0)]) : name($0) }.joined(separator: ", ")
    }
}

struct AppPasswordRow: View {
    let password: OwnWingID.AppPassword

    var body: some View {
        HStack(spacing: 14) {
            IconChip("key.fill", .gray)
            VStack(alignment: .leading, spacing: 2) {
                Text(password.name).foregroundStyle(Palette.label)
                Text(AppPasswordApp.summary(password)).font(.footnote).foregroundStyle(Palette.label2)
                Text(used).font(.caption).foregroundStyle(Palette.label2)
            }
        }
        .padding(.vertical, 2)
        .accessibilityElement(children: .combine)
    }

    var used: String {
        guard password.lastUsedAt != nil else { return t("ios.apppw.unused", "Not used yet") }
        if let from = password.lastAddress { return t("ios.apppw.used_from", "Used {when} from {from}", ["when": agoText(password.lastUsedAt), "from": from]) }
        return t("ios.apppw.used", "Used {when}", ["when": agoText(password.lastUsedAt)])
    }
}

/// A name, each app on or off with read only or read & write, then Face ID, then the letters shown once.
struct AddAppPasswordSheet: View {
    let apps: [String]
    var done: () -> Void
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var chosen: [String: String] = [:]
    @State private var busy = false
    @State private var error: String?
    @State private var made: OwnWingID.NewAppPassword?
    @State private var copied = false

    var ready: Bool { !busy && !name.trimmingCharacters(in: .whitespaces).isEmpty && !chosen.isEmpty }

    var body: some View {
        NavigationStack {
            Form {
                if let made {
                    Section {
                        LabeledContent(t("ios.apppw.username", "Username"), value: made.username)
                        Text(made.password)
                            .font(.title2.monospaced().weight(.semibold))
                            .textSelection(.enabled)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 6)
                            .accessibilityIdentifier("settings.apppw.letters")
                        Button {
                            Pasteboard.copy(made.password)
                            copied = true
                            Haptics.success()
                        } label: {
                            SettingLabel(copied ? t("ios.apppw.copied", "Copied") : t("ios.apppw.copy", "Copy")) { IconChip(copied ? "checkmark" : "doc.on.doc", .blue) }
                        }
                        .foregroundStyle(Palette.accentText)
                    } header: {
                        Text(made.appPassword.name)
                    } footer: {
                        Text(t("ios.apppw.made_footer", "Type it in the app's password field, with your username. It won't be shown again."))
                    }
                } else {
                    Section {
                        TextField(t("ios.apppw.name_placeholder", "Alice's Mac"), text: $name)
                            .textInputAutocapitalization(.words)
                    } header: {
                        Text(t("ios.apppw.name", "Name"))
                    } footer: {
                        Text(t("ios.apppw.name_footer", "The device it's for, so you know which to revoke."))
                    }
                    Section {
                        ForEach(apps, id: \.self) { a in
                            Toggle(isOn: Binding(get: { chosen[a] != nil }, set: { chosen[a] = $0 ? "write" : nil })) {
                                SettingLabel(AppPasswordApp.name(a)) { AppPasswordApp.chip(a) }
                            }
                            if chosen[a] != nil {
                                Picker(t("ios.apppw.access", "Access"), selection: Binding(get: { chosen[a] ?? "write" }, set: { chosen[a] = $0 })) {
                                    Text(t("ios.apppw.access_write", "Read & write")).tag("write")
                                    Text(t("ios.apppw.access_read", "Read only")).tag("read")
                                }
                            }
                        }
                    } header: {
                        Text(t("ios.apppw.apps", "Apps"))
                    } footer: {
                        Text(error ?? t("ios.apppw.apps_footer", "Read only lets it see, never change."))
                            .foregroundStyle(error == nil ? Palette.label2 : Palette.danger)
                    }
                }
            }
            .navigationTitle(made == nil ? t("ios.apppw.new", "New App Password") : t("ios.apppw.one", "App Password"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                if made == nil {
                    ToolbarItem(placement: .cancellationAction) { Button(t("ios.apppw.cancel", "Cancel")) { dismiss() } }
                    ToolbarItem(placement: .confirmationAction) {
                        Button { create() } label: { if busy { ProgressView() } else { Text(t("ios.apppw.create", "Create")) } }
                            .fontWeight(.semibold)
                            .disabled(!ready)
                    }
                } else {
                    ToolbarItem(placement: .confirmationAction) { Button(t("ios.apppw.done", "Done")) { dismiss() }.fontWeight(.semibold) }
                }
            }
        }
        .interactiveDismissDisabled(made != nil && !copied)
    }

    func create() {
        guard ready else { return }
        busy = true
        error = nil
        Task {
            defer { busy = false }
            guard await confirmIdentity(t("ios.apppw.confirm", "Make an app password")) else { return }
            do {
                made = try await app.ownwingID.createAppPassword(name: name.trimmingCharacters(in: .whitespaces), apps: chosen, confirmed: true)
                Haptics.success()
                done()
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
        }
    }
}

/// Settings › This iPhone › Calendar, Reminders & Contacts: the iPhone's own apps synced with
/// OwnWing. Face ID, then OwnWing makes a profile with a fresh app password (and the server's
/// certificate when it has its own) and Safari opens it; iOS installs it from Settings.
struct DeviceSyncPage: View {
    @Environment(AppModel.self) private var app
    @Environment(\.openURL) private var openURL
    @State private var busy = false
    @State private var error: String?
    @State private var opened = false

    var body: some View {
        GroupedList {
            Section {
                ForEach(AppPasswordApps.profile, id: \.self) { a in
                    SettingLabel(AppPasswordApp.name(a)) { AppPasswordApp.chip(a) }
                }
            } footer: {
                Text((AppleDevice.isMac ? t("ios.sync.footer_mac", "Your events, reminders and contacts in this Mac's own apps, so alerts ring and Siri knows them. The OwnWing app's own modules don't need this.") : t("ios.sync.footer", "Your events, reminders and contacts in this iPhone's own apps, so calls show names, alerts ring and Siri knows them. The OwnWing app's own modules don't need this.")))
            }
            Section {
                Button { setUp() } label: {
                    HStack {
                        SettingLabel(t("ios.sync.set_up", "Set Up in Safari"), external: true) { IconChip("arrow.down.circle.fill", .blue) }
                        if busy { ProgressView() }
                    }
                }
                .foregroundStyle(Palette.label)
                .disabled(busy)
                .accessibilityIdentifier("settings.sync.setup")
            } footer: {
                Text(error ?? (opened
                    ? t("ios.sync.then", "Then open Settings › Profile Downloaded › Install. Removing the profile, or revoking its app password, stops the sync.")
                    : (AppleDevice.isMac ? t("ios.sync.how_mac", "Safari downloads a profile with a new app password for this Mac. Install it in System Settings › General › Device Management.") : t("ios.sync.how", "Safari downloads a profile with a new app password for this iPhone. Install it from Settings; it works the same way on a Mac."))))
                    .foregroundStyle(error == nil ? Palette.label2 : Palette.danger)
            }
        }
        .settingsTitle(t("ios.sync.title", "Calendar, Reminders & Contacts"))
        .navigationBarTitleDisplayMode(.inline)
    }

    func setUp() {
        busy = true
        error = nil
        Task {
            defer { busy = false }
            guard await confirmIdentity(t("ios.sync.confirm", "Set up Calendar, Reminders and Contacts")) else { return }
            do {
                let p = try await app.ownwingID.setupProfile(name: app.deviceName, device: app.deviceKind, confirmed: true)
                guard let url = URL(string: p.url) else { return }
                Haptics.success()
                opened = true
                openURL(url)
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
        }
    }
}
