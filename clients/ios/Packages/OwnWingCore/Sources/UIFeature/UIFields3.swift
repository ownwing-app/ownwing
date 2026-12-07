import SwiftUI
import PhotosUI
#if os(iOS)
import VisionKit
#endif
import AVFoundation
import UniformTypeIdentifiers
import OwnWingCore
import OwnWingUI
import UICore

// Revision 3's field kinds and options (packages/contracts/ui/README.md § 4.12): `secret`, `tokens`, searchable pickers with `optionsFrom`
// and `search`, and the photo field's camera and document scanner.

// MARK: secret

/// `kind: "secret"` (§ 4.12.1): masked, with an eye button; no autocorrect, capitalisation or suggestions; the `autocomplete` hint lets
/// password managers fill and save it. A `SecureField`, so the app switcher's snapshot hides it too.
struct UISecretField: View {
    let label: String
    let placeholder: String
    let autocomplete: String
    @Binding var text: String
    @State private var shown = false

    #if os(iOS)
    private var contentType: UITextContentType? {
        switch autocomplete {
        case "current-password": return .password
        case "one-time-code": return .oneTimeCode
        case "off": return nil
        default: return .newPassword
        }
    }
    #endif

    var body: some View {
        LabeledContent(label) {
            HStack(spacing: 8) {
                Group {
                    if shown { TextField(placeholder, text: $text) } else { SecureField(placeholder, text: $text) }
                }
                #if os(iOS)
                .textContentType(contentType)
                #endif
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .keyboardType(autocomplete == "one-time-code" ? .numberPad : .default)
                .multilineTextAlignment(.trailing)
                .privacySensitive()
                Button { shown.toggle() } label: { Image(systemName: shown ? "eye.slash" : "eye") }
                    .buttonStyle(.borderless)
                    .tint(.secondary)
                    .accessibilityLabel(shown ? t("ios.ui.hide_password", "Hide password") : t("ios.ui.show_password", "Show password"))
            }
        }
    }
}

// MARK: options (pickers and token suggestions)

/// One option of a picker or one suggestion of a tokens field.
struct UIOption: Identifiable, Equatable {
    let value: JSON
    let label: String
    let subtitle: String?
    let icon: String?
    var id: String { Expr.str(value) }
}

@MainActor
struct UIOptions {
    var items: [UIOption] = []
    /// the data source behind them (`optionsFrom`), whose state the list shows
    var source: String?
    var loading = false
    var hasMore = false

    /// `options`, or the items of `optionsFrom`'s source with its `value`, `label`, `subtitle` and `icon` expressions on `item`.
    static func of(_ block: UIBlock, _ ctx: UICtx, key: String = "options") -> UIOptions {
        if let from = block["optionsFrom"]?.map, let source = from["source"]?.string {
            let box = ctx.screen.sources[source]
            let list = box?.value.list ?? []
            let items = list.prefix(5000).enumerated().map { i, item -> UIOption in
                let c = ctx.layered(["item": item, "index": .number(Double(i))])
                return UIOption(value: c.eval(from["value"]), label: c.text(from["label"]) ?? "", subtitle: c.text(from["subtitle"]), icon: c.text(from["icon"]))
            }
            return UIOptions(items: items, source: source, loading: box?.loading ?? false, hasMore: box?.more ?? false)
        }
        let items = (ctx.prop(block, key).list ?? []).compactMap(\.map).map { o in
            UIOption(value: o["value"] ?? .null, label: o["label"]?.string ?? "", subtitle: o["subtitle"]?.string, icon: ctx.text(o["icon"]))
        }
        return UIOptions(items: items)
    }
}

// MARK: searchable picker

/// A `picker` with `searchable` (default above 12 options) or `optionsFrom` (§ 4.12.2): a row that opens a searchable list. With `search`
/// (a state path) the typed text goes there 300 ms after the last key, so the source's `url` can read it and the server filters.
struct UISearchablePicker: View {
    let label: String
    let block: UIBlock
    let ctx: UICtx
    @Binding var value: JSON
    @State private var seen: [String: String] = [:]

    var body: some View {
        let opts = UIOptions.of(block, ctx)
        let current = Expr.str(value)
        let placeholder = ctx.text(block, "placeholder") ?? ""
        // the chosen option's label, even when the current results don't contain it: the last one seen
        let shown = value.isNull ? placeholder : (opts.items.first { $0.id == current }?.label ?? seen[current] ?? current)
        NavigationLink {
            UIPickerList(label: label, block: block, ctx: ctx, value: $value, remember: { seen[$0.id] = $0.label })
        } label: {
            LabeledContent(label) { Text(verbatim: shown).foregroundStyle(value.isNull ? .tertiary : .secondary).multilineTextAlignment(.trailing) }
        }
        .onChange(of: opts.items, initial: true) { _, items in for o in items { seen[o.id] = o.label } }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isSearchField)
    }
}

struct UIPickerList: View {
    let label: String
    let block: UIBlock
    let ctx: UICtx
    @Binding var value: JSON
    let remember: (UIOption) -> Void
    @State private var query = ""
    @State private var debounce: Task<Void, Never>?
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let opts = UIOptions.of(block, ctx)
        let searchBind = block["search"]?.string
        // without `search` the list filters itself; with it the server did
        let q = UITokens.fold(query.trimmingCharacters(in: .whitespaces))
        let items = searchBind != nil || q.isEmpty ? opts.items : opts.items.filter { UITokens.fold($0.label).contains(q) || UITokens.fold($0.subtitle ?? "").contains(q) }
        List {
            if opts.loading && opts.items.isEmpty {
                HStack { Spacer(); ProgressView(); Spacer() }.listRowBackground(Color.clear)
            }
            ForEach(items) { o in
                Button {
                    remember(o)
                    value = o.value
                    ctx.fire(block.actions("onChange"), locals: ["event": .map(["value": o.value])])
                    dismiss()
                } label: {
                    HStack(spacing: 12) {
                        if let icon = o.icon { Image(systemName: UIStyle.symbol(icon)).frame(width: 24).foregroundStyle(ctx.accentText) }
                        VStack(alignment: .leading, spacing: 2) {
                            Text(verbatim: o.label).foregroundStyle(.primary)
                            if let s = o.subtitle, !s.isEmpty { Text(verbatim: s).font(.subheadline).foregroundStyle(.secondary) }
                        }
                        Spacer()
                        if o.id == Expr.str(value), !value.isNull { Image(systemName: "checkmark").foregroundStyle(ctx.accentText).accessibilityLabel(t("ios.ui.selected", "Selected")) }
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .onAppear {
                    // a paged source loads more at the end of the list
                    if let source = opts.source, opts.hasMore, o.id == items.last?.id { Task { await ctx.screen.more(source) } }
                }
            }
            if opts.loading && !opts.items.isEmpty {
                HStack { Spacer(); ProgressView(); Spacer() }.listRowBackground(Color.clear)
            }
            if !opts.loading && items.isEmpty {
                Text(t("ios.ui.no_results", "No results")).foregroundStyle(.secondary).frame(maxWidth: .infinity).listRowBackground(Color.clear)
            }
        }
        .navigationTitle(label)
        .navigationBarTitleDisplayMode(.inline)
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: ctx.text(block, "placeholder") ?? t("ios.ui.search", "Search"))
        .onChange(of: query) { _, text in
            guard let searchBind else { return }
            debounce?.cancel()
            debounce = Task {
                try? await Task.sleep(for: .milliseconds(300))
                if !Task.isCancelled { ctx.screen.setState([(searchBind, .string(text))], animate: nil) }
            }
        }
        .tint(ctx.accent)
    }
}

// MARK: tokens

/// `kind: "tokens"` (§ 4.12.2): chips typed one after the other. Enter, comma (and space for `email`) turn the text into a chip;
/// backspace in an empty text removes the last; a chip that isn't valid for `tokenKind` is red and the field is invalid until it goes.
struct UITokensField: View {
    let label: String
    let block: UIBlock
    let ctx: UICtx
    @Binding var tokens: JSON
    @State private var draft = Self.sentinel
    @FocusState private var focused: Bool

    /// Backspace in an empty text field can't be seen; a zero-width mark ahead of the text can be, as it is deleted first.
    static let sentinel = "\u{200B}"

    private var kind: String { ctx.text(block, "tokenKind") ?? "text" }
    private var list: [String] { (tokens.list ?? []).compactMap(\.string) }
    private var maxItems: Int { UITokens.maxItems(block["maxItems"].map { ctx.eval($0) }) }

    private func set(_ l: [String]) {
        tokens = .list(l.map(JSON.string))
        ctx.fire(block.actions("onChange"), locals: ["event": .map(["value": tokens])])
    }

    private func commit() {
        let typed = draft.replacingOccurrences(of: Self.sentinel, with: "")
        let next = UITokens.addingAll(typed, to: list, kind: kind, maxItems: maxItems)
        if next != list { set(next) }
        draft = Self.sentinel
    }

    var body: some View {
        let chosen = list
        let opts = UIOptions.of(block, ctx, key: "suggestions")
        let typed = draft.replacingOccurrences(of: Self.sentinel, with: "")
        let suggestions = UITokens.matches(typed, in: opts.items.map { (value: Expr.str($0.value), label: $0.label) }, excluding: chosen, limit: 5)
        VStack(alignment: .leading, spacing: 8) {
            Text(verbatim: label)
            UIFlowLayout(spacing: 6) {
                ForEach(chosen, id: \.self) { token in chip(token) }
                TextField("", text: Binding(get: { draft }, set: { v in
                    if v.isEmpty {
                        // the mark was deleted: backspace in an empty text removes the last chip
                        if let last = chosen.last { set(Array(chosen.dropLast())); _ = last }
                        draft = Self.sentinel
                        return
                    }
                    draft = v
                    if let last = v.last, UITokens.isSeparator(last, kind: kind) { commit() }
                }))
                .focused($focused)
                .keyboardType(kind == "email" ? .emailAddress : (kind == "url" ? .URL : .default))
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .submitLabel(.done)
                .onSubmit { commit(); focused = true }
                .frame(minWidth: 120)
                .overlay(alignment: .leading) {
                    // the mark ahead of the text keeps the field from being empty, so its placeholder is drawn by hand
                    if chosen.isEmpty, typed.isEmpty, let p = ctx.text(block, "placeholder") { Text(verbatim: p).foregroundStyle(.tertiary).allowsHitTesting(false).accessibilityHidden(true) }
                }
                .disabled(chosen.count >= maxItems)
                .accessibilityLabel(label)
            }
            if !suggestions.isEmpty {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(suggestions, id: \.value) { s in
                        Button {
                            set(UITokens.adding(s.value, to: chosen, maxItems: maxItems))
                            draft = Self.sentinel
                        } label: {
                            VStack(alignment: .leading, spacing: 0) {
                                Text(verbatim: s.label).foregroundStyle(.primary)
                                if s.label != s.value { Text(verbatim: s.value).font(.footnote).foregroundStyle(.secondary) }
                            }
                            .frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 6).contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
        }
        .onChange(of: focused) { _, f in if !f { commit() } }
    }

    @ViewBuilder private func chip(_ token: String) -> some View {
        let valid = UITokens.isValid(token, kind: kind)
        HStack(spacing: 4) {
            Text(verbatim: token).font(.subheadline).lineLimit(1)
            Button { set(list.filter { $0 != token }) } label: { Image(systemName: "xmark.circle.fill").font(.subheadline) }
                .buttonStyle(.borderless)
                .accessibilityLabel(t("ios.ui.remove_token", "Remove {item}", ["item": token]))
        }
        .foregroundStyle(valid ? Color.primary : Color(.systemRed))
        .padding(.leading, 10).padding(.trailing, 6).padding(.vertical, 5)
        .background((valid ? Color(.tertiarySystemFill) : Color(.systemRed).opacity(0.15)), in: Capsule())
        .accessibilityElement(children: .combine)
        .accessibilityAction(named: t("ios.ui.remove", "Remove")) { set(list.filter { $0 != token }) }
    }
}

/// Lays its children out left to right, wrapping to the next line when a row is full.
struct UIFlowLayout: Layout {
    var spacing: CGFloat = 8

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let rows = arrange(width: proposal.width ?? .infinity, subviews: subviews)
        return CGSize(width: proposal.width ?? rows.map(\.width).max() ?? 0, height: rows.last.map { $0.y + $0.height } ?? 0)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for row in arrange(width: bounds.width, subviews: subviews) {
            for item in row.items {
                subviews[item.index].place(at: CGPoint(x: bounds.minX + item.x, y: bounds.minY + row.y + (row.height - item.height) / 2), proposal: ProposedViewSize(width: item.width, height: item.height))
            }
        }
    }

    private struct Item { var index: Int; var x: CGFloat; var width: CGFloat; var height: CGFloat }
    private struct Row { var y: CGFloat; var height: CGFloat; var width: CGFloat; var items: [Item] }

    private func arrange(width: CGFloat, subviews: Subviews) -> [Row] {
        var rows: [Row] = []
        var x: CGFloat = 0, y: CGFloat = 0, rowHeight: CGFloat = 0
        var items: [Item] = []
        for (i, s) in subviews.enumerated() {
            let ideal = s.sizeThatFits(.unspecified)
            // the last child (the text field) takes what is left of its row, at least its own minimum
            let isLast = i == subviews.count - 1
            var w = min(ideal.width, width)
            if x > 0, x + w > width { rows.append(Row(y: y, height: rowHeight, width: x - spacing, items: items)); y += rowHeight + spacing; x = 0; rowHeight = 0; items = [] }
            if isLast { w = max(w, min(width - x, width)) }
            let h = s.sizeThatFits(ProposedViewSize(width: w, height: nil)).height
            items.append(Item(index: i, x: x, width: w, height: h))
            x += w + spacing
            rowHeight = max(rowHeight, h)
        }
        if !items.isEmpty { rows.append(Row(y: y, height: rowHeight, width: max(0, x - spacing), items: items)) }
        return rows
    }
}

// MARK: camera and document scanner

/// What a `photo` field's camera or scanner gives: the file as the field keeps it.
struct UICaptured { let name: String; let type: String; let data: Data }

enum UICapture {
    /// `Photo 2026-12-04 14.05.09.jpg`, `Scan 2026-12-04 14.05.09.pdf`: the person's wall clock, no characters a file name dislikes
    static func stamp() -> String {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyy-MM-dd HH.mm.ss"
        return f.string(from: Date())
    }

    /// One camera photo as JPEG (a HEIC original is converted by drawing it).
    static func photo(_ image: PlatformImage) -> UICaptured? {
        guard let data = image.jpegData(compressionQuality: 0.9) else { return nil }
        return UICaptured(name: "Photo \(stamp()).jpg", type: "image/jpeg", data: data)
    }

    /// The scanned pages: all in one PDF (`application/pdf`), or one JPEG each.
    static func scan(_ pages: [PlatformImage], format: String) -> [UICaptured] {
        let stamp = stamp()
        if format == "jpeg" {
            return pages.enumerated().compactMap { i, img in
                img.jpegData(compressionQuality: 0.85).map { UICaptured(name: "Scan \(stamp)\(pages.count > 1 ? " \(i + 1)" : "").jpg", type: "image/jpeg", data: $0) }
            }
        }
        #if os(iOS)
        guard !pages.isEmpty else { return [] }
        let data = UIGraphicsPDFRenderer(bounds: CGRect(origin: .zero, size: pages[0].size)).pdfData { ctx in
            for img in pages {
                let rect = CGRect(origin: .zero, size: img.size)
                ctx.beginPage(withBounds: rect, pageInfo: [:])
                img.draw(in: rect)
            }
        }
        return [UICaptured(name: "Scan \(stamp).pdf", type: "application/pdf", data: data)]
        #else
        return []
        #endif
    }

    #if os(iOS)
    static var cameraAvailable: Bool { UIImagePickerController.isSourceTypeAvailable(.camera) }
    static var cameraRefused: Bool { [.denied, .restricted].contains(AVCaptureDevice.authorizationStatus(for: .video)) }
    static var scannerAvailable: Bool { VNDocumentCameraViewController.isSupported }
    #else
    // a Mac has no document camera and no capture sheet: the photo field offers the library only
    static var cameraAvailable: Bool { false }
    static var cameraRefused: Bool { false }
    static var scannerAvailable: Bool { false }
    #endif
}

#if os(iOS)
/// `UIImagePickerController` on the camera: one photo.
struct UICameraView: UIViewControllerRepresentable {
    let done: (UIImage?) -> Void
    func makeUIViewController(context: Context) -> UIImagePickerController {
        let p = UIImagePickerController()
        p.sourceType = .camera
        p.delegate = context.coordinator
        return p
    }
    func updateUIViewController(_ vc: UIImagePickerController, context: Context) {}
    func makeCoordinator() -> Coordinator { Coordinator(done) }
    final class Coordinator: NSObject, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
        let done: (UIImage?) -> Void
        init(_ done: @escaping (UIImage?) -> Void) { self.done = done }
        func imagePickerController(_ picker: UIImagePickerController, didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]) { done(info[.originalImage] as? UIImage) }
        func imagePickerControllerDidCancel(_ picker: UIImagePickerController) { done(nil) }
    }
}

/// VisionKit's document scanner: edge detection, perspective correction, several pages.
struct UIScannerView: UIViewControllerRepresentable {
    let done: ([UIImage]?) -> Void
    func makeUIViewController(context: Context) -> VNDocumentCameraViewController {
        let v = VNDocumentCameraViewController()
        v.delegate = context.coordinator
        return v
    }
    func updateUIViewController(_ vc: VNDocumentCameraViewController, context: Context) {}
    func makeCoordinator() -> Coordinator { Coordinator(done) }
    final class Coordinator: NSObject, VNDocumentCameraViewControllerDelegate {
        let done: ([UIImage]?) -> Void
        init(_ done: @escaping ([UIImage]?) -> Void) { self.done = done }
        func documentCameraViewController(_ controller: VNDocumentCameraViewController, didFinishWith scan: VNDocumentCameraScan) {
            done((0..<scan.pageCount).map { scan.imageOfPage(at: $0) })
        }
        func documentCameraViewControllerDidCancel(_ controller: VNDocumentCameraViewController) { done(nil) }
        func documentCameraViewController(_ controller: VNDocumentCameraViewController, didFailWithError error: Error) { done(nil) }
    }
}
#else
/// Never shown on the Mac (`cameraAvailable` is false); keeps the field's one code path.
struct UICameraView: View {
    let done: (PlatformImage?) -> Void
    var body: some View { Color.clear.onAppear { done(nil) } }
}

/// Never shown on the Mac (`scannerAvailable` is false).
struct UIScannerView: View {
    let done: ([PlatformImage]?) -> Void
    var body: some View { Color.clear.onAppear { done(nil) } }
}
#endif
