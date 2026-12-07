import SwiftUI
import PhotosUI
import UniformTypeIdentifiers
import Observation
import OwnWingCore
import OwnWingUI
import FilesCore

/// Uploads from this iPhone (Photos, Files), on the web's protocol: a manifest, then chunks with a
/// digest, resumable, never over another file ("keep both"). One file at a time, in order.
@MainActor @Observable
final class FilesUploads {
    @MainActor @Observable
    final class Job: Identifiable {
        enum State: Equatable { case waiting, sending, done, failed(String), cancelled }
        let id = UUID()
        let name: String
        let folder: Int
        let folderName: String
        let file: URL
        let size: Int64
        /// folders to make under `folder` first (a whole-folder upload)
        let dirs: [String]
        /// the phone's own copy, deleted once sent (a folder is read where it is)
        let owned: Bool
        var sent: Int64 = 0
        var state: State = .waiting
        var node: FilesNode?
        var uploadID: String?
        init(name: String, folder: Int, folderName: String, file: URL, size: Int64, dirs: [String] = [], owned: Bool = true) {
            self.name = name; self.folder = folder; self.folderName = folderName; self.file = file; self.size = size; self.dirs = dirs; self.owned = owned
        }
        var progress: Double { size == 0 ? (state == .done ? 1 : 0) : Double(sent) / Double(size) }
        var active: Bool { state == .waiting || state == .sending }
    }

    weak var model: FilesModel?
    private(set) var jobs: [Job] = []
    private var running = false
    /// folders picked from Files, readable until their files are sent
    private var openScopes: [URL] = []
    var showList = false

    var active: [Job] { jobs.filter(\.active) }
    var progress: Double {
        let a = jobs.filter { $0.state != .cancelled }
        let total = a.reduce(Int64(0)) { $0 + $1.size }
        return total == 0 ? 0 : Double(a.reduce(Int64(0)) { $0 + $1.sent }) / Double(total)
    }

    /// Files on this phone (already copied somewhere Files owns) into a folder of the drive.
    func add(_ files: [(url: URL, name: String)], into folder: Int, folderName: String) {
        for f in files {
            let size = (try? f.url.resourceValues(forKeys: [.fileSizeKey]).fileSize).map(Int64.init) ?? 0
            jobs.append(Job(name: f.name, folder: folder, folderName: folderName, file: f.url, size: size))
        }
        Haptics.tap()
        run()
    }

    func cancel(_ job: Job) {
        guard job.active else { return }
        job.state = .cancelled
        if let id = job.uploadID, let api = model?.api { Task { await api.cancelUpload(id) } }
        if job.owned { try? FileManager.default.removeItem(at: job.file) }
    }

    func clearFinished() { jobs.removeAll { !$0.active } }

    private func run() {
        guard !running else { return }
        running = true
        Task {
            while let job = jobs.first(where: { $0.state == .waiting }) {
                await send(job)
            }
            running = false
            for u in openScopes { u.stopAccessingSecurityScopedResource() }
            openScopes = []
            let done = jobs.filter { $0.state == .done }
            if !done.isEmpty, active.isEmpty, let model {
                model.toaster.show(done.count == 1 ? t("ios.files.upload.done_one", "Uploaded “{name}” to {folder}", ["name": done[0].name, "folder": done[0].folderName]) : t("ios.files.upload.done_many", "{n, plural, one {# upload} other {# uploads}} complete", ["n": done.count]))
                try? await Task.sleep(for: .seconds(4))
                if active.isEmpty { clearFinished() }
            }
        }
    }

    private func send(_ job: Job) async {
        guard let model else { return }
        job.state = .sending
        do {
            let answer = try await FilesTransfer(api: model.api).upload(
                file: job.file, name: job.name, parent: job.folder, dirs: job.dirs,
                started: { id in await MainActor.run { job.uploadID = id } },
                progress: { sent in await MainActor.run { job.sent = sent } },
                cancelled: { await MainActor.run { job.state == .cancelled } })
            if job.state == .cancelled { return }
            job.node = answer
            job.state = .done
            if job.owned { try? FileManager.default.removeItem(at: job.file) }
            await model.load(job.folder)
        } catch {
            if job.state == .cancelled { return }
            job.state = .failed(Loadable<Int>.apiError(error).localizedDescription)
            model.toaster.error(error)
        }
    }

    /// Whole folders from the Files app, the web's way: each folder's name and the ones inside it are
    /// made in `folder` first (a taken name is reused), files read where they are, empty folders
    /// made on their own.
    func addFolders(_ urls: [URL], into folder: Int, folderName: String) {
        var count = 0
        for root in urls {
            if root.startAccessingSecurityScopedResource() { openScopes.append(root) }
            let plan = FilesFolderWalk.plan(root)
            for e in plan.files {
                let size = (try? e.url.resourceValues(forKeys: [.fileSizeKey]).fileSize).map(Int64.init) ?? 0
                jobs.append(Job(name: e.name, folder: folder, folderName: folderName, file: e.url, size: size, dirs: e.dirs, owned: false))
                count += 1
            }
            if !plan.emptyDirs.isEmpty, let api = model?.api {
                let dirs = plan.emptyDirs
                Task { for d in dirs { _ = try? await api.makeDirs(in: folder, d) }; await model?.load(folder) }
            }
            if plan.tooDeep > 0 { model?.toaster.show(t("ios.files.upload.too_deep", "Some folders nest too deep and were left out.")) }
        }
        if count > 0 { Haptics.tap(); run() } else { for u in openScopes { u.stopAccessingSecurityScopedResource() }; openScopes = [] }
    }

    // MARK: getting files out of Photos and Files

    /// Files' own copy of a picked file, deleted once it's on the NAS.
    nonisolated static func stash(_ url: URL, name: String? = nil) throws -> URL {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("files-uploads/\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let dest = dir.appendingPathComponent(FilesRules.safeFileName(name ?? url.lastPathComponent))
        try FileManager.default.copyItem(at: url, to: dest)
        return dest
    }

    /// Files from the Files app: copied while their security scope is open.
    func addFromFiles(_ urls: [URL], into folder: Int, folderName: String) {
        var picked: [(URL, String)] = []
        for u in urls {
            let open = u.startAccessingSecurityScopedResource()
            defer { if open { u.stopAccessingSecurityScopedResource() } }
            if let copy = try? Self.stash(u) { picked.append((copy, u.lastPathComponent)) }
        }
        add(picked.map { (url: $0.0, name: $0.1) }, into: folder, folderName: folderName)
    }

    /// Pictures and videos from Photos (the system picker: no access to the library needed).
    func addFromPhotos(_ items: [PhotosPickerItem], into folder: Int, folderName: String) async {
        var picked: [(url: URL, name: String)] = []
        for item in items {
            if let f = try? await item.loadTransferable(type: PickedFile.self) {
                picked.append((f.url, f.url.lastPathComponent))
            }
        }
        if picked.count < items.count { model?.toaster.show(t("ios.files.upload.unreadable", "{n, plural, one {# item couldn''t be read from Photos.} other {# items couldn''t be read from Photos.}}", ["n": items.count - picked.count])) }
        add(picked, into: folder, folderName: folderName)
    }
}

private extension Int {
    var int64: Int64 { Int64(self) }
}

/// A picture or video handed over by Photos, as a file (originals, HEIC and HEVC kept as they are).
struct PickedFile: Transferable {
    let url: URL
    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(importedContentType: .movie) { PickedFile(url: try FilesUploads.stash($0.file)) }
        FileRepresentation(importedContentType: .image) { PickedFile(url: try FilesUploads.stash($0.file)) }
        FileRepresentation(importedContentType: .item) { PickedFile(url: try FilesUploads.stash($0.file)) }
    }
}

/// The pickers, presented from Files' root when `model.picking` asks.
struct FilesPickers: ViewModifier {
    @Environment(FilesModel.self) private var model
    @State private var photos: [PhotosPickerItem] = []

    func body(content: Content) -> some View {
        @Bindable var model = model
        content
            .photosPicker(isPresented: Binding(get: { model.picking?.source == .photos }, set: { if !$0, model.picking?.source == .photos { model.picking = nil } }),
                          selection: $photos, maxSelectionCount: 50, matching: .any(of: [.images, .videos]), preferredItemEncoding: .current)
            .onChange(of: photos) { _, items in
                guard !items.isEmpty, let p = model.picking ?? lastTarget else { return }
                photos = []
                Task { await model.uploads.addFromPhotos(items, into: p.folder, folderName: p.name) }
            }
            .fileImporter(isPresented: Binding(get: { model.picking?.source == .files || model.picking?.source == .folders }, set: { if !$0, model.picking?.source != .photos { model.picking = nil } }),
                          allowedContentTypes: model.picking?.source == .folders ? [.folder] : [.item], allowsMultipleSelection: true) { result in
                guard let p = model.picking ?? lastTarget, case .success(let urls) = result else { return }
                if p.source == .folders { model.uploads.addFolders(urls, into: p.folder, folderName: p.name) } else { model.uploads.addFromFiles(urls, into: p.folder, folderName: p.name) }
            }
            .onChange(of: model.picking?.folder) { _, _ in if let p = model.picking { lastTarget = (p.source, p.folder, p.name) } }
    }

    /// The picker clears `picking` as it closes, before its result arrives.
    @State private var lastTarget: (source: FilesModel.PickSource, folder: Int, name: String)?
}

/// The uploads under way: a quiet pill above the tab bar; a tap shows each file.
/// Where the upload pill lives: iOS 26's tab bar accessory, which lifts the lists' content above it (a floating bar
/// never covers the page: ownwing-design tokens.md § Floating bars and pills); shown only while there are uploads.
struct UploadAccessory: ViewModifier {
    @Environment(FilesModel.self) private var model

    func body(content: Content) -> some View {
        if #available(iOS 26.1, *) {
            content.tabViewBottomAccessory(isEnabled: !model.uploads.jobs.isEmpty) { UploadPill(inAccessory: true) }
        } else {
            content.overlay(alignment: .bottom) { UploadPill().animation(.spring(duration: 0.35), value: model.uploads.jobs.isEmpty) }
        }
    }
}

struct UploadPill: View {
    @Environment(FilesModel.self) private var model
    /// in the tab bar's accessory, which draws the capsule and places it
    var inAccessory = false

    var body: some View {
        let u = model.uploads
        if !u.jobs.isEmpty {
            Button { u.showList = true } label: {
                HStack(spacing: 10) {
                    ZStack {
                        Circle().stroke(FilesTokens.line, lineWidth: 3)
                        Circle().trim(from: 0, to: u.active.isEmpty ? 1 : max(0.02, u.progress))
                            .stroke(u.active.isEmpty ? FilesTokens.up : Iris.accent, style: StrokeStyle(lineWidth: 3, lineCap: .round))
                            .rotationEffect(.degrees(-90))
                        if u.active.isEmpty { Image(systemName: "checkmark").font(.system(size: Metrics.type(9), weight: .bold)).foregroundStyle(FilesTokens.up) }
                    }
                    .frame(width: 20, height: 20)
                    Text(u.active.isEmpty ? t("ios.files.upload.done_many", "{n, plural, one {# upload} other {# uploads}} complete", ["n": u.jobs.filter { $0.state == .done }.count])
                         : t("ios.files.upload.progress", "Uploading {index} of {total} · {percent}", ["index": u.jobs.count - u.active.count + 1, "total": u.jobs.filter { $0.state != .cancelled }.count, "percent": u.progress.formatted(.percent.precision(.fractionLength(0)))]))
                        .font(.subheadline.weight(.medium)).monospacedDigit()
                        .foregroundStyle(FilesTokens.ink)
                }
                .padding(.horizontal, Space.lg).frame(maxWidth: inAccessory ? .infinity : nil, minHeight: 44)
                .contentShape(Capsule())
            }
            .buttonStyle(.plain)
            .modifier(FloatingCapsule(on: !inAccessory))
            .accessibilityLabel(t("ios.files.uploads", "Uploads"))
        }
    }
}

/// Every upload, with Cancel while it runs.
struct UploadList: View {
    @Environment(FilesModel.self) private var model
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            List {
                ForEach(model.uploads.jobs) { j in
                    HStack(spacing: 12) {
                        Image(systemName: "doc").foregroundStyle(FilesTokens.ink3)
                        VStack(alignment: .leading, spacing: 4) {
                            Text(j.name).font(.subheadline.weight(.medium)).lineLimit(1)
                            switch j.state {
                            case .waiting: Text(t("ios.files.upload.waiting", "Waiting · {size}", ["size": FilesFormat.bytes(j.size)])).font(.caption).foregroundStyle(FilesTokens.ink3)
                            case .sending: ProgressView(value: j.progress).tint(Iris.accent)
                            case .done: Text(t("ios.files.upload.in", "In {folder}", ["folder": j.folderName])).font(.caption).foregroundStyle(FilesTokens.ink3)
                            case .failed(let m): Text(m).font(.caption).foregroundStyle(FilesTokens.danger)
                            case .cancelled: Text(t("ios.files.upload.cancelled", "Cancelled")).font(.caption).foregroundStyle(FilesTokens.ink3)
                            }
                        }
                        Spacer()
                        if j.active {
                            Button { model.uploads.cancel(j) } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(FilesTokens.ink3) }
                                .buttonStyle(.plain).accessibilityLabel(t("ios.files.upload.cancel", "Cancel {name}", ["name": j.name]))
                        } else if j.state == .done {
                            Image(systemName: "checkmark.circle.fill").foregroundStyle(FilesTokens.up)
                        }
                    }
                }
            }
            .navigationTitle(t("ios.files.uploads", "Uploads"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    if model.uploads.jobs.contains(where: { !$0.active }) { Button(t("ios.files.clear", "Clear")) { model.uploads.clearFinished() } }
                }
                ToolbarItem(placement: .topBarTrailing) { Button(t("ios.files.done", "Done")) { dismiss() } }
            }
        }
        .presentationDetents([.medium, .large])
        .macSheet(width: 480, height: 420)
    }
}

/// The pill's own glass and place when it floats by itself (before iOS 26.1's accessory).
private struct FloatingCapsule: ViewModifier {
    let on: Bool
    func body(content: Content) -> some View {
        if on {
            content.glassEffect(.regular.interactive(), in: Capsule())
                .padding(.bottom, 64)
                .transition(.move(edge: .bottom).combined(with: .opacity))
        } else {
            content
        }
    }
}
