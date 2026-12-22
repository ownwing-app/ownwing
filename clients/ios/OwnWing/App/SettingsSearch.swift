import SwiftUI
import OwnWingCore
import OwnWingUI

/// Settings' search, the iPhone's side of OwnWing's "Search settings, apps and people"
/// (apps/auth/web/src/search.tsx): the pages and rows of Settings, your apps, and for admins the
/// people on the server. A hit opens its page (a person: their sheet in People).
struct SettingsHit: Identifiable {
    enum Icon { case chip(String, IconChip.Tone), app(ModuleID), person(String, String), ownwing }
    let id: String
    let title: String
    /// Where it lives ("Sign-in & security"), shown under the title.
    let place: String
    let icon: Icon
    /// The page it opens; none for a row on Settings' own screen (a switch), which [anchor] scrolls to instead.
    let page: SettingsPage?
    /// More words that find it ("passcode" finds Face ID & Passcode).
    var also: [String] = []
    /// The row's id on Settings' screen, for a hit with no page of its own.
    var anchor: String? = nil

    /// The title, the place and the words people use for it, one typo forgiven (`SettingsSearchRules`, as on the web and Android).
    func matches(_ q: String) -> Bool {
        SettingsSearchRules.matches(q, ([title, place, SettingsWords.of(id)] + also).joined(separator: " "))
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
            hits.append(SettingsHit(id: "account", title: t("ios.settings.search.account", "Your account"), place: p.name, icon: .person(p.name, p.sub), page: .profile))
        }
        hits += app.modules.map { m in SettingsHit(id: "app.\(m.rawValue)", title: m.title, place: appsPlace, icon: .app(m), page: .app(m)) }
        hits += [
            .init(id: "security", title: SecurityPage.title, place: security, icon: .chip(Biometry.available ? Biometry.current.symbol : "lock.fill", .green), page: .security),
            .init(id: "passkeys", title: t("ios.settings.passkeys", "Passkeys"), place: security, icon: .chip("person.badge.key.fill", .gray), page: .passkeys),
            .init(id: "two-step", title: t("ios.settings.two_step", "Two-Step Codes"), place: security, icon: .chip("lock.shield.fill", .blue), page: .twoStep),
            .init(id: "devices", title: t("ios.settings.devices", "Devices"), place: security, icon: .chip("laptopcomputer.and.iphone", .blue), page: .devices),
            .init(id: "agents", title: t("ios.agents.title", "Connected Agents"), place: security, icon: .chip("chevron.left.forwardslash.chevron.right", .blue), page: .agents),
            .init(id: "app-passwords", title: t("ios.apppw.title", "App Passwords"), place: security, icon: .chip("key.fill", .indigo), page: .appPasswords),
            .init(id: "sync", title: t("ios.sync.title", "Calendar, Reminders & Contacts"), place: t("ios.settings.this_iphone", "This iPhone"), icon: .chip("calendar", .red), page: .deviceSync),
        ]
        if admin {
            hits += [
                .init(id: "people", title: t("ios.settings.people", "People"), place: peoplePlace, icon: .chip("person.2.fill", .indigo), page: .people),
                .init(id: "groups", title: t("ios.settings.groups", "Groups"), place: peoplePlace, icon: .chip("person.3.fill", .indigo), page: .groups),
                .init(id: "activity", title: t("ios.settings.activity", "Activity"), place: peoplePlace, icon: .chip("list.bullet.rectangle.fill", .gray), page: .activity),
                .init(id: "sso", title: t("ios.settings.sso_apps", "Applications & Sites"), place: sso, icon: .chip("square.grid.2x2.fill", .purple), page: .sso, also: [sso]),
            ]
            hits += people.map { p in SettingsHit(id: "person.\(p.sub)", title: p.name, place: "@\(p.username)", icon: .person(p.name, p.sub), page: .person(p.sub), also: [p.username]) }
        }
        hits += [
            .init(id: "appearance", title: t("ios.settings.appearance", "Appearance"), place: general, icon: .chip("circle.lefthalf.filled", .blue), page: .appearance),
            .init(id: "notifications", title: t("ios.notifications.title", "Notifications"), place: general, icon: .chip("bell.badge.fill", .red), page: .notifications),
            .init(id: "alerts", title: t("ios.notifications.alerts_device", "Alerts on this device"), place: general, icon: .chip("bell.badge.fill", .red), page: .notifications),
        ]
        if !app.health.links.isEmpty {
            hits.append(.init(id: "health", title: t("ios.health.title", "Health"), place: general, icon: .chip("heart.fill", .pink), page: .health))
        }
        hits += [
            .init(id: "language", title: t("ios.settings.language", "Language"), place: general, icon: .chip("globe", .teal), page: .language),
            .init(id: "animations", title: t("ios.settings.animations", "Animations"), place: general, icon: .chip("sparkles", .purple), page: nil, anchor: "animations"),
            .init(id: "haptics", title: t("ios.settings.haptics", "Haptics"), place: general, icon: .chip("hand.tap.fill", .pink), page: nil, anchor: "haptics"),
            .init(id: "ownwing-id", title: t("ios.settings.ownwing_id", "OwnWing"), place: server, icon: .ownwing, page: .ownwingID),
            .init(id: "certificate", title: t("ios.settings.certificate", "Certificate"), place: server, icon: .chip("checkmark.seal.fill", .gray), page: .certificate),
            .init(id: "about", title: t("ios.settings.about", "About"), place: server, icon: .chip("info", .gray), page: .about),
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
        case .app(let m): AppMark(m.mark, size: IconChip.size)
        case .person(let name, let seed): OwnWingAvatar(name: name, seed: seed, size: 29)
        case .ownwing: OwnWingMark(size: IconChip.size)
        }
    }
}

/// The words people use for each place in Settings, beyond what its row says: the web's (settingsWords.ts) and
/// Android's, in the same English, so "animation" finds Appearance and "2FA" two-step codes on every system.
enum SettingsWords {
    static func of(_ id: String) -> String {
        switch id {
        case "account": t("ios.settings.words.account", "profile, name, photo, avatar, email, me, my account")
        case "security": t("ios.settings.words.passcode", "password, PIN, change password, sign in, log in") + ", " + t("ios.settings.words.passkeys", "Face ID, Touch ID, fingerprint, Windows Hello, biometrics, security key")
        case "passkeys": t("ios.settings.words.passkeys", "Face ID, Touch ID, fingerprint, Windows Hello, biometrics, security key")
        case "two-step": t("ios.settings.words.two_step", "2FA, two-factor, authenticator, one-time code, OTP, verification")
        case "devices": t("ios.settings.words.devices", "phones, computers, sessions, signed in, sign out, log out, logout")
        case "app-passwords": t("ios.settings.words.app_passwords", "CalDAV, CardDAV, WebDAV, Thunderbird, DAVx5, sync, API key, token")
        case "agents": t("ios.settings.words.agents", "AI, MCP, Claude, Codex, coding agent, assistant, LLM")
        case "appearance": t("ios.settings.words.appearance", "theme, dark mode, light mode, colours, animation, motion, display, look")
        case "notifications", "alerts": t("ios.settings.words.notifications", "notifications, alerts, bell, badge, push, unread, inbox, notify")
        case "health": t("ios.settings.words.health", "Apple Health, calories, energy burned, steps, workouts, weight, activity, watch, fitness")
        case "language": t("ios.settings.words.language", "translation, locale, region, English, French, Arabic")
        case "animations": t("ios.settings.words.animations", "motion, reduce motion, effects, transitions, movement")
        case "haptics": t("ios.settings.words.haptics", "vibration, vibrate, feedback, taps, buzz")
        case "activity": t("ios.settings.words.activity", "history, log, audit, sign-ins, events")
        case "storage": t("ios.settings.words.storage", "space, quota, disk, usage, full, size")
        case "sync": t("ios.settings.words.sync", "calendar, contacts, reminders, CalDAV, CardDAV, phone sync")
        case "people": t("ios.settings.words.people", "users, family, members, accounts, invite, add someone")
        case "groups": t("ios.settings.words.groups", "teams, family, roles")
        case "sso": t("ios.settings.words.applications", "SSO, single sign-on, OpenID, OAuth, clients") + ", " + t("ios.settings.words.sites", "proxy, forward auth, protected sites")
        case "ownwing-id", "certificate", "about": t("ios.settings.words.server", "address, URL, certificate, version, about")
        default: ""
        }
    }
}

