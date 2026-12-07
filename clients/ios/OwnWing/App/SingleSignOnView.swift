import SwiftUI
import OwnWingCore
import OwnWingUI

// Settings › Single sign-on (admins), the web's /sso, /sso/apps/<id>, /sso/sites/<id> and
// /sso/roles/<id> (apps/auth/web/src/Applications.tsx): the same groups, rows and words, in the
// same order. Every change asks for Face ID first (OwnWing wants a fresh check for each).

/// "Web app", "Phone app" or "Protected site".
func ssoKindWord(_ a: OwnWingID.Application) -> String {
    switch a.kind {
    case "native": t("ios.settings.sso.kind_native", "Phone app")
    case "proxy": t("ios.settings.sso.kind_proxy", "Protected site")
    default: t("ios.settings.sso.kind_web", "Web app")
    }
}

/// Every application that signs people in through OwnWing, then the sites it protects.
struct SingleSignOnPage: View {
    @Environment(AppModel.self) private var app
    @Environment(AdminData.self) private var admin
    @State private var adding = false

    var body: some View {
        GroupedList {
            Section {
                Text(t("ios.settings.sso.about", "Each signs people in through OwnWing with OpenID Connect: a one-time code and PKCE, never a password."))
                    .font(.subheadline).foregroundStyle(Palette.label2)
                    .listRowBackground(Color.clear)
            }
            Section {
                let signIn = admin.apps.filter { $0.kind != "proxy" }
                if signIn.isEmpty { Text(!admin.loaded ? t("ios.settings.asking", "Asking OwnWing…") : (admin.error ?? "")).foregroundStyle(Palette.label2) }
                ForEach(signIn) { a in
                    NavigationLink(value: SettingsPage.ssoApp(a.id)) {
                        SettingLabel(a.name, subtitle: appLine(a), value: a.enabled ? nil : t("ios.settings.sso.off", "Off")) { ApplicationMark(id: a.id, name: a.name, kind: a.kind) }
                    }
                    .accessibilityIdentifier("settings.sso.app.\(a.id)")
                }
            } header: {
                Text(t("ios.settings.sso.apps", "Applications"))
            } footer: {
                Text(t("ios.settings.sso.apps_footer", "Who may use an app is set per person and group in People & groups; what a role lets them do, in the app. Turning an app off, or back to owner only, signs out everyone it shuts out at once."))
            }
            Section {
                let sites = admin.apps.filter { $0.kind == "proxy" }
                if sites.isEmpty && admin.loaded { Text(t("ios.settings.sso.sites_empty", "No protected sites yet.")).foregroundStyle(Palette.label2) }
                ForEach(sites) { a in
                    NavigationLink(value: SettingsPage.ssoSite(a.id)) {
                        SettingLabel(a.name, subtitle: t("ios.settings.sso.site_line", "{host} · {n, plural, one {# person} other {# people}}", ["host": a.host ?? "", "n": a.people]), value: a.enabled ? nil : t("ios.settings.sso.off", "Off")) { ApplicationMark(id: a.id, name: a.name, kind: a.kind) }
                    }
                    .accessibilityIdentifier("settings.sso.site.\(a.id)")
                }
                Button { adding = true } label: { Text(t("ios.settings.sso.site_add", "Protect a Site…")).foregroundStyle(Palette.accentText) }
                    .accessibilityIdentifier("settings.sso.site.add")
            } header: {
                Text(t("ios.settings.sso.sites", "Protected sites"))
            } footer: {
                Text(t("ios.settings.sso.sites_footer", "Sites with no sign-in of their own (a status page, an admin panel…): your proxy asks OwnWing about every request, so only the people you choose get in. Each needs a snippet in its proxy configuration, shown in the site."))
            }
        }
        .settingsTitle(t("ios.settings.sso_apps", "Applications & Sites"))
        .navigationBarTitleDisplayMode(.inline)
        .task { await admin.load(app) }
        .refreshable { await admin.load(app) }
        .sheet(isPresented: $adding) { AddSiteSheet().macSheet(height: 420) }
    }

    /// "2 people · asks first · owner only", or "Phone app · 3 signed-in devices", as the web says it.
    func appLine(_ a: OwnWingID.Application) -> String {
        a.kind == "native"
            ? t("ios.settings.sso.line_native", "{kind} · {n, plural, one {# signed-in device} other {# signed-in devices}}", ["kind": ssoKindWord(a), "n": a.people])
            : t("ios.settings.sso.line_web", "{n, plural, one {# person} other {# people}}{asks, select, yes { · asks first} other {}}{owner, select, yes { · owner only} other {}}", ["n": a.people, "asks": a.consent == "explicit" ? "yes" : "no", "owner": a.multiUser ? "no" : "yes"])
    }
}

// MARK: - An application

/// What an admin can change about an application, as the web's form holds it.
struct AppDraft: Equatable {
    var redirects: String
    var logouts: String
    var events: String
    var idSeconds: Int
    var accessMinutes: Int
    var idle: Int
    var max: Int
    var consent: String
    var enabled: Bool
    var multiUser: Bool
    var sessionLogout: Bool

    init(_ a: OwnWingID.Application) {
        redirects = a.redirectUris.joined(separator: "\n")
        logouts = a.postLogoutUris.joined(separator: "\n")
        events = a.eventsUrl ?? ""
        idSeconds = a.idTokenSeconds
        accessMinutes = Int((Double(a.accessTokenSeconds) / 60).rounded())
        idle = a.refreshIdleDays
        max = a.refreshMaxDays
        consent = a.consent
        enabled = a.enabled
        multiUser = a.multiUser
        sessionLogout = a.sessionLogout
    }

    static func lines(_ s: String) -> [String] { s.split(whereSeparator: \.isNewline).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty } }

    /// Only what differs from `a`, in the server's names (the web's `changes`).
    func changes(from a: OwnWingID.Application) -> [String: Any] {
        var c: [String: Any] = [:]
        if Self.lines(redirects) != a.redirectUris { c["redirectUris"] = Self.lines(redirects) }
        if Self.lines(logouts) != a.postLogoutUris { c["postLogoutUris"] = Self.lines(logouts) }
        let ev = events.trimmingCharacters(in: .whitespaces)
        if ev != (a.eventsUrl ?? "") { c["eventsUrl"] = ev.isEmpty ? NSNull() : ev as Any }
        if idSeconds != a.idTokenSeconds { c["idTokenSeconds"] = idSeconds }
        if accessMinutes * 60 != a.accessTokenSeconds { c["accessTokenSeconds"] = accessMinutes * 60 }
        if idle != a.refreshIdleDays { c["refreshIdleDays"] = idle }
        if max != a.refreshMaxDays { c["refreshMaxDays"] = max }
        if consent != a.consent { c["consent"] = consent }
        if enabled != a.enabled { c["enabled"] = enabled }
        if multiUser != a.multiUser { c["multiUser"] = multiUser }
        if sessionLogout != a.sessionLogout { c["sessionLogout"] = sessionLogout }
        return c
    }
}

/// One application: on, ready for everyone, asking first, its roles, addresses, tokens, secret.
struct SSOAppPage: View {
    let id: String
    @Environment(AppModel.self) private var app
    @Environment(AdminData.self) private var admin
    @State private var draft: AppDraft?
    @State private var busy = false
    @State private var error: String?
    @State private var saved = false
    @State private var secret: String?
    @State private var askSecret: Bool?

    var application: OwnWingID.Application? { admin.apps.first { $0.id == id && $0.kind != "proxy" } }
    var web: Bool { application?.kind == "web" }
    var entry: OwnWingID.CatalogApp? { admin.catalog?.apps.first { $0.id == id } }
    var roles: [OwnWingID.Role] { admin.catalog?.roles(for: id) ?? [] }
    var dirty: Bool { guard let a = application, let d = draft else { return false }; return !d.changes(from: a).isEmpty }

    var body: some View {
        Form {
            if let a = application, draft != nil {
                form(a)
            } else {
                Section {
                    Text(!admin.loaded ? t("ios.settings.asking", "Asking OwnWing…") : t("ios.settings.sso.app_none", "No such application.")).foregroundStyle(Palette.label2)
                }
            }
        }
        .settingsTitle(application?.name ?? t("ios.settings.sso.app", "Application"))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if dirty && !Platform.isMac {
                ToolbarItem(placement: .confirmationAction) {
                    Button(action: save) { if busy { ProgressView() } else { Text(t("ios.settings.save", "Save")).bold() } }.disabled(busy)
                }
            }
        }
        .macSaveBar(dirty, busy: busy, disabled: busy, action: save)
        .task {
            if !admin.loaded { await admin.load(app) }
            if draft == nil, let a = application { draft = AppDraft(a) }
        }
        .onChange(of: admin.apps) { _, _ in if draft == nil, let a = application { draft = AppDraft(a) } }
        .confirmationDialog(secretTitle, isPresented: Binding(get: { askSecret != nil }, set: { if !$0 { askSecret = nil } }), titleVisibility: .visible) {
            if let remove = askSecret {
                Button(remove ? t("ios.settings.sso.secret_remove_confirm", "Remove") : t("ios.settings.sso.secret_replace_confirm", "Replace"), role: .destructive) { newSecret(remove: remove) }
            }
        } message: {
            Text(askSecret == true
                 ? t("ios.settings.sso.secret_remove_message", "{app} proves itself with PKCE alone from then on. Take the secret out of its .env too.", ["app": application?.name ?? ""])
                 : t("ios.settings.sso.secret_replace_message", "The old one stops working at once: {app} can''t sign anyone in until its .env has the new one.", ["app": application?.name ?? ""]))
        }
    }

    var secretTitle: String {
        askSecret == true ? t("ios.settings.sso.secret_remove_title", "Remove the client secret?") : t("ios.settings.sso.secret_replace_title", "Replace the client secret?")
    }

    var d: Binding<AppDraft> { Binding(get: { draft! }, set: { draft = $0 }) }

    @ViewBuilder func form(_ a: OwnWingID.Application) -> some View {
        Section {
            VStack(spacing: 8) {
                ApplicationMark(id: a.id, name: a.name, kind: a.kind, size: 72)
                Text(a.name).font(.title2.weight(.bold)).foregroundStyle(Palette.label)
                Text(t("ios.settings.sso.app_line", "{kind} · {auth, select, secret {confidential (secret + PKCE)} other {public (PKCE)}} · changed {when}", ["kind": ssoKindWord(a), "auth": a.clientAuth == "secret" ? "secret" : "none", "when": agoText(a.updatedAt)]))
                    .font(.footnote).foregroundStyle(Palette.label2).multilineTextAlignment(.center)
            }
            .frame(maxWidth: .infinity)
            .listRowBackground(Color.clear)
        }
        if saved { Section { Text(t("ios.settings.sso.saved", "Saved.")).foregroundStyle(Palette.success) } }
        if let error { Section { Text(error).foregroundStyle(Palette.danger) } }

        Section {
            LabeledContent(t("ios.settings.sso.client_id", "Client id")) { Text(a.id).font(.body.monospaced()).textSelection(.enabled) }
            Toggle(t("ios.settings.sso.on", "On"), isOn: d.enabled)
            if web { Toggle(t("ios.settings.sso.multi", "Ready for everyone"), isOn: d.multiUser) }
        } footer: {
            Text(web ? t("ios.settings.sso.on_footer_web", "Off: nobody can sign in to it, and everyone in it is signed out. Ready for everyone: it keeps each person''s things apart; off, only the owner may use it.") : t("ios.settings.sso.on_footer", "Off: nobody can sign in to it, and everyone in it is signed out."))
        }

        Section {
            check(t("ios.settings.sso.consent_no", "Don''t ask"), on: draft?.consent == "implicit") { draft?.consent = "implicit" }
            check(t("ios.settings.sso.consent_yes", "Ask first"), on: draft?.consent == "explicit") { draft?.consent = "explicit" }
        } header: {
            Text(t("ios.settings.sso.consent", "Ask before opening"))
        } footer: {
            Text(draft?.consent == "explicit" ? t("ios.settings.sso.consent_footer_explicit", "Each person agrees once to what it may do; again if that grows.") : t("ios.settings.sso.consent_footer_implicit", "Our own apps: opening one needs no question."))
        }

        if let entry {
            Section {
                ForEach(roles) { r in
                    NavigationLink(value: SettingsPage.ssoRole(r.id, app: a.id)) {
                        SettingLabel(OwnWingID.coreText(r.name), subtitle: r.scopes.map { s in OwnWingID.coreText(entry.scopes.first { $0.id == s }?.label ?? s) }.joined(separator: " · "), value: r.builtin ? t("ios.settings.sso.preset", "Preset") : nil) { IconChip("tag.fill", r.builtin ? .gray : .blue) }
                    }
                }
                NavigationLink(value: SettingsPage.ssoRole("new", app: a.id)) {
                    Text(t("ios.settings.sso.role_new", "New Role…")).foregroundStyle(Palette.accentText)
                }
            } header: {
                Text(t("ios.settings.sso.roles", "Roles"))
            } footer: {
                Text(t("ios.settings.sso.roles_footer", "A role is what someone may do in this app. Presets come with the app and are fixed; your own roles can be changed, and everyone who has one is signed in again with the change."))
            }
            let kinds = AccountKind.allCases.filter { entry.defaults?[$0.rawValue] != nil }
            if !kinds.isEmpty {
                Section {
                    ForEach(kinds) { k in LabeledContent(k.label, value: admin.roleName(entry.defaults?[k.rawValue] ?? "")) }
                } header: {
                    Text(t("ios.settings.sso.defaults", "New accounts get"))
                } footer: {
                    Text(t("ios.settings.sso.defaults_footer", "The role each kind of account starts with in this app, unless you choose another."))
                }
            }
        }

        Section {
            addresses(d.redirects, label: t("ios.settings.sso.redirects", "Redirect addresses"))
        } header: {
            Text(t("ios.settings.sso.redirects", "Redirect addresses"))
        } footer: {
            Text(t("ios.settings.sso.redirects_footer", "One per line, matched exactly: where a sign-in sends people back with their code."))
        }
        if web {
            Section {
                addresses(d.logouts, label: t("ios.settings.sso.logouts", "Sign-out addresses"))
            } header: {
                Text(t("ios.settings.sso.logouts", "Sign-out addresses"))
            } footer: {
                Text(t("ios.settings.sso.logouts_footer", "Where \"Sign out\" may send people back afterwards."))
            }
            Section {
                LabeledContent(t("ios.settings.sso.address", "Address")) {
                    TextField(t("ios.settings.sso.address", "Address"), text: d.events, prompt: Text(verbatim: "http://photos:8080"))
                        .keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
                        .multilineTextAlignment(.trailing)
                        .environment(\.layoutDirection, .leftToRight)
                }
            } header: {
                Text(t("ios.settings.sso.events", "Events"))
            } footer: {
                Text(t("ios.settings.sso.events_footer", "On the server''s own network: where OwnWing tells it to drop someone (POST …/auth/events)."))
            }
        }

        Section {
            NumberRow(label: t("ios.settings.sso.token_id", "Sign-in token"), unit: t("ios.settings.sso.unit_s", "s"), value: d.idSeconds, range: 30...300)
            NumberRow(label: t("ios.settings.sso.token_access", "Access token"), unit: t("ios.settings.sso.unit_min", "min"), value: d.accessMinutes, range: 1...60)
            NumberRow(label: t("ios.settings.sso.token_idle", "Signed out when unused for"), unit: t("ios.settings.sso.unit_days", "days"), value: d.idle, range: 0...365)
            NumberRow(label: t("ios.settings.sso.token_max", "Signed out after at most"), unit: t("ios.settings.sso.unit_days", "days"), value: d.max, range: 0...365)
        } header: {
            Text(t("ios.settings.sso.tokens", "Tokens"))
        } footer: {
            Text(t("ios.settings.sso.tokens_footer", "Refresh tokens change at every use; one used twice signs that device out everywhere. 0 and 0: none."))
        }

        Section {
            if web {
                Toggle(t("ios.settings.sso.session_logout", "Drops one session at a time"), isOn: d.sessionLogout)
            } else {
                LabeledContent(t("ios.settings.sso.per_device", "One session per device"), value: t("ios.settings.sso.always", "Always"))
            }
        } header: {
            Text(t("ios.settings.sso.sessions", "Sessions"))
        } footer: {
            Text(web ? t("ios.settings.sso.sessions_footer_web", "It understands the logout event, so signing one device out leaves the others signed in.") : t("ios.settings.sso.sessions_footer", "Each phone, iPad or Mac is its own session, listed on its person''s account page."))
        }

        if web {
            Section {
                LabeledContent(t("ios.settings.sso.secret_row", "Secret"), value: a.hasSecret ? t("ios.settings.sso.secret_set", "Set") : t("ios.settings.sso.secret_none", "None"))
                if let secret {
                    HStack {
                        Text(secret).font(.callout.monospaced()).textSelection(.enabled).environment(\.layoutDirection, .leftToRight)
                        Spacer(minLength: 8)
                        Button(t("ios.settings.sso.copy", "Copy")) { Pasteboard.copy(secret); Haptics.success() }.buttonStyle(.borderless)
                    }
                }
                Button(a.hasSecret ? t("ios.settings.sso.secret_new", "New Secret") : t("ios.settings.sso.secret_give", "Give It a Secret")) {
                    if a.hasSecret { askSecret = false } else { newSecret(remove: false) }
                }
                .disabled(busy)
                if a.hasSecret {
                    Button(t("ios.settings.sso.secret_remove", "Remove the Secret"), role: .destructive) { askSecret = true }
                        .foregroundStyle(Palette.danger)
                        .disabled(busy)
                }
            } header: {
                Text(t("ios.settings.sso.secret", "Client secret"))
            } footer: {
                Text(secret != nil ? t("ios.settings.sso.secret_footer_shown", "Shown once. Put it in the app''s .env, then redeploy it.") : a.hasSecret ? t("ios.settings.sso.secret_footer_set", "It must send its secret with every code it trades in.") : t("ios.settings.sso.secret_footer_none", "None: the app proves itself with PKCE alone, which is enough for an app on your own server."))
            }
        }

        Section {
            NavigationLink(value: SettingsPage.activity) {
                SettingLabel(t("ios.settings.activity", "Activity")) { IconChip("clock.fill", .red) }
            }
        }
    }

    func check(_ title: String, on: Bool, _ pick: @escaping () -> Void) -> some View {
        Button { Haptics.selection(); pick() } label: {
            HStack {
                Text(title).foregroundStyle(Palette.label)
                Spacer()
                if on { Image(systemName: "checkmark").font(.body.weight(.semibold)).foregroundStyle(Palette.accentText) }
            }
        }
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    func addresses(_ text: Binding<String>, label: String) -> some View {
        TextField(label, text: text, axis: .vertical)
            .lineLimit(2...8)
            .font(.callout.monospaced())
            .keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
            .environment(\.layoutDirection, .leftToRight)
    }

    func save() {
        guard let a = application, let d = draft else { return }
        let changes = d.changes(from: a)
        busy = true
        error = nil
        Task {
            defer { busy = false }
            guard await confirmIdentity(t("ios.settings.sso.confirm_app", "Change {app}", ["app": a.name])) else { return }
            do {
                let after = try await app.ownwingID.editApplication(a.id, changes, confirmed: true)
                Haptics.success()
                await admin.load(app)
                draft = AppDraft(admin.apps.first { $0.id == a.id } ?? after)
                saved = true
                try? await Task.sleep(for: .seconds(2.5))
                saved = false
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
        }
    }

    func newSecret(remove: Bool) {
        guard let a = application else { return }
        busy = true
        error = nil
        Task {
            defer { busy = false }
            guard await confirmIdentity(remove ? t("ios.settings.sso.confirm_secret_remove", "Remove the client secret of {app}", ["app": a.name]) : t("ios.settings.sso.confirm_secret", "A new client secret for {app}", ["app": a.name])) else { return }
            do {
                let r = try await app.ownwingID.clientSecret(a.id, remove: remove, confirmed: true)
                Haptics.success()
                secret = r.secret
                await admin.load(app)
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
        }
    }
}

/// A number with its unit, kept within `range` (the web's `NumberRow`).
struct NumberRow: View {
    let label: String
    let unit: String
    @Binding var value: Int
    let range: ClosedRange<Int>

    var body: some View {
        HStack(spacing: 8) {
            Text(label).foregroundStyle(Palette.label)
            Spacer(minLength: 8)
            TextField(label, value: Binding(get: { value }, set: { value = Swift.min(range.upperBound, Swift.max(range.lowerBound, $0)) }), format: .number)
                .keyboardType(.numberPad)
                .multilineTextAlignment(.trailing)
                .monospacedDigit()
                .frame(width: 64)
            Text(unit).foregroundStyle(Palette.label2)
        }
    }
}

// MARK: - A protected site

/// A protected site: on or off, who may open it, the proxy snippet, removing it.
struct SSOSitePage: View {
    let id: String
    @Environment(AppModel.self) private var app
    @Environment(AdminData.self) private var admin
    @Environment(\.dismiss) private var dismiss
    @Environment(\.openURL) private var openURL
    @State private var allow: OwnWingID.Application.Allow?
    @State private var enabled = true
    @State private var busy = false
    @State private var error: String?
    @State private var copied = false
    @State private var askRemove = false

    var site: OwnWingID.Application? { admin.apps.first { $0.id == id && $0.kind == "proxy" } }
    var dirty: Bool { guard let s = site, let allow else { return false }; return allow != (s.allow ?? .init(admins: true, groups: [], people: [])) || enabled != s.enabled }

    var body: some View {
        Form {
            if let s = site, allow != nil {
                form(s)
            } else {
                Section {
                    Text(!admin.loaded ? t("ios.settings.asking", "Asking OwnWing…") : t("ios.settings.sso.site_none", "No such site.")).foregroundStyle(Palette.label2)
                }
            }
        }
        .settingsTitle(site?.name ?? t("ios.settings.sso.kind_proxy", "Protected site"))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if dirty && !Platform.isMac {
                ToolbarItem(placement: .confirmationAction) {
                    Button(action: save) { if busy { ProgressView() } else { Text(t("ios.settings.save", "Save")).bold() } }.disabled(busy)
                }
            }
        }
        .macSaveBar(dirty, busy: busy, disabled: busy, action: save)
        .task {
            if !admin.loaded { await admin.load(app) }
            start()
        }
        .onChange(of: admin.apps) { _, _ in start() }
        .confirmationDialog(t("ios.settings.sso.site_remove_title", "Remove {app}?", ["app": site?.name ?? ""]), isPresented: $askRemove, titleVisibility: .visible) {
            Button(t("ios.settings.sso.site_remove_confirm", "Remove"), role: .destructive) { remove() }
        } message: {
            Text(t("ios.settings.sso.site_remove_message", "OwnWing stops guarding it. Take its snippet out of your proxy too, or nobody gets in."))
        }
    }

    func start() {
        guard allow == nil, let s = site else { return }
        allow = s.allow ?? .init(admins: true, groups: [], people: [])
        enabled = s.enabled
    }

    func toggled(_ list: [String], _ id: String, _ on: Bool) -> [String] { on ? list + [id] : list.filter { $0 != id } }

    @ViewBuilder func form(_ s: OwnWingID.Application) -> some View {
        Section {
            VStack(spacing: 8) {
                ApplicationMark(id: s.id, name: s.name, kind: s.kind, size: 72)
                Text(s.name).font(.title2.weight(.bold)).foregroundStyle(Palette.label)
                HStack(spacing: 4) {
                    if let host = s.host, let url = URL(string: "https://\(host)/") {
                        Button(host) { openURL(url) }.buttonStyle(.borderless).environment(\.layoutDirection, .leftToRight)
                        Text(verbatim: "·").foregroundStyle(Palette.label2)
                    }
                    Text(t("ios.settings.sso.changed", "changed {when}", ["when": agoText(s.updatedAt)])).foregroundStyle(Palette.label2)
                }
                .font(.footnote)
            }
            .frame(maxWidth: .infinity)
            .listRowBackground(Color.clear)
        }
        if let error { Section { Text(error).foregroundStyle(Palette.danger) } }

        Section {
            Toggle(t("ios.settings.sso.on", "On"), isOn: $enabled)
        } footer: {
            Text(t("ios.settings.sso.site_on_footer", "Off: nobody gets in, even signed in."))
        }

        Section {
            Toggle(isOn: Binding(get: { allow?.admins ?? true }, set: { allow?.admins = $0 })) {
                SettingLabel(t("ios.settings.sso.site_admins", "Every admin"), subtitle: t("ios.settings.sso.site_admins_sub", "You and anyone else whose account is an admin''s.")) { IconChip("lock.shield.fill", .blue) }
            }
            ForEach(admin.groups) { g in
                Toggle(isOn: Binding(get: { allow?.groups.contains(g.id) ?? false }, set: { on in allow?.groups = toggled(allow?.groups ?? [], g.id, on) })) {
                    SettingLabel(g.name, subtitle: t("ios.settings.sso.site_group", "Group · {n, plural, one {# person} other {# people}}", ["n": g.members.count])) { IconChip("person.3.fill", .indigo) }
                }
            }
            ForEach(admin.people.filter { $0.kind != "admin" && $0.status != "suspended" }) { p in
                Toggle(isOn: Binding(get: { allow?.people.contains(p.sub) ?? false }, set: { on in allow?.people = toggled(allow?.people ?? [], p.sub, on) })) {
                    HStack(spacing: 14) {
                        Avatar(name: p.name, seed: p.sub, size: 29)
                        VStack(alignment: .leading, spacing: 1) {
                            Text(p.name).foregroundStyle(Palette.label)
                            Text(t("ios.settings.people.row", "@{username} · {kind}", ["username": p.username, "kind": AccountKind.label(p.kind, owner: p.owner)])).font(.footnote).foregroundStyle(Palette.label2).lineLimit(1)
                        }
                    }
                }
            }
        } header: {
            Text(t("ios.settings.sso.site_who", "Who may open it"))
        } footer: {
            Text(t("ios.settings.sso.site_who_footer", "Taking someone off shuts the site for them within seconds."))
        }

        Section {
            VStack(alignment: .leading, spacing: 10) {
                Text(t("ios.settings.sso.site_how", "Add this to the server block of {host} (in Nginx Proxy Manager: Hosts › Proxy Hosts › {host} › Edit › Advanced › \"Custom Nginx Configuration\") and save. Until then the site isn''t protected.", ["host": s.host ?? ""]))
                    .font(.footnote).foregroundStyle(Palette.label2)
                ScrollView(.horizontal, showsIndicators: false) {
                    Text(s.npmSnippet ?? "").font(.caption.monospaced()).foregroundStyle(Palette.label).textSelection(.enabled).fixedSize()
                        .padding(10)
                }
                .background(Palette.card2, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                .environment(\.layoutDirection, .leftToRight)
            }
            .padding(.vertical, 4)
            Button {
                Pasteboard.copy(s.npmSnippet ?? "")
                Haptics.success()
                copied = true
                Task { try? await Task.sleep(for: .seconds(2)); copied = false }
            } label: {
                Label(copied ? t("ios.settings.sso.copied", "Copied") : t("ios.settings.sso.site_copy", "Copy the Snippet"), systemImage: copied ? "checkmark" : "doc.on.doc")
            }
        } header: {
            Text(t("ios.settings.sso.site_proxy", "In your proxy"))
        } footer: {
            Text(t("ios.settings.sso.site_proxy_footer", "If the site''s own port is published on the server, it still answers there directly; OwnWing only guards its address."))
        }

        if s.builtin != true {
            Section {
                Button(t("ios.settings.sso.site_remove", "Remove Site"), role: .destructive) { askRemove = true }
                    .frame(maxWidth: .infinity)
                    .foregroundStyle(Palette.danger)
                    .disabled(busy)
            }
        }
    }

    func save() {
        guard let s = site, let allow else { return }
        let body: [String: Any] = ["allow": ["admins": allow.admins, "groups": allow.groups, "people": allow.people], "enabled": enabled]
        busy = true
        error = nil
        Task {
            defer { busy = false }
            guard await confirmIdentity(t("ios.settings.sso.confirm_site", "Change who may open {app}", ["app": s.name])) else { return }
            do {
                _ = try await app.ownwingID.editApplication(s.id, body, confirmed: true)
                Haptics.success()
                await admin.load(app)
                self.allow = nil
                start()
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
        }
    }

    func remove() {
        guard let s = site else { return }
        busy = true
        error = nil
        Task {
            defer { busy = false }
            guard await confirmIdentity(t("ios.settings.sso.confirm_site_remove", "Remove the protected site {app}", ["app": s.name])) else { return }
            do {
                try await app.ownwingID.removeSite(s.id, confirmed: true)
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

/// Protect a site: its name and the address your proxy serves; then who may open it and its snippet.
struct AddSiteSheet: View {
    @Environment(AppModel.self) private var app
    @Environment(AdminData.self) private var admin
    @Environment(SettingsData.self) private var data
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var host = ""
    @State private var busy = false
    @State private var error: String?

    /// Its id: the host's first label (the web's rule).
    var id: String { (host.split(separator: ".").first.map(String.init) ?? "").lowercased().filter { ("a"..."z").contains($0) || ("0"..."9").contains($0) || $0 == "-" } }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(t("ios.settings.sso.name", "Name"), text: $name, prompt: Text(verbatim: "Pi-hole"))
                        .onChange(of: name) { _, v in if v.count > 40 { name = String(v.prefix(40)) } }
                    TextField(t("ios.settings.sso.address", "Address"), text: $host, prompt: Text(verbatim: "status.example.com"))
                        .keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
                        .environment(\.layoutDirection, .leftToRight)
                } footer: {
                    Text(t("ios.settings.sso.site_add_footer", "A host your proxy serves; never OwnWing''s own host, or the proxy''s admin page. Admins may open it to start with; choose others next, then paste its snippet into your proxy."))
                }
                if let error { Section { Text(error).foregroundStyle(Palette.danger) } }
            }
            .navigationTitle(t("ios.settings.sso.site_add_title", "Protect a Site"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.settings.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(action: add) { if busy { ProgressView() } else { Text(t("ios.settings.sso.add", "Add")).bold() } }
                        .disabled(busy || name.trimmingCharacters(in: .whitespaces).isEmpty || id.isEmpty)
                }
            }
        }
        .presentationDetents([.medium, .large])
    }

    func add() {
        let (i, n, h) = (id, name.trimmingCharacters(in: .whitespaces), host.trimmingCharacters(in: .whitespaces).lowercased())
        busy = true
        error = nil
        Task {
            defer { busy = false }
            guard await confirmIdentity(t("ios.settings.sso.confirm_site_add", "Protect {host}", ["host": h])) else { return }
            do {
                let a = try await app.ownwingID.protectSite(id: i, name: n, host: h, confirmed: true)
                Haptics.success()
                await admin.load(app)
                dismiss()
                data.push(.ssoSite(a.id))
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
        }
    }
}

// MARK: - A role

/// A role: the app it's for, its name, what it lets people do. Presets are read-only.
struct SSORolePage: View {
    let id: String
    let app: String?
    @Environment(AppModel.self) private var model
    @Environment(AdminData.self) private var admin
    @Environment(\.dismiss) private var dismiss
    @State private var appID = ""
    @State private var name = ""
    @State private var scopes: [String] = []
    @State private var started = false
    @State private var busy = false
    @State private var error: String?
    @State private var askDelete = false

    var existing: OwnWingID.Role? { id == "new" ? nil : admin.catalog?.roles.first { $0.id == id } }
    var locked: Bool { existing?.builtin == true }
    var entry: OwnWingID.CatalogApp? { admin.catalog?.apps.first { $0.id == appID } }
    var using: [OwnWingID.AdminPerson] { existing.map { r in admin.people.filter { $0.apps.values.contains(r.id) } } ?? [] }
    var dirty: Bool { guard let r = existing else { return true }; return name != r.name || Set(scopes) != Set(r.scopes) }

    var body: some View {
        Form {
            if id != "new" && existing == nil {
                Section {
                    Text(!admin.loaded ? t("ios.settings.asking", "Asking OwnWing…") : t("ios.settings.sso.role_gone", "This role is gone.")).foregroundStyle(Palette.label2)
                }
            } else if let catalog = admin.catalog {
                if let error { Section { Text(error).foregroundStyle(Palette.danger) } }
                if existing == nil {
                    Section {
                        ForEach(catalog.apps) { a in
                            Button { Haptics.selection(); appID = a.id; scopes = [] } label: {
                                HStack {
                                    Label { Text(a.name).foregroundStyle(Palette.label) } icon: { ApplicationMark(id: a.id, name: a.name) }.labelStyle(SettingLabelStyle())
                                    Spacer()
                                    if appID == a.id { Image(systemName: "checkmark").font(.body.weight(.semibold)).foregroundStyle(Palette.accentText) }
                                }
                            }
                        }
                    } header: {
                        Text(t("ios.settings.sso.role_app", "App"))
                    }
                }
                Section {
                    TextField(t("ios.settings.sso.name", "Name"), text: $name, prompt: Text(verbatim: "Pi-hole only"))
                        .disabled(locked)
                        .onChange(of: name) { _, v in if v.count > 60 { name = String(v.prefix(60)) } }
                } footer: {
                    if locked, let entry { Text(t("ios.settings.sso.role_preset", "A preset of {app}: it comes with the app and can''t be changed.", ["app": entry.name])) }
                }
                if let entry {
                    Section {
                        ForEach(entry.scopes, id: \.id) { s in
                            Toggle(isOn: Binding(get: { scopes.contains(s.id) }, set: { on in scopes = on ? scopes + [s.id] : scopes.filter { $0 != s.id } })) {
                                VStack(alignment: .leading, spacing: 1) {
                                    Text(OwnWingID.coreText(s.label)).foregroundStyle(Palette.label)
                                    if s.adminOnly { Text(t("ios.settings.sso.role_admin_only", "Admin accounts only, whatever the role says")).font(.footnote).foregroundStyle(Palette.label2) }
                                }
                            }
                            .disabled(locked)
                        }
                    } header: {
                        Text(t("ios.settings.sso.role_can", "What it lets them do in {app}", ["app": entry.name]))
                    } footer: {
                        if !using.isEmpty {
                            Text(t("ios.settings.sso.role_using", "{names} {n, plural, one {has} other {have}} this role{locked, select, yes {} other {; saving signs them in again with the change}}.", ["names": using.map(\.name).formatted(.list(type: .and).locale(I18n.locale)), "n": using.count, "locked": locked ? "yes" : "no"]))
                        }
                    }
                }
                if existing != nil && !locked && using.isEmpty {
                    Section {
                        Button(t("ios.settings.sso.role_delete", "Delete Role"), role: .destructive) { askDelete = true }
                            .frame(maxWidth: .infinity)
                            .foregroundStyle(Palette.danger)
                            .disabled(busy)
                    }
                }
            } else {
                Section { Text(t("ios.settings.asking", "Asking OwnWing…")).foregroundStyle(Palette.label2) }
            }
        }
        .settingsTitle(existing.map { OwnWingID.coreText($0.name) } ?? t("ios.settings.sso.role_new_title", "New Role"))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if !locked && dirty && !Platform.isMac {
                ToolbarItem(placement: .confirmationAction) {
                    Button(action: save) { if busy { ProgressView() } else { Text(t("ios.settings.save", "Save")).bold() } }
                        .disabled(busy || name.trimmingCharacters(in: .whitespaces).isEmpty || scopes.isEmpty || entry == nil)
                }
            }
        }
        .macSaveBar(!locked && dirty, busy: busy, disabled: busy || name.trimmingCharacters(in: .whitespaces).isEmpty || scopes.isEmpty || entry == nil, action: save)
        .task {
            if !admin.loaded { await admin.load(model) }
            start()
        }
        .onChange(of: admin.catalog) { _, _ in start() }
        .confirmationDialog(t("ios.settings.groups.delete_title", "Delete {name}?", ["name": existing?.name ?? ""]), isPresented: $askDelete, titleVisibility: .visible) {
            Button(t("ios.settings.groups.delete_confirm", "Delete"), role: .destructive) { delete() }
        } message: {
            Text(t("ios.settings.sso.role_delete_message", "Nobody has it, so nobody is signed out."))
        }
    }

    func start() {
        guard !started, let catalog = admin.catalog else { return }
        started = true
        if let r = existing {
            appID = r.app; name = r.name; scopes = r.scopes
        } else {
            appID = catalog.apps.contains { $0.id == app } ? app! : (catalog.apps.first?.id ?? "")
        }
    }

    func save() {
        let (rid, a, n, s) = (existing?.id, appID, name.trimmingCharacters(in: .whitespaces), scopes)
        busy = true
        error = nil
        Task {
            defer { busy = false }
            guard await confirmIdentity(rid == nil ? t("ios.settings.sso.confirm_role_new", "Make the role {name}", ["name": n]) : t("ios.settings.sso.confirm_role", "Change the role {name}", ["name": n])) else { return }
            do {
                _ = try await model.ownwingID.saveRole(rid, app: a, name: n, scopes: s, confirmed: true)
                Haptics.success()
                await admin.load(model)
                dismiss()
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
        }
    }

    func delete() {
        guard let r = existing else { return }
        busy = true
        error = nil
        Task {
            defer { busy = false }
            guard await confirmIdentity(t("ios.settings.sso.confirm_role_delete", "Delete the role {name}", ["name": r.name])) else { return }
            do {
                try await model.ownwingID.deleteRole(r.id, confirmed: true)
                Haptics.success()
                await admin.load(model)
                dismiss()
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
        }
    }
}
