import SwiftUI
#if canImport(UIKit)
import UIKit
#endif
import OwnWingCore
import OwnWingUI
import PhotosCore

/// People (pages/People.tsx): hidden toggle, merge mode, pets; "Same person?" pairs; named people,
/// then "Not named yet".
struct PeopleScreen: View {
    @Environment(PhotosModel.self) private var model
    @Environment(\.photos) private var style
    @State private var people: Loadable<[Person]> = .idle
    @State private var pairs: [PeopleSuggestions.Pair] = []
    @State private var showHidden = false
    @State private var merging = false
    @State private var picked: [Int64] = []
    @State private var confirmMerge = false

    var visible: [Person] { (people.value ?? []).filter { showHidden || $0.hidden != true } }
    var named: [Person] { visible.filter { ($0.name ?? "").isEmpty == false } }
    var unnamed: [Person] { visible.filter { ($0.name ?? "").isEmpty } }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 22) {
                PageHead(t("ios.photos.people", "People"), note: t("ios.photos.faces_are_found_on_your", "Faces are found on your server (nothing leaves it) and grouped automatically. Name someone to search for them; merge the same person found twice.")) {
                    HStack(spacing: 8) {
                        if merging {
                            Button(t("ios.photos.cancel", "Cancel")) { withAnimation(style.spring) { merging = false; picked = [] } }.buttonStyle(.photos(.secondary, compact: true))
                            Button(t("ios.photos.merge_n", "Merge {n}", ["n": picked.count])) { confirmMerge = true }.buttonStyle(.photos(.primary, compact: true)).disabled(picked.count < 2)
                        } else {
                            Button { withAnimation(style.spring) { showHidden.toggle() } } label: { Label(showHidden ? t("ios.photos.hide_hidden", "Hide hidden") : t("ios.photos.hidden", "Hidden"), systemImage: showHidden ? "eye.slash" : "eye") }
                                .buttonStyle(.photos(.secondary, compact: true))
                            Button { withAnimation(style.spring) { merging = true } } label: { Label(t("ios.photos.merge", "Merge"), systemImage: "person.2") }
                                .buttonStyle(.photos(.secondary, compact: true))
                            NavigationLink(value: PhotosRoute.collection(.pets)) { Label(t("ios.photos.pets", "Pets"), systemImage: "pawprint") }
                                .buttonStyle(.photos(.secondary, compact: true))
                        }
                    }
                    .padding(.top, 4)
                }
                if !pairs.isEmpty && !merging { suggestions }
                if people.value != nil {
                    if visible.isEmpty { PhotosEmpty(text: t("ios.photos.no_people_yet_faces_appear", "No people yet. Faces appear here as photos are scanned."), symbol: "person.crop.circle") }
                    if !named.isEmpty { grid(named) }
                    if !unnamed.isEmpty {
                        SectionHead(t("ios.photos.not_named_yet", "Not named yet"))
                        grid(unnamed)
                    }
                } else if let e = people.error {
                    ErrorBanner(e) { Task { await load() } }.padding(.horizontal, Metrics.gutter)
                } else {
                    Skeleton(height: 300).padding(.horizontal, Metrics.gutter)
                }
            }
            .padding(.bottom, 100)
        }
        .scrollIndicators(.hidden)
        .photosPage()
        .navigationTitle(t("ios.photos.people", "People"))
        .navigationBarTitleDisplayMode(.inline)
        .task(id: model.generation) { await load() }
        .refreshable { await load() }
        .confirmationDialog(t("ios.photos.merge_people_into_one", "Merge {n} people into one?", ["n": picked.count]), isPresented: $confirmMerge, titleVisibility: .visible) {
            Button(t("ios.photos.merge", "Merge")) { Task { await merge() } }
        }
    }

    func load() async {
        if people.value == nil { people.start() }
        do {
            async let p = model.api.people()
            async let s = model.api.peopleSuggestions()
            people.finish(try await p)
            pairs = (try? await s)?.pairs ?? []
        } catch { people.fail(error) }
    }

    /// Into a named person first, then whoever has the most photos (the web's rule).
    func merge() async {
        let chosen = (people.value ?? []).filter { picked.contains($0.id) }
        guard let into = chosen.first(where: { ($0.name ?? "").isEmpty == false }) ?? chosen.max(by: { ($0.count ?? 0) < ($1.count ?? 0) }) else { return }
        do {
            try await model.api.mergePeople(picked, into: into.id)
            model.toaster.show(t("ios.photos.merged_into", "Merged into {name}", ["name": into.displayName]))
            merging = false; picked = []
            model.changed()
        } catch { model.toaster.error(Loadable<Int>.apiError(error).localizedDescription) }
    }

    var suggestions: some View {
        VStack(alignment: .leading, spacing: 12) {
            SectionHead(t("ios.photos.same_person_2", "Same person?"))
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 12) {
                    ForEach(pairs, id: \.a.id) { pair in
                        PhotosCard {
                            VStack(spacing: 12) {
                                HStack(spacing: -10) {
                                    FaceCircle(face: pair.a.face, size: 64).overlay(Circle().stroke(PhotosTokens.surface, lineWidth: 3))
                                    FaceCircle(face: pair.b.face, size: 64).overlay(Circle().stroke(PhotosTokens.surface, lineWidth: 3))
                                }
                                HStack(spacing: 8) {
                                    Button(t("ios.photos.not_the_same", "Not the same")) { Task { try? await model.api.notSamePerson(pair.a.id, pair.b.id); pairs.removeAll { $0 == pair } } }
                                        .buttonStyle(.photos(.ghost, compact: true))
                                    Button(t("ios.photos.same_person", "Same person")) {
                                        Task {
                                            let into = (pair.a.name ?? "").isEmpty ? pair.b : pair.a
                                            try? await model.api.mergePeople([pair.a.id, pair.b.id], into: into.id)
                                            pairs.removeAll { $0 == pair }
                                            model.changed()
                                        }
                                    }
                                    .buttonStyle(.photos(.primary, compact: true))
                                }
                            }
                        }
                        .frame(width: 260)
                    }
                }
                .padding(.horizontal, Metrics.gutter)
            }
        }
    }

    func grid(_ list: [Person]) -> some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 104), spacing: 10)], spacing: 10) {
            ForEach(list) { p in
                let isPicked = picked.contains(p.id)
                Group {
                    if merging {
                        Button {
                            Haptics.selection()
                            if isPicked { picked.removeAll { $0 == p.id } } else { picked.append(p.id) }
                        } label: { PersonCard(person: p, picked: isPicked) }
                    } else {
                        NavigationLink(value: PhotosRoute.person(p)) { PersonCard(person: p) }
                    }
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.horizontal, Metrics.gutter)
    }
}

struct PersonCard: View {
    let person: Person
    var picked = false
    @Environment(\.photos) private var style
    var body: some View {
        VStack(spacing: 8) {
            FaceCircle(face: person.face, size: 76)
                .overlay { if picked { Circle().strokeBorder(style.accent.accent, lineWidth: 4) } }
                .opacity(person.hidden == true ? 0.5 : 1)
            Text((person.name ?? "").isEmpty ? t("ios.photos.add_a_name", "Add a name") : person.name!)
                .font(.system(size: Metrics.type(14), weight: .semibold))
                .foregroundStyle((person.name ?? "").isEmpty ? PhotosTokens.ink3 : PhotosTokens.ink).lineLimit(1)
            Text(PhotosFormat.number(person.count ?? 0)).font(PhotosType.meta).foregroundStyle(PhotosTokens.ink3)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 14)
        .background(PhotosTokens.surface, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
    }
}

/// One person: big face, the name (type to set it), Hide this person, "Maybe X too", their photos.
struct PersonScreen: View {
    let person: Person
    @Environment(PhotosModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var hidden = false
    @State private var maybe: [MaybeFaces.Candidate] = []
    @FocusState private var editing: Bool

    var body: some View {
        PhotoListScreen(query: .person(person.id), title: person.displayName) {
            VStack(alignment: .leading, spacing: 14) {
                FaceCircle(face: person.face, size: 120).shadow(color: .black.opacity(0.12), radius: 12, y: 6)
                TextField(t("ios.photos.add_a_name", "Add a name"), text: $name)
                    .font(.system(size: Metrics.type(34), weight: .bold)).tracking(-1)
                    .focused($editing)
                    .submitLabel(.done)
                    .onSubmit { Task { await saveName() } }
                    .onChange(of: editing) { _, now in if !now { Task { await saveName() } } }
                Text(PhotosFormat.count(person.count ?? 0, "photo")).font(PhotosType.meta).foregroundStyle(PhotosTokens.ink3)
                Button(hidden ? t("ios.photos.show_in_people", "Show in People") : t("ios.photos.hide_this_person", "Hide this person")) { Task { await toggleHidden() } }.buttonStyle(.photos(.secondary, compact: true))
                if !maybe.isEmpty { maybeRow }
            }
            .padding(.horizontal, Metrics.gutter)
        }
        .onAppear { name = person.name ?? ""; hidden = person.hidden ?? false }
        .task { maybe = (try? await model.api.maybeFaces(person.id)) ?? [] }
    }

    func saveName() async {
        let new = name.trimmingCharacters(in: .whitespaces)
        guard new != (person.name ?? "") else { return }
        do {
            try await model.api.renamePerson(person.id, name: new)
            model.toaster.show(new.isEmpty ? t("ios.photos.name_removed", "Name removed") : t("ios.photos.named", "Named {name}", ["name": new]))
            model.changed()
        } catch { model.toaster.error(Loadable<Int>.apiError(error).localizedDescription) }
    }

    func toggleHidden() async {
        do {
            try await model.api.setPersonHidden(person.id, !hidden)
            hidden.toggle()
            model.changed()
            if hidden { dismiss() }
        } catch { model.toaster.error(Loadable<Int>.apiError(error).localizedDescription) }
    }

    var maybeRow: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text(t("ios.photos.maybe_too", "Maybe {name} too", ["name": person.displayName])).font(PhotosType.section)
                Spacer()
                Button(t("ios.photos.all_n_are", "All {n} are", ["n": maybe.count])) {
                    Task {
                        for c in maybe { _ = try? await model.api.assignFace(c.face, to: person.id) }
                        maybe = []; model.changed()
                    }
                }
                .buttonStyle(.photos(.secondary, compact: true))
            }
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 12) {
                    ForEach(maybe, id: \.face) { c in
                        VStack(spacing: 6) {
                            FaceCircle(face: c.face, size: 72)
                            HStack(spacing: 6) {
                                Button { Task { try? await model.api.faceIsNot(c.face, person: person.id); maybe.removeAll { $0 == c } } } label: { Image(systemName: "xmark") }
                                Button { Task { _ = try? await model.api.assignFace(c.face, to: person.id); maybe.removeAll { $0 == c }; model.changed() } } label: { Image(systemName: "checkmark") }
                            }
                            .buttonStyle(.photos(.secondary, compact: true))
                        }
                    }
                }
            }
        }
    }
}
