import SwiftUI
import OwnWingCore
import OwnWingUI

/// Settings › Groups (admins), the web's People & groups › Groups: each group gives everyone in it
/// the same apps, on top of their own. A tap opens the group; New Group makes one.
struct GroupsPage: View {
    @Environment(AppModel.self) private var app
    @Environment(AdminData.self) private var admin

    var body: some View {
        GroupedList {
            Section {
                if admin.groups.isEmpty {
                    Text(!admin.loaded ? t("ios.settings.asking", "Asking OwnWing…") : (admin.error ?? t("ios.settings.groups.empty", "No groups yet. A group gives everyone in it the same apps, such as \"Family\" with Photos and Files.")))
                        .foregroundStyle(Palette.label2)
                }
                ForEach(admin.groups) { g in
                    NavigationLink(value: SettingsPage.group(g.id)) {
                        SettingLabel(g.name, subtitle: apps(g), value: t("ios.settings.groups.people", "{n, plural, one {# person} other {# people}}", ["n": g.members.count])) { IconChip("person.3.fill", .indigo) }
                    }
                    .accessibilityIdentifier("settings.group.\(g.id)")
                }
                NavigationLink(value: SettingsPage.group("new")) {
                    Text(t("ios.settings.groups.new", "New Group…")).foregroundStyle(Palette.accentText)
                }
                .disabled(admin.catalog == nil)
                .accessibilityIdentifier("settings.group.new")
            } footer: {
                Text(t("ios.settings.groups.footer", "Someone in a group gets its apps on top of their own, still within what their kind of account allows (a child never gets public links)."))
            }
        }
        .settingsTitle(t("ios.settings.groups", "Groups"))
        .navigationBarTitleDisplayMode(.inline)
        .task { await admin.load(app) }
        .refreshable { await admin.load(app) }
    }

    /// "Photos (Own library) · Files (Own drive)", as the web's row says it.
    func apps(_ g: OwnWingID.Group) -> String {
        guard let catalog = admin.catalog else { return "" }
        let line = catalog.apps.filter { g.apps[$0.id] != nil }.map { "\($0.name) (\(admin.roleName(g.apps[$0.id]!)))" }.joined(separator: " · ")
        return line.isEmpty ? t("ios.settings.groups.no_apps", "No apps") : line
    }
}

/// One group, or a new one: its name, the role it gives in each app, who is in it, and deleting it.
/// Saving asks for Face ID, then signs everyone whose access changed in again with their new apps.
struct GroupPage: View {
    let id: String
    @Environment(AppModel.self) private var app
    @Environment(AdminData.self) private var admin
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var apps: [String: String] = [:]
    @State private var members: [String] = []
    @State private var started = false
    @State private var busy = false
    @State private var askDelete = false
    @State private var error: String?

    var existing: OwnWingID.Group? {
        #if DEBUG
        if id == "first" { return admin.groups.first }
        #endif
        return admin.groups.first { $0.id == id }
    }
    var isNew: Bool { id == "new" }
    var dirty: Bool {
        guard let g = existing else { return isNew }
        return name != g.name || apps != g.apps || Set(members) != Set(g.members)
    }

    var body: some View {
        Form {
            if !isNew && existing == nil {
                Section {
                    Text(!admin.loaded ? t("ios.settings.asking", "Asking OwnWing…") : t("ios.settings.groups.gone", "This group is gone.")).foregroundStyle(Palette.label2)
                }
            } else {
                if let error { Section { Text(error).foregroundStyle(Palette.danger) } }
                Section {
                    TextField(t("ios.settings.groups.name", "Name"), text: $name, prompt: Text(t("ios.settings.groups.name_placeholder", "Family")))
                        .onChange(of: name) { _, v in if v.count > 60 { name = String(v.prefix(60)) } }
                }
                if let catalog = admin.catalog {
                    Section {
                        ForEach(catalog.apps) { a in
                            Picker(selection: Binding(get: { apps[a.id] ?? "" }, set: { apps[a.id] = $0.isEmpty ? nil : $0 })) {
                                Text(t("ios.settings.groups.nothing", "Nothing")).tag("")
                                ForEach(catalog.roles(for: a.id)) { Text(OwnWingID.coreText($0.name)).tag($0.id) }
                            } label: {
                                Label { Text(a.name) } icon: { ApplicationMark(id: a.id, name: a.name) }
                                    .labelStyle(SettingLabelStyle())
                            }
                        }
                    } header: {
                        Text(t("ios.settings.groups.apps", "Apps it gives"))
                    }
                }
                Section {
                    ForEach(admin.people.filter { $0.status != "suspended" }) { p in
                        Toggle(isOn: Binding(get: { members.contains(p.sub) }, set: { on in
                            members = on ? members + [p.sub] : members.filter { $0 != p.sub }
                        })) {
                            HStack(spacing: 12) {
                                Avatar(name: p.name, seed: p.sub, size: 32)
                                VStack(alignment: .leading, spacing: 1) {
                                    Text(p.name).foregroundStyle(Palette.label)
                                    Text(t("ios.settings.people.row", "@{username} · {kind}", ["username": p.username, "kind": AccountKind.label(p.kind, owner: p.owner)]))
                                        .font(.footnote).foregroundStyle(Palette.label2).lineLimit(1)
                                }
                            }
                        }
                        .accessibilityLabel(t("ios.settings.groups.member_toggle", "{name} in the group", ["name": p.name]))
                    }
                } header: {
                    Text(t("ios.settings.groups.members", "Who is in it"))
                } footer: {
                    Text(t("ios.settings.groups.members_footer", "Saving signs everyone whose access changes in again, everywhere, with their new apps."))
                }
                if existing != nil {
                    Section {
                        Button(t("ios.settings.groups.delete", "Delete Group"), role: .destructive) { askDelete = true }
                            .frame(maxWidth: .infinity)
                            .foregroundStyle(Palette.danger)
                            .disabled(busy)
                    }
                }
            }
        }
        .settingsTitle(existing?.name ?? t("ios.settings.groups.new_title", "New Group"))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if dirty && !Platform.isMac {
                ToolbarItem(placement: .confirmationAction) {
                    Button(action: save) { if busy { ProgressView() } else { Text(t("ios.settings.save", "Save")).bold() } }
                        .disabled(busy || name.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
        }
        .macSaveBar(dirty, busy: busy, disabled: busy || name.trimmingCharacters(in: .whitespaces).isEmpty, action: save)
        .task {
            if !admin.loaded { await admin.load(app) }
            start()
        }
        .onChange(of: admin.groups) { _, _ in start() }
        .confirmationDialog(t("ios.settings.groups.delete_title", "Delete {name}?", ["name": existing?.name ?? ""]), isPresented: $askDelete, titleVisibility: .visible) {
            Button(t("ios.settings.groups.delete_confirm", "Delete"), role: .destructive) { delete() }
        } message: {
            Text(t("ios.settings.groups.delete_message", "Everyone in it loses the apps it gave them, and is signed in again with what''s left."))
        }
    }

    /// The form starts from the group as the server has it (once).
    func start() {
        guard !started, isNew || existing != nil else { return }
        started = true
        if let g = existing { name = g.name; apps = g.apps; members = g.members }
    }

    func save() {
        let (n, a, m) = (name.trimmingCharacters(in: .whitespaces), apps, members)
        let gid = existing?.id
        busy = true
        error = nil
        Task {
            defer { busy = false }
            guard await confirmIdentity(gid == nil ? t("ios.settings.groups.confirm_new", "Make the group {name}", ["name": n]) : t("ios.settings.groups.confirm_save", "Change the group {name}", ["name": n])) else { return }
            do {
                _ = try await app.ownwingID.saveGroup(gid, name: n, apps: a, members: m, confirmed: true)
                Haptics.success()
                await admin.load(app)
                dismiss()
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
        }
    }

    func delete() {
        guard let g = existing else { return }
        busy = true
        error = nil
        Task {
            defer { busy = false }
            guard await confirmIdentity(t("ios.settings.groups.confirm_delete", "Delete the group {name}", ["name": g.name])) else { return }
            do {
                try await app.ownwingID.deleteGroup(g.id, confirmed: true)
                Haptics.success()
                await admin.load(app)
                dismiss()
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
        }
    }
}
