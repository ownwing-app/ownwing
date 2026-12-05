import SwiftUI
import OwnWingCore
import OwnWingUI
import __Type__Core

/// The module's screen: the shared list and the person's own, as inset grouped sections. A tap
/// opens the address in Safari; a swipe removes; "Add" asks for a title and an address.
struct __Type__RootView: View {
    let model: __Type__Model
    @State private var adding: ListKind?
    @State private var showSettings = false
    @State private var accountAfterSettings = false
    @Environment(\.openURL) private var openURL
    @Environment(\.ownwingAccount) private var account

    var body: some View {
        NavigationStack {
            List {
                if let lists = model.lists.value {
                    if let e = model.lists.error { ErrorBanner(e) { Task { await model.load() } }.listRowBackground(Color.clear) }
                    section(.shared, lists.shared, canChange: lists.viewer.canEdit)
                    section(.mine, lists.mine, canChange: true)
                } else if let e = model.lists.error {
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
            .sheet(item: $adding) { kind in __Type__AddSheet(kind: kind, model: model) }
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

    @ViewBuilder
    func section(_ kind: ListKind, _ items: [Item], canChange: Bool) -> some View {
        Section {
            if items.isEmpty {
                Text(kind == .shared ? t("__key__.ios.shared.empty", "Nothing shared yet.") : t("__key__.ios.mine.empty", "Nothing saved yet. Only you can see these."))
                    .foregroundStyle(Palette.label2)
            }
            ForEach(items) { item in
                Button { if let u = URL(string: item.url) { openURL(u) } } label: { row(item, kind) }
                    .swipeActions {
                        if canChange {
                            Button(role: .destructive) { Task { await model.remove(kind, item) } } label: {
                                Label(t("__key__.ios.remove", "Remove"), systemImage: "trash")
                            }
                        }
                    }
            }
            if canChange {
                Button { adding = kind } label: { Label(t("__key__.ios.add", "Add"), systemImage: "plus") }
            }
        } header: {
            Text(kind == .shared ? t("__key__.ios.shared.title", "Shared with everyone") : t("__key__.ios.mine.title", "Just yours"))
        }
    }

    func row(_ item: Item, _ kind: ListKind) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(item.title).font(.body.weight(.medium)).foregroundStyle(Palette.label)
            Text(kind == .shared ? t("__key__.ios.added_by", "{host} · added by {name}", ["host": item.host, "name": item.addedBy]) : item.host)
                .font(.footnote).foregroundStyle(Palette.label2)
        }
        .padding(.vertical, 2)
    }

    #if DEBUG
    /// OWNWING_DEV_ROUTE=__id__/<home|add|settings> (simulator screenshots: tools/scripts/agent/mac.sh sim).
    func devRoute() async {
        guard let r = ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"], r.hasPrefix("__id__/") else { return }
        while model.lists.value == nil && model.lists.error == nil { try? await Task.sleep(for: .milliseconds(200)) }
        switch r.dropFirst("__id__/".count) {
        case "add": adding = .mine
        case "settings": showSettings = true
        default: break
        }
    }
    #endif
}

/// "Add": a title and an address, into one list.
struct __Type__AddSheet: View {
    let kind: ListKind
    let model: __Type__Model
    @Environment(\.dismiss) private var dismiss
    @State private var title = ""
    @State private var url = ""
    @State private var saving = false
    @State private var error: String?

    var body: some View {
        NavigationStack {
            Form {
                TextField(t("__key__.ios.form.title", "Title"), text: $title)
                TextField("https://…", text: $url)
                    .keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
                if let error { Text(error).foregroundStyle(Palette.danger) }
            }
            .navigationTitle(kind == .shared ? t("__key__.ios.shared.title", "Shared with everyone") : t("__key__.ios.mine.title", "Just yours"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("__key__.ios.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("__key__.ios.form.add", "Add")) { Task { await save() } }
                        .disabled(saving || title.trimmingCharacters(in: .whitespaces).isEmpty || url.isEmpty)
                }
            }
        }
    }

    func save() async {
        saving = true
        do {
            try await model.add(kind, title: title.trimmingCharacters(in: .whitespaces), url: url.trimmingCharacters(in: .whitespaces))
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
                if let v = model.lists.value?.viewer {
                    Section {
                        SettingLabel(t("__key__.ios.settings.shared", "Shared list"), value: v.canEdit ? t("__key__.ios.settings.can_edit", "You can change it") : t("__key__.ios.settings.read_only", "Read only")) {
                            IconChip("link", color: __Type__Module.look.style.accent)
                        }
                    } header: {
                        Text("__Name__")
                    } footer: {
                        Text(t("__key__.ios.settings.footer", "Whoever runs OwnWing gives roles in OwnWing ID."))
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

/// Its card on the hub: how many things, and the newest.
struct __Type__HubCard: View {
    let model: __Type__Model

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 10) {
                AppMark(.__camel__, size: 30)
                Text("__Name__").font(.system(size: 17, weight: .semibold)).foregroundStyle(Palette.label)
                Spacer()
            }
            if let l = model.lists.value {
                Text(t("__key__.ios.hub.count", "{count, plural, one {# item} other {# items}}", ["count": l.shared.count + l.mine.count]))
                    .font(.system(size: 24, weight: .semibold)).foregroundStyle(Palette.label)
                if let newest = (l.mine + l.shared).max(by: { $0.addedAt < $1.addedAt }) {
                    Text(newest.title).font(.subheadline).foregroundStyle(Palette.label2).lineLimit(1)
                }
            } else {
                Text(model.lists.error == nil ? t("__key__.ios.hub.connecting", "Connecting") : t("__key__.ios.hub.down", "__Name__ isn't answering right now."))
                    .font(.subheadline).foregroundStyle(Palette.label2)
            }
        }
        .task { if model.lists.value == nil { await model.load() } }
    }
}
