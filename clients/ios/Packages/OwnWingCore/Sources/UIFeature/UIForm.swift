import SwiftUI
import PhotosUI
import UniformTypeIdentifiers
import OwnWingCore
import OwnWingUI
import UICore

/// A `form`: sections and fields over one set of values, `form.<name>` (§ 4.3), and a `submit`.
struct UIForm: View {
    let block: UIBlock
    let ctx: UICtx
    @Environment(\.uiInSheet) private var inSheet

    var body: some View {
        let id = block.id ?? "form"
        let model = ctx.screen.form(id)
        let c = UICtx(screen: ctx.screen, scope: FormScope(form: model, parent: ctx.scope), form: model, formID: id)
        let submit = block["submit"]?.map
        let label = c.text(submit?["label"]) ?? t("ios.ui.save", "Save")
        GroupedList {
            ForEach(c.expand(block.children)) { n in
                if n.block.type == "section" { UISection(block: n.block, ctx: n.ctx) } else { Section { UIBlockView(node: n) } }
            }
            if submit != nil, !inSheet {
                Section {
                    Button { run(model, c, submit!) } label: { Text(verbatim: label).frame(maxWidth: .infinity) }
                        .uiProminent(accent: ctx.accent, ink: ctx.accent.room.on)
                        .listRowBackground(Color.clear)
                }
            }
        }
        .scrollContentBackground(.hidden)
        .background(Palette.bg)
        .environment(\.uiInList, true)
        .environment(\.uiCtx, c)
        .uiIf(submit != nil && inSheet) { v in
            v.toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button(label) { run(model, c, submit!) }.fontWeight(.semibold)
                }
            }
        }
    }

    /// Checks every field, then runs the action; a field with an error shows it and `submit` doesn't run.
    func run(_ model: UIFormModel, _ c: UICtx, _ submit: JSONMap) {
        model.showErrors = true
        var bad = false
        for f in UIForm.fields(in: block) where f["name"] != nil {
            if UIFieldBlock.check(f, model: model, ctx: c) { bad = true }
        }
        if bad { Haptics.error(); return }
        c.fire(UIScreenAction.list(submit["action"]), owner: "submit-\(block.id ?? "form")")
    }

    /// Every field block in a form (through sections and conditionals), in order.
    static func fields(in b: UIBlock) -> [UIBlock] {
        var out: [UIBlock] = []
        for c in b.children {
            if c.type == "field" { out.append(c) } else if c.type == "section" { out += fields(in: c) }
        }
        return out
    }
}

struct UIFieldBlock: View {
    let block: UIBlock
    let ctx: UICtx
    @Environment(\.uiInList) private var inList
    @Environment(\.uiEmbedded) private var embedded
    @State private var local = UIBox(.null)
    @State private var picker: PhotosPickerItem?
    @State private var picking = false
    @State private var importing = false
    /// the photo field's camera and scanner (revision 3)
    @State private var showCamera = false
    @State private var showScanner = false
    @State private var cameraProblem: String?
    @State private var handled = 0

    private var kind: String { block["kind"]?.string ?? "text" }

    private var name: String? { block["name"]?.string }
    private var bind: String? { block["bind"]?.string }

    private var box: UIBox {
        if let form = ctx.form, let name { return form.box(name) }
        if let bind { return ctx.screen.box(bind) }
        return local
    }

    private func write(_ v: JSON) {
        if let form = ctx.form, let name {
            form.box(name).value = v
            form.edited.insert(name)
            if form.showErrors { _ = Self.check(block, model: form, ctx: ctx) }
        } else if let bind {
            ctx.screen.setState([(bind, v)], animate: nil)
        } else { local.value = v }
        ctx.fire(block.actions("onChange"), locals: ["event": .map(["value": v])])
    }

    static let defaults: [String: JSON] = ["text": .string(""), "multiline": .string(""), "email": .string(""), "url": .string(""), "phone": .string(""), "toggle": .bool(false), "file": .list([]), "photo": .list([]), "secret": .string(""), "tokens": .list([])]

    var body: some View {
        let label = ctx.text(block, "label") ?? ""
        let initial = block["value"] != nil ? ctx.eval(block["value"]) : (Self.defaults[kind] ?? .null)
        let error = ctx.form.flatMap { f in name.map { f.error($0).value.string } } ?? nil
        VStack(alignment: .leading, spacing: 4) {
            control(label)
            if let help = ctx.text(block, "help") { Text(verbatim: help).font(.footnote).foregroundStyle(Brand.ink2) }
            if let error { Text(verbatim: error).font(.footnote).foregroundStyle(Palette.danger).accessibilityLabel(t("ios.ui.error_label", "Error: {message}", ["message": error])) }
        }
        // the first value, and again when its result changes while the field hasn't been edited (§ 7)
        .onChange(of: initial, initial: true) { _, v in
            let edited = name.map { ctx.form?.edited.contains($0) ?? false } ?? false
            if !edited { if let bind, ctx.form == nil { if block["value"] != nil, box.value.isNull { ctx.screen.setState([(bind, v)], animate: nil) } } else { box.value = v } }
        }
    }

    @ViewBuilder func control(_ label: String) -> some View {
        let b = Binding<JSON>(get: { box.value }, set: { write($0) })
        switch kind {
        case "toggle":
            Toggle(label, isOn: Binding(get: { b.wrappedValue.truthy }, set: { b.wrappedValue = .bool($0) })).tint(ctx.accent)
        case "multiline":
            VStack(alignment: .leading, spacing: 4) {
                Text(verbatim: label).font(.subheadline).foregroundStyle(Brand.ink2)
                TextField(ctx.text(block, "placeholder") ?? "", text: Binding(get: { b.wrappedValue.string ?? "" }, set: { b.wrappedValue = .string($0) }), axis: .vertical).lineLimit(3...8)
            }
        case "number":
            entry(label, least: 64) {
                TextField(label, text: Binding(
                    get: { b.wrappedValue.number.map { JSON.esNumber($0) } ?? "" },
                    set: { s in b.wrappedValue = Double(s.replacingOccurrences(of: ",", with: ".")).map { .number($0) } ?? .null }), prompt: ctx.text(block, "placeholder").map { Text(verbatim: $0) } ?? Text(verbatim: ""))
                    .keyboardType(.decimalPad).multilineTextAlignment(.trailing)
            }
        case "stepper":
            let lo = ctx.number(block, "min") ?? -1e9, hi = ctx.number(block, "max") ?? 1e9, step = ctx.number(block, "step") ?? 1
            Stepper(value: Binding(get: { b.wrappedValue.number ?? lo.clamped(to: lo...hi) }, set: { b.wrappedValue = .number($0) }), in: lo...hi, step: step) {
                entry(label) { Text(verbatim: JSON.esNumber(b.wrappedValue.number ?? 0)).monospacedDigit().foregroundStyle(Brand.ink2).fixedSize() }
            }
        case "slider":
            let lo = ctx.number(block, "min") ?? 0, hi = ctx.number(block, "max") ?? 1
            VStack(alignment: .leading) {
                LabeledContent(label) { Text(verbatim: JSON.esNumber(b.wrappedValue.number ?? lo)).monospacedDigit() }
                Slider(value: Binding(get: { b.wrappedValue.number ?? lo }, set: { b.wrappedValue = .number($0) }), in: lo...hi, step: ctx.number(block, "step") ?? (hi - lo) / 100)
            }
        case "secret":
            UISecretField(label: label, placeholder: ctx.text(block, "placeholder") ?? "", autocomplete: ctx.text(block, "autocomplete") ?? "new-password",
                          text: Binding(get: { b.wrappedValue.string ?? "" }, set: { b.wrappedValue = .string($0) }))
        case "tokens": UITokensField(label: label, block: block, ctx: ctx, tokens: b)
        case "picker": picker(label, b)
        case "date", "time", "datetime": dateControl(label, b)
        case "color":
            ColorPicker(label, selection: Binding(get: { Color(uiHex: b.wrappedValue.string ?? "#000000") ?? .black }, set: { b.wrappedValue = .string(UIFieldBlock.hex($0)) }), supportsOpacity: false)
        case "photo": photoControl(label, b)
        case "file": fileControl(label, b)
        default:
            entry(label, least: 120) {
                TextField(label, text: Binding(get: { b.wrappedValue.string ?? "" }, set: { b.wrappedValue = .string($0) }), prompt: ctx.text(block, "placeholder").map { Text(verbatim: $0) } ?? Text(verbatim: ""))
                    .multilineTextAlignment(.trailing)
                    .keyboardType(kind == "email" ? .emailAddress : (kind == "url" ? .URL : (kind == "phone" ? .phonePad : .default)))
                    .textInputAutocapitalization(kind == "text" ? .sentences : .never)
                    .autocorrectionDisabled(kind != "text")
            }
        }
    }

    /// A label and what is typed or chosen, at its trailing edge: the label has the room it needs and wraps when there
    /// is none left (`LabeledContent` cuts it at half the row), the value keeps `least` points.
    private func entry(_ label: String, least: CGFloat? = nil, @ViewBuilder value: () -> some View) -> some View {
        HStack(spacing: 8) {
            if !label.isEmpty { Text(verbatim: label).layoutPriority(1).accessibilityHidden(least != nil) }
            Spacer(minLength: 0)
            value().frame(minWidth: least)
        }
    }

    // MARK: pickers

    @ViewBuilder func picker(_ label: String, _ b: Binding<JSON>) -> some View {
        let options = (ctx.prop(block, "options").list ?? []).compactMap(\.map)
        let style = ctx.text(block, "pickerStyle") ?? "menu"
        // revision 3: `optionsFrom` (a data source), or `searchable` (default above 12 options): a row that opens a searchable list
        let searchable = block["searchable"] != nil ? ctx.bool(block, "searchable", false) : options.count > 12
        if block["optionsFrom"] != nil || (searchable && style == "menu") {
            UISearchablePicker(label: label, block: block, ctx: ctx, value: b)
        } else {
            classicPicker(label, b, options, style)
        }
    }

    @ViewBuilder func classicPicker(_ label: String, _ b: Binding<JSON>, _ options: [JSONMap], _ style: String) -> some View {
        let sel = Binding<String>(get: { Expr.str(b.wrappedValue) }, set: { key in
            b.wrappedValue = options.first { Expr.str($0["value"] ?? .null) == key }?["value"] ?? .string(key)
        })
        let content = ForEach(Array(options.enumerated()), id: \.offset) { _, o in
            if let icon = ctx.text(o["icon"]) { Label(o["label"]?.string ?? "", systemImage: UIStyle.symbol(icon)).tag(Expr.str(o["value"] ?? .null)) } else { Text(verbatim: o["label"]?.string ?? "").tag(Expr.str(o["value"] ?? .null)) }
        }
        switch style {
        case "segmented":
            VStack(alignment: .leading, spacing: 6) {
                Text(verbatim: label).font(.subheadline).foregroundStyle(Brand.ink2)
                SegmentedPicker(label, selection: sel, options: options.map { (Expr.str($0["value"] ?? .null), $0["label"]?.string ?? "") })
            }
        case "inline": Picker(label, selection: sel) { content }.pickerStyle(.inline)
        case "wheel": Picker(label, selection: sel) { content }.pickerStyle(.wheel)
        default:
            // outside a `List` the menu has padding of its own: taken off, its words line up with the rows around it
            let edge: CGFloat = inList && !embedded ? 0 : -12
            let menu = Picker(label, selection: sel) { content }.pickerStyle(.menu).labelsHidden()
            if label.isEmpty { menu.padding(.leading, -12) } else {
                // side by side with every word whole, else the menu under its label
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 8) {
                        Text(verbatim: label).fixedSize().accessibilityHidden(true)
                        Spacer(minLength: 0)
                        menu.fixedSize().padding(.trailing, edge)
                    }
                    VStack(alignment: .leading, spacing: 0) {
                        Text(verbatim: label).accessibilityHidden(true)
                        menu.padding(.leading, -12)
                    }
                }
            }
        }
    }

    // MARK: dates

    @ViewBuilder func dateControl(_ label: String, _ b: Binding<JSON>) -> some View {
        let tz = UIDate.zone(ctx.screen.env.snapshot.timeZone) ?? .current
        let comps: DatePickerComponents = kind == "date" ? .date : (kind == "time" ? .hourAndMinute : [.date, .hourAndMinute])
        DatePicker(label, selection: Binding<Date>(
            get: { Self.date(b.wrappedValue.string, kind: kind, tz: tz) ?? Date() },
            set: { b.wrappedValue = .string(Self.string($0, kind: kind, tz: tz)) }), displayedComponents: comps)
            .environment(\.timeZone, tz)
    }

    static func date(_ s: String?, kind: String, tz: TimeZone) -> Date? {
        guard let s else { return nil }
        if kind == "time" {
            let p = s.split(separator: ":").compactMap { Int($0) }
            guard p.count >= 2 else { return nil }
            return Date(timeIntervalSince1970: Double(UIDate.fromZone(.init(y: 2000, mo: 1, d: 1, h: p[0], mi: p[1]), tz)) / 1000)
        }
        switch UIDate.parse(s) {
        case .date(let f), .local(let f): return Date(timeIntervalSince1970: Double(UIDate.fromZone(f, tz)) / 1000)
        case .instant(let ms): return Date(timeIntervalSince1970: Double(ms) / 1000)
        case nil: return nil
        }
    }

    static func string(_ d: Date, kind: String, tz: TimeZone) -> String {
        let f = UIDate.toZone(Int((d.timeIntervalSince1970 * 1000).rounded()), tz)
        switch kind {
        case "date": return UIDate.formatDate(y: f.y, mo: f.mo, d: f.d)
        case "time": return String(format: "%02d:%02d", f.h, f.mi)
        default: var g = f; g.s = 0; g.ms = 0; return UIDate.formatLocal(g)
        }
    }

    static func hex(_ c: Color) -> String {
        let u = UIColor(c)
        var r: CGFloat = 0, g: CGFloat = 0, bl: CGFloat = 0, a: CGFloat = 0
        u.getRed(&r, green: &g, blue: &bl, alpha: &a)
        return String(format: "#%02X%02X%02X", Int((r * 255).rounded()), Int((g * 255).rounded()), Int((bl * 255).rounded()))
    }

    // MARK: files

    @ViewBuilder func fileControl(_ label: String, _ b: Binding<JSON>) -> some View {
        let count = b.wrappedValue.list?.count ?? 0
        let multiple = ctx.bool(block, "multiple", false)
        let accept = (ctx.prop(block, "accept").list ?? []).compactMap(\.string).compactMap { UTType(mimeType: $0) }
        HStack {
            Text(verbatim: label)
            Spacer()
            if count > 0 { Text(verbatim: t("ios.ui.files_chosen", "{n, plural, one {# file} other {# files}}", ["n": count])).foregroundStyle(Brand.ink2) }
            Button(t("ios.ui.choose", "Choose")) { importing = true }
        }
        .fileImporter(isPresented: $importing, allowedContentTypes: accept.isEmpty ? [.item] : accept, allowsMultipleSelection: multiple) { r in
            guard let name, case .success(let urls) = r else { return }
            for u in urls {
                let ok = u.startAccessingSecurityScopedResource()
                defer { if ok { u.stopAccessingSecurityScopedResource() } }
                if let data = try? Data(contentsOf: u) {
                    add(name, file: (u.lastPathComponent, UTType(filenameExtension: u.pathExtension)?.preferredMIMEType ?? "application/octet-stream", data), multiple: multiple, b)
                }
            }
        }
    }

    // MARK: photos: library, camera, scanner (§ 4.12.3)

    private var source: String { ["camera", "library"].contains(ctx.text(block, "source") ?? "") ? (ctx.text(block, "source") ?? "any") : "any" }
    private var scan: Bool { ctx.bool(block, "scan", false) }
    /// `capture` finds the field by `<form id>.<name>` or by its `bind` path
    private var captureKey: String? { name.map { "\(ctx.formID ?? "").\($0)" } ?? bind }

    @ViewBuilder func photoControl(_ label: String, _ b: Binding<JSON>) -> some View {
        let count = b.wrappedValue.list?.count ?? 0
        let multiple = ctx.bool(block, "multiple", false) && !scan && source != "camera"
        let trigger = captureKey.map { ctx.screen.captureTrigger($0) }
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(verbatim: label)
                Spacer()
                if count > 0 { Text(verbatim: t("ios.ui.files_chosen", "{n, plural, one {# file} other {# files}}", ["n": count])).foregroundStyle(Brand.ink2) }
                if scan {
                    Button(t("ios.ui.scan", "Scan")) { openScanner() }
                } else if source == "camera" {
                    Button(t("ios.ui.take_photo", "Take Photo")) { openCamera() }
                } else if source == "library" {
                    PhotosPicker(selection: $picker, matching: .images) { Text(t("ios.ui.choose", "Choose")) }
                } else {
                    Menu(t("ios.ui.add_photo", "Add")) {
                        Button(t("ios.ui.take_photo", "Take Photo"), systemImage: "camera") { openCamera() }
                        Button(t("ios.ui.choose_from_library", "Choose from Library"), systemImage: "photo.on.rectangle") { picking = true }
                    }
                }
            }
            if let cameraProblem {
                Text(verbatim: cameraProblem).font(.footnote).foregroundStyle(Palette.danger)
                Button(t("ios.ui.choose_from_library", "Choose from Library")) { picking = true }.font(.footnote)
            }
        }
        .photosPicker(isPresented: $picking, selection: $picker, matching: .images)
        .onChange(of: picker) { _, item in
            guard let item, let name else { return }
            picker = nil
            Task {
                guard let data = try? await item.loadTransferable(type: Data.self) else { return }
                let type = item.supportedContentTypes.first?.preferredMIMEType ?? "image/jpeg"
                add(name, file: ("photo.\(item.supportedContentTypes.first?.preferredFilenameExtension ?? "jpg")", type, data), multiple: multiple, b)
            }
        }
        .fullScreenCover(isPresented: $showCamera) {
            UICameraView { image in
                showCamera = false
                if let image, let name, let c = UICapture.photo(image) { add(name, file: (c.name, c.type, c.data), multiple: false, b) }
            }
            .ignoresSafeArea()
        }
        .fullScreenCover(isPresented: $showScanner) {
            UIScannerView { pages in
                showScanner = false
                guard let pages, let name else { return }
                var first = true
                for c in UICapture.scan(pages, format: ctx.text(block, "scanFormat") ?? "pdf") {
                    add(name, file: (c.name, c.type, c.data), multiple: !first, b)
                    first = false
                }
            }
            .ignoresSafeArea()
        }
        // the `capture` action opens it at once: the scanner, the library or the camera, as the field says
        .onAppear {
            trigger?.mounted = true
            handled = trigger?.count ?? 0
        }
        .onDisappear { trigger?.mounted = false }
        .onChange(of: trigger?.count ?? 0) { _, n in
            guard n > handled else { return }
            handled = n
            if scan { openScanner() } else if source == "library" { picking = true } else { openCamera() }
        }
    }

    private func openCamera() {
        cameraProblem = nil
        guard UICapture.cameraAvailable else { cameraProblem = t("ios.ui.no_camera", "This device has no camera."); return }
        guard !UICapture.cameraRefused else { cameraProblem = t("ios.ui.camera_off", "Camera access is off for OwnWing. Choose a photo instead, or turn it on in Settings."); return }
        showCamera = true
    }

    private func openScanner() {
        cameraProblem = nil
        guard UICapture.scannerAvailable else { cameraProblem = t("ios.ui.no_scanner", "Scanning isn't available on this device."); return }
        guard !UICapture.cameraRefused else { cameraProblem = t("ios.ui.camera_off", "Camera access is off for OwnWing. Choose a photo instead, or turn it on in Settings."); return }
        showScanner = true
    }

    func add(_ name: String, file: (String, String, Data), multiple: Bool, _ b: Binding<JSON>) {
        guard let form = ctx.form else { return }
        var list = multiple ? (form.files[name] ?? []) : []
        list.append((file.0, file.1, file.2))
        form.files[name] = list
        b.wrappedValue = .list(list.map { .map(["name": .string($0.name), "size": .number(Double($0.data.count)), "type": .string($0.type)]) })
    }

    // MARK: validation

    /// Runs the rules and the `validate` expression for one field; true when there is an error (shown under it).
    @discardableResult
    static func check(_ f: UIBlock, model: UIFormModel, ctx: UICtx) -> Bool {
        guard let name = f["name"]?.string else { return false }
        let value = model.box(name).value
        let c = UICtx(screen: ctx.screen, scope: LayeredScope(["value": value], over: FormScope(form: model, parent: ctx.scope)), form: model, formID: ctx.formID)
        let kind = f["kind"]?.string ?? "text"
        let problem = UIValidation.problem(kind: kind, value: value, required: c.bool(f, "required", false), min: f["min"].map { c.eval($0) }, max: f["max"].map { c.eval($0) }, minLength: c.int(f, "minLength"), maxLength: c.int(f, "maxLength"))
        var message: String?
        switch problem {
        case .required?: message = t("ios.ui.required", "Required")
        case .tooShort(let n)?: message = t("ios.ui.too_short", "At least {n, plural, one {# character} other {# characters}}", ["n": n])
        case .tooLong(let n)?: message = t("ios.ui.too_long", "At most {n, plural, one {# character} other {# characters}}", ["n": n])
        case .below(let n)?: message = t("ios.ui.too_small", "At least {n}", ["n": JSON.esNumber(n)])
        case .above(let n)?: message = t("ios.ui.too_large", "At most {n}", ["n": JSON.esNumber(n)])
        case .beforeDate?, .afterDate?: message = t("ios.ui.bad_date", "That date isn't allowed")
        case nil: break
        }
        if message == nil, kind == "tokens", let items = value.list, items.contains(where: { !UITokens.isValid($0.string ?? "", kind: c.text(f["tokenKind"]) ?? "text") }) {
            message = t("ios.ui.tokens_invalid", "Remove the entries that aren't valid")
        }
        if message == nil, let v = f["validate"] { message = c.text(v) }
        model.error(name).value = message.map(JSON.string) ?? .null
        return message != nil
    }
}

private extension Double {
    func clamped(to r: ClosedRange<Double>) -> Double { Swift.min(Swift.max(self, r.lowerBound), r.upperBound) }
}
