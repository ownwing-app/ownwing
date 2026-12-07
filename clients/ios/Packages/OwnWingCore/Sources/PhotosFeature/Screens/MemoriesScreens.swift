import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore

/// Memories (pages/Memories.tsx): today's pick as the accent card, then shelves by kind.
struct MemoriesScreen: View {
    @Environment(PhotosModel.self) private var model
    @Environment(\.photos) private var style

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 26) {
                PageHead(t("ios.photos.memories", "Memories"), note: t("ios.photos.your_library_told_as_stories", "Your library told as stories: this date in other years, trips away, moments the photos share, people, seasons and years."))
                if let feed = model.memories.value {
                    if let f = feed.featured?.first { FeaturedMemory(memory: f) }
                    ForEach(feed.shelves) { shelf in
                        VStack(alignment: .leading, spacing: 12) {
                            SectionHead(shelf.title) { Text(PhotosFormat.number(shelf.memories.count)).font(PhotosType.meta) }
                            ScrollView(.horizontal, showsIndicators: false) {
                                LazyHStack(spacing: 12) {
                                    ForEach(shelf.memories) { MemoryCard(memory: $0) }
                                }
                                .padding(.horizontal, Metrics.gutter)
                                .scrollTargetLayout()
                            }
                            .scrollTargetBehavior(.viewAligned)
                        }
                    }
                    if feed.shelves.isEmpty && feed.featured == nil {
                        PhotosEmpty(text: t("ios.photos.memories_appear_as_the_library", "Memories appear as the library fills up: trips need photos with a place, moments need the search model."), symbol: "memories")
                    }
                } else if let e = model.memories.error {
                    ErrorBanner(e) { Task { await model.loadMemories() } }.padding(.horizontal, Metrics.gutter)
                } else {
                    Skeleton(height: 320).padding(.horizontal, Metrics.gutter)
                }
            }
            .padding(.bottom, 100)
        }
        .scrollIndicators(.hidden)
        .photosPage()
        .navigationTitle(t("ios.photos.memories", "Memories"))
        .navigationBarTitleDisplayMode(.inline)
        .task(id: model.generation) { await model.loadMemories() }
        .refreshable { await model.loadMemories() }
    }
}

/// The memory picked for today: the one accent card on the page.
struct FeaturedMemory: View {
    let memory: Memory
    @Environment(\.photos) private var style
    var body: some View {
        NavigationLink(value: route(memory)) {
            VStack(alignment: .leading, spacing: 14) {
                CoverMosaic(covers: Array((memory.covers ?? []).prefix(3))).frame(height: 230)
                VStack(alignment: .leading, spacing: 4) {
                    Text(memory.title).font(.system(size: Metrics.type(26), weight: .bold)).tracking(-0.6)
                    Text(memoryNote(memory)).font(.system(size: Metrics.type(14)))
                    Text(t("ios.photos.picked_for_today", "{kind} · picked for today", ["kind": kindLabel(memory.kind)])).font(.system(size: Metrics.type(12.5), weight: .semibold)).opacity(0.8).padding(.top, 2)
                }
                Text(t("ios.photos.open_memory", "Open memory →")).font(PhotosType.control)
                    .padding(.horizontal, Metrics.gutter).frame(minHeight: 40)
                    .foregroundStyle(PhotosTokens.primaryInk).background(PhotosTokens.primary, in: Capsule())
            }
            .foregroundStyle(style.accent.ink)
            .padding(14)
            .background(style.accent.gradient, in: RoundedRectangle(cornerRadius: PhotosTokens.rCard, style: .continuous))
        }
        .buttonStyle(.plain)
        .padding(.horizontal, Metrics.gutter)
    }
}

/// A shelf card: 3:4 cover (theme square, year 4:3, person round), title and note.
struct MemoryCard: View {
    let memory: Memory
    var body: some View {
        NavigationLink(value: route(memory)) {
            VStack(alignment: .leading, spacing: 7) {
                if memory.kind == "person" {
                    FaceCircle(face: memory.face, size: 150).frame(width: 160, height: 160)
                } else {
                    CoverMosaic(covers: Array((memory.covers ?? []).prefix(1)))
                        .frame(width: width, height: width / aspect)
                }
                Text(memory.title.isEmpty ? t("ios.photos.add_a_name", "Add a name") : memory.title).font(.system(size: Metrics.type(15), weight: .semibold)).foregroundStyle(memory.title.isEmpty ? PhotosTokens.ink3 : PhotosTokens.ink).lineLimit(1)
                Text(memoryNote(memory)).font(PhotosType.meta).foregroundStyle(PhotosTokens.ink3).lineLimit(1)
            }
            .frame(width: memory.kind == "person" ? 160 : width, alignment: .leading)
        }
        .buttonStyle(.plain)
    }
    var aspect: CGFloat { memory.kind == "theme" ? 1 : memory.kind == "year" ? 4.0 / 3 : 3.0 / 4 }
    var width: CGFloat { memory.kind == "year" ? 260 : 190 }
}

func route(_ m: Memory) -> PhotosRoute {
    if m.kind == "person", let p = m.person { return .person(Person(id: p, name: m.title.isEmpty ? nil : m.title, count: m.count, face: m.face)) }
    if m.kind == "theme", let q = m.query { return .search(q) }
    return .memory(m)
}

func kindLabel(_ k: String) -> String {
    switch k {
    case "on_this_day": return t("ios.photos.kind.on_this_day", "On this day")
    case "trip": return t("ios.photos.kind.trip", "Trip")
    case "theme": return t("ios.photos.kind.moment", "Moment")
    case "season": return t("ios.photos.kind.season", "Season")
    case "year": return t("ios.photos.kind.year_word", "Year")
    case "person": return t("ios.photos.kind.person", "Person")
    default: return t("ios.photos.kind.memory", "Memory")
    }
}

/// The web's notes per kind (memoryNote, Memories.tsx:63).
func memoryNote(_ m: Memory) -> String {
    let n = m.count.map { PhotosFormat.count($0, "photo") }
    switch m.kind {
    case "on_this_day":
        let y = m.from.map { String(PhotosFormat.year($0)) }
        return [[m.place, y].compactMap { $0 }.joined(separator: ", "), n].compactMap { $0?.isEmpty == false ? $0 : nil }.joined(separator: " · ")
    case "trip":
        var parts: [String] = []
        if let f = m.from, let toDate = m.to {
            let mf = DateFormatter(); mf.timeZone = TimeZone(identifier: "UTC"); mf.locale = I18n.locale; mf.setLocalizedDateFormatFromTemplate("MMMM")
            let a = mf.string(from: PhotosFormat.date(f)), b = mf.string(from: PhotosFormat.date(toDate))
            parts.append(a == b ? "\(a) \(PhotosFormat.year(toDate))" : "\(a) – \(b) \(PhotosFormat.year(toDate))")
        }
        if let d = m.days { parts.append(PhotosFormat.count(d, "day")) }
        if let n { parts.append(n) }
        return parts.joined(separator: " · ")
    case "year":
        return [n, m.places.map { PhotosFormat.count($0, "place") }].compactMap { $0 }.joined(separator: " · ")
    default:
        return n ?? ""
    }
}

/// A memory's photos (the web's /memories/:id: the range, headed by title and note).
struct MemoryScreen: View {
    let memory: Memory
    var body: some View {
        if let q = memory.timeline {
            PhotoListScreen(query: q, title: memory.title) { PageHead(memory.title, note: memoryNote(memory)) }
        } else {
            PhotosEmpty(text: t("ios.photos.this_memory_has_no_photos", "This memory has no photos any more."))
        }
    }
}
