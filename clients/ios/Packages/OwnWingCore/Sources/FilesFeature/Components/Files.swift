import SwiftUI
import OwnWingCore
import OwnWingUI
import FilesCore

/// The small square before a name: the thumbnail (pictures, PDFs, videos) or the family's icon on
/// a soft tile of its hue; a folder in its colour, or its emoji (the web's `Glyph`).
struct Glyph: View {
    let node: FilesNode
    var size: CGFloat = 40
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

    var body: some View {
        HStack(spacing: 14) {
            Glyph(node: node, size: 40)
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 6) {
                    Text(node.name).font(.body.weight(.medium)).foregroundStyle(FilesTokens.ink).lineLimit(1).truncationMode(.middle)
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
            Spacer(minLength: 0)
        }
        .padding(.vertical, 4)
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

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ZStack {
                let hue = node.folder ? (FolderColor.hue(node.color) ?? 268) : node.kind.hue
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .fill(hue.map { $0 < 0 ? FilesTokens.surface2 : Color(light: OKLCH(0.95, 0.035, $0), dark: OKLCH(0.28, 0.05, $0)) } ?? FilesTokens.surface2)
                if let e = node.emoji, node.folder {
                    Text(e).font(.system(size: 44))
                } else {
                    Image(systemName: node.kind.symbol)
                        .font(.system(size: 36, weight: .medium))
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
                        .padding(.horizontal, 6).frame(minHeight: 36)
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
            .frame(minHeight: 36)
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

