import SwiftUI
import UniformTypeIdentifiers
import OwnWingCore
import OwnWingUI
import FilesCore

// Sharing (P2), the web's in the same order and words (apps/files/web/src/pages/Shared.tsx,
// ShareSheet.tsx, Activity.tsx): Shared with me (the family space, Links, then what people
// shared, with shortcuts), a shared folder or the family space opened, the links manager, the share
// sheet (people or the family, viewer or editor; links with an expiry, a password, downloads off,
// and file requests) and activity. Every access is the owner's space rooted at the shared item,
// on the server.

/// The Shared tab: the family space, the links, and what people shared with this person.
struct SharedScreen: View {
    @Environment(FilesModel.self) private var model
    @Environment(\.filesPush) private var push
    @State private var shared: Loadable<FilesShared> = .idle

    var body: some View {
        List {
            Section {
                if shared.value?.family == true {
                    Button { push?(.shared(key: filesFamilyKey, id: nil, name: t("ios.files.family", "Family"))) } label: {
                        Label { VStack(alignment: .leading, spacing: 2) {
                            Text(t("ios.files.family", "Family")).font(.body.weight(.semibold)).foregroundStyle(FilesTokens.ink)
                            Text(t("ios.files.family.sub", "A space everyone in the family sees and adds to.")).font(.footnote).foregroundStyle(FilesTokens.ink3)
                        } } icon: { Image(systemName: "house.fill").foregroundStyle(Iris.text) }
                    }
                }
                Button { push?(.links) } label: {
                    Label(t("ios.files.links", "Links"), systemImage: "link").foregroundStyle(FilesTokens.ink)
                }
            }
            if let items = shared.value?.items {
                Section(t("ios.files.shared.people", "From people")) {
                    if items.isEmpty {
                        Text(t("ios.files.shared.empty", "When someone shares a file or a folder with you, it shows up here.")).font(.subheadline).foregroundStyle(FilesTokens.ink3)
                    }
                    ForEach(items) { it in
                        Button { open(it) } label: {
                            HStack(spacing: 14) {
                                Glyph(node: it.node, sharedKey: it.id)
                                VStack(alignment: .leading, spacing: 3) {
                                    Text(it.node.name).font(.body.weight(.medium)).foregroundStyle(FilesTokens.ink).lineLimit(1).truncationMode(.middle)
                                    Text(t("ios.files.shared.by", "{owner} · {role}", ["owner": it.owner.name, "role": it.role.label])).font(.footnote).foregroundStyle(FilesTokens.ink3).lineLimit(1)
                                }
                                Spacer(minLength: 0)
                                if it.shortcut { Image(systemName: "star.fill").font(.caption).foregroundStyle(Color(oklch: 0.78, 0.15, 85)) }
                            }
                        }
                        .swipeActions(edge: .leading) {
                            Button(it.shortcut ? t("ios.files.shortcut.remove", "Remove the shortcut") : t("ios.files.shortcut.add", "Add a shortcut"), systemImage: it.shortcut ? "star.slash" : "star") {
                                Task { await toggle(it) }
                            }
                            .tint(Color(oklch: 0.78, 0.15, 85))
                        }
                    }
                }
            } else if let e = shared.error {
                Text(e.localizedDescription).foregroundStyle(FilesTokens.ink3)
            } else {
                ProgressView().frame(maxWidth: .infinity)
            }
        }
        .listStyle(.insetGrouped)
        .scrollContentBackground(.hidden)
        .background(FilesTokens.shell)
        .navigationTitle(t("ios.files.tab.shared", "Shared"))
        .filesChrome(root: true) { EmptyView() }
        .refreshable { await load() }
        .task(id: model.sharedTick) { await load() }
    }

    func load() async {
        shared.start()
        do { shared.finish(try await model.api.shared()) } catch { shared.fail(error) }
    }

    func open(_ it: FilesSharedItem) {
        if it.node.folder { push?(.shared(key: it.id, id: nil, name: it.node.name)) }
        else { Task { await model.shareShared(it.id, it.node) } }
    }

    func toggle(_ it: FilesSharedItem) async {
        do {
            try await model.api.shortcut(it.id, !it.shortcut)
            await load()
        } catch { model.toaster.error(error) }
    }
}

/// A shared folder (the shared item or a folder in it), or the family space.
struct SharedFolderScreen: View {
    let key: String
    let id: Int?
    let name: String
    @Environment(FilesModel.self) private var model
    @Environment(\.filesPush) private var push
    @State private var listing: Loadable<FilesSharedListing> = .idle
    @State private var naming: FilesNode?
    @State private var newFolder = false
    @State private var newName = ""
    @State private var importing = false

    var body: some View {
        let l = listing.value
        let editor = l?.role == .editor
        List {
            if let l {
                Section {
                    ForEach(l.items) { n in
                        Button { open(n) } label: {
                            HStack(spacing: 14) {
                                Glyph(node: n, sharedKey: key)
                                VStack(alignment: .leading, spacing: 3) {
                                    Text(n.name).font(.body.weight(.medium)).foregroundStyle(FilesTokens.ink).lineLimit(1).truncationMode(.middle)
                                    Text(n.folder ? n.modified.formatted(date: .abbreviated, time: .shortened) : "\(ByteCountFormatter.string(fromByteCount: n.size, countStyle: .file)) · \(n.modified.formatted(date: .abbreviated, time: .shortened))")
                                        .font(.footnote).foregroundStyle(FilesTokens.ink3).lineLimit(1)
                                }
                            }
                        }
                        .contextMenu { menu(n, editor: editor) }
                        .swipeActions(edge: .trailing) {
                            if editor {
                                Button(t("ios.files.swipe.trash", "Trash" /* verb */), systemImage: "trash", role: .destructive) { Task { await trash(n) } }
                            }
                        }
                    }
                } header: {
                    Text(key == filesFamilyKey ? t("ios.files.family.sub", "A space everyone in the family sees and adds to.") : l.role.label).textCase(nil)
                }
                if l.items.isEmpty {
                    Text(editor ? t("ios.files.shared.empty_editor", "Upload files or make a folder: everyone it is shared with sees them.") : t("ios.files.shared.empty_viewer", "Nothing here yet."))
                        .font(.subheadline).foregroundStyle(FilesTokens.ink3)
                }
            } else if let e = listing.error {
                MessageView(symbol: "person.2.slash", title: t("ios.files.shared.gone", "This isn't shared with you any more"), message: e.localizedDescription, action: (t("ios.files.try_again", "Try again"), { Task { await load() } }))
                    .listRowBackground(Color.clear)
            } else {
                ProgressView().frame(maxWidth: .infinity)
            }
        }
        .listStyle(.insetGrouped)
        .scrollContentBackground(.hidden)
        .background(FilesTokens.shell)
        .navigationTitle(l?.folder.name ?? name)
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                if editor {
                    Menu {
                        Button(t("ios.files.new.upload_files", "Upload from Files"), systemImage: "doc.badge.plus") { importing = true }
                        Button(t("ios.files.sheet.new_folder", "New folder"), systemImage: "folder.badge.plus") { newName = ""; newFolder = true }
                    } label: { Image(systemName: "plus") }
                }
                if key == filesFamilyKey, let f = l?.folder {
                    Button(t("ios.files.links", "Links"), systemImage: "link") { model.sheet = .sharing(f, family: true) }
                }
                if let f = l?.folder {
                    Button(t("ios.files.activity", "Activity"), systemImage: "clock.arrow.circlepath") { model.sheet = .activity(f.id, key: key, name: f.name) }
                }
            }
        }
        .refreshable { await load() }
        .task(id: model.sharedTick) { await load() }
        .alert(t("ios.files.sheet.new_folder", "New folder"), isPresented: $newFolder) {
            TextField(t("ios.files.sheet.name", "Name"), text: $newName)
            Button(t("ios.files.cancel", "Cancel"), role: .cancel) {}
            Button(t("ios.files.create", "Create")) { Task { await mkdir() } }
        }
        .alert(t("ios.files.sheet.rename", "Rename"), isPresented: Binding(get: { naming != nil }, set: { if !$0 { naming = nil } })) {
            TextField(t("ios.files.sheet.name", "Name"), text: $newName)
            Button(t("ios.files.cancel", "Cancel"), role: .cancel) { naming = nil }
            Button(t("ios.files.sheet.rename", "Rename")) { Task { await rename() } }
        }
        .fileImporter(isPresented: $importing, allowedContentTypes: [.item], allowsMultipleSelection: true) { r in
            if case .success(let urls) = r { Task { await upload(urls) } }
        }
    }

    @ViewBuilder
    func menu(_ n: FilesNode, editor: Bool) -> some View {
        if !n.folder {
            Button(t("ios.files.menu.share", "{n, plural, one {Download or share…} other {Download or share # files…}}", ["n": 1]), systemImage: "arrow.down.circle") { Task { await model.shareShared(key, n) } }
        }
        if key == filesFamilyKey {
            Button(t("ios.files.links", "Links"), systemImage: "link") { model.sheet = .sharing(n, family: true) }
        }
        Button(t("ios.files.activity", "Activity"), systemImage: "clock.arrow.circlepath") { model.sheet = .activity(n.id, key: key, name: n.name) }
        if editor {
            Divider()
            Button(t("ios.files.sheet.rename", "Rename"), systemImage: "pencil") { newName = n.name; naming = n }
            Button(t("ios.files.menu.trash", "Move to trash"), systemImage: "trash", role: .destructive) { Task { await trash(n) } }
        }
    }

    func open(_ n: FilesNode) {
        if n.folder { push?(.shared(key: key, id: n.id, name: n.name)) }
        else { Task { await model.shareShared(key, n) } }
    }

    func load() async {
        listing.start()
        do { listing.finish(try await model.api.sharedChildren(key, id)) } catch { listing.fail(error) }
    }

    func act(_ work: () async throws -> Void) async {
        do {
            try await work()
            await load()
        } catch { model.toaster.error(error) }
    }

    func mkdir() async {
        guard let f = listing.value?.folder, FilesRules.problem(with: newName) == nil else { return }
        await act { try await model.api.sharedMkdir(key, in: f.id, name: FilesRules.clean(newName)) }
    }

    func rename() async {
        guard let n = naming, FilesRules.problem(with: newName) == nil else { return }
        naming = nil
        await act { try await model.api.sharedRename(key, n.id, to: FilesRules.clean(newName)) }
    }

    func trash(_ n: FilesNode) async {
        await act { try await model.api.sharedTrash(key, [n.id]) }
    }

    func upload(_ urls: [URL]) async {
        guard let f = listing.value?.folder else { return }
        for url in urls {
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            model.toaster.show(t("ios.files.shared.uploading", "Uploading {name}…", ["name": url.lastPathComponent]))
            await act {
                let data = try Data(contentsOf: url)
                _ = try await model.api.sharedUpload(key, into: f.id, name: url.lastPathComponent, data: data)
            }
        }
        model.toaster.dismiss()
    }
}

/// Every link to this person's files and the family's (the web's Links page).
struct LinksScreen: View {
    @Environment(FilesModel.self) private var model
    @State private var links: Loadable<[FilesLink]> = .idle

    var body: some View {
        List {
            Section {
                if let all = links.value {
                    if all.isEmpty {
                        Text(t("ios.files.links.empty", "Share a file or a folder and make a link, or a file request for others to send you files.")).font(.subheadline).foregroundStyle(FilesTokens.ink3)
                    }
                    ForEach(all) { l in
                        LinkRow(link: l)
                            .contextMenu { LinkMenu(link: l) { await load() } }
                            .swipeActions { Button(t("ios.files.link.remove", "Remove the link"), systemImage: "trash", role: .destructive) { Task { await remove(l) } } }
                    }
                } else if let e = links.error {
                    Text(e.localizedDescription).foregroundStyle(FilesTokens.ink3)
                } else {
                    ProgressView().frame(maxWidth: .infinity)
                }
            } footer: {
                Text(t("ios.files.link.home_only", "Links open only at home and on your tailnet, never from the internet."))
            }
        }
        .listStyle(.insetGrouped)
        .scrollContentBackground(.hidden)
        .background(FilesTokens.shell)
        .navigationTitle(t("ios.files.links", "Links"))
        .refreshable { await load() }
        .task(id: model.sharedTick) { await load() }
    }

    func load() async {
        links.start()
        do { links.finish(try await model.api.links()) } catch { links.fail(error) }
    }

    func remove(_ l: FilesLink) async {
        do {
            try await model.api.removeLink(l.id)
            await load()
        } catch { model.toaster.error(error) }
    }
}

struct LinkRow: View {
    let link: FilesLink
    var body: some View {
        HStack(spacing: 14) {
            Image(systemName: link.isRequest ? "tray.and.arrow.down" : "link")
                .font(.system(size: 18, weight: .medium)).foregroundStyle(Iris.text)
                .frame(width: 40, height: 40)
                .background(Iris.soft, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            VStack(alignment: .leading, spacing: 3) {
                Text(link.node?.name ?? t("ios.files.links.gone", "An item no longer there")).font(.body.weight(.medium)).foregroundStyle(FilesTokens.ink).lineLimit(1)
                Text("\(link.isRequest ? t("ios.files.link.kind.request", "File request") : t("ios.files.link.kind.view", "Link to view")) · \(FilesRules.linkSummary(link))")
                    .font(.footnote).foregroundStyle(FilesTokens.ink3).lineLimit(2)
            }
        }
    }
}

/// A link's changes: downloads on or off, no password, no expiry, remove.
struct LinkMenu: View {
    let link: FilesLink
    let changed: () async -> Void
    @Environment(FilesModel.self) private var model

    var body: some View {
        if !link.isRequest {
            Button(link.downloads ? t("ios.files.link.turn_downloads_off", "Turn downloads off") : t("ios.files.link.turn_downloads_on", "Turn downloads on"), systemImage: "arrow.down.circle") {
                Task { await run { try await model.api.changeLink(link.id, downloads: !link.downloads) } }
            }
        }
        if link.password {
            Button(t("ios.files.link.remove_password", "Remove the password"), systemImage: "lock.open") { Task { await run { try await model.api.changeLink(link.id, password: .some(nil)) } } }
        }
        if link.expiresAt != nil {
            Button(t("ios.files.link.remove_expiry", "Never expire"), systemImage: "calendar") { Task { await run { try await model.api.changeLink(link.id, expires: .some(nil)) } } }
        }
        Divider()
        Button(t("ios.files.link.remove", "Remove the link"), systemImage: "trash", role: .destructive) { Task { await run { try await model.api.removeLink(link.id) } } }
    }

    func run(_ work: () async throws -> Void) async {
        do {
            try await work()
            await changed()
        } catch { model.toaster.error(error) }
    }
}

/// The share sheet: people or the family (viewer or editor), then links.
struct SharingSheet: View {
    let node: FilesNode
    var family = false
    @Environment(FilesModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var sharing: Loadable<FilesSharing> = .idle
    @State private var people: FilesPeople?
    @State private var pick: FilesGrantee?
    @State private var role: FilesRole = .viewer
    // a new link
    @State private var request = false
    @State private var expires = false
    @State private var expiry = Date().addingTimeInterval(7 * 86_400)
    @State private var password = ""
    @State private var downloadsOff = false
    @State private var made: FilesLink?

    var body: some View {
        NavigationStack {
            Form {
                if let s = sharing.value {
                    if family {
                        Section { Label(t("ios.files.share.family_space", "Everyone in the family already sees what is in Family."), systemImage: "house") }
                    } else if s.canShare {
                        peopleSection(s)
                    }
                    if s.canLink { linksSection(s) }
                } else if let e = sharing.error {
                    Text(e.localizedDescription).foregroundStyle(FilesTokens.ink3)
                } else {
                    ProgressView().frame(maxWidth: .infinity)
                }
            }
            .scrollContentBackground(.hidden)
            .background(FilesTokens.shell)
            .navigationTitle(t("ios.files.share.title", "Share"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button(t("ios.files.done", "Done")) { dismiss() }.fontWeight(.semibold) } }
        }
        .task { await load() }
    }

    @ViewBuilder
    func peopleSection(_ s: FilesSharing) -> some View {
        Section(t("ios.files.share.people", "People")) {
            ForEach(s.grants) { g in
                HStack {
                    Label(g.grantee.isFamily ? t("ios.files.family.everyone", "Everyone in the family") : (g.grantee.name ?? ""), systemImage: g.grantee.isFamily ? "house" : "person.crop.circle")
                    Spacer()
                    Menu(g.role.label) {
                        ForEach(FilesRole.allCases, id: \.self) { r in
                            Button(r.label) { Task { await run { try await model.api.setRole(g.id, r) } } }
                        }
                    }
                }
                .swipeActions { Button(t("ios.files.share.remove", "Stop sharing"), systemImage: "person.badge.minus", role: .destructive) { Task { await run { try await model.api.ungrant(g.id) } } } }
            }
            let choices = people.map { FilesRules.shareChoices(people: $0, grants: s.grants) } ?? []
            if choices.isEmpty {
                if s.grants.isEmpty { Text(t("ios.files.share.nobody", "No one else has opened Files yet. People appear here once they have signed in once.")).font(.footnote).foregroundStyle(FilesTokens.ink3) }
            } else {
                Picker(t("ios.files.share.with", "Share with"), selection: Binding(get: { pick ?? choices[0] }, set: { pick = $0 })) {
                    ForEach(choices, id: \.self) { c in Text(c.isFamily ? t("ios.files.family.everyone", "Everyone in the family") : (c.name ?? "")).tag(c) }
                }
                Picker(t("ios.files.share.role", "Role"), selection: $role) {
                    ForEach(FilesRole.allCases, id: \.self) { Text($0.label).tag($0) }
                }
                Button(t("ios.files.share.add", "Share"), systemImage: "person.badge.plus") {
                    let who = pick ?? choices[0]
                    Task { await run { _ = try await model.api.grant(node.id, to: who, role: role) }; pick = nil }
                }
            }
        }
    }

    @ViewBuilder
    func linksSection(_ s: FilesSharing) -> some View {
        Section {
            if let url = made?.url {
                VStack(alignment: .leading, spacing: 8) {
                    Text(url).font(.footnote.monospaced()).textSelection(.enabled)
                    HStack {
                        Button(t("ios.files.link.copy", "Copy link"), systemImage: "doc.on.doc") { UIPasteboard.general.string = url; model.toaster.show(t("ios.files.toast.link_copied", "Link copied")) }
                        ShareLink(item: url) { Label(t("ios.files.link.send", "Send"), systemImage: "square.and.arrow.up") }
                    }
                    Text(t("ios.files.link.copy_now", "Copy it now: Files keeps only a fingerprint of it and can't show it again.")).font(.caption).foregroundStyle(FilesTokens.ink3)
                }
            }
            ForEach(s.links) { l in
                LinkRow(link: l).contextMenu { LinkMenu(link: l) { await load() } }
                    .swipeActions { Button(t("ios.files.link.remove", "Remove the link"), systemImage: "trash", role: .destructive) { Task { await run { try await model.api.removeLink(l.id) } } } }
            }
        } header: {
            Text(t("ios.files.links", "Links"))
        } footer: {
            Text(t("ios.files.link.home_only", "Links open only at home and on your tailnet, never from the internet."))
        }
        Section {
            if node.folder {
                Picker(t("ios.files.link.kind", "Kind of link"), selection: $request) {
                    Text(t("ios.files.link.kind.view", "Link to view")).tag(false)
                    Text(t("ios.files.link.kind.request", "File request")).tag(true)
                }
                .pickerStyle(.segmented)
            }
            Toggle(t("ios.files.link.expiry", "Expires"), isOn: $expires)
            if expires { DatePicker(t("ios.files.link.expiry", "Expires"), selection: $expiry, in: Date().addingTimeInterval(3600)..., displayedComponents: .date) }
            SecureField(t("ios.files.link.password_label", "Password (optional)"), text: $password)
            if !request { Toggle(t("ios.files.link.downloads_off_short", "Downloads off"), isOn: $downloadsOff) }
            Button(request ? t("ios.files.link.make_request", "Make a file request") : t("ios.files.link.make", "Make a link"), systemImage: "link.badge.plus") {
                Task { await makeLink() }
            }
            .disabled(!password.isEmpty && password.count < 4)
        } footer: {
            Text(request ? t("ios.files.link.request_note", "People with the link can add files to this folder, but never see what is in it.")
                 : downloadsOff ? t("ios.files.link.downloads_off_note", "Previews only; it can't stop a screenshot.")
                 : t("ios.files.link.view_note", "People with the link can see this item, without signing in."))
        }
    }

    func load() async {
        sharing.start()
        do { sharing.finish(try await model.api.sharing(node.id, family: family)) } catch { sharing.fail(error) }
        if !family, people == nil { people = try? await model.api.people() }
    }

    func run(_ work: () async throws -> Void) async {
        do {
            try await work()
            await load()
        } catch { model.toaster.error(error) }
    }

    func makeLink() async {
        await run {
            made = try await model.api.makeLink(node.id, family: family, request: request && node.folder, expires: expires ? expiry : nil, password: password.isEmpty ? nil : password, downloads: !downloadsOff)
            password = ""
        }
    }
}

/// Who did what to an item, or in a folder and below it.
struct ActivitySheet: View {
    let id: Int
    let key: String?
    let name: String
    @Environment(FilesModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var items: Loadable<[FilesActivity]> = .idle

    var body: some View {
        NavigationStack {
            List { ActivityRows(items: items) }
                .scrollContentBackground(.hidden)
                .background(FilesTokens.shell)
                .navigationTitle(t("ios.files.activity", "Activity"))
                .navigationBarTitleDisplayMode(.inline)
                .toolbar { ToolbarItem(placement: .confirmationAction) { Button(t("ios.files.done", "Done")) { dismiss() } } }
        }
        .presentationDetents([.medium, .large])
        .task {
            items.start()
            do { items.finish(try await model.api.activity(id, key: key)) } catch { items.fail(error) }
        }
    }
}

/// Activity's lines (the sheet's, and Details' section).
struct ActivityRows: View {
    let items: Loadable<[FilesActivity]>
    var body: some View {
        if let all = items.value {
            if all.isEmpty { Text(t("ios.files.activity.none", "Nothing has happened here yet.")).foregroundStyle(FilesTokens.ink3) }
            ForEach(all) { a in
                VStack(alignment: .leading, spacing: 2) {
                    Text(a.sentence).font(.subheadline)
                    Text(a.date.formatted(date: .abbreviated, time: .shortened)).font(.caption).foregroundStyle(FilesTokens.ink3)
                }
            }
        } else if let e = items.error {
            Text(e.localizedDescription).foregroundStyle(FilesTokens.ink3)
        } else {
            ProgressView().frame(maxWidth: .infinity)
        }
    }
}

extension FilesModel {
    /// A shared file on this phone, then the share sheet (Quick Look, Save to Files, send).
    func shareShared(_ key: String, _ node: FilesNode) async {
        toaster.show(t("ios.files.toast.getting", "{zip, select, yes {Getting {what} as a ZIP…} other {Getting {what}…}}", ["zip": "no", "what": node.name]))
        do {
            let folder = FileManager.default.temporaryDirectory.appendingPathComponent("files/shared-\(key)-\(node.id)-\(node.ver)", isDirectory: true)
            let local = folder.appendingPathComponent(FilesRules.safeFileName(node.name))
            if !FileManager.default.fileExists(atPath: local.path) {
                var req = URLRequest(url: await api.sharedFileURL(key, node, download: true))
                for (k, v) in await api.client.authHeaders() { req.setValue(v, forHTTPHeaderField: k) }
                let (tmp, response) = try await URLSession.shared.download(for: req)
                guard let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode) else {
                    throw APIError.server(status: (response as? HTTPURLResponse)?.statusCode ?? 0, message: t("ios.files.shared.gone", "This isn't shared with you any more"))
                }
                try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
                try? FileManager.default.removeItem(at: local)
                try FileManager.default.moveItem(at: tmp, to: local)
            }
            toaster.dismiss()
            sheet = .share([local])
        } catch { toaster.error(error) }
    }
}
