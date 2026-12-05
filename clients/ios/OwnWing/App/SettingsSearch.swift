import SwiftUI
import OwnWingCore
import OwnWingUI

/// Settings' search, the iPhone's side of OwnWing ID's "Search settings, apps and people"
/// (apps/auth/web/src/search.tsx): the pages and rows of Settings, your apps, and for admins the
/// people on the server. A hit opens its page (a person: their sheet in People).
struct SettingsHit: Identifiable {
    enum Icon { case chip(String, IconChip.Tone), app(ModuleID), person(String, String), ownwing }
    let id: String
    let title: String
    /// Where it lives ("Sign-in & security"), shown under the title.
    let place: String
    let icon: Icon
    let page: SettingsPage
    /// More words that find it ("passcode" finds Face ID & Passcode).
    var also: [String] = []

    func matches(_ q: String) -> Bool {
        ([title, place] + also).contains { $0.localizedStandardContains(q) }
    }
}

extension SettingsHit {
    /// Everything Settings' search can find, in Settings' order.
    @MainActor static func index(app: AppModel, person: OwnWingID.Person?, admin: Bool, people: [OwnWingID.AdminPerson]) -> [SettingsHit] {
        let appsPlace = t("ios.settings.apps", "Apps")
        let security = t("ios.settings.security_header", "Sign-in & security")
        let peoplePlace = t("ios.settings.people_header", "People & groups")
        let sso = t("ios.settings.sso_header", "Single sign-on")
        let general = t("ios.settings.general", "General")
        let server = t("ios.settings.server", "Server")
        var hits: [SettingsHit] = []
        if let p = person {
            hits.append(SettingsHit(id: "account", title: t("ios.settings.search.account", "Your account"), place: p.name, icon: .person(p.name, p.sub), page: .profile, also: [t("ios.settings.search.account_words", "name, username, OwnWing ID")]))
        }
        hits += app.modules.map { m in SettingsHit(id: "app.\(m.rawValue)", title: m.title, place: appsPlace, icon: .app(m), page: .app(m)) }
        hits += [
            .init(id: "security", title: SecurityPage.title, place: security, icon: .chip(Biometry.available ? Biometry.current.symbol : "lock.fill", .green), page: .security, also: [t("ios.settings.search.passcode_words", "passcode, lock")]),
            .init(id: "passkeys", title: t("ios.settings.passkeys", "Passkeys"), place: security, icon: .chip("person.badge.key.fill", .gray), page: .passkeys),
            .init(id: "two-step", title: t("ios.settings.two_step", "Two-Step Codes"), place: security, icon: .chip("lock.shield.fill", .blue), page: .twoStep, also: [t("ios.settings.search.two_step_words", "authenticator, TOTP, 2FA")]),
            .init(id: "devices", title: t("ios.settings.devices", "Devices"), place: security, icon: .chip("laptopcomputer.and.iphone", .blue), page: .devices, also: [t("ios.settings.search.devices_words", "sessions, browsers, sign out")]),
            .init(id: "agents", title: t("ios.agents.title", "Connected Agents"), place: security, icon: .chip("chevron.left.forwardslash.chevron.right", .blue), page: .agents, also: [t("ios.settings.search.agents_words", "MCP, Claude Code, coding agent")]),
            .init(id: "app-passwords", title: t("ios.apppw.title", "App Passwords"), place: security, icon: .chip("key.fill", .indigo), page: .appPasswords, also: [t("ios.settings.search.apppw_words", "CalDAV, CardDAV, WebDAV, Thunderbird")]),
            .init(id: "sync", title: t("ios.sync.title", "Calendar, Reminders & Contacts"), place: t("ios.settings.this_iphone", "This iPhone"), icon: .chip("calendar", .red), page: .deviceSync, also: [t("ios.settings.search.sync_words", "profile, sync, Mac")]),
        ]
        if admin {
            hits += [
                .init(id: "people", title: t("ios.settings.people", "People"), place: peoplePlace, icon: .chip("person.2.fill", .indigo), page: .people),
                .init(id: "groups", title: t("ios.settings.groups", "Groups"), place: peoplePlace, icon: .chip("person.3.fill", .indigo), page: .groups),
                .init(id: "activity", title: t("ios.settings.activity", "Activity"), place: peoplePlace, icon: .chip("list.bullet.rectangle.fill", .gray), page: .activity),
                .init(id: "sso", title: t("ios.settings.sso_apps", "Applications & Sites"), place: sso, icon: .chip("square.grid.2x2.fill", .purple), page: .sso, also: [sso, t("ios.settings.search.sso_words", "protected sites, roles, client secret")]),
            ]
            hits += people.map { p in SettingsHit(id: "person.\(p.sub)", title: p.name, place: "@\(p.username)", icon: .person(p.name, p.sub), page: .person(p.sub), also: [p.username]) }
        }
        hits += [
            .init(id: "appearance", title: t("ios.settings.appearance", "Appearance"), place: general, icon: .chip("circle.lefthalf.filled", .blue), page: .appearance, also: [t("ios.settings.search.appearance_words", "light, dark, theme")]),
            .init(id: "language", title: t("ios.settings.language", "Language"), place: general, icon: .chip("globe", .teal), page: .language),
            .init(id: "ownwing-id", title: t("ios.settings.ownwing_id", "OwnWing ID"), place: server, icon: .ownwing, page: .ownwingID, also: [t("ios.settings.search.server_words", "server, address")]),
            .init(id: "certificate", title: t("ios.settings.certificate", "Certificate"), place: server, icon: .chip("checkmark.seal.fill", .gray), page: .certificate),
            .init(id: "about", title: t("ios.settings.about", "About"), place: server, icon: .chip("info", .gray), page: .about, also: [t("ios.settings.search.about_words", "version")]),
        ]
        return hits
    }
}

/// The results, in place of Settings' groups while there is a query.
struct SettingsSearchResults: View {
    let hits: [SettingsHit]
    let open: (SettingsHit) -> Void

    var body: some View {
        Section {
            if hits.isEmpty {
                Text(t("ios.settings.search.none", "No results")).foregroundStyle(Palette.label2)
            }
            ForEach(hits) { hit in
                Button { open(hit) } label: {
                    HStack(spacing: 12) {
                        icon(hit.icon)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(hit.title).foregroundStyle(Palette.label)
                            Text(hit.place).font(.footnote).foregroundStyle(Palette.label2).lineLimit(1)
                        }
                        Spacer(minLength: 8)
                        Image(systemName: "chevron.forward")
                            .font(.footnote.weight(.semibold)).foregroundStyle(Palette.label3)
                    }
                }
                .accessibilityIdentifier("settings.search.\(hit.id)")
            }
        }
    }

    @ViewBuilder func icon(_ i: SettingsHit.Icon) -> some View {
        switch i {
        case .chip(let symbol, let tone): IconChip(symbol, tone)
        case .app(let m): AppMark(m.mark, size: 29)
        case .person(let name, let seed): OwnWingAvatar(name: name, seed: seed, size: 29)
        case .ownwing: OwnWingMark(size: 29)
        }
    }
}
