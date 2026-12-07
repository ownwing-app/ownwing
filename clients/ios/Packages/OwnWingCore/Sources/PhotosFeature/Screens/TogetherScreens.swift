import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore

// Living together (the web's pages/Together.tsx; the gateway's spaces.rs): the library's Personal,
// Family or Both, shared albums between the people of the install, and the phone backup's rules for
// the family library (Settings › Family library).

/// The library's Personal / Family / Both, as on the web.
struct SpacePicker: View {
    @Binding var space: String
    var body: some View {
        SegmentedPicker(t("ios.photos.family.space", "Which library"), selection: $space, options: [
            (LibrarySpace.personal.rawValue, t("ios.photos.family.personal", "Personal")),
            (LibrarySpace.family.rawValue, t("ios.photos.family.family", "Family")),
            (LibrarySpace.both.rawValue, t("ios.photos.family.both", "Both")),
        ])
        .frame(maxWidth: 300)
    }
}

/// Albums › Shared albums: the ones you own and the ones shared with you.
struct SharedAlbumsSection: View {
    @Environment(PhotosModel.self) private var model
    @State private var albums: [SharedAlbum]?
    @State private var naming = false
    @State private var newName = ""

    var body: some View {
        if model.sharing {
            VStack(alignment: .leading, spacing: 12) {
                HStack {
                    Text(t("ios.photos.shared.title", "Shared albums")).font(.system(size: Metrics.type(20), weight: .semibold)).foregroundStyle(PhotosTokens.ink)
                    Spacer()
                    Button { naming = true } label: { Label(t("ios.photos.shared.new", "New shared album"), systemImage: "plus") }.buttonStyle(.photos(.secondary, compact: true))
                }
                .padding(.horizontal, Metrics.gutter)
                if let list = albums {
                    if list.isEmpty { PhotosEmpty(text: t("ios.photos.shared.empty", "No shared albums yet. Make one and invite people from your home, or the whole family."), symbol: "person.2") }
                    LazyVGrid(columns: [GridItem(.flexible(), spacing: 12), GridItem(.flexible(), spacing: 12)], spacing: 16) {
                        ForEach(list) { a in
                            NavigationLink(value: PhotosRoute.sharedAlbum(a)) { card(a) }.buttonStyle(.plain)
                        }
                    }
                    .padding(.horizontal, Metrics.gutter)
                }
            }
            .padding(.top, 20)
            .task(id: model.generation) { await load() }
            .alert(t("ios.photos.shared.new", "New shared album"), isPresented: $naming) {
                TextField(t("ios.photos.name", "Name"), text: $newName)
                Button(t("ios.photos.create", "Create")) {
                    let name = newName.trimmingCharacters(in: .whitespaces)
                    newName = ""
                    guard !name.isEmpty else { return }
                    Task {
                        do { _ = try await model.api.createSharedAlbum(name: name); await load() } catch { model.toaster.show(error.localizedDescription) }
                    }
                }
                Button(t("ios.photos.cancel", "Cancel"), role: .cancel) { newName = "" }
            }
        }
    }

    func card(_ a: SharedAlbum) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Color.clear
                .aspectRatio(1, contentMode: .fit)
                .overlay {
                    if let key = a.cover { RemoteImage(model.url(PhotosAPI.Paths.sharedThumb(a.id, key, .large)), headers: model.headers, maxPixel: 600, placeholder: Color(hex: a.color ?? 0x999999)) } else { PhotosTokens.tileEmpty }
                }
                .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
            Text(a.name).font(.system(size: Metrics.type(15), weight: .semibold)).foregroundStyle(PhotosTokens.ink).lineLimit(1)
            Text([PhotosFormat.count(a.count, "photo"), a.role == .owner ? roleLabel(.owner) : t("ios.photos.shared.from", "From {name}", ["name": a.owner.name ?? ""])].joined(separator: " · "))
                .font(PhotosType.meta).foregroundStyle(PhotosTokens.ink3).lineLimit(1)
        }
    }

    func load() async { albums = try? await model.api.sharedAlbums() }
}

func roleLabel(_ r: SharedRole) -> String {
    switch r {
    case .owner: t("ios.photos.shared.owner", "Owner")
    case .editor: t("ios.photos.shared.contributor", "Contributor")
    case .viewer: t("ios.photos.shared.viewer", "Viewer")
    }
}

/// One shared album: its photos (read through the album's own routes), who's in it and how much
/// each added; its owner invites (a person or the family, as viewers or contributors), removes
/// someone, renames or deletes; anyone else leaves.
struct SharedAlbumScreen: View {
    let album: SharedAlbum
    @Environment(PhotosModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var detail: SharedAlbumDetail?
    @State private var people: [SharingPeople.Person] = []
    @State private var inviting = false
    @State private var confirm = false
    @State private var open: UInt32?

    var body: some View {
        PhotoListScreen(query: .sharedAlbum(album.id), title: album.name, emptyText: t("ios.photos.shared.empty_one", "Nothing in this album yet. Select photos in your library and choose Add to an album."), showViewBar: false,
                        onOpen: { open = $0 }, readonly: true) {
            VStack(alignment: .leading, spacing: 12) {
                PageHead(detail?.name ?? album.name, note: t("ios.photos.shared.note", "Shared by {owner} · you are {role}", ["owner": album.owner.name ?? "", "role": roleLabel(album.role).lowercased()])) {
                    HStack(spacing: 8) {
                        if album.role == .owner {
                            Button { inviting = true } label: { Label(t("ios.photos.shared.invite", "Invite"), systemImage: "person.badge.plus") }.buttonStyle(.photos(.secondary, compact: true))
                        }
                        Button(role: .destructive) { confirm = true } label: {
                            Label(album.role == .owner ? t("ios.photos.delete_album", "Delete album") : t("ios.photos.shared.leave", "Leave"), systemImage: album.role == .owner ? "trash" : "rectangle.portrait.and.arrow.right")
                        }.buttonStyle(.photos(.danger, compact: true))
                    }
                }
                if let d = detail { members(d) }
            }
        }
        .onAppear { model.sharedAlbum = album.id }
        .onDisappear { model.sharedAlbum = nil }
        .task(id: model.generation) { await load() }
        .sheet(isPresented: $inviting) { InviteSheet(album: album.id, people: people) { detail = $0 } }
        .fullScreenCover(item: Binding(get: { open.map(SharedPhoto.init) }, set: { open = $0?.id })) { p in
            SharedPhotoView(album: album.id, photo: p.id, mine: detail?.items.contains { $0.id == p.id && ($0.added_by == model.me || album.role == .owner) } == true) {
                open = nil
                Task { await load(); model.changed() }
            }
        }
        .confirmationDialog(album.role == .owner ? t("ios.photos.shared.delete_title", "Delete the shared album “{name}”?", ["name": album.name]) : t("ios.photos.shared.leave_title", "Leave “{name}”?", ["name": album.name]),
                            isPresented: $confirm, titleVisibility: .visible) {
            Button(album.role == .owner ? t("ios.photos.delete_album", "Delete album") : t("ios.photos.shared.leave", "Leave"), role: .destructive) {
                Task {
                    do {
                        if album.role == .owner { try await model.api.deleteSharedAlbum(album.id) } else { try await model.api.leaveSharedAlbum(album.id) }
                        model.changed()
                        dismiss()
                    } catch { model.toaster.show(error.localizedDescription) }
                }
            }
        } message: {
            Text(album.role == .owner ? t("ios.photos.shared.delete_body", "It goes away for everyone in it. The photos people added stay in their own libraries.") : t("ios.photos.shared.leave_body", "It leaves your albums. What you added stays in it; its owner can invite you again."))
        }
    }

    func name(_ d: SharedAlbumDetail, _ sub: String) -> String {
        sub == "_family" ? t("ios.photos.shared.the_family", "The family") : d.name(of: sub) ?? t("ios.photos.shared.someone", "Someone")
    }

    func members(_ d: SharedAlbumDetail) -> some View {
        let added = d.added
        return VStack(alignment: .leading, spacing: 8) {
            Text(t("ios.photos.shared.people", "People")).font(.system(size: Metrics.type(15), weight: .semibold)).foregroundStyle(PhotosTokens.ink)
            row(name(d, d.owner), roleLabel(.owner), added[d.owner] ?? 0, remove: nil)
            ForEach(d.grants, id: \.self) { g in
                row(name(d, g.grantee.sub), roleLabel(g.role == .editor ? .editor : .viewer), added[g.grantee.sub] ?? 0, remove: album.role == .owner ? {
                    Task { if let n = try? await model.api.revoke(album.id, g.grantee) { detail = n } }
                } : nil)
            }
        }
        .padding(16)
        .background(PhotosTokens.tileEmpty.opacity(0.35), in: RoundedRectangle(cornerRadius: 18, style: .continuous))
        .padding(.horizontal, Metrics.gutter)
    }

    func row(_ who: String, _ role: String, _ count: Int, remove: (() -> Void)?) -> some View {
        HStack(spacing: 8) {
            Image(systemName: "person.crop.circle").foregroundStyle(PhotosTokens.ink3)
            Text(who).foregroundStyle(PhotosTokens.ink)
            Text(count > 0 ? "\(role) · \(t("ios.photos.shared.added", "added {count}", ["count": String(count)]))" : role).font(PhotosType.meta).foregroundStyle(PhotosTokens.ink3)
            Spacer()
            if let remove {
                Button(action: remove) { Image(systemName: "xmark.circle.fill") }
                    .foregroundStyle(PhotosTokens.ink3)
                    .accessibilityLabel(t("ios.photos.shared.remove_person", "Remove {name}", ["name": who]))
            }
        }
    }

    func load() async {
        detail = try? await model.api.sharedAlbum(album.id)
        if album.role == .owner, people.isEmpty { people = (try? await model.api.sharingPeople()) ?? [] }
    }
}

private struct SharedPhoto: Identifiable { let id: UInt32 }

/// A shared album's photo: the picture, and Remove from the album for what you added.
struct SharedPhotoView: View {
    let album: Int64
    let photo: UInt32
    let mine: Bool
    let close: () -> Void
    @Environment(PhotosModel.self) private var model

    var body: some View {
        ZStack(alignment: .top) {
            Color.black.ignoresSafeArea()
            RemoteImage(model.url(PhotosAPI.Paths.sharedFull(album, photo)), headers: model.headers, maxPixel: 2400, contentMode: .fit, placeholder: .black)
            HStack {
                Button(action: close) { Image(systemName: "xmark").font(.system(size: Metrics.type(17), weight: .semibold)) }
                    .accessibilityLabel(t("ios.photos.close", "Close"))
                Spacer()
                if mine {
                    Button(role: .destructive) {
                        Task {
                            do { _ = try await model.api.removeFromShared(album, [photo]); close() } catch { model.toaster.show(error.localizedDescription) }
                        }
                    } label: { Label(t("ios.photos.shared.remove", "Remove from the album"), systemImage: "trash") }
                }
            }
            .foregroundStyle(.white)
            .padding()
        }
    }
}

/// The owner invites a person (or the family) as a viewer or a contributor.
private struct InviteSheet: View {
    let album: Int64
    let people: [SharingPeople.Person]
    let done: (SharedAlbumDetail) -> Void
    @Environment(PhotosModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var who = "_family"
    @State private var role = Grant.Role.viewer

    var body: some View {
        NavigationStack {
            Form {
                Picker(t("ios.photos.shared.invite_who", "Who"), selection: $who) {
                    Text(t("ios.photos.shared.the_family", "The family")).tag("_family")
                    ForEach(people) { p in Text(p.name ?? p.username).tag(p.sub) }
                }
                Picker(t("ios.photos.shared.invite_role", "As"), selection: $role) {
                    Text(roleLabel(.viewer)).tag(Grant.Role.viewer)
                    Text(roleLabel(.editor)).tag(Grant.Role.editor)
                }
            }
            .navigationTitle(t("ios.photos.shared.invite", "Invite"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.photos.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("ios.photos.shared.invite", "Invite")) {
                        Task {
                            let g = Grant(grantee: who == "_family" ? .family : .person(who), role: role)
                            do { done(try await model.api.grant(album, g)); dismiss() } catch { model.toaster.show(error.localizedDescription) }
                        }
                    }
                }
            }
        }
        .presentationDetents([.medium])
    }
}

/// Settings › Family library: what the phone's backup sends there by itself (family.rs).
struct FamilyRulesSection: View {
    @Environment(PhotosModel.self) private var model
    @State private var rules: FamilyRules?
    @State private var people: [Person] = []

    var body: some View {
        Section {
            if let r = rules {
                Toggle(isOn: Binding(get: { r.on }, set: { v in save { $0.on = v } })) {
                    SettingLabel(t("ios.photos.family.auto", "Add from my phone's backup")) { IconChip("person.2.fill", .teal) }
                }
                if r.on {
                    // home: where your newest photo with a place was taken (the web asks the browser)
                    Button {
                        Task { if let h = await newestPlace() { save { $0.home = FamilyRules.Home(lat: h.0, lon: h.1, radius_m: $0.home?.radius_m ?? 200) } } }
                    } label: {
                        SettingLabel(t("ios.photos.family.at_home", "Taken at home"),
                                     subtitle: r.home.map { t("ios.photos.family.home_at", "Within {radius} m of {lat}, {lon}", ["radius": String(Int($0.radius_m)), "lat": String(format: "%.4f", $0.lat), "lon": String(format: "%.4f", $0.lon)]) } ?? t("ios.photos.family.no_home", "Not set")) { IconChip("mappin.circle.fill", .green) }
                    }
                    if r.home != nil {
                        Picker(selection: Binding(get: { Int(r.home?.radius_m ?? 200) }, set: { m in save { $0.home?.radius_m = Double(m) } })) {
                            ForEach([100, 200, 500, 1000], id: \.self) { m in Text(t("ios.photos.family.metres", "{count} m", ["count": String(m)])).tag(m) }
                        } label: { SettingLabel(t("ios.photos.family.radius", "Distance")) { IconChip("circle.dashed", .gray) } }
                    }
                    ForEach(people) { p in
                        Toggle(isOn: Binding(get: { r.people.contains(p.id) }, set: { on in save { rr in rr.people = on ? rr.people + [p.id] : rr.people.filter { $0 != p.id } } })) {
                            SettingLabel(p.name ?? "") { IconChip("person.crop.circle.fill", .blue) }
                        }
                    }
                }
            }
        } header: { Text(t("ios.photos.family.s_family", "Family library")) } footer: {
            Text(t("ios.photos.family.rules_note", "Photos your phone backs up go to the family library by themselves when they match a rule; everything else stays yours."))
        }
        .task {
            rules = try? await model.api.familyRules()
            people = ((try? await model.api.people()) ?? []).filter { $0.name != nil && $0.hidden != true }
        }
    }

    /// Where the newest of your last photos that has a place was taken.
    func newestPlace() async -> (Double, Double)? {
        guard let items = try? await model.timeline(.library) else { return nil }
        for item in items.prefix(30) {
            if let a = try? await model.api.asset(item.id), let lat = a.lat, let lon = a.lon { return (lat, lon) }
        }
        model.toaster.show(t("ios.photos.family.no_place", "None of your newest photos has a place."))
        return nil
    }

    func save(_ change: (inout FamilyRules) -> Void) {
        guard var r = rules else { return }
        change(&r)
        rules = r
        let next = r
        Task {
            do { rules = try await model.api.setFamilyRules(next) } catch { model.toaster.show(error.localizedDescription) }
        }
    }
}
