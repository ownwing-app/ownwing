import SwiftUI
import OwnWingCore
import OwnWingUI
import FilesCore

/// The small square before a name: the thumbnail (pictures, PDFs, videos) or the family's icon on
/// a soft tile of its hue; a folder in its colour, or its emoji (the web's `Glyph`).
struct Glyph: View {
    let node: FilesNode
    var size: CGFloat = AppleDevice.isMac ? 28 : 40
    /// an item shared with this person (its grant's id, or `family`): its thumbnail comes from there
    var sharedKey: String? = nil
    @Environment(FilesModel.self) private var model
    @State private var thumb: URL?

    var body: some View {
        let hue = node.folder ? (FolderColor.hue(node.color) ?? 268) : node.kind.hue
        ZStack {
            if node.folder {
                if let e = node.emoji {
                    Text(e).font(.system(size: size * 0.62))
                } else {
                    Image(systemName: "folder.fill")
                        .font(.system(size: size * 0.62))
                        .foregroundStyle(hue.map { $0 < 0 ? FilesTokens.ink3 : Color(light: OKLCH(0.62, 0.15, $0), dark: OKLCH(0.72, 0.13, $0)) } ?? FilesTokens.ink3)
                }
            } else {
                RoundedRectangle(cornerRadius: size * 0.3, style: .continuous)
                    .fill(hue.map { Color(light: OKLCH(0.95, 0.035, $0), dark: OKLCH(0.3, 0.06, $0)) } ?? FilesTokens.surface2)
                Image(systemName: node.kind.symbol)
                    .font(.system(size: size * 0.42, weight: .medium))
                    .foregroundStyle(hue.map { Color(light: OKLCH(0.52, 0.15, $0), dark: OKLCH(0.82, 0.1, $0)) } ?? FilesTokens.ink2)
                if node.thumb, let thumb {
                    RemoteImage(thumb, headers: model.headers, maxPixel: size * 3, placeholder: .clear)
                        .clipShape(RoundedRectangle(cornerRadius: size * 0.3, style: .continuous))
                }
            }
        }
        .frame(width: size, height: size)
        .task(id: node.ver) {
            guard node.thumb else { return }
            if let sharedKey { thumb = await model.api.sharedThumbURL(sharedKey, node) } else { thumb = await model.api.thumbURL(node, .small) }
        }
        .accessibilityHidden(true)
    }
}

/// One item in a list: its glyph, name, star or lock, and the second line (when and how big; in
/// Recent, Starred, Trash and search, the folder it is in).
struct NodeRow: View {
    let node: FilesNode
    var showWhere = false

    /// the Mac's list row (Finder's, Mail's): a 28 pt glyph, a 13 pt name, an 11 pt second line, about 42 tall
    private var mac: Bool { AppleDevice.isMac }

    var body: some View {
        HStack(spacing: mac ? 8 : 14) {
            Glyph(node: node, size: mac ? 28 : 40)
            VStack(alignment: .leading, spacing: mac ? 1 : 3) {
                HStack(spacing: 6) {
                    Text(node.name).font(mac ? .body : .body.weight(.medium)).foregroundStyle(FilesTokens.ink).lineLimit(1).truncationMode(.middle)
                    if node.starred { Image(systemName: "star.fill").font(.caption).foregroundStyle(Color(oklch: 0.78, 0.15, 85)).accessibilityLabel(t("ios.files.row.starred", "Starred")) }
                    if node.readonly && node.parent == 1 { Image(systemName: "lock.fill").font(.caption2).foregroundStyle(FilesTokens.ink3).accessibilityLabel(t("ios.files.row.managed_by_its_app", "Managed by its app")) }
                    if node.vault { Image(systemName: "lock.fill").font(.caption2).foregroundStyle(FilesTokens.ink3).accessibilityLabel(t("ios.files.vault", "Vault")) }
                    // P4: flagged by the sensitive-file guard; found by its meaning alone
                    if !node.sensitive.isEmpty { SensitiveMark(codes: node.sensitive) }
                    if node.byMeaning { MeaningMark() }
                    // its tags, the first two (the web's row)
                    ForEach(node.tags.prefix(2), id: \.self) { tg in
                        Text(tg).font(.caption2.weight(.semibold)).foregroundStyle(Iris.text).lineLimit(1)
                            .padding(.horizontal, 7).frame(height: 18).background(Iris.soft, in: Capsule())
                    }
                }
                Text(second).font(.subheadline).foregroundStyle(FilesTokens.ink3).lineLimit(1)
                // a search hit inside the file: the passage that matched
                if let s = node.snippet { SnippetText(snippet: s) }
            }
            .macSeparatorAtText()
            Spacer(minLength: 0)
        }
        .padding(.vertical, mac ? 0 : 4)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }

    var second: String {
        var parts: [String] = []
        if let gone = node.trashedDate { parts.append(t("ios.files.row.trashed", "Trashed {when}", ["when": FilesFormat.when(gone)])) } else { parts.append(FilesFormat.when(node.modified)) }
        if !node.folder { parts.append(FilesFormat.bytes(node.size)) }
        if showWhere, let w = FilesRules.whereLabel(node) { parts.append(w) }
        return parts.joined(separator: " · ")
    }
}

/// A grid card: the thumbnail filling it, or the family's icon large.
struct NodeCard: View {
    let node: FilesNode
    @Environment(FilesModel.self) private var model
    @State private var thumb: URL?

    /// the Mac's icon view (Finder's): the picture on its own, the name and its line centred under it, no card
    private var mac: Bool { AppleDevice.isMac }
    private var radius: CGFloat { mac ? 8 : 16 }

    var body: some View {
        if mac {
            VStack(spacing: 3) {
                picture.padding(.bottom, 3)
                HStack(spacing: 3) {
                    Text(node.name).font(.callout).foregroundStyle(FilesTokens.ink).lineLimit(1).truncationMode(.middle)
                    if node.starred { Image(systemName: "star.fill").font(.caption2).foregroundStyle(Color(oklch: 0.78, 0.15, 85)) }
                    if node.readonly && node.parent == 1 { Image(systemName: "lock.fill").font(.caption2).foregroundStyle(FilesTokens.ink3) }
                }
                Text(line).font(.caption).foregroundStyle(FilesTokens.ink3).lineLimit(1)
            }
            .padding(6)
            .contentShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
            .task(id: node.ver) { if node.thumb { thumb = await model.api.thumbURL(node, .medium) } }
            .accessibilityElement(children: .combine)
        } else {
            phone
        }
    }

    var line: String {
        node.folder ? FilesFormat.when(node.modified) : t("ios.files.row.size_when", "{size} · {when}", ["size": FilesFormat.bytes(node.size), "when": FilesFormat.when(node.modified)])
    }

    var picture: some View {
        ZStack {
            let hue = node.folder ? (FolderColor.hue(node.color) ?? 268) : node.kind.hue
            RoundedRectangle(cornerRadius: radius, style: .continuous)
                .fill(hue.map { $0 < 0 ? FilesTokens.surface2 : Color(light: OKLCH(0.95, 0.035, $0), dark: OKLCH(0.28, 0.05, $0)) } ?? FilesTokens.surface2)
            if let e = node.emoji, node.folder {
                Text(e).font(.system(size: Metrics.type(44)))
            } else {
                Image(systemName: node.kind.symbol)
                    .font(.system(size: Metrics.type(36), weight: .medium))
                    .foregroundStyle(hue.map { $0 < 0 ? FilesTokens.ink3 : Color(light: OKLCH(0.55, 0.15, $0), dark: OKLCH(0.8, 0.1, $0)) } ?? FilesTokens.ink2)
            }
            if node.thumb, let thumb {
                RemoteImage(thumb, headers: model.headers, maxPixel: 600, placeholder: .clear)
                    .clipShape(RoundedRectangle(cornerRadius: radius, style: .continuous))
            }
        }
        .aspectRatio(1.25, contentMode: .fit)
    }

    var phone: some View {
        VStack(alignment: .leading, spacing: 8) {
            ZStack {
                let hue = node.folder ? (FolderColor.hue(node.color) ?? 268) : node.kind.hue
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .fill(hue.map { $0 < 0 ? FilesTokens.surface2 : Color(light: OKLCH(0.95, 0.035, $0), dark: OKLCH(0.28, 0.05, $0)) } ?? FilesTokens.surface2)
                if let e = node.emoji, node.folder {
                    Text(e).font(.system(size: Metrics.type(44)))
                } else {
                    Image(systemName: node.kind.symbol)
                        .font(.system(size: Metrics.type(36), weight: .medium))
                        .foregroundStyle(hue.map { $0 < 0 ? FilesTokens.ink3 : Color(light: OKLCH(0.55, 0.15, $0), dark: OKLCH(0.8, 0.1, $0)) } ?? FilesTokens.ink2)
                }
                if node.thumb, let thumb {
                    RemoteImage(thumb, headers: model.headers, maxPixel: 600, placeholder: .clear)
                        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                }
            }
            .aspectRatio(1.25, contentMode: .fit)
            HStack(spacing: 4) {
                Text(node.name).font(.subheadline.weight(.medium)).foregroundStyle(FilesTokens.ink).lineLimit(1).truncationMode(.middle)
                if node.starred { Image(systemName: "star.fill").font(.caption2).foregroundStyle(Color(oklch: 0.78, 0.15, 85)) }
                if node.readonly && node.parent == 1 { Image(systemName: "lock.fill").font(.caption2).foregroundStyle(FilesTokens.ink3) }
            }
            .padding(.horizontal, 4)
            Text(node.folder ? FilesFormat.when(node.modified) : t("ios.files.row.size_when", "{size} · {when}", ["size": FilesFormat.bytes(node.size), "when": FilesFormat.when(node.modified)]))
                .font(.caption).foregroundStyle(FilesTokens.ink3).lineLimit(1).padding(.horizontal, 4)
        }
        .padding(6)
        .background(FilesTokens.surface, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
        .contentShape(RoundedRectangle(cornerRadius: 20, style: .continuous))
        .task(id: node.ver) { if node.thumb { thumb = await model.api.thumbURL(node, .medium) } }
        .accessibilityElement(children: .combine)
    }
}

/// The same actions in a row's long press, a card's and the viewer's "…" (the web's `MenuItems`).
struct NodeMenu: View {
    let nodes: [FilesNode]
    var list: [FilesNode] = []
    /// in a list outside the folder (Recent, Starred, search): Show in folder
    var showInFolder = false
    var inViewer = false
    @Environment(FilesModel.self) private var model
    @Environment(\.filesPush) private var push

    var body: some View {
        let one = nodes.count == 1 ? nodes[0] : nil
        if !nodes.isEmpty, nodes.allSatisfy(\.isTrashed) {
            Button(t("ios.files.menu.restore", "Restore"), systemImage: "arrow.uturn.backward") { Task { await model.restore(nodes) } }
            Button(t("ios.files.confirm.purge_action", "Delete for good"), systemImage: "trash", role: .destructive) { model.askPurge(nodes) }
        } else {
            let free = !nodes.contains(where: FilesRules.fixed)
            if let one, !inViewer {
                Button(one.folder ? t("ios.files.menu.open", "Open" /* verb */) : t("ios.files.menu.preview", "Preview" /* verb */), systemImage: one.folder ? "folder" : "eye") {
                    model.open(one, in: list.isEmpty ? [one] : list) { push?($0) }
                }
            }
            // Save to Files and sharing are in the sheet that follows; a folder comes as a ZIP (the web's "Download as ZIP")
            if nodes.contains(where: \.folder) {
                Button(t("ios.files.menu.zip", "Download as ZIP…"), systemImage: "arrow.down.circle") { Task { await model.share(nodes) } }
            } else {
                Button(t("ios.files.menu.share", "{n, plural, one {Download or share…} other {Download or share # files…}}", ["n": nodes.count]), systemImage: "arrow.down.circle") { Task { await model.share(nodes) } }
            }
            let allStarred = nodes.allSatisfy(\.starred)
            Button(allStarred ? t("ios.files.info.unstar", "Remove from Starred") : t("ios.files.info.star", "Add to Starred"), systemImage: allStarred ? "star.slash" : "star") {
                Task { await model.star(nodes, !allStarred) }
            }
            if let one, one.parent != nil {
                Button(t("ios.files.menu.sharing", "Share with people or a link…"), systemImage: "person.crop.circle.badge.plus") { model.sheet = .sharing(one, family: false) }
            }
            if let one {
                Button(t("ios.files.info.details", "Details"), systemImage: "info.circle") { model.sheet = .info(one) }
            }
            Divider()
            if let one, free {
                Button(t("ios.files.sheet.rename", "Rename"), systemImage: "pencil") { model.sheet = .rename(one) }
            }
            if free {
                Button(t("ios.files.sheet.move_to", "Move to…"), systemImage: "folder.badge.gearshape") { model.sheet = .move(nodes, copy: false) }
            }
            Button(t("ios.files.sheet.copy_in", "Make a copy in…"), systemImage: "doc.on.doc") { model.sheet = .move(nodes, copy: true) }
            if let one, one.folder {
                Button(t("ios.files.menu.decorate", "Colour and emoji…"), systemImage: "paintpalette") { model.sheet = .decorate(one) }
            }
            if let one, showInFolder || inViewer, one.parent != nil {
                Button(t("ios.files.menu.show_in_folder", "Show in folder"), systemImage: "folder") { Task { await model.showInDrive(one) } }
            }
            if free {
                Divider()
                Button(t("ios.files.menu.trash", "Move to trash"), systemImage: "trash", role: .destructive) { Task { await model.moveToTrash(nodes) } }
            } else if nodes.contains(where: \.readonly) {
                Section(t("ios.files.row.managed_by_its_app", "Managed by its app")) {}
            }
        }
    }
}

/// The folder's path above its title (Photos' crumbs): every parent one tap away; a long path
/// scrolls sideways and opens scrolled to its end.
struct FolderCrumbs: View {
    let path: [FilesCrumb]
    @Environment(\.filesGoToFolder) private var goTo
    @ScaledMetric(relativeTo: .subheadline) private var maxPart: CGFloat = 168

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 0) {
                ForEach(Array(path.enumerated()), id: \.element.id) { i, c in
                    if i > 0 {
                        Image(systemName: "chevron.forward").font(.caption2.weight(.bold)).foregroundStyle(FilesTokens.ink3).accessibilityHidden(true)
                    }
                    if i == path.count - 1 {
                        HStack(spacing: 5) {
                            Image(systemName: "folder.fill").foregroundStyle(Iris.text)
                            Text(c.name).lineLimit(1)
                        }
                        .fontWeight(.semibold).foregroundStyle(FilesTokens.ink)
                        .padding(.horizontal, 6).frame(minHeight: AppleDevice.isMac ? 22 : 36)
                        .accessibilityLabel(t("ios.files.crumb.current", "{name}, current folder", ["name": c.name]))
                    } else {
                        Button { goTo?(c) } label: {
                            HStack(spacing: 5) {
                                if c.id == 1 { Image(systemName: "externaldrive") }
                                Text(c.name).lineLimit(1).truncationMode(.middle)
                            }
                            .frame(maxWidth: maxPart)
                        }
                        .buttonStyle(CrumbStyle())
                        .accessibilityLabel(t("ios.files.crumb.go", "Go to folder {name}", ["name": c.name]))
                    }
                }
            }
            .padding(.horizontal, 10)
        }
        .scrollIndicators(.hidden)
        .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
        .defaultScrollAnchor(.trailing, for: .initialOffset)
        .font(.subheadline.weight(.medium))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(t("ios.files.crumb.path", "Folder path"))
    }
}

private struct CrumbStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .foregroundStyle(configuration.isPressed ? FilesTokens.ink : FilesTokens.ink2)
            .padding(.horizontal, 6)
            .frame(minHeight: AppleDevice.isMac ? 22 : 36)
            .background(configuration.isPressed ? FilesTokens.surface2 : .clear, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            .contentShape(Rectangle().inset(by: -4))
            .scaleEffect(configuration.isPressed ? 0.96 : 1)
            .animation(.spring(duration: 0.25), value: configuration.isPressed)
    }
}

/// What another OwnWing app does with a folder: a read-only one only reads here, Photos' Photos shows
/// changes, another app's keeps its name and place (the web's `AppNote`).
struct AppNote: View {
    let app: String
    let readonly: Bool
    var body: some View {
        let photos = app == "photos"
        let (icon, lead, text) = readonly
            ? ("lock.fill", t("ios.files.note.managed_lead", "Managed by its app."), t("ios.files.note.managed", "Open and download these files here; the app keeps them in order, so they change only in the app."))
            : photos
                ? ("photo.on.rectangle", t("ios.files.note.photos_lead", "The Photos library."), t("ios.files.note.photos", "Changes here show in Photos too."))
                : ("square.grid.2x2", t("ios.files.note.app_lead", "An app's folder."), t("ios.files.note.app", "Changes here show in its app too; the folder keeps its name and place."))
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            Image(systemName: icon).foregroundStyle(Iris.text)
            (Text(lead).fontWeight(.semibold).foregroundStyle(FilesTokens.ink) + Text(" " + text))
                .foregroundStyle(FilesTokens.ink2)
        }
        .font(.subheadline)
        .padding(.horizontal, 14).padding(.vertical, 11)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Iris.soft, in: RoundedRectangle(cornerRadius: FilesTokens.rControl, style: .continuous))
    }
}

// MARK: navigation inside a stack

private struct PushKey: EnvironmentKey { static let defaultValue: ((FilesRoute) -> Void)? = nil }
private struct GoToFolderKey: EnvironmentKey { static let defaultValue: ((FilesCrumb) -> Void)? = nil }

extension EnvironmentValues {
    /// Pushes a page onto the stack this view is in.
    var filesPush: ((FilesRoute) -> Void)? {
        get { self[PushKey.self] }
        set { self[PushKey.self] = newValue }
    }
    /// Lands on a folder of the path: back down the stack when it is there, else pushed.
    var filesGoToFolder: ((FilesCrumb) -> Void)? {
        get { self[GoToFolderKey.self] }
        set { self[GoToFolderKey.self] = newValue }
    }
}

// MARK: the Mac's list

extension View {
    /// On the Mac, a list row's separator starts under its text (Finder's, Mail's); the iPhone keeps the system's.
    @ViewBuilder func macSeparatorAtText() -> some View {
        #if os(macOS)
        alignmentGuide(.listRowSeparatorLeading) { $0[.leading] }
        #else
        self
        #endif
    }

    /// A list on the shell: the iPhone's groups float on it; the Mac's list keeps its own background (Finder's).
    @ViewBuilder func macListBackground() -> some View {
        #if os(macOS)
        self
        #else
        scrollContentBackground(.hidden)
        #endif
    }
}

/// A list's section whose header only the iPhone draws: the Mac's list starts with its first row (its path, count
/// and notes sit in bars around it).
struct PhoneHeaderSection<Content: View, Header: View>: View {
    @ViewBuilder let content: Content
    @ViewBuilder let header: Header
    var body: some View {
        #if os(macOS)
        Section { content }
        #else
        Section { content } header: { header }
        #endif
    }
}

/// A sheet's sections: the iPhone's list, the Mac's grouped form.
struct SheetList<Content: View>: View {
    @ViewBuilder let content: Content
    var body: some View {
        #if os(macOS)
        Form { content }.formStyle(.grouped)
        #else
        List { content }
        #endif
    }
}

/// How a list of items shows on the Mac: Finder's list view (a `Table`: Name, Modified, Size, Kind, and Where outside a
/// folder), its headings sorting it when the place sorts (a folder, Starred), or the Mac's list (search, whose hits
/// carry a passage).
enum FilesMacLayout {
    case table(sortable: Bool, showWhere: Bool, trash: Bool = false)
    case list
}

/// A list of items: the iPhone's inset grouped list; on the Mac, Finder's list view or list (full width, no cards),
/// selected the system's way (a click picks, ⌘ and ⇧ add, a double-click or Return opens, the context menu acts on
/// the picked ones, Delete trashes them).
struct FilesList<Content: View>: View {
    @Binding var selection: FilesSelection
    let items: [FilesNode]
    var showInFolder = false
    var mac: FilesMacLayout = .list
    let open: (FilesNode) -> Void
    /// Delete on the Mac (the trash: delete for good)
    var delete: (([FilesNode]) -> Void)? = nil
    @ViewBuilder let content: Content

    var body: some View {
        #if os(macOS)
        Group {
            switch mac {
            case .table(let sortable, let showWhere, let trash):
                FilesTable(selection: $selection, items: items, sortable: sortable, showWhere: showWhere, trash: trash)
            case .list:
                List(selection: $selection.ids) { content }
                    .listStyle(.inset)
            }
        }
        .contextMenu(forSelectionType: Int.self) { ids in
            let picked = items.filter { ids.contains($0.id) }
            if !picked.isEmpty { NodeMenu(nodes: picked, list: items, showInFolder: showInFolder) }
        } primaryAction: { ids in
            if ids.count == 1, let n = items.first(where: { ids.contains($0.id) }) { open(n) }
        }
        .onDeleteCommand {
            let picked = items.filter { selection.ids.contains($0.id) }
            if !picked.isEmpty { delete?(picked) }
        }
        #else
        GroupedList { content }
        #endif
    }
}

#if os(macOS)
/// Finder's list view: resizable columns with noun headings, alternating rows, the selection kept; a sortable place's
/// headings sort it (click one, again to reverse) through the same preference as its sort menu (`files.sort`).
struct FilesTable: View {
    @Binding var selection: FilesSelection
    let items: [FilesNode]
    let sortable: Bool
    let showWhere: Bool
    var trash = false
    @AppStorage("files.sort") private var sortRaw = FilesSort.name.rawValue
    @AppStorage("files.sort.desc") private var desc = false

    var order: Binding<[KeyPathComparator<FilesNode>]> {
        Binding {
            let o: SortOrder = desc ? .reverse : .forward
            switch FilesSort(rawValue: sortRaw) ?? .name {
            case .name: return [KeyPathComparator(\FilesNode.name, order: o)]
            case .modified: return [KeyPathComparator(\FilesNode.mtime, order: o)]
            case .size: return [KeyPathComparator(\FilesNode.size, order: o)]
            case .kind: return [KeyPathComparator(\FilesNode.mime, order: o)]
            }
        } set: { cs in
            guard let c = cs.first else { return }
            let key: FilesSort = c.keyPath == \FilesNode.mtime ? .modified : c.keyPath == \FilesNode.size ? .size : c.keyPath == \FilesNode.mime ? .kind : .name
            sortRaw = key.rawValue
            desc = c.order == .reverse
        }
    }

    var body: some View {
        Group {
            if sortable {
                Table(of: FilesNode.self, selection: $selection.ids, sortOrder: order) {
                    TableColumn(t("ios.files.sort.name", "Name"), sortUsing: KeyPathComparator(\FilesNode.name)) { n in name(n) }
                        .width(min: 160, ideal: 320)
                    TableColumn(t("ios.files.sort.modified", "Modified"), sortUsing: KeyPathComparator(\FilesNode.mtime)) { n in date(n) }
                        .width(min: 90, ideal: 150)
                    TableColumn(t("ios.files.sort.size", "Size"), sortUsing: KeyPathComparator(\FilesNode.size)) { n in size(n) }
                        .width(min: 60, ideal: 80)
                    TableColumn(t("ios.files.sort.kind", "Kind"), sortUsing: KeyPathComparator(\FilesNode.mime)) { n in kind(n) }
                        .width(min: 70, ideal: 110)
                    if showWhere {
                        TableColumn(t("ios.files.sheet.where", "Where")) { n in place(n) }
                            .width(min: 70, ideal: 120)
                    }
                } rows: {
                    ForEach(items) { TableRow($0) }
                }
            } else {
                Table(of: FilesNode.self, selection: $selection.ids) {
                    TableColumn(t("ios.files.sort.name", "Name")) { n in name(n) }
                        .width(min: 160, ideal: 320)
                    TableColumn(trash ? t("ios.files.info.trashed", "Trashed") : t("ios.files.sort.modified", "Modified")) { n in date(n) }
                        .width(min: 90, ideal: 150)
                    TableColumn(t("ios.files.sort.size", "Size")) { n in size(n) }
                        .width(min: 60, ideal: 80)
                    TableColumn(t("ios.files.sort.kind", "Kind")) { n in kind(n) }
                        .width(min: 70, ideal: 110)
                    TableColumn(t("ios.files.sheet.where", "Where")) { n in place(n) }
                        .width(min: 70, ideal: 120)
                } rows: {
                    ForEach(items) { TableRow($0) }
                }
            }
        }
        .tableStyle(.inset)
        .alternatingRowBackgrounds(.enabled)
    }

    func name(_ n: FilesNode) -> some View {
        HStack(spacing: 6) {
            Glyph(node: n, size: 18)
            Text(n.name).lineLimit(1).truncationMode(.middle)
            if n.starred { Image(systemName: "star.fill").font(.caption2).foregroundStyle(Color(oklch: 0.78, 0.15, 85)).accessibilityLabel(t("ios.files.row.starred", "Starred")) }
            if (n.readonly && n.parent == 1) || n.vault { Image(systemName: "lock.fill").font(.caption2).foregroundStyle(.secondary) }
            if !n.sensitive.isEmpty { SensitiveMark(codes: n.sensitive) }
            ForEach(n.tags.prefix(2), id: \.self) { tg in
                Text(tg).font(.caption2.weight(.semibold)).foregroundStyle(Iris.text).lineLimit(1)
                    .padding(.horizontal, 6).padding(.vertical, 1).background(Iris.soft, in: Capsule())
            }
        }
    }

    func date(_ n: FilesNode) -> some View {
        Text(FilesFormat.when(trash ? (n.trashedDate ?? n.modified) : n.modified)).foregroundStyle(.secondary).lineLimit(1)
    }

    func size(_ n: FilesNode) -> some View {
        Text(n.folder ? "--" : FilesFormat.bytes(n.size)).foregroundStyle(.secondary).monospacedDigit().lineLimit(1)
    }

    func kind(_ n: FilesNode) -> some View {
        Text(n.folder ? t("ios.files.info.folder", "Folder") : n.kind.single).foregroundStyle(.secondary).lineLimit(1)
    }

    func place(_ n: FilesNode) -> some View {
        Text(FilesRules.whereLabel(n) ?? "").foregroundStyle(.secondary).lineLimit(1)
    }
}
#endif

/// Finder's bar along the window's bottom edge: the folder's path (every parent a click away) and what it holds.
struct FilesPathBar: View {
    var path: [FilesCrumb] = []
    let summary: String

    var body: some View {
        HStack(spacing: 8) {
            if path.count > 1 { FolderCrumbs(path: path) }
            Spacer(minLength: 8)
            Text(summary).font(.caption).foregroundStyle(FilesTokens.ink3).lineLimit(1).fixedSize()
        }
        .padding(.horizontal, path.count > 1 ? 10 : 20)
        .frame(height: 28)
        .frame(maxWidth: .infinity)
        .background(.bar)
        .overlay(alignment: .top) { Divider() }
    }
}
