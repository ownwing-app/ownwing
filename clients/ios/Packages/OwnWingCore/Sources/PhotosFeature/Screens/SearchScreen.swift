import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore

/// Search (pages/Search.tsx): describe the photo in English, French or Arabic; names, places,
/// folders and captions too. Shows how the question was read and lets you drop parts of it.
struct SearchScreen: View {
    var initial: String = ""
    @Environment(PhotosModel.self) private var model
    @Environment(\.photos) private var style
    @State private var query = ""
    @State private var submitted = ""
    @State private var byDate = false
    @State private var result: Loadable<(items: [TimelineItem], info: SearchInfo)> = .idle
    @State private var people: [Person] = []
    @Environment(PhotosViewerHost.self) private var viewerHost
    @State private var selection = Set<UInt32>()
    @State private var selecting = false
    @State private var gridView: GridView = .flat
    @Namespace private var zoom
    static let tries = [t("ios.photos.chip.sunsets", "Sunsets"), t("ios.photos.chip.snow", "Snow"), t("ios.photos.chip.food", "Food"), t("ios.photos.chip.night", "Night"), t("ios.photos.chip.selfies", "Selfies"), t("ios.photos.chip.documents", "Documents"), t("ios.photos.chip.receipts", "Receipts"), t("ios.photos.chip.mountains", "Mountains"), t("ios.photos.chip.birthday_cake", "Birthday cake")]

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                if submitted.isEmpty { emptyState } else { results }
            }
            .padding(.bottom, 100)
        }
        .scrollIndicators(.hidden)
        .scrollDismissesKeyboard(.interactively)
        .photosPage()
        .navigationTitle(t("ios.photos.search", "Search"))
        .navigationBarTitleDisplayMode(.inline)
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: t("ios.photos.search_n", "Search {photos}", ["photos": PhotosFormat.count(model.status?.photos ?? 0, "photo")]))
        .onSubmit(of: .search) { run(query) }
        .task(id: "\(submitted)|\(byDate)|\(model.generation)") { await search() }
        .task { people = ((try? await model.api.people()) ?? []).filter { ($0.name ?? "").isEmpty == false && $0.hidden != true } }
        .onAppear { if !initial.isEmpty && submitted.isEmpty { query = initial; submitted = initial } }
    }

    func run(_ q: String) {
        let t = q.trimmingCharacters(in: .whitespaces)
        guard !t.isEmpty else { return }
        query = t
        submitted = t
    }

    func search() async {
        guard !submitted.isEmpty else { return }
        result = .loading(previous: result.value)
        do { result.finish(try await model.api.search(submitted, sortByDate: byDate)) } catch { result.fail(error) }
    }

    var emptyState: some View {
        VStack(alignment: .leading, spacing: 22) {
            PageHead(t("ios.photos.search", "Search"), note: t("ios.photos.describe_what_is_in_the", "Describe what is in the photo, in English, français or العربية. Names, places, folders and captions work too."))
            if !people.isEmpty {
                SectionHead(t("ios.photos.people", "People"))
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 14) {
                        ForEach(people.prefix(12)) { p in
                            Button { run(p.displayName) } label: {
                                VStack(spacing: 6) {
                                    FaceCircle(face: p.face, size: 64)
                                    Text(p.displayName).font(.system(size: Metrics.type(12.5), weight: .medium)).foregroundStyle(PhotosTokens.ink).lineLimit(1).frame(width: 72)
                                }
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(.horizontal, Metrics.gutter)
                }
            }
            SectionHead(t("ios.photos.try", "Try"))
            FlowLayout(spacing: 8, center: false) {
                ForEach(Self.tries, id: \.self) { t in PhotosChip(text: t) { run(t) } }
            }
            .padding(.horizontal, Metrics.gutter)
        }
    }

    @ViewBuilder var results: some View {
        let info = result.value?.info
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .firstTextBaseline) {
                Text(result.isLoading && result.value == nil ? t("ios.photos.searching", "Searching…") : PhotosFormat.count(info?.count ?? result.value?.items.count ?? 0, "photo"))
                    .font(.system(size: Metrics.type(26), weight: .bold)).tracking(-0.6)
                Spacer()
                SegmentedPicker(t("ios.photos.order", "Order"), selection: $byDate, options: [
                    (false, t("ios.photos.best_matches", "Best matches")),
                    (true, t("ios.photos.by_date", "By date")),
                ])
                .frame(width: 236)
            }
            if let info {
                if !info.chips.isEmpty {
                    FlowLayout(spacing: 6, center: false) {
                        ForEach(info.chips, id: \.self) { c in
                            Button { run(submitted.replacingOccurrences(of: c.source ?? c.label, with: "").trimmingCharacters(in: .whitespaces)) } label: {
                                HStack(spacing: 4) { Text(c.displayLabel); Image(systemName: "xmark").font(.system(size: Metrics.type(9), weight: .bold)) }
                                    .font(.system(size: Metrics.type(13), weight: .medium))
                                    .padding(.horizontal, 10).frame(minHeight: 28)
                                    .foregroundStyle(style.accent.text)
                                    .background(style.accent.soft, in: Capsule())
                            }
                            .buttonStyle(.plain)
                        }
                        if let rest = info.rest, !rest.isEmpty { Text(t("ios.photos.plus_rest", "+ “{rest}”", ["rest": rest])).font(.system(size: Metrics.type(13))).foregroundStyle(PhotosTokens.ink2) }
                    }
                }
                if let translated = info.translated, !translated.isEmpty, info.lang != "en" {
                    Text(info.lang == "ar" ? t("ios.photos.read_as_arabic", "Read as Arabic, also searched “{text}”", ["text": translated]) : t("ios.photos.read_as_french", "Read as French, also searched “{text}”", ["text": translated])).font(.system(size: Metrics.type(13))).foregroundStyle(PhotosTokens.ink3)
                }
            }
        }
        .padding(.horizontal, Metrics.gutter)
        if let items = result.value?.items {
            if items.isEmpty {
                PhotosEmpty(text: t("ios.photos.nothing_matches_yet_try_other", "Nothing matches yet. Try other words, or another language."), symbol: "magnifyingglass")
            } else {
                PhotoGrid(items: items, view: Binding(get: { byDate ? .gridM : .flat }, set: { _ in }), dayLabels: model.dayLabels, selection: $selection, selecting: $selecting, zoom: zoom) { i in
                    viewerHost.open(items, i, zoom: zoom)
                }
                .padding(.horizontal, 3)
            }
        } else if let e = result.error {
            ErrorBanner(e) { Task { await search() } }.padding(.horizontal, Metrics.gutter)
        }
    }
}
