import SwiftUI
import OwnWingCore
import OwnWingUI
import CoreImage.CIFilterBuiltins

/// Settings › People (admins), as on OwnWing ID's web pages: everyone with an account, add someone
/// with a one-time link (QR code or share sheet), and per person: their apps and roles, a new
/// sign-in link, pause, remove. Every change asks for Face ID first.
struct PeoplePage: View {
    let me: OwnWingID.Person?
    /// Someone whose sheet opens once the list is in (a search hit).
    var openSub: String? = nil
    @Environment(AppModel.self) private var app
    @State private var people: [OwnWingID.AdminPerson] = []
    @State private var catalog: OwnWingID.Catalog?
    @State private var groups: [OwnWingID.Group] = []
    @State private var loading = true
    @State private var adding = false
    @State private var open: OwnWingID.AdminPerson?
    @State private var error: String?
    /// each person's storage in total, by sub (StorageViews.swift)
    @State private var totals: [String: Int64] = [:]

    var body: some View {
        List {
            Section {
                Button { adding = true } label: {
                    SettingLabel(t("ios.settings.people.add", "Add a Person")) { IconChip("person.badge.plus", .blue) }
                }
                .foregroundStyle(Palette.label)
                .disabled(catalog == nil)
            } footer: {
                Text(t("ios.settings.people.add_footer", "They get a one-time link to choose their own passcode."))
            }
            Section {
                if people.isEmpty {
                    Text(loading ? t("ios.settings.asking", "Asking OwnWing ID…") : (error ?? t("ios.settings.people.only_you", "Only you so far."))).foregroundStyle(Palette.label2)
                }
                ForEach(people) { p in
                    Button { open = p } label: { PersonListRow(person: p, total: totals[p.sub]) }
                        .foregroundStyle(Palette.label)
                }
            } header: {
                Text(people.isEmpty ? t("ios.settings.people", "People") : t("ios.settings.people.header_count", "People · {n}", ["n": people.count]))
            } footer: {
                Text(t("ios.settings.people.footer", "Everyone gets their own private photos and files. You choose which apps each person has."))
            }
        }
        .listStyle(.insetGrouped)
        .navigationTitle(t("ios.settings.people", "People"))
        .navigationBarTitleDisplayMode(.inline)
        .task { await load() }
        .task { await loadTotals() }
        .refreshable { await load(); await loadTotals() }
        .sheet(isPresented: $adding) {
            if let catalog { AddPersonSheet(catalog: catalog, added: { _ in Task { await load() } }) }
        }
        .sheet(item: $open) { p in
            if let catalog { PersonSheet(person: p, catalog: catalog, groups: groups, isMe: p.sub == me?.sub, changed: { Task { await load() } }) }
        }
    }

    func load() async {
        loading = true
        do {
            async let ps = app.ownwingID.people()
            async let c = app.ownwingID.catalog()
            async let gs = app.ownwingID.groups()
            (people, catalog, groups) = try await (ps, c, gs)
            error = nil
        } catch {
            self.error = Loadable<Int>.apiError(error).localizedDescription
        }
        #if DEBUG
        if app.devMode, people.isEmpty {
            struct Envelope<T: Decodable>: Decodable { let data: T }
            struct P: Decodable { let people: [OwnWingID.AdminPerson] }
            let env = ProcessInfo.processInfo.environment
            if let j = env["OWNWING_DEV_PEOPLE"] { people = (try? JSONDecoder().decode(Envelope<P>.self, from: Data(j.utf8)).data.people) ?? [] }
            if let j = env["OWNWING_DEV_CATALOG"] { catalog = try? JSONDecoder().decode(Envelope<OwnWingID.Catalog>.self, from: Data(j.utf8)).data }
            struct G: Decodable { let groups: [OwnWingID.Group] }
            groups = DevFixture.data("OWNWING_DEV_GROUPS", G.self)?.groups ?? []
            error = nil
        }
        #endif
        loading = false
        if let s = openSub, open == nil, let p = people.first(where: { $0.sub == s }) { open = p }
    }

    /// Everyone's storage in total, as the rows' value (nothing when OwnWing ID can't say).
    func loadTotals() async {
        var reports = (try? await app.ownwingID.storage()) ?? []
        #if DEBUG
        if reports.isEmpty, app.devMode, let r = DevFixture.data("OWNWING_DEV_STORAGE", OwnWingID.StorageReport.self) { reports = [r] }
        #endif
        totals = Dictionary(reports.map { ($0.sub, $0.total) }, uniquingKeysWith: { a, _ in a })
    }
}

struct Avatar: View {
    let name: String
    let seed: String
    var size: CGFloat = 40
    var body: some View { OwnWingAvatar(name: name, seed: seed, size: size) }
}

struct PersonListRow: View {
    let person: OwnWingID.AdminPerson
    /// their storage in total, when OwnWing ID said
    var total: Int64? = nil
    var body: some View {
        HStack(spacing: 14) {
            Avatar(name: person.name, seed: person.sub, size: 42)
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 6) {
                    Text(person.name).font(.body.weight(.semibold)).foregroundStyle(Palette.label)
                    if let chip { Chip(chip.0, tint: chip.1) }
                }
                Text(apps.isEmpty ? t("ios.settings.people.row", "@{username} · {kind}", ["username": person.username, "kind": AccountKind.label(person.kind, owner: person.owner)]) : t("ios.settings.people.row_apps", "@{username} · {kind} · {apps}", ["username": person.username, "kind": AccountKind.label(person.kind, owner: person.owner), "apps": apps]))
                    .font(.footnote).foregroundStyle(Palette.label2).lineLimit(1)
            }
            Spacer(minLength: 8)
            if let total { Text(Format.bytes(Double(total))).font(.subheadline).monospacedDigit().foregroundStyle(Palette.label2) }
            Image(systemName: "chevron.forward").font(.footnote.weight(.semibold)).foregroundStyle(Palette.label3)
        }
        .padding(.vertical, 2)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }
    var chip: (String, Color)? {
        switch person.status {
        case "invited": (t("ios.settings.people.invited", "Invited"), Palette.warning)
        case "suspended": (t("ios.settings.people.paused", "Paused"), Palette.danger)
        default: nil
        }
    }
    var apps: String {
        person.apps.keys.sorted().compactMap { ModuleID(appID: $0)?.title }.joined(separator: ", ")
    }
}

/// The roles a kind of account can be given for one app (the server's `kind_allows`, as the web's
/// `kindAllows`): a role is offered when it gives at least one thing this kind may do.
func roles(for app: OwnWingID.CatalogApp, kind: String, in catalog: OwnWingID.Catalog) -> [OwnWingID.Role] {
    func allows(_ scope: OwnWingID.CatalogApp.Scope) -> Bool {
        if kind == "admin" { return true }
        if scope.adminOnly { return false }
        if kind == "member" { return true }
        if kind == "child" { return !(ModuleID(appID: app.id) == .photos && (scope.id == "purge" || scope.id == "links")) }
        return ModuleID(appID: app.id) == .photos && scope.id == "shared"
    }
    return catalog.roles(for: app.id).filter { r in r.scopes.contains { s in app.scopes.first { $0.id == s }.map(allows) ?? false } }
}

/// Which apps someone has, and with which role: one row per app (a menu: no access, or a role).
struct AppsEditor: View {
    let catalog: OwnWingID.Catalog
    let kind: String
    @Binding var apps: [String: String]
    var body: some View {
        ForEach(catalog.apps) { a in
            let choices = roles(for: a, kind: kind, in: catalog)
            HStack(spacing: 12) {
                ApplicationMark(id: a.id, name: a.name, size: 36)
                VStack(alignment: .leading, spacing: 2) {
                    Text(ModuleID(appID: a.id)?.title ?? a.name).font(.body.weight(.semibold))
                    Text(a.ready ? OwnWingID.coreText(a.detail) : t("ios.settings.people.not_ready", "Not ready for more people yet")).font(.caption).foregroundStyle(Palette.label2)
                }
                Spacer()
                Picker(ModuleID(appID: a.id)?.title ?? a.name, selection: Binding(get: { apps[a.id] ?? "" }, set: { apps[a.id] = $0.isEmpty ? nil : $0 })) {
                    Text(t("ios.settings.people.no_access", "No access")).tag("")
                    ForEach(choices) { Text(OwnWingID.coreText($0.name)).tag($0.id) }
                }
                .labelsHidden()
                .disabled(choices.isEmpty)
            }
        }
    }
}

struct AddPersonSheet: View {
    let catalog: OwnWingID.Catalog
    var added: (OwnWingID.SetupLink) -> Void
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var username = ""
    @State private var kind = "member"
    @State private var apps: [String: String] = [:]
    @State private var busy = false
    @State private var error: String?
    @State private var link: OwnWingID.SetupLink?

    var body: some View {
        NavigationStack {
            Group {
                if let link {
                    ScrollView { SetupLinkCard(link: link, invite: true).padding(16) }.background(Palette.bg)
                } else {
                    form
                }
            }
            .navigationTitle(link == nil ? t("ios.settings.people.add_title", "Add a person") : t("ios.settings.people.send_title", "Send the link"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { if link == nil { Button(t("ios.settings.people.cancel", "Cancel")) { dismiss() } } }
                ToolbarItem(placement: .confirmationAction) {
                    if link != nil { Button(t("ios.settings.people.done", "Done")) { dismiss() } } else {
                        Button(action: save) { if busy { ProgressView() } else { Text(t("ios.settings.people.add_button", "Add")) } }.disabled(busy || name.trimmingCharacters(in: .whitespaces).isEmpty || username.isEmpty)
                    }
                }
            }
        }
    }

    var form: some View {
        Form {
            Section {
                TextField(t("ios.settings.people.name", "Name"), text: $name).textContentType(.name)
                TextField(t("ios.settings.people.username", "Username"), text: $username).textInputAutocapitalization(.never).autocorrectionDisabled()
                    .onChange(of: username) { _, v in username = v.lowercased().filter { $0.isLetter || $0.isNumber || $0 == "-" } }
            } footer: { Text(t("ios.settings.people.username_footer", "Lowercase letters, digits or hyphens. They type it with their passcode on a new device.")) }
            Section {
                Picker(t("ios.settings.people.kind", "Kind of account"), selection: $kind) {
                    ForEach(AccountKind.allCases) { Text($0.label).tag($0.rawValue) }
                }
                .pickerStyle(.segmented)
                .onChange(of: kind) { _, k in apps = apps.filter { id, role in catalog.apps.first { $0.id == id }.map { roles(for: $0, kind: k, in: catalog).contains { $0.id == role } } ?? false } }
            } header: { Text(t("ios.settings.people.kind", "Kind of account")) } footer: { Text(AccountKind(rawValue: kind)?.about ?? "") }
            Section { AppsEditor(catalog: catalog, kind: kind, apps: $apps) } header: { Text(t("ios.settings.apps", "Apps")) }
            if let error { Section { Text(error).foregroundStyle(Palette.danger) } }
        }
    }

    func save() {
        busy = true
        error = nil
        Task {
            guard await confirmIdentity(t("ios.settings.people.confirm_add", "Add {name} to OwnWing", ["name": name])) else { busy = false; return }
            do {
                let l = try await app.ownwingID.invite(name: name, username: username, kind: kind, apps: apps, confirmed: true)
                Haptics.success()
                withAnimation { link = l }
                added(l)
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
            busy = false
        }
    }
}

/// The one-time link a person opens to choose their passcode: a QR code to scan from their phone,
/// the share sheet (Messages, AirDrop), and when it stops working.
struct SetupLinkCard: View {
    let link: OwnWingID.SetupLink
    let invite: Bool
    var body: some View {
        VStack(spacing: 16) {
            Avatar(name: link.person.name, seed: link.person.sub, size: 56)
            Text(invite ? t("ios.settings.people.invited_title", "{name} is invited", ["name": link.person.name]) : t("ios.settings.people.new_link_title", "A new sign-in link for {name}", ["name": link.person.name])).font(.title3.weight(.bold)).multilineTextAlignment(.center)
            Text(t("ios.settings.people.link_about", "They open it on their phone, choose a passcode, and they''re in. It works once, until {date}.", ["date": Date(timeIntervalSince1970: link.expiresAt / 1000).formatted(.dateTime.day().month(.abbreviated).year().hour().minute().locale(I18n.locale))]))
                .font(.subheadline).foregroundStyle(Palette.label2).multilineTextAlignment(.center)
            if let qr = QR.image(link.setupLink) {
                Image(uiImage: qr).interpolation(.none).resizable().scaledToFit()
                    .frame(width: 220, height: 220).padding(14)
                    .background(.white, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
                    .accessibilityLabel(t("ios.settings.people.qr", "QR code of the link"))
            }
            if let url = URL(string: link.setupLink) {
                ShareLink(item: url, message: Text(t("ios.settings.people.share_message", "Your OwnWing account: open this link to choose your passcode."))) {
                    Label(t("ios.settings.people.send_title", "Send the link"), systemImage: "square.and.arrow.up")
                }
                .buttonStyle(PrimaryButtonStyle())
            }
            Button { UIPasteboard.general.string = link.setupLink; Haptics.success() } label: { Label(t("ios.settings.people.copy", "Copy the link"), systemImage: "doc.on.doc") }
                .buttonStyle(SecondaryButtonStyle())
        }
        .frame(maxWidth: .infinity)
        .padding(20)
        .background(Palette.card, in: RoundedRectangle(cornerRadius: Metrics.cardRadius, style: .continuous))
    }
}

enum QR {
    static func image(_ text: String) -> UIImage? {
        let f = CIFilter.qrCodeGenerator()
        f.message = Data(text.utf8)
        f.correctionLevel = "M"
        guard let out = f.outputImage?.transformed(by: CGAffineTransform(scaleX: 8, y: 8)),
              let cg = CIContext().createCGImage(out, from: out.extent) else { return nil }
        return UIImage(cgImage: cg)
    }
}

/// One person: who they are, their apps and roles (editable), their sign-in, and what you can do.
struct PersonSheet: View {
    @State var person: OwnWingID.AdminPerson
    let catalog: OwnWingID.Catalog
    /// every group on the server; the ones they are in are switched on
    let groups: [OwnWingID.Group]
    let isMe: Bool
    var changed: () -> Void
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var apps: [String: String] = [:]
    @State private var kind = "member"
    @State private var inGroups: Set<String> = []
    @State private var busy = false
    @State private var error: String?
    @State private var link: OwnWingID.SetupLink?
    @State private var askLink = false
    @State private var events: [OwnWingID.AuditEvent] = []
    /// their storage, and Remove for good (StorageViews.swift)
    @State private var storage = StorageLoader()
    @State private var erase = EraseFlow()

    var dirty: Bool { apps != person.apps || kind != person.kind || inGroups != Set(person.groups ?? []) }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    HStack(spacing: 14) {
                        Avatar(name: person.name, seed: person.sub, size: 52)
                        VStack(alignment: .leading, spacing: 3) {
                            Text(person.name).font(.title3.weight(.bold))
                            Text(t("ios.settings.people.row", "@{username} · {kind}", ["username": person.username, "kind": AccountKind.label(person.kind, owner: person.owner)])).font(.subheadline).foregroundStyle(Palette.label2)
                            Text(signIn).font(.caption).foregroundStyle(Palette.label2)
                        }
                    }
                    .padding(.vertical, 4)
                }
                if let link { Section { SetupLinkCard(link: link, invite: person.status == "invited").listRowInsets(EdgeInsets()) } }
                if !person.owner && !isMe {
                    Section {
                        Picker(t("ios.settings.people.kind", "Kind of account"), selection: $kind) { ForEach(AccountKind.allCases) { Text($0.label).tag($0.rawValue) } }
                            .pickerStyle(.segmented)
                    } header: { Text(t("ios.settings.people.kind", "Kind of account")) } footer: { Text(AccountKind(rawValue: kind)?.about ?? "") }
                }
                Section {
                    AppsEditor(catalog: catalog, kind: kind, apps: $apps).disabled(person.owner)
                } header: { Text(t("ios.settings.apps", "Apps")) } footer: {
                    Text(person.owner ? t("ios.settings.people.owner_apps", "The owner always has every app.") : t("ios.settings.people.apps_footer", "A change signs them out of the apps it touches; they sign in again with what they now have."))
                }
                if !groups.isEmpty {
                    Section {
                        ForEach(groups) { g in
                            Toggle(isOn: Binding(get: { inGroups.contains(g.id) }, set: { on in if on { inGroups.insert(g.id) } else { inGroups.remove(g.id) } })) {
                                SettingLabel(g.name, subtitle: groupApps(g)) { IconChip("person.3.fill", .indigo) }
                            }
                            .accessibilityLabel(t("ios.settings.people.in_group", "In {group}", ["group": g.name]))
                        }
                    } header: { Text(t("ios.settings.groups", "Groups")) } footer: {
                        Text(t("ios.settings.people.groups_footer", "A group''s apps come on top of their own."))
                    }
                }
                PersonStorageSection(storage: storage, sub: person.sub, name: person.name)
                if dirty {
                    Section { Button(action: save) { if busy { ProgressView() } else { Text(t("ios.settings.people.save", "Save changes")).bold() } }.disabled(busy) }
                }
                if !isMe {
                    Section {
                        Button { askLink = true } label: { Label(person.status == "invited" ? t("ios.settings.people.new_invite", "New invite link") : t("ios.settings.people.new_link", "New sign-in link"), systemImage: "link") }
                        if !person.owner {
                            if person.status == "suspended" {
                                Button { act(t("ios.settings.people.confirm_resume", "Resume {name}", ["name": person.name])) { try await app.ownwingID.resume(person.sub, confirmed: true) } } label: { Label(t("ios.settings.people.resume", "Resume"), systemImage: "play.circle") }
                                Button(role: .destructive) { erase.asking = true } label: { Label(t("ios.settings.people.remove_ellipsis", "Remove…"), systemImage: "trash") }
                            } else {
                                Button(role: .destructive) { act(t("ios.settings.people.confirm_pause", "Pause {name}", ["name": person.name])) { try await app.ownwingID.pause(person.sub, confirmed: true) } } label: { Label(t("ios.settings.people.pause", "Pause"), systemImage: "pause.circle") }
                            }
                        }
                    } footer: {
                        Text(person.status == "suspended" ? t("ios.settings.people.paused_footer", "Paused: they can''t sign in, and every device of theirs is signed out. Their data stays.") : t("ios.settings.people.pause_footer", "Pause signs them out everywhere and stops their sign-in until you resume it. Remove needs a pause first."))
                    }
                }
                if !events.isEmpty {
                    Section(t("ios.settings.profile.recent", "Recent activity")) {
                        ForEach(events) { e in EventRow(event: e, names: [person.sub: person.name.split(separator: " ").first.map(String.init) ?? person.name], unknown: t("ios.settings.people.an_admin", "An admin")) }
                    }
                }
                if let error { Section { Text(error).foregroundStyle(Palette.danger) } }
                if !isMe && !person.owner { RemoveForGoodSection(flow: erase) }
            }
            .modifier(PersonWorkspaceHost(person: person, storage: storage, flow: erase, done: { changed(); dismiss() }))
            .navigationTitle(person.name)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button(t("ios.settings.people.done", "Done")) { dismiss() } } }
            .onAppear { apps = person.apps; kind = person.kind; inGroups = Set(person.groups ?? []) }
            .task { events = (try? await app.ownwingID.audit(sub: person.sub, limit: 8)) ?? [] }
            .confirmationDialog(t("ios.settings.people.new_link_ask", "A new link for {name}?", ["name": person.name]), isPresented: $askLink, titleVisibility: .visible) {
                Button(t("ios.settings.people.new_link_short", "New link")) { newLink(signOut: false) }
                Button(t("ios.settings.people.new_link_signout", "New link and sign out everywhere"), role: .destructive) { newLink(signOut: true) }
                if person.mfa == true && person.status == "active" {
                    Button(t("ios.settings.people.new_link_totp", "New link and turn off two-step codes"), role: .destructive) { newLink(signOut: false, forgetTotp: true) }
                }
            } message: {
                Text(person.mfa == true && person.status == "active"
                     ? t("ios.settings.people.new_link_message_totp", "They choose a new passcode with it. Their old one keeps working until then, unless you also sign them out everywhere. Lost their authenticator? Turn their two-step codes off; they can turn them on again.")
                     : t("ios.settings.people.new_link_message", "They choose a new passcode with it. Their old one keeps working until then, unless you also sign them out everywhere."))
            }
        }
    }

    var signIn: String {
        if person.status == "invited" { return t("ios.settings.people.no_passcode_yet", "Hasn''t chosen a passcode yet") }
        return t("ios.settings.people.sign_in", "{passcode, select, yes {Passcode} other {No passcode}} · {passkeys, plural, one {# passkey} other {# passkeys}} · {mfa, select, yes {two-step codes on} other {no two-step codes}} · {devices, plural, one {# device} other {# devices}} signed in", ["passcode": person.hasPasscode ? "yes" : "no", "passkeys": person.passkeys, "mfa": person.mfa == true ? "yes" : "no", "devices": person.devices])
    }

    /// "Photos · Files", the apps a group gives.
    func groupApps(_ g: OwnWingID.Group) -> String {
        let names = catalog.apps.filter { g.apps[$0.id] != nil }.map(\.name).joined(separator: " · ")
        return names.isEmpty ? t("ios.settings.groups.no_apps", "No apps") : names
    }

    func save() {
        let (k, a) = (kind, apps)
        let g = inGroups != Set(person.groups ?? []) ? Array(inGroups).sorted() : nil
        act(t("ios.settings.people.confirm_apps", "Change {name}''s apps", ["name": person.name])) {
            try await app.ownwingID.edit(person.sub, kind: k != person.kind ? k : nil, apps: a, groups: g, confirmed: true)
        }
    }

    func newLink(signOut: Bool, forgetTotp: Bool = false) {
        busy = true
        Task {
            guard await confirmIdentity(t("ios.settings.people.confirm_new_link", "A new link for {name}", ["name": person.name])) else { busy = false; return }
            do {
                let l = try await app.ownwingID.newSignInLink(person.sub, signOutEverywhere: signOut, forgetTotp: forgetTotp, confirmed: true)
                Haptics.success()
                person = l.person
                withAnimation { link = l }
                changed()
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
            busy = false
        }
    }

    /// Face ID, then the change; the sheet shows the person as the server now has them.
    func act(_ reason: String, _ change: @escaping () async throws -> OwnWingID.AdminPerson?) {
        busy = true
        error = nil
        Task {
            guard await confirmIdentity(reason) else { busy = false; return }
            do {
                if let p = try await change() {
                    person = p
                    apps = p.apps
                    kind = p.kind
                    inGroups = Set(p.groups ?? [])
                } else {
                    dismiss()
                }
                Haptics.success()
                changed()
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
            busy = false
        }
    }
}

/// Settings › Activity (admins): everything that happened at OwnWing ID, newest first.
struct AdminActivityPage: View {
    @Environment(AppModel.self) private var app
    @State private var events: [OwnWingID.AuditEvent] = []
    @State private var names: [String: String] = [:]
    @State private var loading = true
    @State private var more = true

    var body: some View {
        List {
            Section {
                if events.isEmpty { Text(loading ? t("ios.settings.asking", "Asking OwnWing ID…") : t("ios.settings.people.activity_none", "Nothing yet.")).foregroundStyle(Palette.label2) }
                ForEach(events) { e in EventRow(event: e, names: names) }
                if more && !events.isEmpty {
                    Button(t("ios.settings.people.older", "Show Older")) { Task { await load(before: events.last?.at) } }
                }
            } footer: {
                Text(t("ios.settings.people.activity_footer", "Sign-ins, app openings and every change to people, for everyone on your server."))
            }
        }
        .listStyle(.insetGrouped)
        .navigationTitle(t("ios.settings.activity", "Activity"))
        .navigationBarTitleDisplayMode(.inline)
        .task { await load(before: nil) }
        .refreshable { await load(before: nil) }
    }

    func load(before: Double?) async {
        loading = true
        if names.isEmpty, let people = try? await app.ownwingID.people() {
            let me = app.person?.sub
            names = Dictionary(uniqueKeysWithValues: people.map { ($0.sub, $0.sub == me ? OwnWingID.you : ($0.name.split(separator: " ").first.map(String.init) ?? $0.name)) })
        }
        let page = (try? await app.ownwingID.audit(before: before, limit: 60)) ?? []
        #if DEBUG
        if app.devMode, page.isEmpty, before == nil, let j = ProcessInfo.processInfo.environment["OWNWING_DEV_ACTIVITY"] {
            struct Envelope: Decodable { let data: D }
            struct D: Decodable { let events: [OwnWingID.AuditEvent] }
            events = (try? JSONDecoder().decode(Envelope.self, from: Data(j.utf8)).data.events) ?? []
            names = ["owner": OwnWingID.you, "u_lbymphbwja": "Sara"]
            more = false
            loading = false
            return
        }
        #endif
        more = page.count == 60
        events = before == nil ? page : events + page
        loading = false
    }
}
