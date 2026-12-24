import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore

/// Library: every photo and video, newest first.
struct LibraryScreen: View {
    @Environment(PhotosModel.self) private var model
    /// Personal, Family or Both (the web's library switch; this device's choice)
    @AppStorage("photos.space") private var spaceRaw = LibrarySpace.personal.rawValue
    var body: some View {
        let space = model.inFamily ? (LibrarySpace(rawValue: spaceRaw) ?? .personal) : .personal
        PhotoListScreen(query: space == .personal ? .library : .space(space), title: t("ios.photos.library", "Library"),
                        emptyText: space == .family ? t("ios.photos.family.empty", "The family library is empty. Select photos in your library and choose Move to the family library, or let your phone's backup add them (Settings › Family library).") : t("ios.photos.no_photos_yet_turn_on", "No photos yet. Turn on Backup on your iPhone, or add some to your library folder, and they appear here."),
                        freeUp: space == .personal) {
            PageHead(t("ios.photos.library", "Library"), note: space == .family ? t("ios.photos.family.note", "Everyone in the family sees these photos and can add to them.") : space == .both ? t("ios.photos.family.both_note", "Your photos and the family library's, together.") : t("ios.photos.library_note", "{photos} and videos, newest first. Pinch or use the views to change the size.", ["photos": PhotosFormat.count(model.status?.photos ?? 0, "photo")])) {
                if model.inFamily { SpacePicker(space: $spaceRaw) }
            }
        }
        .id(space)
    }
}

/// Favorites, Videos, Live Photos, Archive, Private, Pets, Trash.
struct CollectionScreen: View {
    let collection: PhotosCollection
    @Environment(PhotosModel.self) private var model
    @AppStorage(PhotosPrefs.trashDaysKey) private var trashDays = 30
    @State private var confirmEmpty = false

    var body: some View {
        PhotoListScreen(query: collection.query, title: collection.title, emptyText: collection.emptyText, trash: collection == .trash) {
            PageHead(collection.title, note: collection.note(trashDays: trashDays)) {
                if collection == .trash {
                    Button(role: .destructive) { confirmEmpty = true } label: { Label(t("ios.photos.empty_the_trash", "Empty the trash"), systemImage: "trash") }
                        .buttonStyle(.photos(.danger, compact: true))
                }
            }
        }
        .confirmationDialog(t("ios.photos.delete_everything_in_the_trash", "Delete everything in the trash for good?"), isPresented: $confirmEmpty, titleVisibility: .visible) {
            Button(t("ios.photos.delete_for_good", "Delete for good"), role: .destructive) { Task { await model.emptyTrash() } }
        } message: {
            Text(t("ios.photos.the_files_are_removed_from", "The files are removed from your server. This can't be undone."))
        }
    }
}

/// One page in More: its icon, its name, a short note, a count, the chevron.
struct MoreRow: View {
    let entry: MoreScreen.Entry
    var body: some View {
        HStack(spacing: 14) {
            IconChip(entry.symbol)
            VStack(alignment: .leading, spacing: 1) {
                Text(entry.title).font(.callout.weight(.semibold)).foregroundStyle(Palette.label)
                if let n = entry.note { Text(n).font(.footnote).foregroundStyle(Palette.label2) }
            }
            Spacer(minLength: 8)
            if entry.badge > 0 {
                Text(entry.badge > 999 ? "999+" : PhotosFormat.number(entry.badge))
                    .font(.subheadline).monospacedDigit()
                    .foregroundStyle(Brand.ink2)
            }
            Image(systemName: "chevron.forward").font(.system(size: 13, weight: .semibold)).foregroundStyle(Palette.label2)
        }
        .frame(minHeight: 56)
        .contentShape(Rectangle())
    }
}

/// The web's More sheet, as a page: every other place in Photos, in the same groups (shell.tsx
/// MORE_GROUPS). Only places: Settings and Sign out are in the account menu, light or dark in Your
/// OwnWing account, the accent in Settings › Appearance.
struct MoreScreen: View {
    @Environment(PhotosModel.self) private var model

    struct Entry: Identifiable {
        let title: String
        let symbol: String
        let route: PhotosRoute
        var note: String? = nil
        var badge: Int = 0
        var id: String { title }
    }
    struct Category: Identifiable {
        /// nil: a group of one, shown without a heading (Backup)
        let title: String?
        let entries: [Entry]
        var id: String { title ?? entries.first?.title ?? "" }
    }

    /// The pages, grouped by what you came to do (like iOS Settings): your photos, finding them by
    /// where and what, tidying up, and this iPhone's backup. People is a tab of its own.
    var groups: [Category] {
        var all: [Category] = [
            Category(title: t("ios.photos.library", "Library"), entries: [
                Entry(title: t("ios.photos.favorites", "Favorites"), symbol: "heart", route: .collection(.favorites)),
                Entry(title: t("ios.photos.albums", "Albums"), symbol: "rectangle.stack", route: .albums),
                Entry(title: t("ios.photos.folders", "Folders"), symbol: "folder", route: .folder(path: "", name: t("ios.photos.folders", "Folders")), note: t("ios.photos.as_on_your_server", "As on your server")),
                Entry(title: t("ios.photos.videos", "Videos"), symbol: "film", route: .collection(.videos)),
                Entry(title: t("ios.photos.live_photos", "Live Photos"), symbol: "livephoto", route: .collection(.live)),
                Entry(title: t("ios.photos.private", "Private"), symbol: "lock", route: .collection(.private), note: t("ios.photos.hidden_from_the_library", "Hidden from the library")),
            ]),
            Category(title: t("ios.photos.discover", "Discover"), entries: [
                Entry(title: t("ios.photos.places", "Places"), symbol: "map", route: .places),
                Entry(title: t("ios.photos.pets", "Pets"), symbol: "pawprint", route: .collection(.pets)),
            ]),
            Category(title: t("ios.photos.tidy_up", "Tidy up"), entries: [
                Entry(title: t("ios.photos.desk", "Desk"), symbol: "tray.full", route: .desk, note: t("ios.photos.sort_what_s_new", "Sort what's new")),
                Entry(title: t("ios.photos.similar", "Similar"), symbol: "square.on.square", route: .similar, note: t("ios.photos.near_duplicates", "Near-duplicates")),
                Entry(title: t("ios.photos.archive", "Archive"), symbol: "archivebox", route: .collection(.archive)),
                Entry(title: t("ios.photos.trash", "Trash"), symbol: "trash", route: .collection(.trash), badge: model.status?.trashed ?? 0),
            ]),
        ]
        all.append(
            Category(title: nil, entries: [
                Entry(title: t("ios.photos.backup", "Backup"), symbol: "arrow.up.circle", route: .backup,
                      note: PhotosBackup.shared.settings.enabled ? BackupText.status(PhotosBackup.shared.counts, gate: PhotosBackup.shared.gate, running: PhotosBackup.shared.running, lastBackup: PhotosBackup.shared.lastBackup).title : t("ios.photos.keep_photos_on_server", "Keep this iPhone's photos on your server"),
                      badge: PhotosBackup.shared.settings.enabled ? PhotosBackup.shared.counts.pending : 0),
            ]))
        return all
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                PageHead(t("ios.photos.more", "More"))
                ForEach(groups) { g in
                    VStack(alignment: .leading, spacing: 8) {
                        if let title = g.title {
                            Text(title).typeface(.label).foregroundStyle(Brand.ink2)
                                .accessibilityAddTraits(.isHeader)
                        }
                        VStack(spacing: 0) {
                            ForEach(Array(g.entries.enumerated()), id: \.element.id) { i, e in
                                if i > 0 { Rectangle().fill(Brand.line).frame(height: 1).padding(.leading, 48) }
                                NavigationLink(value: e.route) { MoreRow(entry: e) }
                                    .buttonStyle(.plain)
                            }
                        }
                    }
                    .padding(.horizontal, Metrics.gutter)
                }
            }
            .padding(.bottom, 100)
        }
        .names(page: t("ios.photos.more", "More"))
        .photosPage()
    }
}

/// The accent dots (Settings › Appearance).
struct AccentSwatches: View {
    @Binding var selection: String
    var size: CGFloat = 32
    @Environment(\.photos) private var style
    var body: some View {
        // the dots share the width; each is at most `size`
        HStack(spacing: 0) {
            ForEach(PhotosAccent.allCases) { a in
                Button {
                    Haptics.selection()
                    withAnimation(style.spring) { selection = a.rawValue }
                } label: {
                    ZStack {
                        Circle().fill(a.room.piece).frame(width: size, height: size)
                        if selection == a.rawValue {
                            Circle().strokeBorder(Palette.label, lineWidth: 2).frame(width: size + 6, height: size + 6)
                            Image(systemName: "checkmark").font(.system(size: size * 0.36, weight: .heavy)).foregroundStyle(Brand.night)
                        }
                    }
                    .frame(width: size + 6, height: size + 6)
                    .frame(maxWidth: .infinity)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(a.label)
                .accessibilityAddTraits(selection == a.rawValue ? .isSelected : [])
            }
        }
    }
}
