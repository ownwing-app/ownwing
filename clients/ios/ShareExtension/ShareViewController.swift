// "Save to OwnWing" in the share sheet: the files and photos handed over go into a folder of the
// drive, picked here, on the resumable upload protocol. The session is the app's own, read from the
// keychain group they share; this extension never signs in.
import SwiftUI
import UIKit
import UniformTypeIdentifiers
import OwnWingCore
import FilesCore

final class ShareViewController: UIViewController {
    private let model = ShareModel()

    override func viewDidLoad() {
        super.viewDidLoad()
        model.finish = { [weak self] error in
            guard let self else { return }
            if let error { self.extensionContext?.cancelRequest(withError: error) } else { self.extensionContext?.completeRequest(returningItems: nil) }
        }
        let host = UIHostingController(rootView: ShareView(model: model))
        addChild(host)
        host.view.frame = view.bounds
        host.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(host.view)
        host.didMove(toParent: self)
        let providers = (extensionContext?.inputItems as? [NSExtensionItem] ?? []).flatMap { $0.attachments ?? [] }
        Task { await model.load(providers) }
    }
}

/// One thing to save: a copy of the file in this extension's own folder, deleted afterwards.
struct ShareFile: Identifiable {
    let id = UUID()
    let url: URL
    let name: String
    let size: Int64
}

@MainActor @Observable
final class ShareModel {
    enum Phase: Equatable { case picking, sending(Int, Int), failed(String) }

    var files: [ShareFile] = []
    var loading = true
    var phase: Phase = .picking
    var sent: Int64 = 0
    var finish: (Error?) -> Void = { _ in }

    // the folder browser
    var api: FilesAPI?
    var at = 1
    var path: [FilesCrumb] = []
    var folders: [FilesNode]?
    var readonly = false
    var signedIn: Bool { api != nil }

    var folderName: String { path.last?.name ?? t("ios.files.tab.drive", "My Drive") }
    var total: Int64 { files.reduce(0) { $0 + $1.size } }

    init() {
        if let config = FilesProviderConfig(), let link = FilesProviderLink.load(from: config.store()) { api = link.api() }
    }

    func load(_ providers: [NSItemProvider]) async {
        var out: [ShareFile] = []
        for p in providers {
            if let f = await Self.copy(p) { out.append(f) }
        }
        files = out
        loading = false
        await go(1)
    }

    /// The provider's file, copied (the system's copy lives only as long as the callback).
    nonisolated static func copy(_ p: NSItemProvider) async -> ShareFile? {
        let types = [UTType.fileURL, .image, .movie, .audio, .pdf, .data, .item].map(\.identifier)
        guard let type = types.first(where: { p.hasItemConformingToTypeIdentifier($0) }) else { return nil }
        return await withCheckedContinuation { cont in
            p.loadFileRepresentation(forTypeIdentifier: type) { url, _ in
                guard let url else { cont.resume(returning: nil); return }
                let dir = FileManager.default.temporaryDirectory.appendingPathComponent("share-\(UUID().uuidString)", isDirectory: true)
                do {
                    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
                    var name = url.lastPathComponent
                    if let suggested = p.suggestedName, !suggested.isEmpty {
                        let ext = url.pathExtension
                        name = ext.isEmpty || suggested.lowercased().hasSuffix("." + ext.lowercased()) ? suggested : suggested + "." + ext
                    }
                    let dest = dir.appendingPathComponent(FilesRules.safeFileName(name))
                    try FileManager.default.copyItem(at: url, to: dest)
                    let size = (try? dest.resourceValues(forKeys: [.fileSizeKey]).fileSize).map(Int64.init) ?? 0
                    cont.resume(returning: ShareFile(url: dest, name: dest.lastPathComponent, size: size))
                } catch { cont.resume(returning: nil) }
            }
        }
    }

    func go(_ id: Int) async {
        guard let api else { return }
        at = id
        folders = nil
        do {
            let l = try await api.children(id == 1 ? nil : id)
            guard at == id else { return }
            readonly = l.folder.readonly
            path = l.path.isEmpty ? [FilesCrumb(id: 1, name: t("ios.files.tab.drive", "My Drive"))] : l.path
            folders = l.items.filter { $0.folder && !$0.vault && !FilesProviderRules.isNASName($0, in: id) }
        } catch {
            phase = .failed(Loadable<Int>.apiError(error).localizedDescription)
        }
    }

    func save() async {
        guard let api, !files.isEmpty, !readonly else { return }
        let transfer = FilesTransfer(api: api)
        phase = .sending(0, files.count)
        var done = 0
        var base: Int64 = 0
        for f in files {
            do {
                let before = base
                try await transfer.upload(file: f.url, name: f.name, parent: at, progress: { n in await MainActor.run { self.sent = before + n } })
            } catch {
                phase = .failed(Loadable<Int>.apiError(error).localizedDescription)
                return
            }
            base += f.size
            done += 1
            phase = .sending(done, files.count)
            try? FileManager.default.removeItem(at: f.url.deletingLastPathComponent())
        }
        finish(nil)
    }

    func cancel() {
        for f in files { try? FileManager.default.removeItem(at: f.url.deletingLastPathComponent()) }
        finish(NSError(domain: NSCocoaErrorDomain, code: NSUserCancelledError))
    }
}

struct ShareView: View {
    let model: ShareModel

    var body: some View {
        NavigationStack {
            Group {
                if !model.signedIn {
                    ContentUnavailableView(t("ios.share.signed_out", "Sign in to OwnWing first"), systemImage: "person.crop.circle.badge.exclamationmark", description: Text(t("ios.share.signed_out_hint", "Open OwnWing and sign in to Files, then share again.")))
                } else if model.loading {
                    ProgressView()
                } else if model.files.isEmpty {
                    ContentUnavailableView(t("ios.share.nothing", "Nothing to save"), systemImage: "doc", description: Text(t("ios.share.nothing_hint", "OwnWing saves files, photos and videos.")))
                } else {
                    content
                }
            }
            .navigationTitle(t("ios.share.title", "Save to OwnWing"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.files.cancel", "Cancel")) { model.cancel() } }
                if model.signedIn, !model.files.isEmpty {
                    ToolbarItem(placement: .confirmationAction) {
                        Button(t("ios.share.save_in", "Save in {folder}", ["folder": model.folderName])) { Task { await model.save() } }
                            .disabled(model.phase != .picking || model.readonly || model.folders == nil)
                            .fontWeight(.semibold)
                    }
                }
            }
        }
    }

    @ViewBuilder var content: some View {
        List {
            Section {
                ForEach(model.files) { f in
                    HStack {
                        Image(systemName: "doc").foregroundStyle(.secondary)
                        Text(f.name).lineLimit(1)
                        Spacer()
                        Text(ByteCountFormatter.string(fromByteCount: f.size, countStyle: .file)).font(.caption).foregroundStyle(.secondary)
                    }
                }
            } header: { Text(t("ios.share.files", "{n, plural, one {# file} other {# files}}", ["n": model.files.count])) }
            switch model.phase {
            case .picking:
                Section(t("ios.files.sheet.where", "Where")) {
                    ScrollView(.horizontal) {
                        HStack(spacing: 2) {
                            ForEach(Array(model.path.enumerated()), id: \.element.id) { i, c in
                                if i > 0 { Image(systemName: "chevron.forward").font(.caption2.weight(.bold)).foregroundStyle(.secondary) }
                                Button(c.name) { Task { await model.go(c.id) } }
                                    .font(.subheadline.weight(i == model.path.count - 1 ? .semibold : .regular))
                                    .buttonStyle(.plain)
                                    .padding(.horizontal, 4).frame(minHeight: 32)
                            }
                        }
                    }
                    .scrollIndicators(.hidden)
                    if model.readonly {
                        Text(t("ios.files.new.managed", "Managed by its app: nothing can go in here from Files")).font(.footnote).foregroundStyle(.secondary)
                    }
                    if let folders = model.folders {
                        if folders.isEmpty { Text(t("ios.files.sheet.no_folders", "No folders in here.")).foregroundStyle(.secondary) }
                        ForEach(folders) { f in
                            Button { Task { await model.go(f.id) } } label: {
                                HStack {
                                    Image(systemName: "folder.fill").foregroundStyle(.tint)
                                    Text(f.name).foregroundStyle(.primary).lineLimit(1)
                                    Spacer()
                                    Image(systemName: f.readonly ? "lock.fill" : "chevron.forward").font(.caption.weight(.semibold)).foregroundStyle(.secondary)
                                }
                            }
                            .disabled(f.readonly)
                        }
                    } else {
                        ProgressView().frame(maxWidth: .infinity)
                    }
                }
            case .sending(let done, let all):
                Section {
                    ProgressView(value: model.total == 0 ? Double(done) / Double(max(all, 1)) : Double(model.sent) / Double(model.total))
                    Text(t("ios.share.sending", "Saving {index} of {total}…", ["index": min(done + 1, all), "total": all])).font(.footnote).foregroundStyle(.secondary)
                }
            case .failed(let message):
                Section { Text(message).foregroundStyle(.red) }
            }
        }
    }
}
