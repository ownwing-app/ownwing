import SwiftUI
import PDFKit
import OwnWingCore
import OwnWingUI
import FilesCore

#if os(iOS)
import UIKit
import VisionKit

/// The camera's document scanner (VisionKit): each page straightened, handed back as a picture
/// (an empty list when cancelled or it failed).
struct FilesDocumentScanner: UIViewControllerRepresentable {
    let done: ([UIImage]) -> Void

    static var isSupported: Bool { VNDocumentCameraViewController.isSupported }

    func makeUIViewController(context: Context) -> VNDocumentCameraViewController {
        let vc = VNDocumentCameraViewController()
        vc.delegate = context.coordinator
        return vc
    }
    func updateUIViewController(_ vc: VNDocumentCameraViewController, context: Context) {}
    func makeCoordinator() -> Coordinator { Coordinator(done: done) }

    final class Coordinator: NSObject, VNDocumentCameraViewControllerDelegate {
        let done: ([UIImage]) -> Void
        init(done: @escaping ([UIImage]) -> Void) { self.done = done }
        func documentCameraViewController(_ controller: VNDocumentCameraViewController, didFinishWith scan: VNDocumentCameraScan) {
            done((0..<scan.pageCount).map { scan.imageOfPage(at: $0) })
        }
        func documentCameraViewControllerDidCancel(_ controller: VNDocumentCameraViewController) { done([]) }
        func documentCameraViewController(_ controller: VNDocumentCameraViewController, didFailWithError error: Error) { done([]) }
    }
}

#else
/// No document camera on the Mac: nothing offers Scan there.
struct FilesDocumentScanner: View {
    let done: ([PlatformImage]) -> Void
    static var isSupported: Bool { false }
    var body: some View { EmptyView() }
}
#endif

enum FilesScan {
    /// The pages as one PDF, in a folder of its own that Files deletes once it is sent.
    static func pdf(from pages: [PlatformImage], named name: String) throws -> URL {
        let doc = PDFDocument()
        for image in pages {
            if let page = PDFKit.PDFPage(image: image, options: [.compressionQuality: 0.75]) { doc.insert(page, at: doc.pageCount) }
        }
        guard doc.pageCount > 0 else { throw CocoaError(.fileWriteUnknown) }
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("files-uploads/\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let url = dir.appendingPathComponent(FilesRules.safeFileName(name))
        guard doc.write(to: url) else { throw CocoaError(.fileWriteUnknown) }
        return url
    }
}

/// A scan, named and put in a folder picked like Move to… (starting where Scan was chosen).
struct ScanSaveSheet: View {
    let pdf: URL
    let start: Int
    @Environment(FilesModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var picker: FolderBrowser?

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(t("ios.files.sheet.name", "Name"), text: $name).autocorrectionDisabled()
                } footer: {
                    if let p = problem { Text(p).foregroundStyle(FilesTokens.danger) }
                }
                if let picker { Section(t("ios.files.sheet.where", "Where")) { FolderBrowserView(browser: picker) } }
            }
            .scrollContentBackground(.hidden)
            .background(FilesTokens.shell)
            .navigationTitle(t("ios.files.scan.title", "Scanned document"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.files.cancel", "Cancel")) { discard() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("ios.files.scan.save_in", "Save in {folder}", ["folder": picker?.name ?? ""])) { save() }
                        .disabled(problem != nil || name.isEmpty || (picker?.readonly ?? true))
                        .fontWeight(.semibold)
                }
            }
        }
        .presentationDetents([.large])
        .macSheet(width: 520, height: 560)
        .interactiveDismissDisabled()
        .onAppear {
            name = pdf.deletingPathExtension().lastPathComponent
            picker = FolderBrowser(api: model.api, start: start)
        }
    }

    var fileName: String { FilesRules.clean(name).lowercased().hasSuffix(".pdf") ? FilesRules.clean(name) : FilesRules.clean(name) + ".pdf" }
    var problem: String? { name.isEmpty ? nil : FilesRules.problem(with: fileName) }

    func save() {
        guard let picker, !picker.readonly else { return }
        model.uploads.add([(url: pdf, name: fileName)], into: picker.at, folderName: picker.name)
        dismiss()
    }

    func discard() {
        try? FileManager.default.removeItem(at: pdf.deletingLastPathComponent())
        dismiss()
    }
}
