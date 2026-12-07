import SwiftUI
import OwnWingCore
import OwnWingUI

// Storage across the apps and removing a person for good (packages/contracts/auth/README.md § Across the
// apps), as on OwnWing's web pages: the person's own storage in their profile; for admins, each
// person's storage, their soft storage limit, and Remove for good (export, then erase).

// MARK: - Storage

/// The rows of a storage report: the total, the limit's bar when there is one, then each app.
struct StorageRows: View {
    let report: OwnWingID.StorageReport

    var body: some View {
        SettingLabel(t("ios.settings.storage.total", "Total"), value: Format.bytes(Double(report.total))) { IconChip("internaldrive.fill", .gray) }
        if let used = report.used, let quota = report.quotaBytes {
            VStack(alignment: .leading, spacing: 6) {
                ProgressView(value: used).tint(report.over ? Palette.danger : Palette.accent)
                Text(report.over
                     ? t("ios.settings.storage.over", "{used} of {quota}: over the limit", ["used": Format.bytes(Double(report.total)), "quota": Format.bytes(Double(quota))])
                     : t("ios.settings.storage.of", "{used} of {quota}", ["used": Format.bytes(Double(report.total)), "quota": Format.bytes(Double(quota))]))
                    .font(.footnote).monospacedDigit()
                    .foregroundStyle(report.over ? Palette.danger : Palette.label2)
            }
            .padding(.vertical, 4)
            .accessibilityElement(children: .combine)
        }
        ForEach(report.apps) { a in
            SettingLabel(ModuleID(appID: a.app)?.title ?? a.name,
                         subtitle: a.items.map { t("ios.settings.storage.items", "{n, plural, one {# item} other {# items}}", ["n": $0]) },
                         value: Format.bytes(Double(a.bytes))) { ApplicationMark(id: a.app, name: a.name) }
        }
    }

    /// Under the rows: the apps that didn't answer, or what the limit means.
    var footer: String? {
        if !report.unavailable.isEmpty {
            let names = report.unavailable.map { ModuleID(appID: $0)?.title ?? $0 }.formatted(.list(type: .and).locale(I18n.locale))
            return t("ios.settings.storage.unavailable", "{apps} didn''t answer just now, so the total leaves it out.", ["apps": names])
        }
        return nil
    }
}

/// A storage report, loaded by the page that shows it (its `.task`), so a section with nothing to
/// show yet still gets asked for.
@MainActor @Observable
final class StorageLoader {
    private(set) var report: OwnWingID.StorageReport?
    private(set) var failed = false

    /// Yours (`sub` nil) or one person's (admins).
    func load(_ app: AppModel, sub: String? = nil) async {
        do {
            if let sub { report = try await app.ownwingID.storage(of: sub) } else { report = try await app.ownwingID.accountStorage() }
            failed = false
        } catch {
            failed = true
        }
        #if DEBUG
        // the dev servers have no OwnWing: the contract's sample (dev-sim.sh passes it)
        if report == nil, app.devMode, let r = DevFixture.data("OWNWING_DEV_STORAGE", OwnWingID.StorageReport.self) { report = r; failed = false }
        #endif
    }
}

/// Settings › OwnWing (your profile): what your data takes in each app. Hidden when OwnWing
/// can't say (an older server, or offline).
struct AccountStorageSection: View {
    let storage: StorageLoader

    var body: some View {
        if let report = storage.report {
            let rows = StorageRows(report: report)
            Section {
                rows
            } header: {
                Text(t("ios.settings.storage", "Storage"))
            } footer: {
                Text(rows.footer ?? (report.quotaBytes != nil
                     ? t("ios.settings.storage.account_quota_footer", "Your admin set a storage limit. Over it, nothing stops working; they see it too.")
                     : t("ios.settings.storage.account_footer", "What your photos, files and everything else take on your server.")))
            }
            .id("storage")
        }
    }
}

/// People › a person (admins): their storage per app and in total, and their storage limit.
struct PersonStorageSection: View {
    let storage: StorageLoader
    let sub: String
    let name: String
    @Environment(AppModel.self) private var app

    var body: some View {
        Section {
            if let report = storage.report {
                StorageRows(report: report)
                NavigationLink {
                    QuotaPage(sub: sub, name: name, quota: report.quotaBytes) { Task { await storage.load(app, sub: sub) } }
                } label: {
                    SettingLabel(t("ios.settings.storage.limit", "Storage Limit"), value: report.quotaBytes.map { Format.bytes(Double($0)) } ?? t("ios.settings.storage.no_limit", "None")) { IconChip("gauge.with.dots.needle.67percent", color: Palette.warning) }
                }
                .accessibilityIdentifier("person.quota")
            } else {
                Text(storage.failed ? t("ios.settings.storage.unknown", "OwnWing can''t say right now.") : t("ios.settings.asking", "Asking OwnWing…")).foregroundStyle(Palette.label2)
            }
        } header: {
            Text(t("ios.settings.storage", "Storage"))
        } footer: {
            Text(storage.report.flatMap { StorageRows(report: $0).footer } ?? t("ios.settings.storage.person_footer", "A soft limit: over it, {name} and the admins see it; nothing is refused.", ["name": name]))
        }
    }
}

/// Sets or clears a person's soft storage limit (Face ID first, like every admin change).
struct QuotaPage: View {
    let sub: String
    let name: String
    let quota: Int64?
    var saved: () -> Void
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var limited = false
    @State private var gigabytes = ""
    @State private var busy = false
    @State private var error: String?

    /// The limit typed, in bytes (decimal gigabytes, as the sizes are shown); nil when it isn't a number.
    var bytes: Int64? {
        guard let gb = Double(gigabytes.replacingOccurrences(of: ",", with: ".").trimmingCharacters(in: .whitespaces)), gb > 0 else { return nil }
        return Int64((gb * 1_000_000_000).rounded())
    }

    var body: some View {
        Form {
            Section {
                Toggle(isOn: $limited.animation()) {
                    SettingLabel(t("ios.settings.storage.limit_toggle", "Limit Storage")) { IconChip("gauge.with.dots.needle.67percent", color: Palette.warning) }
                }
                if limited {
                    HStack {
                        TextField(t("ios.settings.storage.limit_field", "Limit"), text: $gigabytes)
                            .keyboardType(.decimalPad)
                            .multilineTextAlignment(.trailing)
                        Text(t("ios.settings.storage.gb", "GB")).foregroundStyle(Palette.label2)
                    }
                }
            } footer: {
                Text(t("ios.settings.storage.person_footer", "A soft limit: over it, {name} and the admins see it; nothing is refused.", ["name": name]))
            }
            if let error { Section { Text(error).foregroundStyle(Palette.danger) } }
        }
        .navigationTitle(t("ios.settings.storage.limit", "Storage Limit"))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .confirmationAction) {
                Button(action: save) { if busy { ProgressView() } else { Text(t("ios.settings.storage.save", "Save")) } }
                    .disabled(busy || (limited && bytes == nil))
            }
        }
        .onAppear {
            limited = quota != nil
            if let q = quota { gigabytes = Format.number(Double(q) / 1_000_000_000, digits: 1) }
        }
    }

    func save() {
        let value = limited ? bytes : nil
        busy = true
        error = nil
        Task {
            guard await confirmIdentity(t("ios.settings.storage.confirm", "Change {name}''s storage limit", ["name": name])) else { busy = false; return }
            do {
                try await app.ownwingID.setQuota(sub, bytes: value, confirmed: true)
                Haptics.success()
                saved()
                dismiss()
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
            busy = false
        }
    }
}

// MARK: - Remove for good

/// Remove for good's sheet: asked from its section, presented by the person's page (`PersonWorkspaceHost`).
@MainActor @Observable
final class EraseFlow {
    var asking = false
    /// The job finished and the person is gone: People again once the sheet has gone.
    var finished = false
}

/// People › a person, the last group (admins; never the owner or yourself): export everything of
/// theirs, then erase it from every app, then remove them.
struct RemoveForGoodSection: View {
    let flow: EraseFlow

    var body: some View {
        Section {
            Button(role: .destructive) { flow.asking = true } label: {
                Label(t("ios.settings.erase.button", "Remove for Good…"), systemImage: "trash.slash")
            }
            .foregroundStyle(Palette.danger)
            .accessibilityIdentifier("person.erase")
        } footer: {
            Text(t("ios.settings.erase.footer", "Their data is exported to a folder on your server, then erased from every app, and their account is removed. This can''t be undone."))
        }
    }
}

/// On the person's page (a stable host, not a row): loads their storage and presents Remove for good.
struct PersonWorkspaceHost: ViewModifier {
    let person: OwnWingID.AdminPerson
    let storage: StorageLoader
    let flow: EraseFlow
    /// Removed for good: back to People.
    var done: () -> Void
    @Environment(AppModel.self) private var app

    func body(content: Content) -> some View {
        @Bindable var flow = flow
        content
            .task { await storage.load(app, sub: person.sub) }
            .sheet(isPresented: $flow.asking, onDismiss: { if flow.finished { done() } }) {
                EraseSheet(person: person, finished: { flow.finished = true; flow.asking = false })
                    .macSheet(height: 400)
            }
            #if DEBUG
            // settings/person-<sub>/erase (the confirmation) or …/erase-job (the sample job's progress)
            .task { if DevFixture.route(endsWith: "/erase") || DevFixture.route(endsWith: "/erase-job") { try? await Task.sleep(for: .milliseconds(800)); flow.asking = true } }
            #endif
    }
}

/// What Remove for good does, the username typed to confirm, Face ID, then each app's export and
/// erase as OwnWing runs them, and the archive folder.
struct EraseSheet: View {
    let person: OwnWingID.AdminPerson
    var finished: () -> Void
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var typed = ""
    @State private var busy = false
    @State private var error: String?
    @State private var job: OwnWingID.EraseJob?

    var matches: Bool { typed.trimmingCharacters(in: .whitespaces).lowercased() == person.username.lowercased() }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    HStack(spacing: 14) {
                        Avatar(name: person.name, seed: person.sub, size: 48)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(person.name).font(.headline)
                            Text("@\(person.username)").font(.subheadline).foregroundStyle(Palette.label2)
                        }
                    }
                    .padding(.vertical, 2)
                }
                if let job { progress(job) } else { confirm }
                if let error { Section { Text(error).foregroundStyle(Palette.danger) } }
            }
            .navigationTitle(t("ios.settings.erase.title", "Remove for Good"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    if job == nil { Button(t("ios.settings.people.cancel", "Cancel")) { dismiss() } }
                }
                ToolbarItem(placement: .confirmationAction) {
                    if let job, job.finished { Button(t("ios.settings.people.done", "Done")) { if job.done { finished() } else { dismiss() } }.fontWeight(.semibold) }
                }
            }
            .interactiveDismissDisabled(job.map { !$0.finished } ?? busy)
            .task(id: job?.state) { await follow() }
            #if DEBUG
            .task { if app.devMode, DevFixture.route(endsWith: "/erase-job") { job = DevFixture.data("OWNWING_DEV_ERASE", OwnWingID.EraseJob.self) } }
            #endif
        }
    }

    // before: what happens, and the username typed to confirm

    @ViewBuilder var confirm: some View {
        Section {
            step(1, t("ios.settings.erase.step_export", "Every app exports {name}''s data into a folder on your server.", ["name": person.name]))
            step(2, t("ios.settings.erase.step_erase", "Each app then erases it."))
            step(3, t("ios.settings.erase.step_remove", "Their account is removed: signed out everywhere, and their username is never reused."))
        } header: {
            Text(t("ios.settings.erase.what", "What happens"))
        } footer: {
            Text(t("ios.settings.erase.safe", "If an export fails, nothing is erased."))
        }
        Section {
            TextField(t("ios.settings.erase.field", "Username"), text: $typed)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .accessibilityIdentifier("erase.username")
        } header: {
            Text(t("ios.settings.erase.type", "Type {username} to confirm", ["username": person.username]))
        }
        Section {
            Button(role: .destructive, action: start) {
                HStack {
                    Spacer()
                    if busy { ProgressView() } else { Text(t("ios.settings.erase.go", "Remove {name} for Good", ["name": person.name])).bold() }
                    Spacer()
                }
            }
            .disabled(!matches || busy)
            .accessibilityIdentifier("erase.go")
        } footer: {
            Text(t("ios.settings.erase.cant_undo", "This can''t be undone. The exports stay in the archive folder until you delete them."))
        }
    }

    func step(_ n: Int, _ text: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            Text(Format.number(Double(n))).font(.subheadline.weight(.bold)).foregroundStyle(Palette.danger).frame(width: 18)
            Text(text).font(.subheadline).foregroundStyle(Palette.label)
        }
    }

    // after: each app's export and erase, as the job goes

    @ViewBuilder func progress(_ job: OwnWingID.EraseJob) -> some View {
        Section {
            HStack(spacing: 10) {
                if !job.finished { ProgressView() } else {
                    Image(systemName: job.done ? "checkmark.circle.fill" : "exclamationmark.octagon.fill").foregroundStyle(job.done ? Palette.success : Palette.danger)
                }
                Text(headline(job)).font(.body.weight(.semibold))
            }
            ForEach(job.apps) { a in
                HStack(spacing: 12) {
                    ApplicationMark(id: a.app, name: a.name)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(ModuleID(appID: a.app)?.title ?? a.name)
                        Text(a.error ?? stage(a, job)).font(.footnote).foregroundStyle(a.error == nil ? Palette.label2 : Palette.danger)
                    }
                    Spacer()
                    Image(systemName: a.erased ? "checkmark.circle.fill" : a.exported ? "arrow.down.circle.fill" : a.error != nil ? "xmark.circle.fill" : "circle.dotted")
                        .foregroundStyle(a.erased ? Palette.success : a.error != nil ? Palette.danger : Palette.accentText)
                }
                .accessibilityElement(children: .combine)
            }
        } footer: {
            if let e = job.error { Text(e).foregroundStyle(Palette.danger) }
        }
        if !job.archive.isEmpty {
            Section {
                LabeledContent(t("ios.settings.erase.archive", "Archive folder"), value: job.archive)
            } footer: {
                Text(t("ios.settings.erase.archive_footer", "Each app''s export is a zip in this folder, in OwnWing''s archive on your server."))
            }
        }
    }

    func headline(_ job: OwnWingID.EraseJob) -> String {
        switch job.state {
        case "exporting": t("ios.settings.erase.exporting", "Exporting their data…")
        case "erasing": t("ios.settings.erase.erasing", "Erasing their data…")
        case "done": t("ios.settings.erase.done", "{name} is removed for good", ["name": person.name])
        default: t("ios.settings.erase.failed", "Stopped. Nothing more was erased.")
        }
    }

    func stage(_ a: OwnWingID.EraseJob.App, _ job: OwnWingID.EraseJob) -> String {
        if a.erased { return t("ios.settings.erase.app_erased", "Exported and erased") }
        if a.exported { return job.state == "erasing" ? t("ios.settings.erase.app_erasing", "Exported · erasing…") : t("ios.settings.erase.app_exported", "Exported") }
        return job.finished ? t("ios.settings.erase.app_untouched", "Not touched") : t("ios.settings.erase.app_exporting", "Exporting…")
    }

    func start() {
        busy = true
        error = nil
        Task {
            guard await confirmIdentity(t("ios.settings.erase.confirm", "Remove {name} for good", ["name": person.name])) else { busy = false; return }
            do {
                job = try await app.ownwingID.erase(person.sub, confirm: person.username, confirmed: true)
                Haptics.success()
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
            busy = false
        }
    }

    /// Asks OwnWing where the job stands until it is over.
    func follow() async {
        guard let current = job, !current.finished else { return }
        while !Task.isCancelled, let j = job, !j.finished {
            try? await Task.sleep(for: .milliseconds(1200))
            guard !Task.isCancelled else { return }
            if let fresh = try? await app.ownwingID.eraseJob(person.sub) {
                job = fresh
                if fresh.done { Haptics.success() } else if fresh.failed { Haptics.error() }
            }
        }
    }
}
