import SwiftUI
import OwnWingCore
import OwnWingUI
import __Type__Core

/// The module's screen: the timer (its phase, the time left, start or pause, skip) and the person's tasks, as
/// inset grouped sections. A swipe completes or removes a task; "Add" asks for a title and an estimate.
struct __Type__RootView: View {
    let model: __Type__Model
    @State private var adding = false
    @State private var showSettings = false
    @State private var accountAfterSettings = false
    @Environment(\.ownwingAccount) private var account

    var body: some View {
        NavigationStack {
            List {
                if let state = model.state.value {
                    if let e = model.state.error { ErrorBanner(e) { Task { await model.load() } }.listRowBackground(Color.clear) }
                    timerSection(state)
                    tasksSection(state)
                } else if let e = model.state.error {
                    MessageView(symbol: "wifi.exclamationmark", title: t("__key__.ios.couldnt_load", "Couldn't load"), message: e.localizedDescription,
                                action: (t("__key__.ios.try_again", "Try again"), { Task { await model.load() } }))
                        .listRowBackground(Color.clear)
                } else {
                    ProgressView().frame(maxWidth: .infinity).listRowBackground(Color.clear)
                }
            }
            .navigationTitle("__Name__")
            .refreshable { await model.load() }
            .toolbar {
                ToolbarItem(placement: .topBarLeading) { OwnWingHubButton() }
                ToolbarItem(placement: .topBarTrailing) { ModuleAccountMenu { showSettings = true } }
            }
            .sheet(isPresented: $adding) { __Type__AddSheet(model: model) }
            .sheet(isPresented: $showSettings, onDismiss: {
                // Your OwnWing account is a sheet of the app's: it shows once Settings has gone
                if accountAfterSettings { accountAfterSettings = false; account?.openAccount() }
            }) { __Type__Settings(model: model, openAccount: { accountAfterSettings = true }) }
            .alert(t("__key__.ios.error.title", "Couldn't do that"), isPresented: Binding(get: { model.actionError != nil }, set: { if !$0 { model.actionError = nil } })) {
                Button(t("__key__.ios.ok", "OK"), role: .cancel) {}
            } message: { Text(model.actionError ?? "") }
        }
        .tint(__Type__Module.look.style.accent)
        .task { await model.load() }
        #if DEBUG
        .task { await devRoute() }
        #endif
    }

    func phaseName(_ phase: String) -> String {
        switch phase {
        case "short": return t("__key__.ios.phase.short", "Short break")
        case "long": return t("__key__.ios.phase.long", "Long break")
        default: return t("__key__.ios.phase.focus", "Focus")
        }
    }

    @ViewBuilder
    func timerSection(_ state: Snapshot) -> some View {
        Section {
            // the time left ticks on the phone, from the server's end; every change reads the state again
            TimelineView(.periodic(from: .now, by: 1)) { ctx in
                let left = Int(state.remaining(at: ctx.date).rounded(.up))
                Text(String(format: "%02d:%02d", left / 60, left % 60))
                    .font(.system(size: 56, weight: .semibold, design: .rounded)).monospacedDigit()
                    .foregroundStyle(Palette.label)
                    .frame(maxWidth: .infinity)
                    .accessibilityLabel(t("__key__.ios.time_left", "{minutes} min left", ["minutes": String((left + 59) / 60)]))
            }
            HStack {
                if state.timer.running {
                    Button(t("__key__.ios.pause", "Pause"), systemImage: "pause.fill") { Task { await model.timer(.pause) } }
                } else {
                    Button(t("__key__.ios.start", "Start"), systemImage: "play.fill") { Task { await model.timer(state.timer.status == "paused" ? .resume : .start) } }
                }
                Spacer()
                Button(t("__key__.ios.skip", "Skip"), systemImage: "forward.end.fill") { Task { await model.timer(.skip) } }
            }
            .buttonStyle(.borderless)
        } header: {
            Text(phaseName(state.timer.phase))
        } footer: {
            Text(t("__key__.ios.today", "Today: {done} of {goal}", ["done": String(state.today.pomodoros), "goal": String(state.today.goal)]))
        }
    }

    @ViewBuilder
    func tasksSection(_ state: Snapshot) -> some View {
        Section {
            if state.tasks.isEmpty {
                Text(t("__key__.ios.tasks.empty", "No tasks yet. Only you can see these.")).foregroundStyle(Palette.label2)
            }
            ForEach(state.tasks) { task in
                row(task, current: task.id == state.timer.taskId)
                    .swipeActions(edge: .leading) {
                        Button { Task { await model.complete(task) } } label: {
                            Label(task.completed ? t("__key__.ios.reopen", "Reopen") : t("__key__.ios.complete", "Complete"), systemImage: task.completed ? "arrow.uturn.backward" : "checkmark")
                        }
                        .tint(.green)
                    }
                    .swipeActions {
                        Button(role: .destructive) { Task { await model.remove(task) } } label: {
                            Label(t("__key__.ios.remove", "Remove"), systemImage: "trash")
                        }
                    }
            }
            Button { adding = true } label: { Label(t("__key__.ios.add", "Add"), systemImage: "plus") }
        } header: {
            Text(t("__key__.ios.tasks.title", "Tasks"))
        }
    }

    func row(_ task: TaskItem, current: Bool) -> some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(task.title).font(.body.weight(.medium)).foregroundStyle(task.completed ? Palette.label2 : Palette.label)
                    .strikethrough(task.completed)
                Text(t("__key__.ios.task.rounds", "{done} of {estimate}", ["done": String(task.done), "estimate": String(task.estimate)]))
                    .font(.footnote).foregroundStyle(Palette.label2)
            }
            Spacer()
            if current { Image(systemName: "target").foregroundStyle(__Type__Module.look.style.accent).accessibilityLabel(t("__key__.ios.task.current", "Current task")) }
        }
        .padding(.vertical, 2)
    }

    #if DEBUG
    /// OWNWING_DEV_ROUTE=__id__/<home|add|settings> (simulator screenshots: tools/scripts/agent/mac.sh sim).
    func devRoute() async {
        guard let r = ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"], r.hasPrefix("__id__/") else { return }
        while model.state.value == nil && model.state.error == nil { try? await Task.sleep(for: .milliseconds(200)) }
        switch r.dropFirst("__id__/".count) {
        case "add": adding = true
        case "settings": showSettings = true
        default: break
        }
    }
    #endif
}

/// "Add": a title and how many rounds it should take.
struct __Type__AddSheet: View {
    let model: __Type__Model
    @Environment(\.dismiss) private var dismiss
    @State private var title = ""
    @State private var estimate = 1
    @State private var saving = false
    @State private var error: String?

    var body: some View {
        NavigationStack {
            Form {
                TextField(t("__key__.ios.form.title", "Title"), text: $title)
                Stepper(t("__key__.ios.form.estimate", "Rounds: {count}", ["count": String(estimate)]), value: $estimate, in: 1...20)
                if let error { Text(error).foregroundStyle(Palette.danger) }
            }
            .navigationTitle(t("__key__.ios.form.new", "New task"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("__key__.ios.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("__key__.ios.form.add", "Add")) { Task { await save() } }
                        .disabled(saving || title.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
        }
    }

    func save() async {
        saving = true
        do {
            try await model.addTask(title: title.trimmingCharacters(in: .whitespaces), estimate: estimate)
            dismiss()
        } catch {
            self.error = error.localizedDescription
        }
        saving = false
    }
}

/// The module's Settings (the avatar menu), as every OwnWing settings screen and the web's
/// `settingsPage()` (src/pages.ts): you, the app's own group, General, About, Sign out last in red.
struct __Type__Settings: View {
    let model: __Type__Model
    /// Your OwnWing account opens once this sheet has gone (one sheet at a time)
    var openAccount: () -> Void = {}
    @Environment(\.dismiss) private var dismiss
    @State private var server: String?

    var body: some View {
        NavigationStack {
            Form {
                ModuleSettingsYou(open: { dismiss(); openAccount() })
                if let today = model.state.value?.today {
                    Section {
                        SettingLabel(t("__key__.ios.settings.goal", "Daily goal"), value: String(today.goal)) {
                            IconChip("target", color: __Type__Module.look.style.accent)
                        }
                    } header: {
                        Text("__Name__")
                    } footer: {
                        Text(t("__key__.ios.settings.footer", "Change it on the web, in {name}'s settings.", ["name": "__Name__"]))
                    }
                }
                Section {
                    ModuleSettingsScheme(open: { dismiss(); openAccount() })
                } header: {
                    Text(t("__key__.ios.settings.general", "General"))
                } footer: {
                    Text(t("__key__.ios.settings.appearance_footer", "Light or dark is in your OwnWing account, the same in every OwnWing app."))
                }
                Section {
                    SettingLabel(t("__key__.ios.settings.server", "Server"), value: server) { IconChip("server.rack", .gray) }
                } header: {
                    Text(t("__key__.ios.settings.about", "About"))
                }
                ModuleSettingsSignOut()
            }
            .navigationTitle(t("__key__.ios.settings.title", "Settings"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button(t("__key__.ios.done", "Done")) { dismiss() } } }
            .task { server = await model.api.client.baseURL.host }
        }
    }
}
