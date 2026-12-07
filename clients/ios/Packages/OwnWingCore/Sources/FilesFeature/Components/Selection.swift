import SwiftUI
import OwnWingCore
import OwnWingUI
import FilesCore

/// Select mode of a list or grid (the web's selection, Edit-style like Apple's Files): Select in the
/// top bar, a circle on every item, then the web's selection bar as the bottom toolbar (Files.tsx
/// `SelectionBar`): Download, Move, Star or Unstar, Trash; in the trash Restore and Delete for good.
/// "Make a copy in…" and Details (one item) are in its "…", as in the web's menu for a selection.
struct FilesSelection: Equatable {
    var on = false
    var ids: Set<Int> = []

    func has(_ n: FilesNode) -> Bool { ids.contains(n.id) }

    mutating func toggle(_ n: FilesNode) {
        if ids.contains(n.id) { ids.remove(n.id) } else { ids.insert(n.id) }
    }

    /// The page title while selecting: "2 selected" (the web's `files.selection.count`).
    func title(else other: String) -> String {
        on ? t("ios.files.select.count", "{count, plural, one {# selected} other {# selected}}", ["count": ids.count]) : other
    }
}

/// "Select", in a page's top bar or first in its menu.
struct FilesSelectButton: View {
    @Binding var selection: FilesSelection
    var inMenu = false
    var body: some View {
        let title = t("ios.files.select", "Select" /* verb: choose several items */)
        if inMenu {
            Button(title, systemImage: "checkmark.circle", action: start)
        } else {
            Button(title, action: start)
        }
    }

    func start() {
        Haptics.selection()
        withAnimation(.snappy(duration: 0.25)) { selection = FilesSelection(on: true) }
    }
}

/// The round check before an item while selecting.
struct SelectCheck: View {
    let on: Bool
    var body: some View {
        Image(systemName: on ? "checkmark.circle.fill" : "circle")
            .font(.system(size: Metrics.type(22), weight: .regular))
            .symbolRenderingMode(.palette)
            .foregroundStyle(on ? Iris.ink : FilesTokens.ink3, on ? Iris.accent : FilesTokens.ink3)
            .contentTransition(.symbolEffect(.replace))
            .accessibilityHidden(true)
    }
}

/// An item of a list: a tap opens it, or (while selecting) picks it; its long press and swipes are
/// for one item, so they rest while selecting.
struct SelectableRow<Trailing: View, Leading: View>: View {
    let node: FilesNode
    let list: [FilesNode]
    @Binding var selection: FilesSelection
    var showWhere = false
    let open: () -> Void
    let trailing: Trailing
    let leading: Leading

    init(node: FilesNode, list: [FilesNode], selection: Binding<FilesSelection>, showWhere: Bool = false, open: @escaping () -> Void,
         @ViewBuilder trailing: () -> Trailing = { EmptyView() }, @ViewBuilder leading: () -> Leading = { EmptyView() }) {
        self.node = node
        self.list = list
        _selection = selection
        self.showWhere = showWhere
        self.open = open
        self.trailing = trailing()
        self.leading = leading()
    }

    var body: some View {
        #if os(macOS)
        // the Mac's list row: picked by the list's own selection, opened and acted on through `FilesList`
        NodeRow(node: node, showWhere: showWhere)
            .tag(node.id)
            .swipeActions(edge: .trailing) { trailing }
            .swipeActions(edge: .leading) { leading }
            .listRowSeparator(.visible)
        #else
        phone
        #endif
    }

    var phone: some View {
        let on = selection.has(node)
        return Button {
            if selection.on { Haptics.selection(); selection.toggle(node) } else { open() }
        } label: {
            HStack(spacing: 12) {
                if selection.on { SelectCheck(on: on).transition(.move(edge: .leading).combined(with: .opacity)) }
                NodeRow(node: node, showWhere: showWhere)
            }
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selection.on && on ? .isSelected : [])
        .modifier(ItemMenu(enabled: !selection.on) { NodeMenu(nodes: [node], list: list, showInFolder: showWhere) })
        .swipeActions(edge: .trailing) { if !selection.on { trailing } }
        .swipeActions(edge: .leading) { if !selection.on { leading } }
        .listRowBackground(on ? Iris.soft : FilesTokens.surface)
    }
}

/// A grid card: the same, with its circle in the corner and a ring when picked.
struct SelectableCard: View {
    let node: FilesNode
    let list: [FilesNode]
    @Binding var selection: FilesSelection
    let open: () -> Void
    /// the Mac's pointer over the card: Finder's quiet highlight
    @State private var hovering = false

    var body: some View {
        let on = selection.has(node)
        let r: CGFloat = AppleDevice.isMac ? 10 : 20
        Button {
            if selection.on { Haptics.selection(); selection.toggle(node) } else { open() }
        } label: {
            NodeCard(node: node)
                .background {
                    if AppleDevice.isMac, hovering || on { RoundedRectangle(cornerRadius: r, style: .continuous).fill(on ? Iris.soft : FilesTokens.surface2) }
                }
                .overlay {
                    if on { RoundedRectangle(cornerRadius: r, style: .continuous).strokeBorder(Iris.accent, lineWidth: AppleDevice.isMac ? 2 : 3) }
                }
                .overlay(alignment: .topLeading) {
                    if selection.on {
                        SelectCheck(on: on)
                            .background(Circle().fill(FilesTokens.surface).padding(2))
                            .padding(12)
                            .transition(.scale.combined(with: .opacity))
                    }
                }
        }
        .buttonStyle(.plain)
        .onHover { hovering = $0 }
        .accessibilityAddTraits(selection.on && on ? .isSelected : [])
        .modifier(ItemMenu(enabled: !selection.on) { NodeMenu(nodes: [node], list: list) })
    }
}

/// A long-press menu only when it is on (an empty `contextMenu` still lifts the item).
private struct ItemMenu<M: View>: ViewModifier {
    let enabled: Bool
    @ViewBuilder let menu: () -> M
    func body(content: Content) -> some View {
        if enabled { content.contextMenu { menu() } } else { content }
    }
}

extension View {
    /// Select mode's bars on a page: Select All and Done on top, the selection's actions at the
    /// bottom (the tab bar steps aside), back hidden; a picked item that leaves the list leaves the
    /// selection.
    func filesSelectMode(_ selection: Binding<FilesSelection>, items: [FilesNode], trash: Bool = false) -> some View {
        modifier(FilesSelectMode(selection: selection, items: items, trash: trash))
    }
}

struct FilesSelectMode: ViewModifier {
    @Binding var selection: FilesSelection
    let items: [FilesNode]
    let trash: Bool
    @Environment(FilesModel.self) private var model

    func body(content: Content) -> some View {
        let chosen = items.filter(selection.has)
        content
            .toolbar {
                if selection.on {
                    ToolbarItem(placement: .topBarLeading) {
                        let all = !items.isEmpty && chosen.count == items.count
                        Button(all ? t("ios.files.select.none", "Deselect all") : t("ios.files.select.all", "Select all")) {
                            Haptics.selection()
                            selection.ids = all ? [] : Set(items.map(\.id))
                        }
                    }
                    ToolbarItem(placement: .topBarTrailing) {
                        Button(t("ios.files.done", "Done")) { end() }.fontWeight(.semibold)
                    }
                    if trash { trashBar(chosen) } else { bar(chosen) }
                }
            }
            #if os(iOS)
            .toolbar(selection.on ? .hidden : .visible, for: .tabBar)
            #endif
            .navigationBarBackButtonHidden(selection.on)
            .onChange(of: items.map(\.id)) { _, ids in
                let kept = selection.ids.intersection(ids)
                if kept != selection.ids { selection.ids = kept }
            }
    }

    func end() { withAnimation(.snappy(duration: 0.25)) { selection = FilesSelection() } }

    /// does it, then leaves select mode (Star keeps it: the items stay)
    func run(_ action: @escaping () async -> Void) {
        end()
        Task { await action() }
    }

    @ToolbarContentBuilder func bar(_ chosen: [FilesNode]) -> some ToolbarContent {
        let none = chosen.isEmpty
        let free = !chosen.contains(where: FilesRules.fixed)
        let allStarred = !none && chosen.allSatisfy(\.starred)
        ToolbarItemGroup(placement: .bottomBar) {
            Button(t("ios.files.select.download", "Download"), systemImage: "arrow.down.circle") { run { await model.share(chosen) } }
                .disabled(none)
            Button(t("ios.files.select.move", "Move" /* verb */), systemImage: "folder") { end(); model.sheet = .move(chosen, copy: false) }
                .disabled(none || !free)
            Button(allStarred ? t("ios.files.swipe.unstar", "Unstar") : t("ios.files.swipe.star", "Star" /* verb */), systemImage: allStarred ? "star.slash" : "star") {
                Task { await model.star(chosen, !allStarred) }
            }
            .disabled(none)
            Menu {
                Button(t("ios.files.sheet.copy_in", "Make a copy in…"), systemImage: "doc.on.doc") { end(); model.sheet = .move(chosen, copy: true) }
                if chosen.count == 1 {
                    Button(t("ios.files.info.details", "Details"), systemImage: "info.circle") { end(); model.sheet = .info(chosen[0]) }
                }
            } label: { Image(systemName: "ellipsis") }
            .accessibilityLabel(t("ios.files.select.more", "More"))
            .disabled(none)
        }
        ToolbarSpacer(.flexible, placement: .bottomBar)
        ToolbarItem(placement: .bottomBar) {
            Button(t("ios.files.swipe.trash", "Trash" /* verb */), systemImage: "trash", role: .destructive) { run { await model.moveToTrash(chosen) } }
                .tint(FilesTokens.danger)
                .disabled(none || !free)
        }
    }

    @ToolbarContentBuilder func trashBar(_ chosen: [FilesNode]) -> some ToolbarContent {
        ToolbarItem(placement: .bottomBar) {
            Button(t("ios.files.menu.restore", "Restore")) { run { await model.restore(chosen) } }
                .disabled(chosen.isEmpty)
        }
        ToolbarSpacer(.flexible, placement: .bottomBar)
        ToolbarItem(placement: .bottomBar) {
            Button(t("ios.files.confirm.purge_action", "Delete for good"), role: .destructive) { let c = chosen; end(); model.askPurge(c) }
                .tint(FilesTokens.danger)
                .disabled(chosen.isEmpty)
        }
    }
}

#if DEBUG
extension FilesSelection {
    /// files/select, files/select-grid, files/select-trash, files/search-select: select mode on that
    /// page (`FilesModel.devSelect`) with its first two items picked
    @MainActor static func dev(_ items: [FilesNode], at place: String) -> FilesSelection? {
        guard FilesModel.devSelect == place, items.count >= 2 else { return nil }
        return FilesSelection(on: true, ids: Set(items.prefix(2).map(\.id)))
    }
}
#endif
