import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore

/// Settings (pages/Settings.tsx), in the web's order and with its titles: you, Browsing, Library,
/// Phone backup, Sorter, Trash and upkeep, Sharing, Appearance, About, Sign out. Every group stays
/// when the server doesn't answer ("…" where its numbers go), as on the web. Account matters
/// (passcode, devices, Face ID, Animations, Haptics, light or dark) are in Your OwnWing account.
struct PhotosSettingsScreen: View {
    @Environment(PhotosModel.self) private var model
    @AppStorage(PhotosPrefs.accentKey) private var accentRaw = PhotosAccent.yellow.rawValue
    @AppStorage(PhotosPrefs.startKey) private var startRaw = "home"
    @AppStorage(PhotosPrefs.densityKey) private var viewRaw = GridView.stories.rawValue
    @State private var settings: Loadable<PhotosSettings> = .idle
    @State private var sorter: SorterStatus?
    @State private var shares: [Share]?
    @State private var trashDays = 30
    @State private var nightlyHour = PhotosSettings.defaultNightlyHour
    @State private var revoking: Share?

    /// what a value shows until the server answers
    static let pending = "…"

    var body: some View {
        Form {
            ModuleSettingsYou()
            browsing
            library
            if model.inFamily { FamilyRulesSection() }
            // this iPhone's own: there even when the server doesn't answer
            #if os(iOS)
            Section {
                NavigationLink(value: PhotosRoute.backup) { BackupSettingsRow() }
                    .accessibilityIdentifier("settings.backup")
            } header: { Text(t("ios.photos.phone_backup", "Phone backup")) } footer: { Text(t("ios.photos.this_iphone_s_photos_and", "This iPhone's photos and videos, kept on your server by themselves.")) }
            #endif
            if let st = sorter { sorterSection(st) }
            upkeep
            sharing
            appearance
            about
            ModuleSettingsSignOut()
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .background(PhotosTokens.canvas)
        .navigationTitle(t("ios.photos.settings", "Settings"))
        .navigationBarTitleDisplayMode(.large)
        .task { await load() }
        .confirmationDialog(t("ios.photos.stop_sharing_title", "Stop sharing “{title}”?", ["title": revoking?.title ?? ""]), isPresented: Binding(get: { revoking != nil }, set: { if !$0 { revoking = nil } }), titleVisibility: .visible) {
            Button(t("ios.photos.stop_sharing", "Stop sharing"), role: .destructive) {
                guard let sh = revoking else { return }
                Task { try? await model.api.deleteShare(sh.id); model.toaster.show(t("ios.photos.link_turned_off", "Link turned off")); await load() }
            }
        } message: { Text(t("ios.photos.the_link_stops_working_at", "The link stops working at once for everyone who has it. The photos themselves are not touched.")) }
    }

    // MARK: the groups

    var browsing: some View {
        Section {
            Picker(selection: $startRaw) {
                Text(t("ios.photos.home", "Home")).tag("home")
                Text(t("ios.photos.library", "Library")).tag("library")
            } label: {
                SettingLabel(t("ios.photos.open_on", "Open on")) { IconChip("house.fill", .blue) }
            }
            // by family, as the web: a list's own size switch keeps "grid-s", which is still Grid
            Picker(selection: listFamily) {
                ForEach(GridView.Family.allCases) { f in Text(f.label).tag(f) }
            } label: {
                SettingLabel(t("ios.photos.photo_lists", "Photo lists")) { IconChip("square.grid.2x2.fill", .indigo) }
            }
        } header: { Text(t("ios.photos.browsing", "Browsing")) } footer: {
            Text(t("ios.photos.on_this_device_photo_lists", "On this device. Photo lists is how the library, folders and albums show their photos at first; each list can still switch."))
        }
    }

    var library: some View {
        let s = settings.value
        let lib = s?.library
        return Section {
            if s == nil, let e = settings.error { ErrorBanner(e) { Task { await load() } } }
            stat(t("ios.photos.photos", "Photos"), lib?.photos, "photo.fill", .blue)
            stat(t("ios.photos.videos", "Videos"), lib?.videos, "video.fill", .purple)
            stat(t("ios.photos.people", "People"), lib?.people, "person.2.fill", .indigo)
            stat(t("ios.photos.albums", "Albums"), lib?.albums, "rectangle.stack.fill", .teal)
            stat(t("ios.photos.in_the_trash", "In the trash"), lib?.trashed, "trash.fill", .gray)
            if let m = lib?.missing, m > 0 {
                SettingLabel(t("ios.photos.missing", "Missing"), value: PhotosFormat.number(m)) { IconChip("exclamationmark.triangle.fill", .red) }
            }
            SettingLabel(t("ios.photos.folder", "Folder"), subtitle: s == nil ? Self.pending : (lib?.path ?? t("ios.photos.your_library_folder", "Your library folder"))) { IconChip("folder.fill", .blue) }
            SettingLabel(t("ios.photos.last_full_scan", "Last full scan"), value: lib.map { $0.last_scan.map { PhotosFormat.ago($0) } ?? t("ios.photos.never", "Never") } ?? Self.pending) { IconChip("clock.fill", .gray) }
            SettingLabel(t("ios.photos.space_used_by_photos", "Space used by Photos"),
                         subtitle: s.map { t("ios.photos.space_breakdown", "{thumbnails} thumbnails · {videos} videos · {catalog} catalogue", ["thumbnails": PhotosFormat.bytes($0.storage.thumbnails ?? 0), "videos": PhotosFormat.bytes($0.storage.videos ?? 0), "catalog": PhotosFormat.bytes($0.storage.catalog ?? 0)]) },
                         value: s.map { PhotosFormat.bytes(($0.storage.catalog ?? 0) + ($0.storage.thumbnails ?? 0) + ($0.storage.videos ?? 0)) } ?? Self.pending) { IconChip("internaldrive.fill", .gray) }
            Button { Task { await rescan() } } label: {
                SettingLabel(t("ios.photos.rescan_now", "Rescan now")) { IconChip("arrow.clockwise", .green) }
            }
        } header: { Text(t("ios.photos.library", "Library")) } footer: {
            Text(t("ios.photos.the_real_files_on_your", "The real files on your server. Changes made here, in Files, over a network share or in the terminal all land in the same files. New and changed files are picked up by themselves; a full scan double-checks everything. Thumbnails and video copies can be rebuilt; the catalogue holds favourites, albums, people and the history."))
        }
    }

    /// A count of the library; "…" until the server answers, left out when it doesn't keep that one.
    @ViewBuilder func stat(_ title: String, _ n: Int?, _ symbol: String, _ tone: IconChip.Tone) -> some View {
        if settings.value == nil || n != nil {
            SettingLabel(title, value: n.map { PhotosFormat.number($0) } ?? Self.pending) { IconChip(symbol, tone) }
        }
    }

    func sorterSection(_ st: SorterStatus) -> some View {
        Section {
            SegmentedPicker(t("ios.photos.sorter", "Sorter"), selection: Binding(get: { st.mode }, set: { m in Task { await setMode(m) } }), options: [
                ("active", t("ios.photos.files_uploads", "Files uploads")),
                ("shadow", t("ios.photos.shadow", "Shadow")),
                ("off", t("ios.photos.gate.paused", "Paused")),
            ])
        } header: { Text(t("ios.photos.sorter", "Sorter")) } footer: {
            // what the sorter is for, then what the chosen mode does: said once, here
            Text(t("ios.photos.phone_backups_and_other_uploads", "Phone backups and other uploads arrive in Camera Uploads; the sorter files them.") + " " + sorterNote(st.mode))
        }
    }

    func sorterNote(_ mode: String) -> String {
        switch mode {
        case "shadow": t("ios.photos.sorter_shadow_note", "Shadow: it decides for every upload but moves nothing, so you can compare it with the old inbox service.")
        case "active": t("ios.photos.sorter_active_note", "It files every new upload into its folder by date; unsure ones wait in To review on the Desk.")
        default: t("ios.photos.sorter_paused_note", "Paused: uploads stay in Camera Uploads.")
        }
    }

    var upkeep: some View {
        Section {
            let keep = t("ios.photos.keep_deleted_photos", "Keep deleted photos")
            let nightly = t("ios.photos.nightly_upkeep", "Nightly upkeep")
            if settings.value != nil {
                Picker(selection: Binding(get: { trashDays }, set: { saveTrashDays($0) })) {
                    ForEach(trashChoices, id: \.self) { d in Text(PhotosFormat.count(d, "day")).tag(d) }
                } label: {
                    SettingLabel(keep) { IconChip("trash.fill", .gray) }
                }
                Picker(selection: Binding(get: { nightlyHour }, set: { saveNightlyHour($0) })) {
                    ForEach(0..<24, id: \.self) { h in Text(PhotosFormat.hour(h)).tag(h) }
                } label: {
                    SettingLabel(nightly) { IconChip("moon.fill", .indigo) }
                }
            } else {
                SettingLabel(keep, value: Self.pending) { IconChip("trash.fill", .gray) }
                SettingLabel(nightly, value: Self.pending) { IconChip("moon.fill", .indigo) }
            }
        } header: { Text(t("ios.photos.trash_and_upkeep", "Trash and upkeep")) } footer: {
            Text(t("ios.photos.kept_on_your_server_for", "Kept on the server for everyone using this library. Files in the trash are deleted for good after this long; the trash itself is emptied on its page. Nightly upkeep backs up the catalogue, rescans, empties old trash and prunes backups once a day."))
        }
    }

    var sharing: some View {
        Section {
            if let shares {
                if shares.isEmpty {
                    Text(t("ios.photos.no_links_shared_select_photos", "No links shared. Select photos or open an album and choose Share.")).foregroundStyle(PhotosTokens.ink2)
                }
                ForEach(shares) { sh in
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(sh.title).lineLimit(1)
                            Text(shareNote(sh)).font(.footnote).foregroundStyle(PhotosTokens.ink3)
                        }
                        Spacer()
                        if let url = shareURL(sh) {
                            ShareLink(item: url) { Image(systemName: "square.and.arrow.up") }.buttonStyle(.borderless)
                        }
                    }
                    .swipeActions { Button(t("ios.photos.stop_sharing", "Stop sharing"), systemImage: "trash", role: .destructive) { revoking = sh } }
                    .contextMenu {
                        if let url = shareURL(sh) { Button(t("ios.photos.copy_link", "Copy link"), systemImage: "doc.on.doc") { Pasteboard.copy(url: url); model.toaster.show(t("ios.photos.link_copied", "Link copied")) } }
                        Button(t("ios.photos.stop_sharing", "Stop sharing"), systemImage: "trash", role: .destructive) { revoking = sh }
                    }
                }
            } else {
                Text(Self.pending).foregroundStyle(PhotosTokens.ink3)
            }
        } header: { Text(t("ios.photos.sharing", "Sharing")) } footer: { Text(t("ios.photos.links_work_wherever_your_server", "Links work for anyone who can reach your server.")) }
    }

    var appearance: some View {
        Section {
            VStack(alignment: .leading, spacing: 12) {
                SettingLabel(t("ios.photos.accent_colour", "Accent colour"), subtitle: t("ios.photos.used_for_the_highlights_and", "Used for the highlights and selection.")) { IconChip("paintpalette.fill", .pink) }
                AccentSwatches(selection: $accentRaw, size: 26)
            }
            .padding(.vertical, 4)
            ModuleSettingsScheme()
        } header: { Text(t("ios.photos.appearance", "Appearance")) } footer: {
            Text(t("ios.photos.light_or_dark_is_set", "The accent is this device's. Light or dark and your language are set for every app in your OwnWing account."))
        }
    }

    var about: some View {
        let s = settings.value
        return Section {
            SettingLabel(t("ios.photos.photos", "Photos"), value: t("ios.photos.version_n", "Version {n}", ["n": s?.version ?? Self.pending])) { AppMark(.photos, size: 29) }
            SettingLabel(t("ios.photos.search_and_faces", "Search and faces"), value: s.map { $0.ml == true ? t("ios.photos.running", "Running") : t("ios.photos.not_reachable", "Not reachable") } ?? Self.pending) { IconChip("sparkle.magnifyingglass", .purple) }
            SettingLabel(t("ios.photos.running_since", "Running since"), value: s.map { $0.started.map { PhotosFormat.ago($0) } ?? Self.pending } ?? Self.pending) { IconChip("power", .green) }
            if let host = model.baseURL?.host {
                SettingLabel(t("ios.photos.server", "Server"), value: host) { IconChip("server.rack", .gray) }
            }
        } header: { Text(t("ios.photos.about", "About")) } footer: {
            Text(t("ios.photos.your_photo_library_on_your", "Your photo library on your own server, working on the plain files. SigLIP2 and InsightFace run on your server; nothing leaves it."))
        }
    }

    // MARK: state

    /// The list family, whatever size the lists last used (`grid-s` is Grid); choosing another
    /// family starts it at its middle size, as the web's Settings does.
    var listFamily: Binding<GridView.Family> {
        Binding(get: { (GridView(rawValue: viewRaw) ?? .stories).family },
                set: { f in if (GridView(rawValue: viewRaw) ?? .stories).family != f { viewRaw = defaultView(f).rawValue } })
    }

    /// The web's five choices; a value set elsewhere (the API takes 1 to 365) shows as one more.
    var trashChoices: [Int] {
        PhotosSettings.trashDayChoices.contains(trashDays) ? PhotosSettings.trashDayChoices : (PhotosSettings.trashDayChoices + [trashDays]).sorted()
    }

    func load() async {
        if settings.value == nil { settings.start() }
        do {
            let s = try await model.api.settings()
            trashDays = s.trash_days
            nightlyHour = s.nightly_hour
            UserDefaults.standard.set(s.trash_days, forKey: PhotosPrefs.trashDaysKey)
            settings.finish(s)
        } catch { settings.fail(error) }
        sorter = try? await model.api.sorter()
        if let l = try? await model.api.shares() { shares = l }
    }

    func saveTrashDays(_ d: Int) {
        guard d != trashDays else { return }
        trashDays = d
        UserDefaults.standard.set(d, forKey: PhotosPrefs.trashDaysKey)
        Task {
            do {
                try await model.api.updateSettings(SettingsChange(trash_days: d))
                model.toaster.show(t("ios.photos.deleted_kept_days", "{n, plural, one {Deleted photos are kept # day} other {Deleted photos are kept # days}}", ["n": d]))
            } catch { model.toaster.error(Loadable<Int>.apiError(error).localizedDescription); await load() }
        }
    }

    func saveNightlyHour(_ h: Int) {
        guard h != nightlyHour else { return }
        nightlyHour = h
        Task {
            do {
                try await model.api.updateSettings(SettingsChange(nightly_hour: h))
                model.toaster.show(t("ios.photos.nightly_upkeep_at", "Nightly upkeep at {time}", ["time": PhotosFormat.hour(h)]))
            } catch { model.toaster.error(Loadable<Int>.apiError(error).localizedDescription); await load() }
        }
    }

    func rescan() async {
        do {
            try await model.api.rescan()
            model.toaster.show(t("ios.photos.rescanning", "Rescanning your library. Changes show up as they are found."))
        } catch { model.toaster.error(Loadable<Int>.apiError(error).localizedDescription) }
    }

    func setMode(_ m: String) async {
        try? await model.api.setSorterMode(m)
        sorter = try? await model.api.sorter()
        model.toaster.show(m == "active" ? t("ios.photos.sorter_now_files", "The sorter now files new uploads") : m == "shadow" ? t("ios.photos.shadow_mode", "Shadow mode: deciding, not moving") : t("ios.photos.sorter_paused", "Sorter paused"))
    }

    func shareURL(_ s: Share) -> URL? { model.url("/s/\(s.token)") }

    /// The web's line under a link: what it shares, when it was made, then its options.
    func shareNote(_ s: Share) -> String {
        var parts: [String] = []
        if s.album_id != nil { parts.append(t("ios.photos.album", "Album")) } else if let c = s.count { parts.append(PhotosFormat.count(c, "photo")) }
        parts.append(t("ios.photos.share.made", "made {date}", ["date": PhotosFormat.shortDate(s.created_at)]))
        if s.password { parts.append(t("ios.photos.share.password", "password")) }
        if let e = s.expires_at { parts.append(t("ios.photos.share.until", "until {date}", ["date": PhotosFormat.shortDate(e)])) }
        if s.allow_download { parts.append(t("ios.photos.share.downloads_on", "downloads on")) }
        return parts.joined(separator: " · ")
    }

    func defaultView(_ f: GridView.Family) -> GridView {
        switch f {
        case .stories: return .stories
        case .grid: return .gridM
        case .squares: return .squaresM
        case .list: return .list
        }
    }
}
