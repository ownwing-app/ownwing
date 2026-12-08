import SwiftUI
import OwnWingCore
import OwnWingUI

/// Settings › Sign-in & security › Connected Agents, as the web's (apps/auth/web/src/Agents.tsx): the
/// coding agents that use this person's apps through OwnWing's MCP server, each with what it may do,
/// when it last acted and on what. Changing what one may do asks for Face ID; disconnecting ends its
/// tokens at once. Connecting one happens in the browser the agent opens (`/agent`).
struct AgentsPage: View {
    @Environment(AppModel.self) private var app
    @State private var list: OwnWingID.AgentList?
    @State private var error: String?

    var body: some View {
        GroupedList {
            Section {
                if let list {
                    if list.agents.isEmpty {
                        Text(t("ios.agents.empty", "No agents connected.")).foregroundStyle(Palette.label2)
                    }
                    ForEach(list.agents) { a in
                        NavigationLink {
                            AgentPage(agent: a, apps: list.apps, canAdmin: list.canAdmin) { Task { await load() } }
                        } label: {
                            SettingLabel(a.name, subtitle: "\(AgentText.summary(a, list.apps)) · \(AgentText.lastSeen(a, list.apps))") { IconChip("chevron.left.forwardslash.chevron.right", .blue) }
                        }
                    }
                } else {
                    Text(error ?? t("ios.settings.asking", "Asking OwnWing…")).foregroundStyle(error == nil ? Palette.label2 : Palette.danger)
                }
            } footer: {
                Text(t("ios.agents.footer", "Coding agents such as Claude Code that use your apps through OwnWing's MCP server. An agent asks to connect the first time you add OwnWing to it; each one acts as you, in the apps you gave it."))
            }
        }
        .navigationTitle(t("ios.agents.title", "Connected Agents"))
        .navigationBarTitleDisplayMode(.inline)
        .refreshable { await load() }
        .task { await load() }
    }

    func load() async {
        do {
            list = try await app.ownwingID.agents()
            error = nil
        } catch {
            #if DEBUG
            struct Sample: Decodable { let list: DevFixture.Envelope<OwnWingID.AgentList> }
            if app.devMode, let s = DevFixture.decode("OWNWING_DEV_AGENTS", Sample.self) { list = s.list.data; return }
            #endif
            self.error = Loadable<Int>.apiError(error).localizedDescription
        }
    }
}

/// The words both screens use for an agent.
enum AgentText {
    static func runsOn(_ a: OwnWingID.Agent) -> String {
        if a.remote == true { return t("ios.agents.runs_remote", "On another computer (you paste a code into it)") }
        return a.loopback == true ? t("ios.agents.runs_loopback", "On this computer ({host})", ["host": a.host]) : t("ios.agents.runs_app", "In the app {host}", ["host": a.host])
    }

    static func appName(_ id: String, _ apps: [OwnWingID.AgentApp]) -> String {
        apps.first { $0.id == id }?.name ?? id
    }

    /// "Photos (read only), Files".
    static func summary(_ a: OwnWingID.Agent, _ apps: [OwnWingID.AgentApp]) -> String {
        var parts = a.apps.keys.sorted().map { a.readOnly($0) ? t("ios.agents.read_only", "{app} (read only)", ["app": appName($0, apps)]) : appName($0, apps) }
        if a.admin { parts.append(t("ios.agents.admin_short", "OwnWing admin")) }
        return parts.isEmpty ? t("ios.agents.nothing", "No apps") : parts.joined(separator: ", ")
    }

    /// "create_album in Photos 5 minutes ago".
    static func lastSeen(_ a: OwnWingID.Agent, _ apps: [OwnWingID.AgentApp]) -> String {
        if let act = a.lastAction { return t("ios.agents.last_action", "{tool} in {app} {when}", ["tool": act.tool, "app": appName(act.app, apps), "when": agoText(act.at)]) }
        if a.lastUsedAt != nil { return t("ios.agents.last_used", "Used {when}", ["when": agoText(a.lastUsedAt)]) }
        return t("ios.agents.never_used", "Not used yet")
    }
}

/// One agent: where it runs, its last action, each app Off, Read or Read and write, the admin switch
/// for an admin (saved after Face ID), and Disconnect.
struct AgentPage: View {
    let agent: OwnWingID.Agent
    let apps: [OwnWingID.AgentApp]
    let canAdmin: Bool
    var changed: () -> Void
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var chosen: [String: String] = [:]
    @State private var admin = false
    @State private var busy = false
    @State private var error: String?
    @State private var asking = false

    var dirty: Bool { chosen != agent.apps || admin != agent.admin }
    /// what every app has, or "mixed"
    var allApps: String {
        let each = Set(apps.map { chosen[$0.id] ?? "off" })
        return each.count == 1 ? each.first! : (each.isEmpty ? "off" : "mixed")
    }

    var body: some View {
        GroupedList {
            Section {
                LabeledContent(t("ios.agents.runs", "Runs"), value: AgentText.runsOn(agent))
                if let at = agent.connectedAt { LabeledContent(t("ios.agents.connected", "Connected"), value: agoText(at)) }
                LabeledContent(t("ios.agents.last", "Last Activity"), value: AgentText.lastSeen(agent, apps))
                if let targets = agent.lastAction?.targets, !targets.isEmpty {
                    LabeledContent(t("ios.agents.touched", "Touched"), value: targets.joined(separator: ", ")).font(.body.monospaced())
                }
            }
            Section {
                if apps.count > 1 {
                    // one choice for every app; "Mixed" while they differ
                    Picker(selection: Binding(get: { allApps }, set: { v in
                        guard v != "mixed" else { return }
                        chosen = v == "off" ? [:] : Dictionary(uniqueKeysWithValues: apps.map { ($0.id, v) })
                    })) {
                        Text(t("ios.agents.access_off", "Off")).tag("off")
                        Text(t("ios.agents.access_read", "Read")).tag("read")
                        Text(t("ios.agents.access_write", "Read and Write")).tag("write")
                        if allApps == "mixed" { Text(t("ios.agents.access_mixed", "Mixed")).tag("mixed") }
                    } label: {
                        SettingLabel(t("ios.agents.all_apps", "All Apps")) { IconChip("square.grid.2x2.fill", .blue) }
                    }
                }
                ForEach(apps) { a in
                    Picker(selection: Binding(get: { chosen[a.id] ?? "off" }, set: { chosen[a.id] = $0 == "off" ? nil : $0 })) {
                        Text(t("ios.agents.access_off", "Off")).tag("off")
                        Text(t("ios.agents.access_read", "Read")).tag("read")
                        Text(t("ios.agents.access_write", "Read and Write")).tag("write")
                    } label: {
                        SettingLabel(a.name) { IconChip("app.fill", .gray) }
                    }
                }
            } header: {
                Text(t("ios.agents.apps", "Apps"))
            } footer: {
                Text(error ?? t("ios.agents.apps_footer", "Read lets it look and search; read and write lets it change and delete too, as you. It never sees the Vault, locked notes or anyone else's things."))
                    .foregroundStyle(error == nil ? Palette.label2 : Palette.danger)
            }
            if canAdmin {
                Section {
                    Toggle(isOn: $admin) { SettingLabel(t("ios.agents.admin", "Administer OwnWing")) { IconChip("lock.shield.fill", .red) } }
                } footer: {
                    Text(t("ios.agents.admin_footer", "People, roles, invitations and app passwords. Leave it off unless you ask the agent to manage OwnWing."))
                }
            }
            Section {
                Button(t("ios.agents.disconnect", "Disconnect"), role: .destructive) { asking = true }
                    .frame(maxWidth: .infinity)
                    .foregroundStyle(Palette.danger)
            }
        }
        .navigationTitle(agent.name)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .confirmationAction) {
                Button { save() } label: { if busy { ProgressView() } else { Text(t("ios.agents.save", "Save")) } }
                    .fontWeight(.semibold)
                    .disabled(!dirty || busy)
            }
        }
        .onAppear { chosen = agent.apps; admin = agent.admin }
        .confirmationDialog(t("ios.agents.disconnect_title", "Disconnect “{name}”?", ["name": agent.name]), isPresented: $asking, titleVisibility: .visible) {
            Button(t("ios.agents.disconnect", "Disconnect"), role: .destructive) { disconnect() }
        } message: {
            Text(t("ios.agents.disconnect_message", "It stops at once; to use it again, connect it again from the agent."))
        }
    }

    func save() {
        busy = true
        error = nil
        Task {
            defer { busy = false }
            guard await confirmIdentity(t("ios.agents.confirm", "Change what {name} may do", ["name": agent.name])) else { return }
            do {
                _ = try await app.ownwingID.setAgent(agent.id, apps: chosen, admin: admin, confirmed: true)
                Haptics.success()
                changed()
                dismiss()
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
        }
    }

    func disconnect() {
        Task {
            do {
                try await app.ownwingID.disconnectAgent(agent.id)
                Haptics.success()
                changed()
                dismiss()
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
        }
    }
}
