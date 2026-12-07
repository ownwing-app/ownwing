import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore

/// Similar photos (pages/Similar.tsx): moments shot more than once, the best of each ringed;
/// tap another to keep it instead; trash the rest per group or all at once (with Undo).
struct SimilarScreen: View {
    @Environment(PhotosModel.self) private var model
    @Environment(\.photos) private var style
    @State private var data: Loadable<SimilarGroups> = .idle
    @State private var pick: [UInt32: UInt32] = [:]
    @AppStorage("photos.similar-kept") private var keptRaw = ""

    var keptWhole: Set<UInt32> { Set(keptRaw.split(separator: ",").compactMap { UInt32($0) }) }
    var groups: [SimilarGroup] { (data.value?.groups ?? []).filter { !keptWhole.contains($0.id) && $0.photos.count > 1 } }
    func keep(_ g: SimilarGroup) -> UInt32 { pick[g.id] ?? g.id }
    func extra(_ g: SimilarGroup) -> [UInt32] { g.photos.map(\.id).filter { $0 != keep(g) } }
    var totalExtra: Int { groups.reduce(0) { $0 + $1.photos.count - 1 } }

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 16) {
                PageHead(t("ios.photos.similar_photos", "Similar photos"), note: data.value == nil ? nil : groups.isEmpty
                         ? t("ios.photos.no_near_duplicates", "No near-duplicates left. Bursts and retakes show up here as you take them.")
                         : t("ios.photos.moments_shot_twice", "{n} moments shot more than once. Photos ringed the best of each: a favourite first, then the sharpest. Tap another photo to keep it instead.", ["n": groups.count])) {
                    if !groups.isEmpty {
                        Button { Task { await trashAll() } } label: { Label(t("ios.photos.keep_best_trash", "Keep the best, trash {n}", ["n": totalExtra]), systemImage: "trash") }
                            .buttonStyle(.photos(.primary, compact: true))
                    }
                }
                if data.value == nil {
                    if let e = data.error { ErrorBanner(e) { Task { await load() } }.padding(.horizontal, Metrics.gutter) }
                    else { ForEach(0..<3, id: \.self) { _ in Skeleton(height: 190).padding(.horizontal, Metrics.gutter) } }
                }
                ForEach(groups) { g in group(g) }
            }
            .padding(.bottom, 100)
        }
        .photosPage()
        .navigationTitle(t("ios.photos.similar_photos", "Similar photos"))
        .navigationBarTitleDisplayMode(.inline)
        .task(id: model.generation) { await load() }
    }

    func load() async {
        if data.value == nil { data.start() }
        do { data.finish(try await model.api.similarGroups()) } catch { data.fail(error) }
    }

    func trashAll() async {
        let ids = groups.flatMap(extra)
        _ = await model.trash(ids)
    }

    @ViewBuilder func group(_ g: SimilarGroup) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text(PhotosFormat.dateline(g.taken)).font(PhotosType.dateline)
                    Text(t("ios.photos.clock_and_count", "{time} · {photos}", ["time": PhotosFormat.clock(g.taken), "photos": PhotosFormat.count(g.photos.count, "photo")])).font(PhotosType.meta).foregroundStyle(PhotosTokens.ink3)
                }
                Spacer()
                Button(t("ios.photos.keep_all", "Keep all")) { withAnimation(style.spring) { keptRaw = (keptWhole.union([g.id])).map(String.init).joined(separator: ",") } }
                    .buttonStyle(.photos(.ghost, compact: true))
                Button { Task { _ = await model.trash(extra(g)) } } label: { Label(t("ios.photos.trash_n", "Trash {n}", ["n": g.photos.count - 1]), systemImage: "trash") }
                    .buttonStyle(.photos(.danger, compact: true))
            }
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(g.photos) { p in
                        let kept = keep(g) == p.id
                        Button { withAnimation(style.spring) { pick[g.id] = p.id }; Haptics.selection() } label: {
                            RemoteImage(model.thumb(p.key, .medium), headers: model.headers, maxPixel: 500, placeholder: PhotosTokens.tileEmpty)
                                .frame(width: 150 * aspect(p), height: 150)
                                .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                                .overlay {
                                    RoundedRectangle(cornerRadius: 12, style: .continuous)
                                        .strokeBorder(kept ? style.accent.accent : .clear, lineWidth: 3)
                                }
                                .overlay(alignment: .topTrailing) {
                                    if kept {
                                        Image(systemName: "checkmark").font(.system(size: Metrics.type(11), weight: .heavy))
                                            .foregroundStyle(style.accent.ink).frame(width: 24, height: 24)
                                            .background(style.accent.accent, in: Circle()).padding(6)
                                    }
                                }
                                .overlay(alignment: .bottomLeading) {
                                    if p.favorite == true { Image(systemName: "heart.fill").foregroundStyle(.white).shadow(radius: 2).padding(7) }
                                }
                                .opacity(kept ? 1 : 0.78)
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(kept ? t("ios.photos.kept", "Kept") : t("ios.photos.keep_this_one", "Keep this one instead"))
                    }
                }
                .padding(.horizontal, Metrics.gutter)
            }
            .padding(.horizontal, -16)
            NavigationLink(value: PhotosRoute.moreLike(g.id)) {
                Label(t("ios.photos.see_them_larger", "See them larger"), systemImage: "arrow.up.left.and.arrow.down.right").font(.system(size: Metrics.type(13.5), weight: .semibold)).foregroundStyle(style.accent.text)
            }
        }
        .padding(16)
        .background(PhotosTokens.surface, in: RoundedRectangle(cornerRadius: PhotosTokens.rCard, style: .continuous))
        .padding(.horizontal, Metrics.gutter)
    }

    func aspect(_ p: SimilarPhoto) -> CGFloat {
        guard let w = p.w, let h = p.h, h > 0 else { return 1 }
        return CGFloat(max(0.5, min(1.8, Double(w) / Double(h))))
    }
}
