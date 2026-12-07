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

/// One page in More: a coloured icon tile, its name, a short note, a count, the chevron.
struct MoreRow: View {
    let entry: MoreScreen.Entry
    var body: some View {
        HStack(spacing: 14) {
            Image(systemName: entry.symbol)
                .font(.system(size: Metrics.type(15), weight: .semibold))
                .foregroundStyle(.white)
                .frame(width: 30, height: 30)
                .background(entry.tint.gradient, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            VStack(alignment: .leading, spacing: 1) {
                Text(entry.title).font(.system(size: Metrics.type(16), weight: .medium)).foregroundStyle(PhotosTokens.ink)
                if let n = entry.note { Text(n).font(.system(size: Metrics.type(12))).foregroundStyle(PhotosTokens.ink3) }
            }
            Spacer(minLength: 8)
            if entry.badge > 0 {
                Text(entry.badge > 999 ? "999+" : PhotosFormat.number(entry.badge))
                    .font(.system(size: Metrics.type(13), weight: .semibold)).monospacedDigit()
                    .foregroundStyle(PhotosTokens.ink3)
            }
            Image(systemName: "chevron.forward").font(.system(size: Metrics.type(13), weight: .semibold)).foregroundStyle(PhotosTokens.ink3.opacity(0.7))
        }
        .padding(.horizontal, 14)
        .frame(minHeight: 54)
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
        let tint: Color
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
                Entry(title: t("ios.photos.favorites", "Favorites"), symbol: "heart.fill", tint: Color(red: 1, green: 0.27, blue: 0.4), route: .collection(.favorites)),
                Entry(title: t("ios.photos.albums", "Albums"), symbol: "rectangle.stack.fill", tint: Color(red: 1, green: 0.62, blue: 0.04), route: .albums),
                Entry(title: t("ios.photos.folders", "Folders"), symbol: "folder.fill", tint: Color(red: 0.2, green: 0.55, blue: 1), route: .folder(path: "", name: t("ios.photos.folders", "Folders")), note: t("ios.photos.as_on_your_server", "As on your server")),
                Entry(title: t("ios.photos.videos", "Videos"), symbol: "film.fill", tint: Color(red: 0.55, green: 0.36, blue: 0.96), route: .collection(.videos)),
                Entry(title: t("ios.photos.live_photos", "Live Photos"), symbol: "livephoto", tint: Color(red: 0.95, green: 0.72, blue: 0.1), route: .collection(.live)),
                Entry(title: t("ios.photos.private", "Private"), symbol: "lock.fill", tint: Color(red: 0.42, green: 0.44, blue: 0.5), route: .collection(.private), note: t("ios.photos.hidden_from_the_library", "Hidden from the library")),
            ]),
            Category(title: t("ios.photos.discover", "Discover"), entries: [
                Entry(title: t("ios.photos.places", "Places"), symbol: "map.fill", tint: Color(red: 0.2, green: 0.74, blue: 0.4), route: .places),
                Entry(title: t("ios.photos.pets", "Pets"), symbol: "pawprint.fill", tint: Color(red: 0.96, green: 0.5, blue: 0.2), route: .collection(.pets)),
            ]),
            Category(title: t("ios.photos.tidy_up", "Tidy up"), entries: [
                Entry(title: t("ios.photos.desk", "Desk"), symbol: "tray.full.fill", tint: Color(red: 0.36, green: 0.4, blue: 0.95), route: .desk, note: t("ios.photos.sort_what_s_new", "Sort what's new")),
                Entry(title: t("ios.photos.similar", "Similar"), symbol: "square.on.square.fill", tint: Color(red: 0.1, green: 0.68, blue: 0.75), route: .similar, note: t("ios.photos.near_duplicates", "Near-duplicates")),
                Entry(title: t("ios.photos.archive", "Archive"), symbol: "archivebox.fill", tint: Color(red: 0.62, green: 0.48, blue: 0.34), route: .collection(.archive)),
                Entry(title: t("ios.photos.trash", "Trash"), symbol: "trash.fill", tint: Color(red: 0.95, green: 0.26, blue: 0.24), route: .collection(.trash), badge: model.status?.trashed ?? 0),
            ]),
        ]
        #if os(iOS)
        all.append(
            Category(title: nil, entries: [
                Entry(title: t("ios.photos.backup", "Backup"), symbol: "arrow.up.circle.fill", tint: Color(red: 0.2, green: 0.7, blue: 0.45), route: .backup,
                      note: PhotosBackup.shared.settings.enabled ? BackupText.status(PhotosBackup.shared.counts, gate: PhotosBackup.shared.gate, running: PhotosBackup.shared.running, lastBackup: PhotosBackup.shared.lastBackup).title : t("ios.photos.keep_photos_on_server", "Keep this iPhone's photos on your server"),
                      badge: PhotosBackup.shared.settings.enabled ? PhotosBackup.shared.counts.pending : 0),
            ]))
        #endif
        return all
    }

    var body: some View {
        #if os(macOS)
        // the Mac: System Settings' boxed groups, each place a row that pushes it (the tab's name is the toolbar's)
        GroupedList {
            ForEach(groups) { g in
                Section {
                    ForEach(g.entries) { e in
                        NavigationLink(value: e.route) {
                            HStack {
                                SettingLabel(e.title, subtitle: e.note) { IconChip(e.symbol, color: e.tint) }
                                if e.badge > 0 {
                                    Spacer()
                                    Text(e.badge > 999 ? "999+" : PhotosFormat.number(e.badge)).monospacedDigit().foregroundStyle(.secondary)
                                }
                            }
                        }
                    }
                } header: {
                    if let title = g.title { Text(title) }
                }
            }
        }
        .navigationTitle(t("ios.photos.more", "More"))
        #else
        phone
        #endif
    }

    var phone: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                PageHead(t("ios.photos.more", "More"))
                ForEach(groups) { g in
                    VStack(alignment: .leading, spacing: 8) {
                        if let title = g.title {
                            Text(title).font(.system(size: Metrics.type(13), weight: .semibold)).foregroundStyle(PhotosTokens.ink3)
                                .padding(.leading, 6)
                                .accessibilityAddTraits(.isHeader)
                        }
                        VStack(spacing: 0) {
                            ForEach(Array(g.entries.enumerated()), id: \.element.id) { i, e in
                                if i > 0 { Rectangle().fill(PhotosTokens.line).frame(height: 0.5).padding(.leading, 58) }
                                NavigationLink(value: e.route) { MoreRow(entry: e) }
                                    .buttonStyle(.plain)
                            }
                        }
                        .background(PhotosTokens.surface, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
                    }
                    .padding(.horizontal, Metrics.gutter)
                }
            }
            .padding(.bottom, 100)
        }
        .photosPage()
        .navigationTitle(t("ios.photos.more", "More"))
        .navigationBarTitleDisplayMode(.inline)
    }
}

/// The nine accent dots (Settings › Appearance).
struct AccentSwatches: View {
    @Binding var selection: String
    var size: CGFloat = 32
    @Environment(\.photos) private var style
    var body: some View {
        // nine dots share the width; each is at most `size`
        HStack(spacing: 0) {
            ForEach(PhotosAccent.allCases) { a in
                Button {
                    Haptics.selection()
                    withAnimation(style.spring) { selection = a.rawValue }
                } label: {
                    ZStack {
                        Circle().fill(a.accent).frame(width: size, height: size)
                        if selection == a.rawValue {
                            Circle().strokeBorder(PhotosTokens.ink, lineWidth: 2).frame(width: size + 6, height: size + 6)
                            Image(systemName: "checkmark").font(.system(size: size * 0.36, weight: .heavy)).foregroundStyle(a.ink)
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
