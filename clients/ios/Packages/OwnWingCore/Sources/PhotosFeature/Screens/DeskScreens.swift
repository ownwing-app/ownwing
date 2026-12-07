import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore

/// The sorter's labels (Desk.tsx CAT_LABEL) and the review's five choices (Review.tsx CHOICES).
enum SorterCategory {
    static let labels: [String: String] = [
        "camera": t("ios.photos.cat.camera", "Camera"), "received": t("ios.photos.cat.without_camera", "Without camera info"), "screenshot": t("ios.photos.cat.screenshot", "Screenshot"), "meme": t("ios.photos.cat.meme", "Meme or graphic"),
        "document": t("ios.photos.cat.document", "Document"), "unsure": t("ios.photos.cat.to_review", "To review"), "duplicate": t("ios.photos.cat.duplicate", "Duplicate"),
    ]
    static let choices: [(key: String, label: String, folder: String, symbol: String)] = [
        ("camera", t("ios.photos.cat.camera", "Camera"), "Camera", "camera"),
        ("received", t("ios.photos.cat.photo_no_camera", "Photo, no camera"), "Photos without camera info", "photo"),
        ("screenshot", t("ios.photos.cat.screenshot", "Screenshot"), "Screenshots", "iphone"),
        ("meme", t("ios.photos.cat.meme", "Meme or graphic"), "Memes & graphics", "face.smiling"),
        ("document", t("ios.photos.cat.document_or_receipt", "Document or receipt"), "Documents & receipts", "doc.text"),
    ]
    static func label(_ k: String) -> String { labels[k] ?? k }

    static func ago(_ at: Int64, now: Date = Date()) -> String {
        let s = now.timeIntervalSince1970 - Double(at)
        if s < 90 { return t("ios.photos.ago.now", "just now") }
        if s < 3600 { return t("ios.photos.ago.minutes", "{n} min ago", ["n": Int((s / 60).rounded())]) }
        if s < 86400 { return t("ios.photos.ago.h", "{n} h ago", ["n": Int((s / 3600).rounded())]) }
        return t("ios.photos.ago.d", "{n} d ago", ["n": Int((s / 86400).rounded())])
    }
}

/// The Desk (pages/Desk.tsx): the inbox sorter, Similar, Tidy a folder, the latest moves and the
/// To review queue.
struct DeskScreen: View {
    @Environment(PhotosModel.self) private var model
    @Environment(\.photos) private var style
    @State private var st: Loadable<SorterStatus> = .idle
    @State private var tidyFolder = "To review"
    @State private var tidy: (folder: String, plan: [SorterPlanItem])?
    @State private var reviewing: ReviewStart?
    @AppStorage(ReviewDeck.storeKey) private var storedLabels = "{}"

    struct ReviewStart: Identifiable { let id = UUID(); var start: UInt32?; var prefill = false }

    var waiting: Int { ReviewDeck.decode(storedLabels).count }

    var body: some View {
        PhotoListScreen(query: .folder("To review"), title: t("ios.photos.desk", "Desk"), emptyText: t("ios.photos.nothing_waiting_the_sorter_was", "Nothing waiting. The sorter was sure about everything."), fileAs: true, onOpen: { id in reviewing = ReviewStart(start: id) }) {
            VStack(alignment: .leading, spacing: 16) {
                PageHead(t("ios.photos.desk", "Desk"), note: t("ios.photos.new_iphone_uploads_arrive_in", "New iPhone uploads arrive in Camera Uploads; the sorter files them into Camera, Screenshots, Memes & graphics, Documents & receipts or Photos without camera info, by date. What it cannot tell waits below."))
                if let s = st.value {
                    sorterCard(s)
                    NavigationLink(value: PhotosRoute.similar) {
                        DeskCard(title: t("ios.photos.similar_photos", "Similar photos"), symbol: "square.on.square") {
                            Text(t("ios.photos.bursts_and_retakes_of_the", "Bursts and retakes of the same moment, with the best shot of each picked out. Keep the best, trash the rest, with undo.")).deskNote()
                            Label(t("ios.photos.open", "Open"), systemImage: "arrow.forward").labelStyle(TrailingIcon()).font(.system(size: Metrics.type(14), weight: .semibold)).foregroundStyle(style.accent.text)
                        }
                    }
                    .buttonStyle(.plain)
                    tidyCard
                    if !s.recent.isEmpty { latestMoves(s) }
                    reviewHead(s)
                } else if let e = st.error {
                    ErrorBanner(e) { Task { await load() } }.padding(.horizontal, Metrics.gutter)
                } else {
                    Skeleton(height: 180).padding(.horizontal, Metrics.gutter)
                    Skeleton(height: 90).padding(.horizontal, Metrics.gutter)
                }
            }
        }
        .task(id: model.generation) { await load() }
        .fullScreenCover(item: $reviewing, onDismiss: { Task { await load() } }) { r in
            ReviewDeck(start: r.start, prefill: r.prefill)
        }
    }

    func load() async {
        if st.value == nil { st.start() }
        do { st.finish(try await model.api.sorter()) } catch { st.fail(error) }
    }

    func setMode(_ mode: String) async {
        do {
            try await model.api.setSorterMode(mode)
            await load()
            model.toaster.show(mode == "active" ? t("ios.photos.sorter_now_files", "The sorter now files new uploads") : mode == "shadow" ? t("ios.photos.shadow_mode", "Shadow mode: deciding, not moving") : t("ios.photos.sorter_paused", "Sorter paused"))
        } catch { model.toaster.error(Loadable<Int>.apiError(error).localizedDescription) }
    }

    func undo(_ batch: String) async {
        _ = try? await model.api.undo(batch: batch)
        model.changed()
        model.toaster.show(t("ios.photos.moved_back", "Moved back to Camera Uploads"))
    }

    @ViewBuilder func sorterCard(_ s: SorterStatus) -> some View {
        DeskCard(title: t("ios.photos.inbox_sorter", "Inbox sorter"), symbol: "tray") {
            SegmentedPicker(t("ios.photos.sorter_mode", "Sorter mode"), selection: Binding(get: { s.mode }, set: { m in Task { await setMode(m) } }), options: [
                ("active", t("ios.photos.files_uploads", "Files uploads")),
                ("shadow", t("ios.photos.shadow", "Shadow")),
                ("off", t("ios.photos.gate.paused", "Paused")),
            ])
            Text(s.mode == "shadow" ? t("ios.photos.desk_shadow_note", "Shadow: it decides for every upload but moves nothing, so you can compare it with the old inbox service before switching over.")
                 : s.mode == "active" ? t("ios.photos.desk_active_note", "It files every upload once it has been untouched for two minutes. Live Photo halves move together; exact copies go to Duplicates.")
                 : t("ios.photos.sorter_paused_note", "Paused: uploads stay in Camera Uploads.")).deskNote()
            if let l = s.learned, let acc = l.accuracy {
                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    Image(systemName: "brain").foregroundStyle(style.accent.text)
                    Text(LocalizedStringKey(t("ios.photos.learned_from_folders", "Learned from your folders: **{accuracy}%** right on {held} photos it had not seen, sure about {share}% of them ({precision}% right when sure).", ["accuracy": Int((acc * 100).rounded()), "held": l.held_out ?? 0, "share": Int(((l.trusted_share ?? 0) * 100).rounded()), "precision": Int(((l.trusted_precision ?? 0) * 100).rounded())])))
                }
                .font(.system(size: Metrics.type(13.5))).foregroundStyle(PhotosTokens.ink2)
            }
            if let a = s.agreement, a.checked > 0 {
                Text(LocalizedStringKey(t("ios.photos.agreement", "**{agree} of {checked}** uploads the old service filed went where this sorter would have put them.", ["agree": a.agree, "checked": a.checked]))).font(.system(size: Metrics.type(13.5))).foregroundStyle(PhotosTokens.ink2)
            }
        }
    }

    var tidyCard: some View {
        DeskCard(title: t("ios.photos.tidy_a_folder", "Tidy a folder"), symbol: "paintbrush") {
            HStack(spacing: 8) {
                TextField(t("ios.photos.folder_to_tidy", "Folder to tidy"), text: $tidyFolder)
                    .textInputAutocapitalization(.never).autocorrectionDisabled()
                    .padding(.horizontal, 12).frame(height: 40)
                    .background(PhotosTokens.surface2, in: RoundedRectangle(cornerRadius: PhotosTokens.rControl, style: .continuous))
                    .onSubmit { Task { await plan() } }
                Button(t("ios.photos.preview", "Preview")) { Task { await plan() } }.buttonStyle(.photos(.secondary, compact: true))
            }
            if let tp = tidy {
                let moving = tp.plan.filter(\.moves)
                if moving.isEmpty {
                    Text(t("ios.photos.everything_in_folder", "Everything in {folder} is already where the sorter would put it.", ["folder": tp.folder])).deskNote()
                } else {
                    let byDest = Dictionary(grouping: moving, by: \.dest).map { ($0.key, $0.value.count) }.sorted { $0.1 > $1.1 }
                    VStack(spacing: 6) {
                        ForEach(byDest.prefix(8), id: \.0) { d, n in
                            HStack { Text(d).lineLimit(1); Spacer(); Text(PhotosFormat.number(n)).monospacedDigit().foregroundStyle(PhotosTokens.ink2) }
                                .font(.system(size: Metrics.type(14)))
                        }
                    }
                    Text(t("ios.photos.desk.moves_real", "Moves real files.")).deskNote()
                    HStack {
                        Button(t("ios.photos.cancel", "Cancel")) { withAnimation(style.spring) { tidy = nil } }.buttonStyle(.photos(.ghost, compact: true))
                        Spacer()
                        Button(t("ios.photos.move_n", "Move {n}", ["n": moving.count])) { Task { await applyTidy(moving.map(\.id)) } }.buttonStyle(.photos(.primary, compact: true))
                    }
                }
            }
        }
    }

    func plan() async {
        let f = tidyFolder.trimmingCharacters(in: .whitespaces)
        guard !f.isEmpty else { return }
        do {
            let p = try await model.api.sorterPlan(SorterPlanRequest(folder: f))
            withAnimation(style.spring) { tidy = (f, p) }
        } catch { model.toaster.error(Loadable<Int>.apiError(error).localizedDescription) }
    }

    func applyTidy(_ ids: [UInt32]) async {
        tidy = nil
        await model.act({ r in t("ios.photos.n_photos_filed", "{n, plural, one {# photo filed} other {# photos filed}}", ["n": r.count]) }) { try await model.api.fileSorted(SorterFileRequest(ids: ids)) }
        await load()
    }

    @ViewBuilder func latestMoves(_ s: SorterStatus) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            SectionHead(t("ios.photos.latest_moves", "Latest moves"))
            VStack(spacing: 0) {
                ForEach(Array(s.recent.prefix(12).enumerated()), id: \.offset) { i, r in
                    MoveRow(r: r) { if let b = r.batch { Task { await undo(b) } } }
                    if i < min(12, s.recent.count) - 1 { Divider().padding(.leading, 72) }
                }
            }
            .background(PhotosTokens.surface, in: RoundedRectangle(cornerRadius: PhotosTokens.rCard, style: .continuous))
            .padding(.horizontal, Metrics.gutter)
        }
    }

    @ViewBuilder func reviewHead(_ s: SorterStatus) -> some View {
        let n = s.review_count ?? 0
        VStack(alignment: .leading, spacing: 10) {
            Text(t("ios.photos.needs_your_eye", "Needs your eye")).font(PhotosType.section).tracking(-0.4)
            Text(n > 0 ? t("ios.photos.in_to_review", "{n} in To review. Go through them one by one with the model's view of each, or select several below and choose File as.", ["n": n]) : t("ios.photos.nothing_in_to_review", "Nothing waiting in To review."))
                .font(PhotosType.body).foregroundStyle(PhotosTokens.ink2)
            if n > 0 {
                HStack(spacing: 8) {
                    Button { reviewing = ReviewStart() } label: {
                        Label(t("ios.photos.review_one_by_one", "Review one by one") + (waiting > 0 ? t("ios.photos.n_labelled", " · {n} labelled", ["n": waiting]) : ""), systemImage: "rectangle.on.rectangle.angled")
                    }
                    .buttonStyle(.photos(.primary, compact: true))
                    if let c = s.confident, c > 0 {
                        Button(t("ios.photos.pre_label", "Pre-label {n} it is sure about", ["n": c])) { reviewing = ReviewStart(prefill: true) }.buttonStyle(.photos(.secondary, compact: true))
                    }
                }
            }
        }
        .padding(.horizontal, Metrics.gutter).padding(.top, 8)
    }
}

/// One line of the sorter's log: the photo, file name, category → folder, why, when, put back.
private struct MoveRow: View {
    let r: SorterDecision
    let putBack: () -> Void
    @Environment(PhotosModel.self) private var model
    @Environment(\.photos) private var style

    var body: some View {
        let name = r.path.split(separator: "/").last.map(String.init) ?? r.path
        let dupe = r.category == "duplicate"
        HStack(alignment: .top, spacing: 12) {
            Group {
                if let k = r.key {
                    RemoteImage(model.thumb(k, .medium), headers: model.headers, maxPixel: 160, placeholder: PhotosTokens.tileEmpty)
                        .overlay(alignment: .bottomLeading) {
                            if r.kind == "video" {
                                HStack(spacing: 2) { Image(systemName: "play.fill"); Text(r.duration_ms.map { PhotosFormat.duration($0 / 1000) } ?? "") }
                                    .font(.system(size: Metrics.type(9), weight: .bold)).foregroundStyle(.white).padding(3)
                            }
                        }
                } else {
                    ZStack { PhotosTokens.surface2; Image(systemName: "photo.on.rectangle").foregroundStyle(PhotosTokens.ink3) }
                        .accessibilityLabel(t("ios.photos.no_preview_the_file_has", "No preview: the file has moved on or was not indexed"))
                }
            }
            .frame(width: 48, height: 48)
            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
            VStack(alignment: .leading, spacing: 3) {
                Text(name).font(.system(size: Metrics.type(14.5), weight: .semibold)).lineLimit(1)
                HStack(spacing: 5) {
                    Text(SorterCategory.label(r.category))
                        .font(.system(size: Metrics.type(11.5), weight: .semibold))
                        .padding(.horizontal, 7).frame(height: 20)
                        .background(r.category == "unsure" ? style.accent.soft : PhotosTokens.surface2, in: Capsule())
                    Image(systemName: "arrow.forward").font(.system(size: Metrics.type(10), weight: .bold)).foregroundStyle(PhotosTokens.ink3)
                    if r.applied {
                        NavigationLink(value: PhotosRoute.folder(r.dest)) {
                            Text(r.dest).font(.system(size: Metrics.type(13), weight: .medium)).lineLimit(1).truncationMode(.middle)
                                .foregroundStyle(PhotosTokens.ink)
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(t("ios.photos.go_to_folder", "Go to folder {name}", ["name": r.dest]))
                    } else {
                        Text(r.dest).font(.system(size: Metrics.type(13))).lineLimit(1).foregroundStyle(PhotosTokens.ink2)
                    }
                }
                Text(dupe ? t("ios.photos.same_as", "Same as {name}", ["name": r.now_path ?? r.reason.replacingOccurrences(of: "exact copy of ", with: "")]) : r.reason)
                    .font(.system(size: Metrics.type(12.5))).foregroundStyle(PhotosTokens.ink3).lineLimit(2)
                Text(r.applied ? SorterCategory.ago(r.at) : t("ios.photos.would_file", "would file, {when}", ["when": SorterCategory.ago(r.at)])).font(PhotosType.meta).foregroundStyle(PhotosTokens.ink3)
            }
            Spacer(minLength: 0)
            if r.applied, r.batch != nil {
                Button(action: putBack) { Image(systemName: "arrow.uturn.backward").frame(width: 36, height: 36) }
                    .buttonStyle(.plain).foregroundStyle(PhotosTokens.ink2)
                    .accessibilityLabel(t("ios.photos.put_back_in_camera_uploads", "Put back in Camera Uploads"))
            }
        }
        .padding(12)
    }
}

struct DeskCard<Content: View>: View {
    let title: String
    let symbol: String
    @ViewBuilder var content: Content
    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Label(title, systemImage: symbol).font(.system(size: Metrics.type(17), weight: .semibold))
            content
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(18)
        .background(PhotosTokens.surface, in: RoundedRectangle(cornerRadius: PhotosTokens.rCard, style: .continuous))
        .padding(.horizontal, Metrics.gutter)
    }
}

struct TrailingIcon: LabelStyle {
    func makeBody(configuration: Configuration) -> some View { HStack(spacing: 4) { configuration.title; configuration.icon } }
}

extension Text {
    func deskNote() -> some View { font(.system(size: Metrics.type(13.5))).foregroundStyle(PhotosTokens.ink2).fixedSize(horizontal: false, vertical: true) }
}

// MARK: review deck

/// The review deck (pages/Review.tsx): one photo at a time with the model's view of it; a label
/// per photo, kept on this device until "Apply"; then one move per folder and one undo for all.
struct ReviewDeck: View {
    var start: UInt32?
    var prefill = false
    static let storeKey = "photos.review-labels"

    @Environment(PhotosModel.self) private var model
    @Environment(\.photos) private var style
    @Environment(\.dismiss) private var dismiss
    @AppStorage(ReviewDeck.storeKey) private var stored = "{}"
    @State private var review: Loadable<SorterReview> = .idle
    @State private var index = 0
    @State private var history: [Int] = []
    @State private var tab = 0
    @State private var confirming = false
    @State private var applying = false

    static func decode(_ s: String) -> [String: String] { (try? JSONDecoder().decode([String: String].self, from: Data(s.utf8))) ?? [:] }
    var labels: [String: String] { Self.decode(stored) }
    func setLabels(_ l: [String: String]) { stored = (try? String(decoding: JSONEncoder().encode(l), as: UTF8.self)) ?? "{}" }

    var items: [SorterReview.Item] { review.value?.items ?? [] }
    var current: SorterReview.Item? { items.indices.contains(index) ? items[index] : nil }

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                SegmentedPicker(t("ios.photos.review", "Review"), selection: $tab, options: [
                    (0, t("ios.photos.photo", "Photo")),
                    (1, t("ios.photos.history_n", "History · {n}", ["n": labels.count])),
                ])
                .padding(.horizontal, Space.lg).padding(.vertical, Space.sm)
                if tab == 0 { deck } else { historyList }
            }
            .background(PhotosTokens.canvas)
            .navigationTitle(items.isEmpty ? t("ios.photos.review", "Review") : t("ios.photos.n_of_m", "{n} of {total}", ["n": min(index + 1, items.count), "total": items.count]))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button { close() } label: { Image(systemName: "xmark") }.accessibilityLabel(t("ios.photos.close_the_review", "Close the review"))
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button(t("ios.photos.apply_n", "Apply {n}", ["n": labels.count])) { confirming = true }
                        .fontWeight(.semibold).disabled(labels.isEmpty || applying)
                }
            }
            .confirmationDialog(t("ios.photos.apply_labels", "Apply {labels}?", ["labels": PhotosFormat.count(labels.count, "label")]), isPresented: $confirming, titleVisibility: .visible) {
                Button(t("ios.photos.move_and_trash_them", "Move and trash them")) { Task { await apply() } }
            } message: { Text(applySummary) }
        }
        .task { await load() }
    }

    func load() async {
        review.start()
        do {
            var r = try await model.api.sorterReview()
            review.finish(r)
            if let s = start, let i = r.items.firstIndex(where: { $0.id == s }) { index = i }
            if prefill {
                var l = labels
                for it in r.items where it.confident && l[String(it.id)] == nil { l[String(it.id)] = it.suggest }
                setLabels(l)
                tab = 1
            }
            // the model may still be loading: ask again for the scores
            var tries = 0
            while r.warming && tries < 10 {
                try await Task.sleep(for: .seconds(2))
                r = try await model.api.sorterReview()
                review.finish(r)
                tries += 1
            }
        } catch is CancellationError {
        } catch { review.fail(error) }
    }

    @ViewBuilder var deck: some View {
        if let it = current {
            ScrollView {
                VStack(spacing: 14) {
                    ZStack {
                        Color.black
                        RemoteImage(it.key.flatMap { model.thumb($0, .preview) }, headers: model.headers, maxPixel: 1400, contentMode: .fit, placeholder: .black)
                        if it.kind == "video" {
                            Image(systemName: "play.circle.fill").font(.system(size: Metrics.type(44))).foregroundStyle(.white.opacity(0.9))
                        }
                    }
                    .frame(height: 340)
                    .clipShape(RoundedRectangle(cornerRadius: PhotosTokens.rCard, style: .continuous))
                    VStack(alignment: .leading, spacing: 4) {
                        Text(it.name).font(.system(size: Metrics.type(15), weight: .semibold)).lineLimit(1)
                        Text([PhotosFormat.dateline(it.taken_at), it.make, it.size.map { PhotosFormat.bytes($0) }].compactMap { $0 }.joined(separator: " · "))
                            .font(PhotosType.meta).foregroundStyle(PhotosTokens.ink3)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    meters(it)
                    choices(it)
                    HStack(spacing: 8) {
                        Button { back() } label: { Image(systemName: "arrow.backward") }.buttonStyle(.photos(.ghost, compact: true)).disabled(history.isEmpty).accessibilityLabel(t("ios.photos.previous", "Previous"))
                        Button { next() } label: { Label(t("ios.photos.skip", "Skip"), systemImage: "arrow.forward").labelStyle(TrailingIcon()) }.buttonStyle(.photos(.ghost, compact: true))
                        Spacer()
                        Button { label(it, "trash") } label: { Label(t("ios.photos.trash", "Trash"), systemImage: "trash") }
                            .buttonStyle(.photos(labels[String(it.id)] == "trash" ? .danger : .ghost, compact: true))
                        Button { undoLast() } label: { Image(systemName: "arrow.uturn.backward") }.buttonStyle(.photos(.ghost, compact: true))
                            .disabled(labels.isEmpty).accessibilityLabel(t("ios.photos.take_back_the_last_label", "Take back the last label"))
                    }
                }
                .padding(16)
            }
        } else if let e = review.error {
            ErrorBanner(e) { Task { await load() } }.padding(16)
            Spacer()
        } else if review.value != nil {
            PhotosEmpty(text: labels.isEmpty ? t("ios.photos.nothing_in_to_review", "Nothing waiting in To review.") : t("ios.photos.last_one", "That was the last one. Apply your labels when you're ready."), symbol: "checkmark.circle")
            Spacer()
        } else {
            ProgressView().frame(maxHeight: .infinity)
        }
    }

    @ViewBuilder func meters(_ it: SorterReview.Item) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text(t("ios.photos.what_the_model_sees", "What the model sees")).font(.system(size: Metrics.type(14), weight: .semibold))
                Spacer()
                if review.value?.warming == true && it.scores == nil { ProgressView().controlSize(.small) }
            }
            let names = [t("ios.photos.photo", "Photo"), t("ios.photos.meme", "Meme"), t("ios.photos.screenshot", "Screenshot"), t("ios.photos.document", "Document")]
            ForEach(0..<4, id: \.self) { i in
                let v = it.scores.flatMap { $0.indices.contains(i) ? $0[i] : nil } ?? 0
                HStack(spacing: 10) {
                    Text(names[i]).font(.system(size: Metrics.type(13))).frame(width: 86, alignment: .leading)
                    GeometryReader { g in
                        ZStack(alignment: .leading) {
                            Capsule().fill(PhotosTokens.surface2)
                            Capsule().fill(style.accent.accent).frame(width: max(4, g.size.width * v))
                        }
                    }
                    .frame(height: 8)
                    Text("\(Int((v * 100).rounded()))%").font(PhotosType.meta).monospacedDigit().frame(width: 40, alignment: .trailing).foregroundStyle(PhotosTokens.ink2)
                }
            }
            Text(it.why).font(.system(size: Metrics.type(13))).foregroundStyle(PhotosTokens.ink3)
        }
        .padding(16)
        .background(PhotosTokens.surface, in: RoundedRectangle(cornerRadius: PhotosTokens.rCard, style: .continuous))
    }

    @ViewBuilder func choices(_ it: SorterReview.Item) -> some View {
        let mine = labels[String(it.id)]
        LazyVGrid(columns: [GridItem(.flexible(), spacing: 8), GridItem(.flexible(), spacing: 8)], spacing: 8) {
            ForEach(SorterCategory.choices, id: \.key) { c in
                Button { label(it, c.key) } label: {
                    HStack(spacing: 8) {
                        Image(systemName: c.symbol).frame(width: 20)
                        Text(c.label).lineLimit(1).minimumScaleFactor(0.85)
                        Spacer(minLength: 0)
                        if mine == c.key { Image(systemName: "checkmark").fontWeight(.bold) }
                    }
                    .font(.system(size: Metrics.type(14), weight: .medium))
                    .padding(.horizontal, 12).frame(height: 46)
                    .foregroundStyle(mine == c.key ? PhotosTokens.primaryInk : PhotosTokens.ink)
                    .background(mine == c.key ? PhotosTokens.primary : PhotosTokens.surface, in: RoundedRectangle(cornerRadius: PhotosTokens.rControl, style: .continuous))
                    .overlay {
                        if it.suggest == c.key && mine != c.key {
                            RoundedRectangle(cornerRadius: PhotosTokens.rControl, style: .continuous).strokeBorder(style.accent.accent, lineWidth: 2)
                        }
                    }
                }
                .buttonStyle(.plain)
                .accessibilityHint(it.suggest == c.key ? t("ios.photos.suggested", "Suggested") : "")
            }
        }
    }

    var historyList: some View {
        List {
            let byId = Dictionary(uniqueKeysWithValues: items.map { ($0.id, $0) })
            ForEach(labels.sorted { $0.key < $1.key }, id: \.key) { id, cat in
                let it = UInt32(id).flatMap { byId[$0] }
                HStack(spacing: 12) {
                    RemoteImage(it?.key.flatMap { model.thumb($0, .small) }, headers: model.headers, maxPixel: 120, placeholder: PhotosTokens.tileEmpty)
                        .frame(width: 44, height: 44).clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                    VStack(alignment: .leading, spacing: 2) {
                        Text(it?.name ?? t("ios.photos.photo_n", "Photo {id}", ["id": id])).font(.system(size: Metrics.type(14.5), weight: .medium)).lineLimit(1)
                        Text(cat == "trash" ? t("ios.photos.trash", "Trash") : SorterCategory.choices.first { $0.key == cat }?.folder ?? cat).font(PhotosType.meta).foregroundStyle(cat == "trash" ? PhotosTokens.danger : PhotosTokens.ink3)
                    }
                    Spacer()
                }
                .contentShape(Rectangle())
                .onTapGesture { if let i = items.firstIndex(where: { String($0.id) == id }) { index = i; tab = 0 } }
                .swipeActions { Button(t("ios.photos.remove_the_label", "Remove the label"), role: .destructive) { var l = labels; l[id] = nil; setLabels(l) } }
            }
        }
        .scrollContentBackground(.hidden)
        .overlay { if labels.isEmpty { PhotosEmpty(text: t("ios.photos.no_labels_yet_pick_a", "No labels yet. Pick a folder for a photo and it shows up here."), symbol: "tag") } }
    }

    func label(_ it: SorterReview.Item, _ cat: String) {
        var l = labels
        l[String(it.id)] = l[String(it.id)] == cat ? nil : cat
        setLabels(l)
        Haptics.selection()
        if l[String(it.id)] != nil { next() }
    }

    func next() {
        guard index < items.count else { return }
        history.append(index)
        withAnimation(style.spring) { index += 1 }
    }

    func back() {
        guard let i = history.popLast() else { return }
        withAnimation(style.spring) { index = i }
    }

    func undoLast() {
        guard let i = history.last, items.indices.contains(i) else { return }
        var l = labels
        l[String(items[i].id)] = nil
        setLabels(l)
        back()
    }

    var applySummary: String {
        let groups = Dictionary(grouping: labels.values, by: { $0 }).mapValues(\.count)
        return groups.sorted { $0.value > $1.value }.map { k, n in
            "\(PhotosFormat.number(n)) → \(k == "trash" ? t("ios.photos.trash", "Trash") : SorterCategory.choices.first { $0.key == k }?.folder ?? k)"
        }.joined(separator: "\n")
    }

    /// Files each folder's photos in one move, trashes the rest; one Undo puts every batch back.
    func apply() async {
        applying = true
        defer { applying = false }
        let l = labels
        var batches: [String] = []
        var done = 0
        do {
            let groups = Dictionary(grouping: l, by: { $0.value }).mapValues { $0.compactMap { UInt32($0.key) } }
            for (cat, ids) in groups {
                let r = cat == "trash" ? try await model.api.trash(ids) : try await model.api.fileSorted(SorterFileRequest(ids: ids, category: cat))
                if let b = r.batch { batches.append(b) }
                done += ids.count
            }
            setLabels([:])
            model.changed()
            let all = batches
            model.toaster.show(t("ios.photos.n_filed", "{photos} filed", ["photos": PhotosFormat.count(done, "photo")])) { [model] in
                for b in all.reversed() { _ = try? await model.api.undo(batch: b) }
                model.changed()
            }
            dismiss()
        } catch {
            model.toaster.error(Loadable<Int>.apiError(error).localizedDescription)
            model.changed()
        }
    }

    func close() {
        if !labels.isEmpty { model.toaster.show(t("ios.photos.labels_kept", "{n, plural, one {# label is kept for later: apply them from the review} other {# labels are kept for later: apply them from the review}}", ["n": labels.count])) }
        dismiss()
    }
}
