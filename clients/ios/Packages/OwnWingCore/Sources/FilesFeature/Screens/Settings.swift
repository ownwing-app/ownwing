import SwiftUI
import OwnWingCore
import OwnWingUI
import FilesCore

/// Settings (the account menu's, the same order in every OwnWing app; pages/Settings.tsx): you,
/// Files' own sections (Storage, Trash, Browsing), then Appearance, About and Sign out. Light or
/// dark, passkeys, devices and sessions are the OwnWing account's.
struct FilesSettingsScreen: View {
    @Environment(FilesModel.self) private var model
    @Environment(\.filesPush) private var push
    @AppStorage("files.view") private var view = "list"
    @AppStorage("files.sort") private var sortRaw = FilesSort.name.rawValue
    @AppStorage("files.sort.desc") private var desc = false

    var sort: FilesSort { FilesSort(rawValue: sortRaw) ?? .name }

    var body: some View {
        Form {
            ModuleSettingsYou()

            if let me = model.me.value, let s = me.storage {
                let line = FilesRules.storageLine(s)
                Section {
                    VStack(alignment: .leading, spacing: 12) {
                        (Text(FilesFormat.bytes(line.used)).font(.title2.weight(.bold)).foregroundStyle(FilesTokens.ink)
                         + Text("  " + (s.quota != nil ? t("ios.files.settings.of", "of {total}", ["total": FilesFormat.bytes(line.of)]) : t("ios.files.settings.used_free", "used · {free} free on the server", ["free": FilesFormat.bytes(s.diskFree)]))).font(.subheadline).foregroundStyle(FilesTokens.ink3))
                            .monospacedDigit()
                        StorageMeter(files: s.used, trash: s.trash, of: line.of)
                        // one line when it fits, else one entry per line (the free space's words are long)
                        ViewThatFits(in: .horizontal) {
                            HStack(spacing: 16) { legends(s, line) }
                            VStack(alignment: .leading, spacing: 6) { legends(s, line) }
                        }
                    }
                    .padding(.vertical, 6)
                } header: { Text(t("ios.files.settings.storage", "Storage")) } footer: {
                    Text(t("ios.files.settings.plain_apps", "Your files are plain files on your server in {location}. Your apps' folders, like the Photos library, sit beside them in the same folder.", ["location": me.location ?? t("ios.files.settings.your_folder", "your folder")]))
                }
            } else if let e = model.me.error {
                Section(t("ios.files.settings.storage", "Storage")) { Text(e.localizedDescription).foregroundStyle(FilesTokens.danger) }
            }

            Section {
                Button { push?(.trash) } label: {
                    SettingLabel(t("ios.files.settings.open_trash", "Open the trash"), value: (model.trash.value?.count).map { FilesFormat.items($0) }, chevron: true) { IconChip("trash.fill", .gray) }
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                // destructive, so last and red; only when there is something to empty (the web's rule)
                if let n = model.trash.value?.count, n > 0 {
                    Button(role: .destructive) { model.askEmptyTrash() } label: {
                        Text(t("ios.files.settings.empty_trash", "Empty trash · {size}", ["size": FilesFormat.bytes(model.me.value?.storage?.trash ?? 0)]))
                    }
                    .foregroundStyle(FilesTokens.danger)
                }
            } header: { Text(t("ios.files.tab.trash", "Trash")) } footer: {
                Text(t("ios.files.settings.trash_note", "Trashed items are deleted for good {n, plural, one {# day} other {# days}} after they were trashed. Until then you can put them back.", ["n": model.me.value?.trashDays ?? 30]))
            }

            Section {
                NavigationLink(value: FilesRoute.aiSettings) {
                    SettingLabel(t("ios.files.ai.title", "Search & AI")) { IconChip("sparkles", .purple) }
                }
            } footer: {
                Text(t("ios.files.settings.ai_note", "Search by meaning, text in scans, types, duplicates and tips, on your server."))
            }

            Section {
                NavigationLink(value: FilesRoute.vault) {
                    SettingLabel(t("ios.files.vault", "Vault")) { IconChip("lock.fill", .indigo) }
                }
            } footer: {
                Text(t("ios.files.settings.vault_note", "A folder that opens only after {biometry}, for ten minutes. A lock, not encryption.", ["biometry": Biometry.name]))
            }

            Section {
                Picker(selection: $view) {
                    Text(t("ios.files.view.list", "List")).tag("list")
                    Text(t("ios.files.view.grid", "Grid")).tag("grid")
                } label: {
                    SettingLabel(t("ios.files.settings.folders_show", "Folders show")) { IconChip("square.grid.2x2.fill", .blue) }
                }
                // another key starts in its own direction, as in the folders' sort menu
                Picker(selection: Binding(get: { sort }, set: { k in if k != sort { sortRaw = k.rawValue; desc = k.startsDescending } })) {
                    ForEach(FilesSort.allCases) { Text($0.label).tag($0) }
                } label: {
                    SettingLabel(t("ios.files.sort.by", "Sort by")) { IconChip("arrow.up.arrow.down", .indigo) }
                }
                Picker(selection: $desc) {
                    ForEach([sort.startsDescending, !sort.startsDescending], id: \.self) { d in Text(sort.order(descending: d)).tag(d) }
                } label: {
                    SettingLabel(t("ios.files.settings.order", "Order")) { IconChip("line.3.horizontal.decrease", .teal) }
                }
            } header: { Text(t("ios.files.settings.browsing", "Browsing")) } footer: {
                Text(t("ios.files.settings.browsing_note", "On this device. A folder's sort menu changes the same order."))
            }

            Section {
                ModuleSettingsScheme()
            } header: { Text(t("ios.files.settings.appearance", "Appearance")) } footer: {
                Text(t("ios.files.settings.accent_note", "Light or dark is set once for every app, in your OwnWing account."))
            }

            Section {
                SettingLabel(t("ios.files.app", "Files"), subtitle: t("ios.files.settings.tagline", "Your files on your own server")) { AppMark(.files, size: 29) }
                if let host = model.serverHost {
                    SettingLabel(t("ios.files.settings.server", "Server"), value: host) { IconChip("server.rack", .gray) }
                }
            } header: { Text(t("ios.files.settings.about", "About")) } footer: {
                Text(t("ios.files.settings.about_note", "The same drive as on the web. Your passcode, passkeys and devices are in your OwnWing account."))
            }

            ModuleSettingsSignOut()
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .background(FilesTokens.shell)
        .navigationTitle(t("ios.files.settings.title", "Settings"))
        .navigationBarTitleDisplayMode(.large)
        .task {
            await model.loadMe()
            await model.loadTrash()
        }
    }

    @ViewBuilder func legends(_ s: FilesMe.Storage, _ line: (used: Int64, of: Int64)) -> some View {
        legend(Iris.accent, t("ios.files.app", "Files"), s.used)
        legend(FilesTokens.ink3, t("ios.files.tab.trash", "Trash"), s.trash)
        legend(FilesTokens.surface3, s.quota != nil ? t("ios.files.settings.left", "Left in your drive") : t("ios.files.settings.free", "Free on the server"), s.quota.map { max(0, $0 - line.used) } ?? s.diskFree)
    }

    func legend(_ color: Color, _ label: String, _ bytes: Int64) -> some View {
        HStack(spacing: 6) {
            Circle().fill(color).frame(width: 8, height: 8)
            Text(label).foregroundStyle(FilesTokens.ink2)
            Text(FilesFormat.bytes(bytes)).fontWeight(.semibold).foregroundStyle(FilesTokens.ink).monospacedDigit()
        }
        .font(.caption)
        .lineLimit(1)
        .fixedSize()
    }
}

/// Files, trash and what is left, as one bar (the web's `.meter`).
struct StorageMeter: View {
    let files: Int64
    let trash: Int64
    let of: Int64
    var body: some View {
        GeometryReader { g in
            let w = g.size.width
            let part = { (n: Int64) -> CGFloat in n <= 0 ? 0 : max(3, w * CGFloat(Double(n) / Double(max(1, of)))) }
            HStack(spacing: 2) {
                Capsule().fill(Iris.gradient).frame(width: part(files))
                Capsule().fill(FilesTokens.ink3).frame(width: part(trash))
                Spacer(minLength: 0)
            }
            .frame(width: w, height: 10)
            .background(FilesTokens.surface3, in: Capsule())
        }
        .frame(height: 10)
        .accessibilityElement()
        .accessibilityLabel(t("ios.files.settings.meter", "{files} in files, {trash} in the trash", ["files": FilesFormat.bytes(files), "trash": FilesFormat.bytes(trash)]))
    }
}
