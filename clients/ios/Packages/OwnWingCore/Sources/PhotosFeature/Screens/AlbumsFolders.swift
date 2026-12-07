import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore

/// Albums (App.tsx:318): new album, then every album as a card.
struct AlbumsScreen: View {
    @Environment(PhotosModel.self) private var model
    @State private var albums: Loadable<[Album]> = .idle
    @State private var naming = false
    @State private var newName = ""

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                PageHead(t("ios.photos.albums", "Albums"), note: t("ios.photos.albums_gather_photos_from_any", "Albums gather photos from any folder; the files stay where they are.")) {
                    Button { naming = true } label: { Label(t("ios.photos.new_album", "New album"), systemImage: "plus") }.buttonStyle(.photos(.primary, compact: true))
                }
                if let list = albums.value {
                    if list.isEmpty { PhotosEmpty(text: t("ios.photos.no_albums_yet_select_photos", "No albums yet. Select photos in the library and choose Add to an album."), symbol: "rectangle.stack") }
                    LazyVGrid(columns: [GridItem(.flexible(), spacing: 12), GridItem(.flexible(), spacing: 12)], spacing: 16) {
                        ForEach(list) { a in
                            NavigationLink(value: PhotosRoute.album(a)) {
                                VStack(alignment: .leading, spacing: 6) {
                                    Color.clear
                                        .aspectRatio(1, contentMode: .fit)
                                        .overlay {
                                            if let key = a.cover { RemoteImage(model.thumb(key, .large), headers: model.headers, maxPixel: 600, placeholder: Color(hex: a.color ?? 0x999999)) } else { PhotosTokens.tileEmpty }
                                        }
                                        .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
                                    Text(a.name).font(.system(size: Metrics.type(15), weight: .semibold)).foregroundStyle(PhotosTokens.ink).lineLimit(1)
                                    Text([a.count.map { PhotosFormat.count($0, "photo") }, a.to.map { PhotosFormat.shortDate($0) }].compactMap { $0 }.joined(separator: " · "))
                                        .font(PhotosType.meta).foregroundStyle(PhotosTokens.ink3).lineLimit(1)
                                }
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(.horizontal, Metrics.gutter)
                } else if let e = albums.error {
                    ErrorBanner(e) { Task { await load() } }.padding(.horizontal, Metrics.gutter)
                } else {
                    Skeleton(height: 220).padding(.horizontal, Metrics.gutter)
                }
                SharedAlbumsSection()
            }
            .padding(.bottom, 100)
        }
        .photosPage()
        .navigationTitle(t("ios.photos.albums", "Albums"))
        .navigationBarTitleDisplayMode(.inline)
        .task(id: model.generation) { await load() }
        .alert(t("ios.photos.new_album", "New album"), isPresented: $naming) {
            TextField(t("ios.photos.name", "Name"), text: $newName)
            Button(t("ios.photos.create", "Create")) { Task { if await model.createAlbum(newName, with: []) != nil { newName = ""; await load() } } }
            Button(t("ios.photos.cancel", "Cancel"), role: .cancel) { newName = "" }
        }
    }

    func load() async {
        if albums.value == nil { albums.start() }
        do { albums.finish(try await model.api.albums()) } catch { albums.fail(error) }
    }
}

/// One album: Share, Rename, Delete; its photos.
struct AlbumScreen: View {
    let album: Album
    @Environment(PhotosModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var renaming = false
    @State private var confirmDelete = false
    @State private var sharing = false

    var body: some View {
        PhotoListScreen(query: .album(album.id), title: name.isEmpty ? album.name : name, emptyText: t("ios.photos.this_album_is_empty_select", "This album is empty. Select photos in the library and choose Add to an album.")) {
            PageHead(name.isEmpty ? album.name : name, note: album.description) {
                HStack(spacing: 8) {
                    Button { sharing = true } label: { Label(t("ios.photos.share_2", "Share"), systemImage: "link") }.buttonStyle(.photos(.secondary, compact: true))
                    Button { renaming = true } label: { Label(t("ios.photos.rename", "Rename"), systemImage: "pencil") }.buttonStyle(.photos(.secondary, compact: true))
                    Button(role: .destructive) { confirmDelete = true } label: { Label(t("ios.photos.delete_album", "Delete album"), systemImage: "trash") }.buttonStyle(.photos(.danger, compact: true))
                }
                .padding(.top, 4)
            }
        }
        .onAppear { if name.isEmpty { name = album.name } }
        .alert(t("ios.photos.rename_album", "Rename album"), isPresented: $renaming) {
            TextField(t("ios.photos.name", "Name"), text: $name)
            Button(t("ios.photos.rename", "Rename")) { Task { try? await model.api.updateAlbum(album.id, AlbumEdit(name: name)); model.changed() } }
            Button(t("ios.photos.cancel", "Cancel"), role: .cancel) { name = album.name }
        }
        .confirmationDialog(t("ios.photos.delete_the_album", "Delete the album “{name}”?", ["name": album.name]), isPresented: $confirmDelete, titleVisibility: .visible) {
            Button(t("ios.photos.delete_album", "Delete album"), role: .destructive) { Task { try? await model.api.deleteAlbum(album.id); model.changed(); dismiss() } }
        } message: { Text(t("ios.photos.the_photos_stay_in_their", "The photos stay in their folders.")) }
        .sheet(isPresented: $sharing) { ShareLinkSheet(ids: [], albumId: album.id, defaultTitle: album.name) }
    }
}

/// Folders (App.tsx:232): the real tree of the library, then the folder's own photos.
struct FoldersScreen: View {
    let path: String
    let name: String
    @Environment(PhotosModel.self) private var model
    @State private var list: FolderList?

    var isRoot: Bool { path.isEmpty }

    var body: some View {
        PhotoListScreen(query: isRoot ? .folder("__none__") : .folder(path), title: name, emptyText: isRoot ? "" : t("ios.photos.no_photos_directly", "No photos directly in this folder."), showViewBar: !isRoot) {
            VStack(alignment: .leading, spacing: 16) {
                if isRoot {
                    PageHead(t("ios.photos.folders", "Folders"), note: t("ios.photos.the_real_folders_of_your", "The real folders of your library, exactly as they are on your server."))
                } else {
                    VStack(alignment: .leading, spacing: 6) {
                        FolderBreadcrumb(path: path)
                        PageHead(name, note: note)
                    }
                }
                if let folders = list?.folders, !folders.isEmpty {
                    LazyVGrid(columns: [GridItem(.flexible(), spacing: 12), GridItem(.flexible(), spacing: 12)], spacing: 14) {
                        ForEach(folders) { f in
                            NavigationLink(value: PhotosRoute.folder(path: f.path, name: f.name)) {
                                VStack(alignment: .leading, spacing: 6) {
                                    Color.clear
                                        .frame(height: 130)
                                        .overlay {
                                            if let c = f.cover { RemoteImage(model.thumb(c, .large), headers: model.headers, maxPixel: 600, placeholder: PhotosTokens.tileEmpty) }
                                            else { ZStack { PhotosTokens.surface2; Image(systemName: "folder").font(.title2).foregroundStyle(PhotosTokens.ink3) } }
                                        }
                                        .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
                                    Text(f.name).font(.system(size: Metrics.type(15), weight: .semibold)).foregroundStyle(PhotosTokens.ink).lineLimit(1)
                                    Text((f.count ?? 0) == 0 ? t("ios.photos.empty", "Empty") : [PhotosFormat.count(f.count ?? 0, "item"), (f.latest ?? 0) > 0 ? PhotosFormat.shortDate(f.latest!) : nil].compactMap { $0 }.joined(separator: " · "))
                                        .font(PhotosType.meta).foregroundStyle(PhotosTokens.ink3).lineLimit(1)
                                }
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(.horizontal, Metrics.gutter)
                }
            }
        }
        .task(id: model.generation) { list = try? await model.api.folders(path) }
    }

    var note: String {
        guard let l = list else { return "" }
        let sub = l.folders.count
        return sub == 0 && (l.count ?? 0) == 0 ? t("ios.photos.empty_folder", "Empty folder") : [sub > 0 ? PhotosFormat.count(sub, "folder") : nil, t("ios.photos.n_items_here", "{items} here", ["items": PhotosFormat.count(l.count ?? 0, "item")])].compactMap { $0 }.joined(separator: " · ")
    }
}
