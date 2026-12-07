import SwiftUI
import PhotosUI
import OwnWingCore
import OwnWingUI
import ContactsCore

/// New and Edit: every field the contract has, in the order Apple's Contacts shows them: the
/// picture, the name, company and title, then phones, emails, addresses, websites, social
/// profiles, the birthday and other dates, relations, notes, groups, the favourite star.
struct ContactEditor: View {
    @Environment(ContactsModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var draft: ConDraft
    @State private var baseline: ConDraft
    let original: ConContact?
    @State private var photo: PhotoChange = .keep
    @State private var picked: PlatformImage?
    @State private var pickerItem: PhotosPickerItem?
    @State private var saving = false

    init(draft: ConDraft, original: ConContact?) {
        _draft = State(initialValue: draft)
        _baseline = State(initialValue: draft)
        self.original = original
    }

    var photoChanged: Bool {
        if case .keep = photo { return false }
        return true
    }

    var body: some View {
        NavigationStack {
            Form {
                photoSection
                Section {
                    SegmentedPicker(t("ios.contacts.kind", "Kind"), selection: $draft.kind, options: [
                        (ConKind.person, t("ios.contacts.kind.person", "Person")),
                        (ConKind.company, t("ios.contacts.kind.company", "Company")),
                    ])
                }
                nameSection
                ItemSection(addTitle: t("ios.contacts.add_phone", "add phone"), items: $draft.phones, labels: ConLabels.phone, placeholder: t("ios.contacts.phone", "Phone"), keyboard: .phonePad)
                ItemSection(addTitle: t("ios.contacts.add_email", "add email"), items: $draft.emails, labels: ConLabels.email, placeholder: t("ios.contacts.email", "Email"), keyboard: .emailAddress)
                addressSection
                ItemSection(addTitle: t("ios.contacts.add_url", "add website"), items: $draft.urls, labels: ConLabels.url, placeholder: t("ios.contacts.url", "Website"), keyboard: .URL)
                ItemSection(addTitle: t("ios.contacts.add_social", "add social profile"), items: $draft.social, labels: ConLabels.social, placeholder: t("ios.contacts.social", "Username"))
                birthdaySection
                datesSection
                relationsSection
                Section(t("ios.contacts.notes", "Notes")) {
                    TextField(t("ios.contacts.notes", "Notes"), text: $draft.notes, axis: .vertical).lineLimit(3...10)
                }
                Section {
                    NavigationLink {
                        GroupPicker(selection: $draft.groups)
                    } label: {
                        LabeledContent(t("ios.contacts.groups", "Groups"), value: draft.groups.isEmpty ? t("ios.contacts.none", "None") : draft.groups.joined(separator: ", "))
                    }
                    if original == nil || model.writableBooks.count > 1 {
                        Picker(t("ios.contacts.book", "Address Book"), selection: $draft.book) {
                            ForEach(model.writableBooks) { b in Text(b.name).tag(b.id) }
                        }
                    }
                    Toggle(t("ios.contacts.favorite_toggle", "Favourite"), isOn: $draft.favorite)
                }
            }
            .navigationTitle(original == nil ? t("ios.contacts.new", "New contact") : t("ios.contacts.edit", "Edit"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("ios.contacts.cancel", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("ios.contacts.save", "Save")) {
                        saving = true
                        Task {
                            let ok = await model.save(draft, original: original, photo: photo)
                            saving = false
                            if ok { dismiss() }
                        }
                    }
                    .disabled(saving || !draft.valid || (draft == baseline && !photoChanged))
                }
            }
            .interactiveDismissDisabled(draft != baseline || photoChanged)
            .onChange(of: pickerItem) { _, item in
                guard let item else { return }
                Task {
                    if let data = try? await item.loadTransferable(type: Data.self), let p = ContactPhotoPrep.prepare(data) {
                        picked = p.image
                        photo = .set(p.jpeg)
                    }
                    pickerItem = nil
                }
            }
        }
    }

    // MARK: sections

    var photoSection: some View {
        Section {
            VStack(spacing: 10) {
                Group {
                    if let picked {
                        Image(platformImage: picked).resizable().scaledToFill().frame(width: 96, height: 96).clipShape(Circle())
                    } else if let c = original, c.hasPhoto, !isRemoved {
                        ContactAvatar(contact: c, size: 96)
                    } else {
                        Text(initials).font(.system(size: Metrics.type(36), weight: .semibold)).foregroundStyle(.white)
                            .frame(width: 96, height: 96).background(Color(hex: 0x8E8E93).gradient, in: Circle())
                    }
                }
                HStack(spacing: 20) {
                    PhotosPicker(selection: $pickerItem, matching: .images) {
                        Text(hasPhoto ? t("ios.contacts.photo.change", "Change Photo") : t("ios.contacts.photo.add", "Add Photo"))
                    }
                    if hasPhoto {
                        Button(t("ios.contacts.photo.remove", "Remove"), role: .destructive) {
                            picked = nil
                            photo = (original?.hasPhoto ?? false) ? .remove : .keep
                        }
                        .buttonStyle(.borderless)
                    }
                }
                .font(.subheadline)
            }
            .frame(maxWidth: .infinity)
        }
        .listRowBackground(Color.clear)
    }

    var isRemoved: Bool {
        if case .remove = photo { return true }
        return false
    }

    var hasPhoto: Bool { picked != nil || ((original?.hasPhoto ?? false) && !isRemoved) }

    var initials: String {
        let s = [draft.name.given, draft.name.family].compactMap { $0.first.map { String($0).uppercased() } }.joined()
        return s.isEmpty ? (draft.company.first.map { String($0).uppercased() } ?? "?") : s
    }

    @ViewBuilder var nameSection: some View {
        if draft.kind == .person {
            Section {
                TextField(t("ios.contacts.name.prefix", "Prefix"), text: $draft.name.prefix)
                TextField(t("ios.contacts.name.given", "First name"), text: $draft.name.given)
                TextField(t("ios.contacts.name.middle", "Middle name"), text: $draft.name.middle)
                TextField(t("ios.contacts.name.family", "Last name"), text: $draft.name.family)
                TextField(t("ios.contacts.name.suffix", "Suffix"), text: $draft.name.suffix)
                TextField(t("ios.contacts.name.nickname", "Nickname"), text: $draft.name.nickname)
                DisclosureGroup(t("ios.contacts.name.phonetic", "Phonetic name")) {
                    TextField(t("ios.contacts.name.phonetic_given", "Phonetic first name"), text: $draft.name.phoneticGiven)
                    TextField(t("ios.contacts.name.phonetic_family", "Phonetic last name"), text: $draft.name.phoneticFamily)
                }
            }
        }
        Section {
            TextField(t("ios.contacts.company", "Company"), text: $draft.company)
            TextField(t("ios.contacts.department", "Department"), text: $draft.department)
            if draft.kind == .person {
                TextField(t("ios.contacts.job_title", "Job title"), text: $draft.title)
            }
        }
    }

    var addressSection: some View {
        Section {
            ForEach($draft.addresses) { $a in
                VStack(alignment: .leading, spacing: 8) {
                    LabelMenu(label: $a.label, options: ConLabels.address)
                    TextField(t("ios.contacts.address.street", "Street"), text: $a.street, axis: .vertical)
                    TextField(t("ios.contacts.address.city", "City"), text: $a.city)
                    HStack {
                        TextField(t("ios.contacts.address.region", "State or region"), text: $a.region)
                        TextField(t("ios.contacts.address.postal", "Postal code"), text: $a.postalCode)
                    }
                    TextField(t("ios.contacts.address.country", "Country"), text: $a.country)
                }
            }
            .onDelete { draft.addresses.remove(atOffsets: $0) }
            Button { draft.addresses.append(.init(label: ConLabels.first(ConLabels.address))) } label: {
                Label(t("ios.contacts.add_address", "add address"), systemImage: "plus.circle.fill")
            }
        }
    }

    var birthdaySection: some View {
        Section {
            if let b = draft.birthday {
                DateField(title: t("ios.contacts.birthday_title", "Birthday"), date: Binding(get: { b }, set: { draft.birthday = $0 }))
                Button(t("ios.contacts.remove_birthday", "Remove birthday"), role: .destructive) { draft.birthday = nil }
            } else {
                Button { draft.birthday = ConDate(date: Date(), withYear: false) } label: {
                    Label(t("ios.contacts.add_birthday", "add birthday"), systemImage: "plus.circle.fill")
                }
            }
        }
    }

    var datesSection: some View {
        Section {
            ForEach($draft.dates) { $d in
                VStack(alignment: .leading, spacing: 6) {
                    LabelMenu(label: $d.label, options: ConLabels.date)
                    DateField(title: "", date: $d.date)
                }
            }
            .onDelete { draft.dates.remove(atOffsets: $0) }
            Button { draft.dates.append(.init(label: ConLabels.first(ConLabels.date), date: ConDate(date: Date(), withYear: true))) } label: {
                Label(t("ios.contacts.add_date", "add date"), systemImage: "plus.circle.fill")
            }
        }
    }

    var relationsSection: some View {
        Section {
            ForEach($draft.relations) { $r in
                HStack(spacing: 10) {
                    LabelMenu(label: $r.label, options: ConLabels.relation)
                    TextField(t("ios.contacts.relation.name", "Name"), text: $r.name)
                }
            }
            .onDelete { draft.relations.remove(atOffsets: $0) }
            Button { draft.relations.append(.init(label: ConLabels.first(ConLabels.relation))) } label: {
                Label(t("ios.contacts.add_relation", "add related name"), systemImage: "plus.circle.fill")
            }
        }
    }
}

#if os(macOS)
typealias UIKeyboardType = MacKeyboardType
#endif

/// A list of rows (phones, emails, websites, profiles): a label menu and a value each.
struct ItemSection: View {
    let addTitle: String
    @Binding var items: [ConDraft.Item]
    let labels: [String]
    let placeholder: String
    var keyboard: UIKeyboardType = .default

    var body: some View {
        Section {
            ForEach($items) { $item in
                HStack(spacing: 10) {
                    LabelMenu(label: $item.label, options: labels)
                    TextField(placeholder, text: $item.value)
                        .keyboardType(keyboard)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                }
            }
            .onDelete { items.remove(atOffsets: $0) }
            Button { items.append(.init(label: ConLabels.first(labels))) } label: {
                Label(addTitle, systemImage: "plus.circle.fill")
            }
        }
    }
}

/// A label: the contract's keywords in the person's language, or "Custom Label…".
struct LabelMenu: View {
    @Binding var label: String
    let options: [String]
    @State private var custom = false
    @State private var text = ""

    var body: some View {
        Menu {
            ForEach(options, id: \.self) { o in Button(ConLabelText.title(o)) { label = o } }
            Button(t("ios.contacts.custom_label_item", "Custom Label…"), systemImage: "pencil") {
                text = options.contains(label) ? "" : label
                custom = true
            }
        } label: {
            Text(label.isEmpty ? t("ios.contacts.label", "label") : ConLabelText.title(label))
                .font(.subheadline).foregroundStyle(ConTokens.accentText)
                .frame(minWidth: 64, alignment: .leading).lineLimit(1)
        }
        .buttonStyle(.borderless)
        .alert(t("ios.contacts.custom_label", "Custom Label"), isPresented: $custom) {
            TextField(t("ios.contacts.label_field", "Label"), text: $text)
            Button(t("ios.contacts.cancel", "Cancel"), role: .cancel) {}
            Button(t("ios.contacts.save", "Save")) { label = text.trimmingCharacters(in: .whitespaces) }
        }
    }
}

/// A day with or without its year (a birthday often has none).
struct DateField: View {
    let title: String
    @Binding var date: ConDate

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            DatePicker(title, selection: Binding(get: { date.date }, set: { date = ConDate(date: $0, withYear: date.year != nil) }), displayedComponents: .date)
                .environment(\.timeZone, TimeZone(identifier: "UTC") ?? .current)
            Toggle(t("ios.contacts.include_year", "Include year"), isOn: Binding(
                get: { date.year != nil },
                set: { on in date = ConDate(month: date.month, day: date.day, year: on ? (date.year ?? Calendar.current.component(.year, from: Date())) : nil) }))
                .font(.subheadline)
        }
    }
}

/// Which groups a contact is in; a new group is a name typed here.
struct GroupPicker: View {
    @Binding var selection: [String]
    @Environment(ContactsModel.self) private var model
    @State private var added: [String] = []
    @State private var newName = ""

    var names: [String] {
        var all = model.groups.map(\.name)
        for n in added + selection where !all.contains(n) { all.append(n) }
        return all
    }

    var body: some View {
        List {
            Section {
                ForEach(names, id: \.self) { n in
                    Button {
                        if selection.contains(n) { selection.removeAll { $0 == n } } else { selection.append(n) }
                    } label: {
                        HStack {
                            Text(n).foregroundStyle(Palette.ink)
                            Spacer()
                            if selection.contains(n) { Image(systemName: "checkmark").foregroundStyle(ConTokens.accentText) }
                        }
                    }
                }
            }
            Section {
                HStack {
                    TextField(t("ios.contacts.new_group", "New group"), text: $newName)
                    Button(t("ios.contacts.add", "Add")) {
                        let n = newName.trimmingCharacters(in: .whitespaces)
                        guard !n.isEmpty else { return }
                        added.append(n)
                        if !selection.contains(n) { selection.append(n) }
                        newName = ""
                    }
                    .disabled(newName.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
        }
        .navigationTitle(t("ios.contacts.groups", "Groups"))
        .navigationBarTitleDisplayMode(.inline)
    }
}

/// A picked picture, brought down to what a contact needs (1024 px on its long side, JPEG).
enum ContactPhotoPrep {
    @MainActor static func prepare(_ data: Data) -> (jpeg: Data, image: PlatformImage)? {
        guard let img = PlatformImage(data: data) else { return nil }
        let longest = max(img.size.width, img.size.height)
        guard longest > 0 else { return nil }
        let scale = min(1, 1024 / longest)
        let size = CGSize(width: img.size.width * scale, height: img.size.height * scale)
        #if os(iOS)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        let out = UIGraphicsImageRenderer(size: size, format: format).image { _ in img.draw(in: CGRect(origin: .zero, size: size)) }
        #else
        let out = NSImage(size: size, flipped: false) { rect in img.draw(in: rect); return true }
        #endif
        guard let jpeg = out.jpegData(compressionQuality: 0.85) else { return nil }
        return (jpeg, out)
    }
}
