import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore

/// What a selection can do (Grid.tsx/PhotoList.tsx): the common ones as buttons, the rest in a
/// menu. Trash shows Restore; the Desk's To review adds File as…; an album adds Remove.
struct SelectionBar: View {
    let items: [TimelineItem]
    var trash = false
    var fileAs = false
    var albumID: Int64?
    @Binding var selection: Set<UInt32>
    @Binding var selecting: Bool
    @Environment(PhotosModel.self) private var model
    @Environment(PhotosActions.self) private var actions
    @Environment(\.photos) private var style

    var ids: [UInt32] { items.map(\.id).filter(selection.contains) }
    var chosen: [TimelineItem] { items.filter { selection.contains($0.id) } }

    var body: some View {
        #if os(macOS)
        // the Mac: one bar along the window's bottom edge, the count first, the actions as push buttons
        HStack(spacing: 8) {
            title.font(.headline)
            selectAll.buttonStyle(.link)
            Spacer(minLength: 12)
            actionButtons.disabled(selection.isEmpty)
        }
        .modifier(BarPlacement())
        #else
        VStack(spacing: 10) {
            HStack {
                title.font(.system(size: 15, weight: .semibold))
                Spacer()
                selectAll.font(.system(size: 14, weight: .semibold))
            }
            HStack(spacing: 0) { actionButtons }
                .disabled(selection.isEmpty)
        }
        .modifier(BarPlacement())
        #endif
    }

    var title: Text {
        Text(selection.isEmpty ? t("ios.photos.select_photos", "Select photos") : t("ios.photos.n_selected", "{n} selected", ["n": selection.count]))
    }

    var selectAll: some View {
        Button(selection.count == items.count ? t("ios.photos.select_none", "Select none") : t("ios.photos.select_all", "Select all")) {
            withAnimation(style.spring) { selection = selection.count == items.count ? [] : Set(items.map(\.id)) }
        }
    }

    @ViewBuilder var actionButtons: some View {
        if trash {
            bar(t("ios.photos.restore", "Restore"), "arrow.uturn.backward") { Task { await model.restore(ids); done() } }
        } else {
            let allFav = !chosen.isEmpty && chosen.allSatisfy(\.isFavorite)
            bar(allFav ? t("ios.photos.unfavorite", "Unfavorite") : t("ios.photos.favorite", "Favorite"), allFav ? "heart.slash" : "heart") { Task { await model.favorite(ids, !allFav); done() } }
            if fileAs { bar(t("ios.photos.file_as_short", "File as"), "tray.and.arrow.down") { actions.open(.fileAs(ids), then: done) } }
            else { bar(t("ios.photos.album", "Album"), "rectangle.stack.badge.plus") { actions.open(.album(ids), then: done) } }
            bar(t("ios.photos.share_2", "Share"), "square.and.arrow.up") { Task { await actions.shareFiles(ids, model: model) } }
            bar(t("ios.photos.trash", "Trash"), "trash", role: .destructive) { actions.trash(ids, then: done) }
            Menu { more } label: { item(t("ios.photos.more", "More"), "ellipsis.circle") }
                .disabled(selection.isEmpty)
                #if os(macOS)
                .fixedSize()
                #endif
        }
    }

    /// The iPhone's floating glass panel; on the Mac a bar along the window's bottom edge (§ 11: no floating bars).
    private struct BarPlacement: ViewModifier {
        func body(content: Content) -> some View {
            #if os(macOS)
            content
                .padding(.horizontal, Metrics.gutter).padding(.vertical, 8)
                .frame(maxWidth: .infinity)
                .background(.bar)
                .overlay(alignment: .top) { Divider() }
            #else
            content
                .padding(.horizontal, 16).padding(.vertical, 12)
                .glassEffect(.regular, in: RoundedRectangle(cornerRadius: PhotosTokens.rSheet, style: .continuous))
                .padding(.horizontal, 12).padding(.bottom, 6)
            #endif
        }
    }

    var devFamily: Bool {
        #if DEBUG
        ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"]?.hasSuffix("/select-family") == true
        #else
        false
        #endif
    }

    @ViewBuilder var more: some View {
        Button { Task { await actions.saveToPhotos(ids, model: model); done() } } label: { Label(t("ios.photos.save_to_photos", "Save to Photos"), systemImage: "photo.badge.plus") }
        Button { actions.open(.share(ids: ids, albumID: nil, title: ""), then: done) } label: { Label(t("ios.photos.share_link", "Share link"), systemImage: "link") }
        if fileAs { Button { actions.open(.album(ids), then: done) } label: { Label(t("ios.photos.add_to_an_album", "Add to an album"), systemImage: "rectangle.stack.badge.plus") } }
        if let albumID {
            Button(role: .destructive) {
                Task {
                    _ = try? await model.api.removeFromAlbum(albumID, ids)
                    model.changed()
                    model.toaster.show(t("ios.photos.removed_from_album", "{photos} removed from the album", ["photos": PhotosFormat.count(ids.count, "photo")]))
                    done()
                }
            } label: { Label(t("ios.photos.remove_from_the_album", "Remove from the album"), systemImage: "rectangle.stack.badge.minus") }
        }
        if model.inFamily || devFamily {
            if ids.allSatisfy(FamilyID.isFamily) {
                Button { actions.moveFamily(ids, to: .personal, then: done) } label: { Label(t("ios.photos.family.to_mine", "Move to my library"), systemImage: "person.2.fill") }
            } else {
                Button { actions.moveFamily(ids, to: .family, then: done) } label: { Label(t("ios.photos.family.to_family", "Move to the family library"), systemImage: "person.2") }
            }
        }
        Divider()
        Button { actions.open(.move(ids), then: done) } label: { Label(t("ios.photos.move_to_a_folder", "Move to a folder"), systemImage: "folder") }
        Button { actions.open(.date(ids), then: done) } label: { Label(t("ios.photos.dates", "Dates"), systemImage: "calendar") }
        Button { actions.open(.place(ids), then: done) } label: { Label(t("ios.photos.place", "Place"), systemImage: "mappin.and.ellipse") }
        Button { actions.open(.caption(ids), then: done) } label: { Label(t("ios.photos.caption", "Caption"), systemImage: "text.quote") }
        if !fileAs { Button { actions.open(.fileAs(ids), then: done) } label: { Label(t("ios.photos.file_as", "File as…"), systemImage: "tray.and.arrow.down") } }
        Divider()
        let allArchived = !chosen.isEmpty && chosen.allSatisfy(\.isArchived)
        Button { Task { await model.archive(ids, !allArchived); done() } } label: { Label(allArchived ? t("ios.photos.back_to_library", "Back to the library") : t("ios.photos.archive", "Archive"), systemImage: "archivebox") }
        let allPrivate = !chosen.isEmpty && chosen.allSatisfy(\.isPrivate)
        Button { Task { await model.setPrivate(ids, !allPrivate); done() } } label: { Label(allPrivate ? t("ios.photos.not_private", "Not private") : t("ios.photos.make_private", "Make private"), systemImage: allPrivate ? "lock.open" : "lock") }
    }

    @ViewBuilder func bar(_ title: String, _ symbol: String, role: ButtonRole? = nil, _ action: @escaping () -> Void) -> some View {
        #if os(macOS)
        Button(role: role, action: action) { item(title, symbol) }
            .buttonStyle(.bordered)
        #else
        Button(role: role, action: action) { item(title, symbol) }
            .foregroundStyle(role == .destructive ? PhotosTokens.danger : PhotosTokens.ink)
        #endif
    }

    @ViewBuilder func item(_ title: String, _ symbol: String) -> some View {
        #if os(macOS)
        Label(title, systemImage: symbol)
        #else
        phoneItem(title, symbol)
        #endif
    }

    func phoneItem(_ title: String, _ symbol: String) -> some View {
        VStack(spacing: 4) {
            Image(systemName: symbol).font(.system(size: Metrics.type(19), weight: .medium)).frame(height: 24)
            Text(title).font(.system(size: Metrics.type(11), weight: .medium))
        }
        .frame(maxWidth: .infinity)
        .contentShape(Rectangle())
    }

    func done() {
        withAnimation(style.spring) { selection.removeAll(); selecting = false }
    }
}
