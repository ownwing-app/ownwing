import SwiftUI
import MapKit
import OwnWingCore
import OwnWingUI
import PhotosCore

/// A sheet's frame: title, close, content, a note, Cancel + the main button (the web's SheetHead
/// and sheet-foot).
struct SheetFrame<Content: View>: View {
    let title: String
    var note: String?
    var action: String?
    var busy = false
    var disabled = false
    var perform: (() async -> Void)?
    @ViewBuilder var content: Content
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            Form {
                content
                if let note { Section { } footer: { Text(note) } }
            }
            .scrollContentBackground(.hidden)
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.photos.cancel", "Cancel")) { dismiss() } }
                if let action, let perform {
                    ToolbarItem(placement: .confirmationAction) {
                        if busy { ProgressView() } else {
                            Button(action) { Task { await perform() } }.fontWeight(.semibold).disabled(disabled)
                        }
                    }
                }
            }
        }
    }
}

// MARK: move

struct MoveSheet: View {
    let ids: [UInt32]
    @Environment(PhotosModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var path = ""
    @State private var list: FolderList?
    @State private var newName = ""
    @State private var busy = false

    var body: some View {
        SheetFrame(title: t("ios.photos.move_photos", "Move {photos}", ["photos": PhotosFormat.count(ids.count, "photo")]),
                   note: t("ios.photos.moving_changes_files", "Moving changes the real files. Other apps that watch the folder may see a moved file as new."),
                   action: t("ios.photos.move_here", "Move here"), busy: busy, perform: { await move(path) }) {
            Section {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 4) {
                        Button(t("ios.photos.photos", "Photos")) { path = "" }
                        let crumbs = path.isEmpty ? [] : path.split(separator: "/").map(String.init)
                        ForEach(Array(crumbs.enumerated()), id: \.offset) { i, c in
                            Image(systemName: "chevron.forward").font(.caption2.weight(.bold)).foregroundStyle(PhotosTokens.ink3)
                            Button(c) { path = crumbs.prefix(i + 1).joined(separator: "/") }
                        }
                    }
                    .buttonStyle(.borderless)
                    .font(.system(size: Metrics.type(14), weight: .medium))
                }
                ForEach((list?.folders ?? []).filter { !["Camera Uploads", "Duplicates"].contains($0.path) }) { f in
                    Button { path = f.path } label: {
                        HStack {
                            Label(f.name, systemImage: "folder")
                            Spacer()
                            if let c = f.count, c > 0 { Text(PhotosFormat.number(c)).foregroundStyle(PhotosTokens.ink3).monospacedDigit() }
                            Image(systemName: "chevron.forward").font(.caption.weight(.semibold)).foregroundStyle(PhotosTokens.ink3)
                        }
                    }
                    .foregroundStyle(PhotosTokens.ink)
                }
                HStack {
                    Image(systemName: "folder.badge.plus").foregroundStyle(PhotosTokens.ink3)
                    TextField(t("ios.photos.new_folder_here", "New folder here"), text: $newName)
                        .onSubmit { let n = newName.trimmingCharacters(in: .whitespaces); if !n.isEmpty { Task { await move(path.isEmpty ? n : "\(path)/\(n)") } } }
                        .submitLabel(.go)
                }
            }
        }
        .task(id: path) { list = try? await model.api.folders(path) }
        .presentationDetents([.medium, .large])
    }

    func move(_ folder: String) async {
        busy = true
        await model.move(ids, to: folder)
        busy = false
        dismiss()
    }
}

// MARK: rename

struct RenameSheet: View {
    let id: UInt32
    @Environment(PhotosModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var asset: Asset?
    @State private var stem = ""
    @State private var ext = ""
    @State private var busy = false

    var body: some View {
        SheetFrame(title: t("ios.photos.rename_the_file", "Rename the file"), note: asset?.isLive == true ? t("ios.photos.live_renamed", "The Live Photo's motion part is renamed with it.") : nil,
                   action: t("ios.photos.rename", "Rename"), busy: busy, disabled: stem.trimmingCharacters(in: .whitespaces).isEmpty, perform: save) {
            Section(t("ios.photos.file_name", "File name")) {
                HStack(spacing: 2) {
                    TextField(t("ios.photos.file_name", "File name"), text: $stem).textInputAutocapitalization(.never).autocorrectionDisabled()
                    Text(ext).foregroundStyle(PhotosTokens.ink3)
                }
            }
        }
        .task {
            asset = try? await model.api.asset(id)
            let name = asset?.fileName ?? ""
            if let dot = name.lastIndex(of: "."), dot > name.startIndex { stem = String(name[..<dot]); ext = String(name[dot...]) } else { stem = name }
        }
        .presentationDetents([.height(240)])
    }

    func save() async {
        busy = true
        let ok = await model.rename(id, to: stem.trimmingCharacters(in: .whitespaces) + ext)
        busy = false
        if ok { dismiss() }
    }
}

// MARK: date

struct DateSheet: View {
    let ids: [UInt32]
    @Environment(PhotosModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var shift = true
    @State private var date = Date()
    @State private var tz = ""
    @State private var days = 0
    @State private var hours = 0.0
    @State private var busy = false
    var single: Bool { ids.count == 1 }
    static let utc = TimeZone(identifier: "UTC")!

    var body: some View {
        SheetFrame(title: single ? t("ios.photos.date_time_taken", "Date and time taken") : t("ios.photos.dates_of", "Dates of {photos}", ["photos": PhotosFormat.count(ids.count, "photo")]),
                   note: t("ios.photos.written_into_metadata", "Written into each file's own metadata, so Files, Finder and every other app see the new date. A copy of each file is kept for 30 days."),
                   action: t("ios.photos.save", "Save"), busy: busy, perform: save) {
            if !single {
                Section {
                    SegmentedPicker(t("ios.photos.date_time_taken", "Date and time taken"), selection: $shift, options: [
                        (true, t("ios.photos.shift_all", "Shift all")),
                        (false, t("ios.photos.set_the_same_date", "Set the same date")),
                    ])
                }
            }
            if shift && !single {
                Section {
                    Stepper(t("ios.photos.days_value", "Days: {n}", ["n": days]), value: $days, in: -3650...3650)
                    Stepper(t("ios.photos.hours_value", "Hours: {n}", ["n": hours.formatted()]), value: $hours, in: -48...48, step: 0.25)
                }
            } else {
                Section {
                    DatePicker(t("ios.photos.taken", "Taken"), selection: $date, displayedComponents: [.date, .hourAndMinute])
                        .environment(\.timeZone, Self.utc)
                    TextField(t("ios.photos.time_zone_04_00", "Time zone (-04:00)"), text: $tz).keyboardType(.numbersAndPunctuation)
                }
            }
        }
        .task {
            guard single, let a = try? await model.api.asset(ids[0]) else { return }
            if let taken = a.taken_at { date = Date(timeIntervalSince1970: TimeInterval(taken)) }
            if let o = a.tz_offset { tz = MetaChange.offset(o) }
        }
        .presentationDetents([.medium])
    }

    func save() async {
        busy = true
        defer { busy = false }
        let ok: Bool
        if shift && !single {
            ok = await model.changeMeta(ids, .shift(seconds: Int64(((Double(days) * 24 + hours) * 3600).rounded())), t("ios.photos.shifted_date", "Shifted date"))
        } else {
            let f = DateFormatter()
            f.timeZone = Self.utc
            f.locale = Locale(identifier: "en_US_POSIX")
            f.dateFormat = "yyyy-MM-dd'T'HH:mm:ss"
            let zone = tz.trimmingCharacters(in: .whitespaces)
            ok = await model.changeMeta(ids, .date(f.string(from: date), tz: zone.isEmpty ? nil : zone), t("ios.photos.new_date", "New date"))
        }
        if ok { dismiss() }
    }
}

// MARK: place

/// Where it was taken: pick on the map (iOS adds this), or paste coordinates; or remove it.
struct PlaceSheet: View {
    let ids: [UInt32]
    @Environment(PhotosModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @Environment(\.photos) private var style
    @State private var coord: CLLocationCoordinate2D?
    @State private var text = ""
    @State private var position: MapCameraPosition = .automatic
    @State private var busy = false
    @State private var hadPlace = false

    var body: some View {
        SheetFrame(title: t("ios.photos.where_taken", "Where it was taken"), note: t("ios.photos.tap_the_map", "Tap the map, or paste coordinates from any map app."),
                   action: t("ios.photos.save", "Save"), busy: busy, disabled: parsed == nil, perform: save) {
            Section {
                MapReader { proxy in
                    Map(position: $position) {
                        if let c = parsed { Marker("", coordinate: c).tint(style.accent.accent) }
                    }
                    .mapStyle(.standard(pointsOfInterest: .excludingAll))
                    .onTapGesture { p in
                        if let c = proxy.convert(p, from: .local) {
                            coord = c
                            text = String(format: "%.5f, %.5f", c.latitude, c.longitude)
                        }
                    }
                }
                .frame(height: 280)
                .listRowInsets(EdgeInsets())
            }
            Section(t("ios.photos.coordinates", "Coordinates")) {
                TextField(t("ios.photos.45_5019_73_5674_paste", "45.5019, -73.5674 (paste from a map)"), text: $text).keyboardType(.numbersAndPunctuation)
            }
            if hadPlace || ids.count > 1 {
                Section {
                    Button(t("ios.photos.remove_the_place", "Remove the place"), role: .destructive) {
                        Task { if await model.changeMeta(ids, .clearLocation, t("ios.photos.removed_place", "Removed place")) { dismiss() } }
                    }
                }
            }
        }
        .task {
            guard ids.count == 1, let a = try? await model.api.asset(ids[0]), let lat = a.lat, let lon = a.lon else { return }
            hadPlace = true
            text = String(format: "%.5f, %.5f", lat, lon)
            position = .region(MKCoordinateRegion(center: CLLocationCoordinate2D(latitude: lat, longitude: lon), latitudinalMeters: 4000, longitudinalMeters: 4000))
        }
        .presentationDetents([.large])
    }

    var parsed: CLLocationCoordinate2D? {
        let parts = text.split(whereSeparator: { $0 == "," || $0 == " " }).compactMap { Double($0) }
        guard parts.count == 2, abs(parts[0]) <= 90, abs(parts[1]) <= 180 else { return nil }
        return CLLocationCoordinate2D(latitude: parts[0], longitude: parts[1])
    }

    func save() async {
        guard let c = parsed else { return }
        busy = true
        let ok = await model.changeMeta(ids, .location(lat: c.latitude, lon: c.longitude), t("ios.photos.new_place", "New place"))
        busy = false
        if ok { dismiss() }
    }
}

// MARK: caption

struct CaptionSheet: View {
    let ids: [UInt32]
    @Environment(PhotosModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var text = ""
    @State private var busy = false

    var body: some View {
        SheetFrame(title: t("ios.photos.caption", "Caption"), action: t("ios.photos.save_into_file", "Save into the file"), busy: busy, perform: save) {
            Section(t("ios.photos.what_is_happening_here", "What is happening here")) {
                TextField(t("ios.photos.iftar_chez_grand_m_re", "Iftar chez grand-mère, Rabat"), text: $text, axis: .vertical).lineLimit(3...8)
            }
        }
        .task {
            guard ids.count == 1, let a = try? await model.api.asset(ids[0]) else { return }
            text = a.description ?? ""
        }
        .presentationDetents([.medium])
    }

    func save() async {
        busy = true
        let ok = await model.changeMeta(ids, .caption(text.trimmingCharacters(in: .whitespacesAndNewlines)), t("ios.photos.caption_saved", "Caption saved"))
        busy = false
        if ok { dismiss() }
    }
}

// MARK: album

struct AlbumSheet: View {
    let ids: [UInt32]
    @Environment(PhotosModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var albums: [Album]?
    /// shared albums you own or contribute to: a copy of each photo goes in
    @State private var shared: [SharedAlbum] = []
    @State private var newName = ""

    var body: some View {
        SheetFrame(title: t("ios.photos.add_photos_to_album", "Add {photos} to an album", ["photos": PhotosFormat.count(ids.count, "photo")]), note: t("ios.photos.albums_live_in_photos", "Albums live in Photos only; the files stay where they are.")) {
            Section {
                HStack {
                    Image(systemName: "plus.rectangle.on.rectangle").foregroundStyle(PhotosTokens.ink3)
                    TextField(t("ios.photos.new_album", "New album"), text: $newName).submitLabel(.done)
                        .onSubmit {
                            let n = newName.trimmingCharacters(in: .whitespaces)
                            guard !n.isEmpty else { return }
                            Task { if await model.createAlbum(n, with: ids) != nil { dismiss() } }
                        }
                }
            }
            Section {
                if albums == nil { ProgressView() }
                ForEach(albums ?? []) { a in
                    Button { Task { await model.addToAlbum(a, ids); dismiss() } } label: {
                        HStack(spacing: 12) {
                            RemoteImage(a.cover.flatMap { model.thumb($0, .small) }, headers: model.headers, maxPixel: 120, placeholder: PhotosTokens.tileEmpty)
                                .frame(width: 44, height: 44).clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                            VStack(alignment: .leading, spacing: 2) {
                                Text(a.name).foregroundStyle(PhotosTokens.ink)
                                Text(PhotosFormat.count(a.count ?? 0, "photo")).font(.footnote).foregroundStyle(PhotosTokens.ink3)
                            }
                        }
                    }
                }
            }
            if !shared.isEmpty {
                Section(t("ios.photos.shared.title", "Shared albums")) {
                    ForEach(shared) { a in
                        Button { Task { if await model.addToShared(a, ids) { dismiss() } } } label: {
                            HStack(spacing: 12) {
                                Image(systemName: "person.2.fill").foregroundStyle(PhotosTokens.ink3).frame(width: 44, height: 44)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(a.name).foregroundStyle(PhotosTokens.ink)
                                    Text(PhotosFormat.count(a.count, "photo")).font(.footnote).foregroundStyle(PhotosTokens.ink3)
                                }
                            }
                        }
                    }
                }
            }
        }
        .task {
            albums = (try? await model.api.albums()) ?? []
            #if DEBUG
            if ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"]?.hasSuffix("/select-album") == true { shared = DevOnce.sharedAlbums; return }
            #endif
            if model.sharing { shared = ((try? await model.api.sharedAlbums()) ?? []).filter { $0.role != .viewer } }
        }
        .presentationDetents([.medium, .large])
    }
}

// MARK: file as

struct FileAsSheet: View {
    let ids: [UInt32]
    @Environment(PhotosModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    static let options: [(key: String, label: String, folder: String)] = [
        ("camera", t("ios.photos.cat.camera", "Camera"), "Camera/YYYY/YYYY-MM"),
        ("received", t("ios.photos.cat.received", "Photos without camera info"), "Photos without camera info"),
        ("screenshot", t("ios.photos.cat.screenshots", "Screenshots"), "Screenshots/YYYY"),
        ("meme", t("ios.photos.cat.memes", "Memes & graphics"), "Memes & graphics/YYYY"),
        ("document", t("ios.photos.cat.documents", "Documents & receipts"), "Documents & receipts/YYYY"),
    ]

    var body: some View {
        SheetFrame(title: t("ios.photos.file_photos_as", "File {photos} as", ["photos": PhotosFormat.count(ids.count, "photo")]), note: t("ios.photos.each_photo_goes", "Each photo goes to the folder for its year (and month for Camera), as the sorter would file it.")) {
            Section {
                ForEach(Self.options, id: \.key) { o in
                    Button { Task { await model.fileAs(ids, o.key); dismiss() } } label: {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(o.label).foregroundStyle(PhotosTokens.ink)
                            Text(o.folder).font(.footnote).foregroundStyle(PhotosTokens.ink3)
                        }
                    }
                }
            }
        }
        .presentationDetents([.medium])
    }
}

// MARK: share link

struct ShareLinkSheet: View {
    let ids: [UInt32]
    var albumId: Int64?
    var defaultTitle = ""
    @Environment(PhotosModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var title = ""
    @State private var days = 30
    @State private var password = ""
    @State private var download = false
    @State private var busy = false
    @State private var link: URL?

    var body: some View {
        if let link {
            SheetFrame(title: t("ios.photos.link_ready", "Link ready"), note: t("ios.photos.link_works", "The link works for anyone who has it and can reach your server.")) {
                Section {
                    Text(link.absoluteString).font(.system(.footnote, design: .monospaced)).textSelection(.enabled)
                    ShareLink(item: link) { Label(t("ios.photos.share", "Share…"), systemImage: "square.and.arrow.up") }
                    Button { Pasteboard.copy(url: link); model.toaster.show(t("ios.photos.link_copied", "Link copied")) } label: { Label(t("ios.photos.copy_the_link", "Copy the link"), systemImage: "doc.on.doc") }
                }
            }
            .presentationDetents([.medium])
        } else {
            SheetFrame(title: albumId != nil ? t("ios.photos.share_this_album", "Share this album") : t("ios.photos.share_photos", "Share {photos}", ["photos": PhotosFormat.count(ids.count, "photo")]),
                       note: t("ios.photos.link_works", "The link works for anyone who has it and can reach your server."),
                       action: t("ios.photos.create_the_link", "Create the link"), busy: busy, perform: create) {
                Section(t("ios.photos.title_shown_to_them", "Title shown to them")) { TextField(t("ios.photos.weekend_in_rabat", "Weekend in Rabat"), text: $title) }
                Section {
                    Picker(t("ios.photos.expires", "Expires"), selection: $days) {
                        Text(t("ios.photos.in_a_day", "in a day")).tag(1)
                        Text(t("ios.photos.in_a_week", "in a week")).tag(7)
                        Text(t("ios.photos.in_a_month", "in a month")).tag(30)
                        Text(t("ios.photos.ago.never", "never")).tag(0)
                    }
                    SecureField(t("ios.photos.password_optional", "Password (optional)"), text: $password)
                    Toggle(t("ios.photos.allow_downloading_the_originals", "Allow downloading the originals"), isOn: $download)
                }
            }
            .onAppear { if title.isEmpty { title = defaultTitle } }
            .presentationDetents([.medium, .large])
        }
    }

    func create() async {
        busy = true
        defer { busy = false }
        do {
            let r = try await model.api.createShare(ShareRequest(title: title.isEmpty ? nil : title, album_id: albumId, ids: albumId == nil ? ids : nil,
                                                                 password: password.isEmpty ? nil : password, expires_days: days == 0 ? nil : days, allow_download: download))
            if let token = r.token { withAnimation { link = model.url("/s/\(token)") } }
        } catch { model.toaster.error(Loadable<Int>.apiError(error).localizedDescription) }
    }
}
